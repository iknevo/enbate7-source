use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use color_eyre::eyre::Result;
#[cfg(test)]
use color_eyre::eyre::eyre;

use crate::dictation::claude_code;
use crate::dictation::context::ContextSnapshot;
use crate::dictation::numbers::numbers_only;
use crate::dictation::text_replacements::ReplacementSet;
use crate::dictation::vocabulary::VocabularyEntry;

mod catalog;
mod processed;

#[cfg(test)]
use self::catalog::enbate7_catalog;
pub use self::catalog::{ModelCatalog, ModelChoice, load_model_catalog};
pub use self::processed::{Processed, ProcessingObservation};

const PROTOCOL_PROMPT: &str = "You transform dictated speech into replacement text. Return only the text that should be pasted. Do not add an explanation, label, alternative, or Markdown fence.\n\nNumbers: keep every number the speaker said. Never drop, merge, reorder, round, or reinterpret a number, and never add thousands separators or other formatting to a number that the transcript already writes in digits.\n\nLists: unless the profile instructions say otherwise, when the speaker enumerates items (for example \"point one ... point two ...\", \"first ... second ...\", or \"number one ... number two ...\"), keep every item and write them as a numbered list, one item per line (\"1. ...\", \"2. ...\"), without the spoken cue words.";

pub use crate::app_settings::DictationPostProcessing as PostProcessingSettings;

#[derive(Clone)]
pub struct Profile {
    name: String,
    ai_enabled: bool,
    prompt: String,
    model: Option<Model>,
    deadline: Duration,
    replacements: ReplacementSet,
    /// The mode's own vocabulary, heard and spelled ahead of the shared list.
    vocabulary: Vec<VocabularyEntry>,
    /// Who rewrites when the mode's own model fails (Output › English).
    backup: Option<Model>,
}

impl Profile {
    pub fn new(name: impl Into<String>, prompt: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ai_enabled: false,
            prompt: prompt.into(),
            model: None,
            deadline: Duration::from_secs(30),
            replacements: ReplacementSet::default(),
            vocabulary: Vec::new(),
            backup: None,
        }
    }

    pub(crate) fn vocabulary(mut self, vocabulary: Vec<VocabularyEntry>) -> Self {
        self.vocabulary = vocabulary;
        self
    }

    pub fn ai_enabled(mut self, enabled: bool) -> Self {
        self.ai_enabled = enabled;
        self
    }

    /// Whether this profile runs the rewrite.
    #[cfg(test)]
    pub(crate) fn rewrites(&self) -> bool {
        self.ai_enabled
    }

    pub(crate) fn replacements(mut self, replacements: ReplacementSet) -> Self {
        self.replacements = replacements;
        self
    }

    pub fn model(mut self, provider: impl Into<String>, id: impl Into<String>) -> Self {
        self.model = Some(Model {
            provider: provider.into(),
            id: id.into(),
        });
        self
    }

    pub fn deadline(mut self, deadline: Duration) -> Self {
        self.deadline = deadline;
        self
    }

    pub(crate) fn from_mode(mode: &crate::app_settings::DictationMode) -> Self {
        Self::configured(
            "Global",
            ReplacementSet::new(&mode.replacements),
            &mode.post_processing,
        )
        .vocabulary(mode.vocabulary.clone())
    }

    /// Builds a runtime profile from persisted settings. A malformed model key
    /// falls back to the default model rather than disabling the mode.
    pub(crate) fn configured(
        name: impl Into<String>,
        replacements: ReplacementSet,
        settings: &PostProcessingSettings,
    ) -> Self {
        Self::configured_under(
            name,
            replacements,
            settings,
            crate::policy::Policy::current(),
        )
    }

    /// [`Self::configured`] under `policy`: a managed lock drops the
    /// rewrite, leaving the mode saved as is.
    fn configured_under(
        name: impl Into<String>,
        replacements: ReplacementSet,
        settings: &PostProcessingSettings,
        policy: crate::policy::Policy,
    ) -> Self {
        use crate::policy::Lock;
        let mut profile = Self::new(name, &settings.prompt)
            .ai_enabled(settings.enabled && !policy.locks(Lock::OpenCodeProcessing))
            .replacements(replacements);
        if let Some((provider, model)) = settings
            .model
            .as_deref()
            .and_then(|key| key.split_once('/'))
        {
            profile = profile.model(provider, model);
        }
        if settings.claude_backup {
            profile.backup = Some(crate::dictation::claude_code::default_model());
        }
        profile.deadline(Duration::from_secs(settings.deadline_seconds.max(1)))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Model {
    pub provider: String,
    pub id: String,
}

#[derive(Clone)]
pub struct Profiles {
    default: Profile,
}

impl Profiles {
    pub(crate) fn from_settings(
        settings: &crate::app_settings::DictationProcessingSettings,
    ) -> Self {
        let profiles = Self::new(Profile::from_mode(&settings.default_mode));
        // A unit test never starts either ahead of the words.
        if !cfg!(test) {
            use crate::dictation::local_model;
            let default = &profiles.default;
            local_model::want(
                default
                    .model
                    .as_ref()
                    .filter(|model| default.ai_enabled && model.provider == local_model::PROVIDER)
                    .map(|_| instructions(&default.prompt)),
            );
            let Model { provider, id } = writer(default.model.as_ref());
            let claude = default.ai_enabled && provider == claude_code::PROVIDER;
            claude_code::want(claude.then(|| claude_code::Wanted {
                model: id,
                instructions: instructions(&default.prompt),
            }));
        }
        profiles
    }

    pub fn new(default: Profile) -> Self {
        Self { default }
    }

    /// The mode's own vocabulary.
    pub(crate) fn vocabulary(&self) -> Vec<VocabularyEntry> {
        self.default.vocabulary.clone()
    }

    /// Whether a rewrite runs.
    pub(crate) fn rewrites(&self) -> bool {
        self.default.ai_enabled
    }

    /// Enbate7: that mode's rewrite of an annotation, whose words come in one
    /// part for each picture. Every part comes back in its place, or none do.
    #[cfg(hex_capture)]
    pub(crate) fn rewrite_parts(&self, parts: &[String]) -> Result<Vec<String>, String> {
        let profile = &self.default;
        let clean_up = crate::app_settings::clean_up_what_i_say();
        let heard: Vec<String> = parts
            .iter()
            .map(|part| corrected(profile, part, "auto", clean_up))
            .collect();
        let vocabulary = crate::dictation::vocabulary::merged(
            &profile.vocabulary,
            &crate::dictation::vocabulary::entries(),
        );
        let prompt = parts_prompt(profile, &heard, &vocabulary);
        // A long recording takes longer to write than a dictation.
        let letters: usize = heard.iter().map(|part| part.chars().count()).sum();
        let deadline =
            (profile.deadline + Duration::from_millis(letters as u64 * 10)).min(PARTS_DEADLINE);
        let cancelled = AtomicBool::new(false);
        let started = Instant::now();
        let mut written = None;
        let (_, observation) = with_backup(
            &writer(profile.model.as_ref()),
            profile.backup.as_ref(),
            deadline,
            started,
            &cancelled,
            |model, deadline| {
                let (text, mut observation) =
                    generate_observed(&prompt, model, deadline, &cancelled, &profile.name, started);
                if let Some(text) = &text {
                    written = read_parts(text, &heard);
                    if written.is_none() {
                        observation.fallback = Some("the parts came back mixed up".into());
                    }
                }
                (text, observation)
            },
        );
        tracing::info!(
            latency_ms = observation.latency_ms,
            model = %observation.model.as_deref().unwrap_or_default(),
            parts = heard.len(),
            fallback = observation.fallback.as_deref().map(claude_code::for_log),
            "annotation rewrite finished"
        );
        let written = written.ok_or_else(|| observation.fallback.unwrap_or_default())?;
        Ok(written
            .iter()
            .map(|part| crate::dictation::vocabulary::correct_rewrite(part, &vocabulary))
            .collect())
    }

    pub fn process_cancellable(
        &self,
        transcript: &str,
        language: &str,
        context: &ContextSnapshot,
        cancelled: &AtomicBool,
    ) -> Processed {
        self.process_cancellable_inner(
            transcript,
            language,
            context,
            cancelled,
            true,
            crate::app_settings::clean_up_what_i_say(),
        )
    }

    /// The same steps for text that isn't being dictated now (the local API's
    /// `process=global`, and a sentence History writes again): no Chinese
    /// output formatting and no notice, which belong to a dictation's paste.
    pub fn process_api_cancellable(
        &self,
        transcript: &str,
        language: &str,
        context: &ContextSnapshot,
        cancelled: &AtomicBool,
    ) -> Processed {
        self.process_cancellable_inner(
            transcript,
            language,
            context,
            cancelled,
            false,
            crate::app_settings::clean_up_what_i_say(),
        )
    }

    fn process_cancellable_inner(
        &self,
        transcript: &str,
        language: &str,
        context: &ContextSnapshot,
        cancelled: &AtomicBool,
        is_dictation: bool,
        clean_up: bool,
    ) -> Processed {
        let profile = &self.default;
        let corrected = corrected(profile, transcript, language, clean_up);
        // A transcript of numbers alone has nothing to rewrite; a model only
        // turns it into digits and re-punctuates it (#949).
        let numbers_only = numbers_only(&corrected);
        // Clean up what I say: the tagger takes the ums, repeats, and
        // spoken corrections out of what was heard, ahead of the mode's
        // rewrite. Numbers alone stay as they are.
        let (cleaned, tagged) = crate::dictation::cleanup::stage(
            clean_up,
            &corrected,
            &crate::dictation::cleanup::Dictation {
                model: context.transcription_model,
                language,
                heard: context.heard_language.as_deref(),
                numbers_only,
                cancelled,
                vocabulary: &profile.vocabulary,
                screen_terms: &context.screen_terms,
            },
        );
        let corrected = crate::dictation::english_casing::apply_if(
            &cleaned,
            language,
            numbers_only,
            &profile.vocabulary,
            &context.screen_terms,
        );
        if profile.ai_enabled && numbers_only {
            tracing::info!(
                profile = profile.name,
                "dictation post-processing skipped for a numbers-only transcript"
            );
        }
        if !profile.ai_enabled {
            tracing::info!(
                profile = profile.name,
                "dictation post-processing skipped: the rewrite is off for this mode"
            );
        }
        if !profile.ai_enabled || numbers_only {
            return Processed {
                text: finished(corrected, is_dictation, language),
                observation: tagged,
            };
        }
        let vocabulary = crate::dictation::vocabulary::merged(
            &profile.vocabulary,
            &crate::dictation::vocabulary::entries(),
        );
        let prompt = prompt(profile, &corrected, context, &vocabulary);
        let started = Instant::now();
        let (text, observation) = with_backup(
            &writer(profile.model.as_ref()),
            profile.backup.as_ref(),
            profile.deadline,
            started,
            cancelled,
            |model, deadline| {
                generate_observed(&prompt, model, deadline, cancelled, &profile.name, started)
            },
        );
        let text =
            text.map(|text| crate::dictation::vocabulary::correct_rewrite(&text, &vocabulary));
        let model = observation.model.as_deref().unwrap_or_default();
        match &observation.fallback {
            None => tracing::info!(
                profile = profile.name,
                latency_ms = observation.latency_ms,
                model = %model,
                "dictation post-processing completed"
            ),
            Some(reason) => tracing::warn!(
                profile = profile.name,
                latency_ms = observation.latency_ms,
                model = %model,
                reason = claude_code::for_log(reason),
                "dictation post-processing failed; pasting the corrected transcript"
            ),
        }
        if let Some(reason) = &observation.fallback
            && is_dictation
            && !cancelled.load(std::sync::atomic::Ordering::Acquire)
        {
            crate::rune_ui::live_text::show_failure(&pasted_as_heard(reason));
        }
        Processed {
            text: finished(text.unwrap_or(corrected), is_dictation, language),
            observation: Some(observation),
        }
    }
}

/// What the notice says when a dictation is pasted without its rewrite, so
/// Arabic where English was expected comes with the reason.
fn pasted_as_heard(reason: &str) -> String {
    format!(
        "Pasted as heard, not translated. {}.",
        reason.trim().trim_end_matches('.')
    )
}

/// `text` as it is pasted: a dictation's Chinese gets its script and spacing.
fn finished(text: String, is_dictation: bool, language: &str) -> String {
    if is_dictation {
        crate::dictation::style::format_dictation(text, language)
    } else {
        text
    }
}

/// Runs `model`, then `backup` when that fails. Both share the deadline:
/// the first gets half, so a stalled one still leaves time for the other.
fn with_backup(
    model: &Model,
    backup: Option<&Model>,
    deadline: Duration,
    started: Instant,
    cancelled: &AtomicBool,
    mut run: impl FnMut(&Model, Duration) -> (Option<String>, ProcessingObservation),
) -> (Option<String>, ProcessingObservation) {
    let Some(backup) = backup.filter(|backup| model.provider != backup.provider) else {
        return run(model, deadline);
    };
    let first = run(model, deadline / 2);
    let Some(reason) = first.1.fallback.clone() else {
        return first;
    };
    if cancelled.load(Ordering::Acquire) {
        return first;
    }
    tracing::warn!(
        model = %first.1.model.as_deref().unwrap_or_default(),
        reason = claude_code::for_log(&reason),
        "the rewrite failed; using the backup"
    );
    let (text, mut observation) = run(backup, deadline.saturating_sub(started.elapsed()));
    observation.fallback = observation
        .fallback
        .map(|also| format!("{reason}; the backup also failed: {also}"));
    (text, observation)
}

/// Runs one generation and reports it as a processing observation. The text is
/// `None` whenever the caller must fall back, with the reason recorded in the
/// observation.
fn generate_observed(
    prompt: &str,
    model: &Model,
    deadline: Duration,
    cancelled: &AtomicBool,
    profile_name: &str,
    started: Instant,
) -> (Option<String>, ProcessingObservation) {
    observed(
        generate_cancellable(prompt, model, deadline, cancelled),
        model,
        profile_name,
        started.elapsed(),
    )
}

/// The text and observation for one generation. The observation names the
/// model that was asked, whether or not it answered, so logs and retained
/// events say which one it was.
fn observed(
    result: Result<String>,
    model: &Model,
    profile_name: &str,
    elapsed: Duration,
) -> (Option<String>, ProcessingObservation) {
    let (text, fallback) = match result {
        Ok(generated) => {
            let trimmed = generated.trim();
            let text = (!trimmed.is_empty()).then(|| trimmed.to_owned());
            let fallback = text
                .is_none()
                .then(|| "processor returned empty text".to_owned());
            (text, fallback)
        }
        Err(error) => (None, Some(error.to_string())),
    };
    let observation = ProcessingObservation {
        profile: profile_name.into(),
        latency_ms: elapsed.as_millis() as u64,
        model: Some(format!("{}/{}", model.provider, model.id)),
        fallback,
    };
    (text, observation)
}

/// The transcript after speech preparation and the mode's corrections.
fn corrected(profile: &Profile, transcript: &str, language: &str, clean_up: bool) -> String {
    profile
        .replacements
        .replace(&prepare_transcript(transcript, language, clean_up))
}

/// The transcript ahead of the mode's corrections: Clean up what I say writes
/// spoken paired quotes as quotation marks.
fn prepare_transcript(transcript: &str, language: &str, clean_up: bool) -> String {
    if clean_up && crate::dictation::cleanup::applies_to(language) {
        crate::dictation::spoken_formatting::apply_paired_quotes(transcript)
    } else {
        transcript.to_owned()
    }
}

fn prompt(
    profile: &Profile,
    transcript: &str,
    context: &ContextSnapshot,
    vocabulary: &[VocabularyEntry],
) -> String {
    let application = context.application.as_deref().unwrap_or("unknown");
    let host = context.browser_host().unwrap_or("none");
    format!(
        "{}\n\n{}Foreground application: {application}\nBrowser host: {host}\n\nRaw transcript:\n<transcript>\n{transcript}\n</transcript>",
        instructions(&profile.prompt),
        vocabulary_lines(vocabulary)
    )
}

/// What every prompt of a mode starts with, the same for each dictation.
pub(super) fn instructions(profile: &str) -> String {
    format!("{PROTOCOL_PROMPT}\n\nProfile instructions:\n{profile}")
}

/// The longest an annotation waits to be written before it is copied as heard.
#[cfg(hex_capture)]
const PARTS_DEADLINE: Duration = Duration::from_secs(60);

#[cfg(hex_capture)]
const PARTS_PROMPT: &str = "The speaker is explaining something on their screen. The transcript is split into numbered parts, one for each picture that was showing. Pictures are taken at every click, so the split often falls in the middle of a sentence. Return the same numbered parts: each starts on a new line with its number in square brackets, like [1], followed by its text. Keep every number, in order.\n\nRead all the parts first, and write whole sentences: never break one between two parts. Put each sentence in the part where the speaker starts it, and leave it out of the parts it runs on into. When nothing starts in a part, write only its number. For example, \"[1] open the menu and then\", \"[2] press\", \"[3] save. The colour is wrong\" becomes \"[1] Open the menu and then press save.\", \"[2]\", \"[3] The colour is wrong.\"";

#[cfg(hex_capture)]
fn parts_prompt(profile: &Profile, parts: &[String], vocabulary: &[VocabularyEntry]) -> String {
    let transcript = parts
        .iter()
        .enumerate()
        .map(|(index, part)| {
            let part = part.split_whitespace().collect::<Vec<_>>().join(" ");
            format!("[{}] {part}\n", index + 1)
        })
        .collect::<String>();
    format!(
        "{PROTOCOL_PROMPT}\n\nProfile instructions:\n{}\n\n{PARTS_PROMPT}\n\n{}Foreground application: a screen recording\n\nRaw transcript:\n<transcript>\n{transcript}</transcript>",
        profile.prompt,
        vocabulary_lines(vocabulary)
    )
}

/// The numbered parts in `text`, one for each that was `heard`, or `None`
/// unless each is there once and in order.
#[cfg(hex_capture)]
fn read_parts(text: &str, heard: &[String]) -> Option<Vec<String>> {
    let mut parts: Vec<String> = Vec::new();
    for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let numbered = line
            .strip_prefix('[')
            .and_then(|line| line.split_once(']'))
            .and_then(|(number, rest)| Some((number.trim().parse::<usize>().ok()?, rest)))
            .filter(|(number, _)| *number > 0);
        match numbered {
            Some((number, rest)) => {
                parts.extend(unsaid(heard, parts.len(), number - 1));
                if number != parts.len() + 1 {
                    return None;
                }
                parts.push(rest.trim().to_owned());
            }
            None => {
                let part = parts.last_mut()?;
                if !part.is_empty() {
                    part.push(' ');
                }
                part.push_str(line);
            }
        }
    }
    parts.extend(unsaid(heard, parts.len(), heard.len()));
    (parts.len() == heard.len()).then_some(parts)
}

/// Empty parts for the ones from `from` up to `to` that had no words: a small
/// model leaves those numbers out, and nothing is lost.
#[cfg(hex_capture)]
fn unsaid(heard: &[String], from: usize, to: usize) -> Vec<String> {
    heard
        .get(from..to)
        .into_iter()
        .flatten()
        .take_while(|part| part.trim().is_empty())
        .map(|_| String::new())
        .collect()
}

/// The vocabulary as prompt lines, so a rewrite spells its terms right;
/// nothing when it is empty (or its experiment is off).
fn vocabulary_lines(vocabulary: &[VocabularyEntry]) -> String {
    if vocabulary.is_empty() {
        return String::new();
    }
    let word = |entry: &VocabularyEntry| match entry.sounds_like.as_slice() {
        [] => entry.term.clone(),
        spellings => format!(
            "{} (may be transcribed as {})",
            entry.term,
            spellings.join(", ")
        ),
    };
    if vocabulary.iter().any(|entry| !entry.note.is_empty()) {
        let lines = vocabulary
            .iter()
            .map(|entry| match entry.note.as_str() {
                "" => format!("- {}\n", word(entry)),
                note => format!("- {}: {note}\n", word(entry)),
            })
            .collect::<String>();
        return format!(
            "Vocabulary (spell these exactly when the speaker means them). Some say what the word is after a colon: use that word only when the sentence shows the speaker means it, and otherwise keep the word that was heard.\n{lines}\n"
        );
    }
    let terms = vocabulary.iter().map(word).collect::<Vec<_>>().join("; ");
    format!("Vocabulary (spell these exactly when the speaker means them): {terms}\n\n")
}

/// The model Enbate7 writes with when `model` is chosen: none, or one it
/// doesn't know, gets the default.
fn writer(model: Option<&Model>) -> Model {
    use crate::dictation::local_model;
    model
        .filter(|model| {
            [claude_code::PROVIDER, local_model::PROVIDER].contains(&model.provider.as_str())
        })
        .cloned()
        .unwrap_or_else(claude_code::default_model)
}

#[cfg(not(test))]
fn generate_cancellable(
    prompt: &str,
    model: &Model,
    deadline: Duration,
    cancelled: &AtomicBool,
) -> Result<String> {
    use crate::dictation::local_model;
    if model.provider == local_model::PROVIDER {
        local_model::generate(prompt, deadline, cancelled)
    } else {
        claude_code::generate(prompt, &model.id, deadline, cancelled)
    }
}

/// A unit test never starts Claude Code or loads Gemma: what it writes with
/// is [`TEST_WRITER`], and with none every rewrite fails.
#[cfg(test)]
fn generate_cancellable(
    _: &str,
    model: &Model,
    _: Duration,
    cancelled: &AtomicBool,
) -> Result<String> {
    if cancelled.load(Ordering::Acquire) {
        return Err(eyre!("the rewrite was cancelled"));
    }
    TEST_WRITER.get().map_or_else(
        || Err(eyre!("no model in unit tests")),
        |write| write(model),
    )
}

#[cfg(test)]
type TestWriter = fn(&Model) -> Result<String>;

#[cfg(test)]
thread_local! {
    static TEST_WRITER: std::cell::Cell<Option<TestWriter>> = const { std::cell::Cell::new(None) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use url::Url;

    /// The notice names the reason once, with one full stop.
    #[test]
    fn a_dictation_pasted_as_heard_says_why() {
        assert_eq!(
            pasted_as_heard("Claude Code isn't installed"),
            "Pasted as heard, not translated. Claude Code isn't installed."
        );
        assert_eq!(
            pasted_as_heard("Claude Code failed: Please sign in. "),
            "Pasted as heard, not translated. Claude Code failed: Please sign in."
        );
    }

    #[test]
    fn a_managed_lock_drops_the_rewrite() {
        use crate::policy::{Lock, Policy};
        let settings = PostProcessingSettings {
            enabled: true,
            ..PostProcessingSettings::default()
        };
        let build = |policy| {
            Profile::configured_under("Mode", ReplacementSet::default(), &settings, policy)
        };
        assert!(build(Policy::default()).rewrites());
        assert!(!build(Policy::default().with(Lock::OpenCodeProcessing)).rewrites());
    }

    fn context(application: &str, url: Option<&str>) -> ContextSnapshot {
        ContextSnapshot {
            transcription_model: None,
            heard_language: None,
            application: Some(application.into()),
            browser_url: url.map(|url| Url::parse(url).unwrap()),
            input_revision: None,
            screen_terms: Vec::new(),
            bundle_name: None,
        }
    }

    #[cfg(hex_capture)]
    #[test]
    fn an_annotations_parts_come_back_in_their_places() {
        let parts =
            |parts: &[&str]| -> Vec<String> { parts.iter().map(|part| part.to_string()).collect() };
        let read = |text: &str| read_parts(text, &parts(&["واحد", "اتنين"]));
        let both = Some(vec!["One.".to_owned(), "Two.".to_owned()]);
        assert_eq!(read("[1] One.\n[2] Two."), both);
        assert_eq!(read("[1]\nOne.\n\n[2]\nTwo.\n"), both);
        assert_eq!(
            read("[1]\n[2] Two."),
            Some(vec![String::new(), "Two.".into()])
        );
        for wrong in [
            "One. Two.",
            "[1] One.",
            "[2] Two.\n[1] One.",
            "[1] a\n[2] b\n[3] c",
            "",
        ] {
            assert_eq!(read(wrong), None, "{wrong}");
        }
        // A number left out is fine where nothing was said, and only there.
        let gaps = parts(&["", "", "تلاتة", ""]);
        assert_eq!(
            read_parts("[3] Three.", &gaps),
            Some(parts(&["", "", "Three.", ""]))
        );
        assert_eq!(read_parts("[2] Three.", &gaps), None);
        assert_eq!(read_parts("[4] Three.", &gaps), None);
        let prompt = parts_prompt(
            &Profile::new("Global", "Write English."),
            &["واحد\nاتنين".into(), "تلاتة".into()],
            &[],
        );
        assert!(prompt.contains("[1] واحد اتنين\n[2] تلاتة\n</transcript>"));
    }

    /// Made-up narration, over the real Claude Code: whole sentences, each in
    /// the part where it starts.
    #[cfg(hex_capture)]
    #[test]
    #[ignore = "calls the real Claude Code"]
    fn live_claude_code_writes_an_annotation_in_whole_sentences() {
        let profile = Profile::new("Global", crate::dictation::claude_code::ENGLISH_PROMPT);
        let ask = |parts: &[&str]| {
            let parts: Vec<String> = parts.iter().map(|part| (*part).to_owned()).collect();
            let started = Instant::now();
            let text = crate::dictation::claude_code::generate(
                &parts_prompt(&profile, &parts, &[]),
                "sonnet",
                Duration::from_secs(40),
                &AtomicBool::new(false),
            )
            .unwrap();
            println!("{:?}\n{text}\n", started.elapsed());
            let written = read_parts(&text, &parts).expect("every part");
            for part in written.iter().filter(|part| !part.is_empty()) {
                assert!(part.ends_with(['.', '?', '!']), "half a sentence: {text}");
            }
            written
        };
        std::thread::scope(|scope| {
            for _ in 0..3 {
                scope.spawn(|| {
                    let cut = ask(&[
                        "بص في صفحة الـ checkout لما بدوس على الصورة بتفتح بس كمان في",
                        "زرار",
                        "اسمه preview.",
                        "أنا مش عايز، أنا",
                        "حاسس إنه مكرر، فممكن نشيل الزرار",
                    ]);
                    assert!(cut[0].contains("preview"), "{cut:?}");
                    assert!(cut[1].is_empty() && cut[2].is_empty(), "{cut:?}");
                    assert!(cut[3..].concat().contains("remove"), "{cut:?}");
                });
                scope.spawn(|| {
                    let whole = ask(&[
                        "الزرار ده كبير أوي، عايزه يبقى أصغر شوية.",
                        "وبعدين الـ sidebar دي، لا لا مش الـ sidebar، الـ header",
                        "خليها sticky وانت بتعمل scroll. واللون هنا غلط",
                    ]);
                    assert!(whole[0].contains("smaller"), "{whole:?}");
                    assert!(
                        whole[1].contains("header") && whole[1].contains("sticky"),
                        "{whole:?}"
                    );
                    assert!(!whole.concat().contains("sidebar"), "{whole:?}");
                    assert!(
                        whole[2].contains("color") || whole[2].contains("colour"),
                        "{whole:?}"
                    );
                });
            }
        });
    }

    #[test]
    fn a_failed_model_hands_over_to_the_backup_in_the_time_left() {
        let model = |provider: &str| Model {
            provider: provider.into(),
            id: "m".into(),
        };
        let (gemma, claude) = (model("local"), model("claude-code"));
        let run = |chosen: &Model, backup: Option<&Model>, fails: &[&str]| {
            let mut asked = Vec::new();
            let (text, seen) = with_backup(
                chosen,
                backup,
                Duration::from_secs(20),
                Instant::now(),
                &AtomicBool::new(false),
                |model, deadline| {
                    asked.push((model.provider.clone(), deadline));
                    let result = if fails.contains(&model.provider.as_str()) {
                        Err(eyre!("{} is down", model.provider))
                    } else {
                        Ok("English".into())
                    };
                    observed(result, model, "Global", Duration::ZERO)
                },
            );
            (text, seen, asked)
        };
        let (text, seen, asked) = run(&gemma, Some(&claude), &["local"]);
        assert_eq!(text.as_deref(), Some("English"));
        assert_eq!(seen.model.as_deref(), Some("claude-code/m"));
        assert_eq!(seen.fallback, None);
        assert_eq!(asked[0], ("local".into(), Duration::from_secs(10)));
        assert!(asked[1].1 > Duration::from_secs(10), "{asked:?}");

        assert_eq!(run(&gemma, Some(&claude), &[]).2.len(), 1);
        // Off, or already Claude's: one try with all the time.
        for (chosen, backup) in [(&gemma, None), (&claude, Some(&claude))] {
            let (text, _, asked) = run(chosen, backup, &["local", "claude-code"]);
            assert_eq!(text, None);
            assert_eq!(asked.len(), 1);
            assert_eq!(asked[0].1, Duration::from_secs(20));
        }
        let (_, seen, _) = run(&gemma, Some(&claude), &["local", "claude-code"]);
        assert_eq!(
            seen.fallback.as_deref(),
            Some("local is down; the backup also failed: claude-code is down")
        );
    }

    #[test]
    fn a_rewrite_that_failed_halfway_leaves_no_words_in_the_log() {
        let first = Model {
            provider: "local".into(),
            id: "m".into(),
        };
        let mut reason = None;
        let log = claude_code::logged(|| {
            let (_, seen) = with_backup(
                &first,
                Some(&claude_code::default_model()),
                Duration::from_secs(20),
                Instant::now(),
                &AtomicBool::new(false),
                |model, _| {
                    let failed = Err(eyre!("Claude Code failed: Call Karim at six."));
                    observed(failed, model, "Global", Duration::ZERO)
                },
            );
            reason = seen.fallback;
        });
        assert!(log.contains("using the backup"), "{log}");
        assert!(!log.contains("Karim"), "{log}");
        // The notice and History still have it.
        assert!(pasted_as_heard(&reason.unwrap()).contains("Call Karim at six."));
    }

    /// Runs the downloaded model, so only when asked for, like
    /// `local_model::tests::live_gemma_writes_english`.
    #[cfg(hex_capture)]
    #[test]
    #[ignore = "runs the downloaded model"]
    fn live_gemma_keeps_an_annotations_parts() {
        let profile = Profile::new("Global", crate::dictation::claude_code::ENGLISH_PROMPT);
        let long = "احنا محتاجين نراجع الـ onboarding كله من الأول، لأن المستخدمين بيقفوا عند خطوة الـ permissions ومش بيكملوا. ".repeat(12);
        for parts in [
            &[
                "الزرار ده كبير أوي",
                "صغره شوية",
                "واللون بتاعه غلط خليه أزرق",
            ][..],
            &[
                "افتح الـ menu وبعدين",
                "دوس على",
                "save. وبعد كده ارجع للـ home",
            ],
            &["", "هنا فيه مشكلة في الـ spacing", ""],
            &[
                "الـ title ده",
                "خليه أربعتاشر بدل ستاشر",
                "",
                "وشيل الـ shadow",
                "من الكارت كله",
            ],
            &[&long],
        ] {
            let parts: Vec<String> = parts.iter().map(|part| part.to_string()).collect();
            let started = Instant::now();
            let text = crate::dictation::local_model::generate(
                &parts_prompt(&profile, &parts, &[]),
                PARTS_DEADLINE,
                &AtomicBool::new(false),
            );
            let read = text.as_ref().ok().and_then(|text| read_parts(text, &parts));
            println!("{:.1}s {read:?}", started.elapsed().as_secs_f32());
            if read.is_none() {
                println!("✗ {text:?}");
            }
        }
    }

    #[test]
    fn claude_code_leads_the_model_on_this_computer() {
        let choice = |key: &str| ModelChoice {
            key: key.into(),
            name: key.into(),
            provider: key.split_once('/').unwrap().0.into(),
        };
        let claude = || vec![choice("claude-code/sonnet")];
        let local = || vec![choice("local/gemma-4-e4b")];
        let keys = |claude, local| -> Vec<String> {
            let catalog = enbate7_catalog(claude, local).unwrap();
            catalog.models.into_iter().map(|model| model.key).collect()
        };
        assert_eq!(
            keys(claude(), local()),
            ["claude-code/sonnet", "local/gemma-4-e4b"]
        );
        assert_eq!(keys(Vec::new(), local()), ["local/gemma-4-e4b"]);
        assert!(enbate7_catalog(Vec::new(), Vec::new()).is_none());
    }

    #[test]
    fn prompt_contains_only_current_transcript_and_selected_context() {
        let profile = Profile::new("default", "Rewrite freely.");
        let prompt = prompt(
            &profile,
            "This is the current transcript.",
            &context("Slack", None),
            &[],
        );
        assert!(prompt.contains("Rewrite freely."));
        assert!(prompt.contains("Foreground application: Slack"));
        assert!(prompt.contains("This is the current transcript."));
        assert!(!prompt.contains("Vocabulary"));
    }

    #[test]
    fn prompt_names_vocabulary_terms_and_their_mistranscriptions() {
        let vocabulary = [
            VocabularyEntry {
                term: "cappuccino".into(),
                sounds_like: vec!["capuchin".into(), "cap a chino".into()],
                note: String::new(),
            },
            VocabularyEntry {
                term: "Rune".into(),
                sounds_like: vec![],
                note: String::new(),
            },
        ];
        let prompt = prompt(
            &Profile::new("default", "Rewrite freely."),
            "Ship the avatar change.",
            &context("Slack", None),
            &vocabulary,
        );
        assert!(prompt.contains(
            "Vocabulary (spell these exactly when the speaker means them): cappuccino (may be \
             transcribed as capuchin, cap a chino); Rune\n\nForeground application: Slack"
        ));
        let mut noted = vocabulary.to_vec();
        noted[0].note = "a coffee".into();
        assert!(vocabulary_lines(&noted).ends_with(
            "heard.\n- cappuccino (may be transcribed as capuchin, cap a chino): a coffee\n- Rune\n\n"
        ));
    }

    #[test]
    fn cleanup_applies_only_paired_quotes() {
        let raw = "quote weekly sync unquote new line period";
        let clean_up = true;
        assert_eq!(
            prepare_transcript(raw, "en", clean_up),
            "\"weekly sync\" new line period"
        );
        assert_eq!(prepare_transcript(raw, "en", false), raw);
    }

    /// Clean up what I say: the tagger's deletions reach the paste of an
    /// English dictation, after the corrections, and nothing else.
    #[test]
    fn the_cleanup_tagger_cleans_an_english_dictation_and_nothing_else() {
        use crate::dictation::text_replacements::TextReplacement;
        let profiles = Profiles::new(Profile::new("Global", "").replacements(ReplacementSet::new(
            &[TextReplacement {
                matched_phrase: "ravi".into(),
                output: "Ravi".into(),
            }],
        )));
        let context = context("Zed", None);
        let cancelled = AtomicBool::new(false);
        let on = true;
        let said = "Um, so call ravi on Thursday.";
        let run = |text: &str, language: &str, clean_up: bool| {
            profiles.process_cancellable_inner(text, language, &context, &cancelled, true, clean_up)
        };
        crate::dictation::cleanup::stand_in_v2(Some(Ok(&["um", "so"])));

        let cleaned = run(said, "en", on);
        assert_eq!(cleaned.text, "Call Ravi on Thursday.");
        let observation = cleaned.observation.as_ref().unwrap();
        assert_eq!(observation.profile, "Clean up what I say");
        assert_eq!((&observation.model, &observation.fallback), (&None, &None));

        // Turned off, another language, and numbers alone never reach the tagger.
        let as_heard = "Um, so call Ravi on Thursday.";
        let off = run(said, "en", false);
        assert_eq!((off.text.as_str(), &off.observation), (as_heard, &None));
        for language in ["de", "zh", "es", "auto"] {
            let other = run(said, language, on);
            assert_eq!(other.text, as_heard);
            // Auto with no language reported says nothing about it, so
            // History says why the words stayed as heard (#3767); a picked
            // language is as asked.
            let fallback = other.observation.as_ref().map(|seen| {
                assert_eq!(seen.profile, "Clean up what I say");
                assert!(crate::dictation::cleanup::skipped_on_detect_language(seen));
                seen.fallback.as_deref().unwrap()
            });
            let detect = "the dictation language is Auto, and the speech model doesn't say which language it heard";
            assert_eq!(
                fallback,
                (language == "auto").then_some(detect),
                "{language}"
            );
        }
        let detect_off = run(said, "auto", false);
        assert_eq!(detect_off.observation, None);
        let numbers = run("1, 2, 3", "en", on);
        assert_eq!(
            (numbers.text.as_str(), &numbers.observation),
            ("1, 2, 3", &None)
        );

        crate::dictation::cleanup::stand_in_v2(None);
    }

    #[test]
    fn paired_quote_cleanup_obeys_the_language_gate() {
        let raw = "quote hello unquote";
        let on = true;
        assert_eq!(prepare_transcript(raw, "en", on), "\"hello\"");
        for language in ["es", "auto"] {
            assert_eq!(prepare_transcript(raw, language, on), raw);
        }
    }

    /// A tagger that is still downloading, late, or broken pastes the
    /// corrected words as heard and says why in History.
    #[test]
    fn a_tagger_that_cannot_answer_keeps_the_corrected_transcript() {
        use crate::dictation::cleanup::Skip;
        let profiles = Profiles::new(Profile::new("Global", ""));
        let on = true;
        for (skip, why) in [
            (Skip::ModelMissing, "the cleanup model is still downloading"),
            (Skip::Late, "the cleanup took longer than 350 ms"),
            (Skip::Failed("no model".into()), "no model"),
        ] {
            crate::dictation::cleanup::stand_in_v2(Some(Err(skip)));
            let processed = profiles.process_cancellable_inner(
                "Um, so we go",
                "en",
                &context("Zed", None),
                &AtomicBool::new(false),
                true,
                on,
            );
            assert_eq!(processed.text, "Um, so we go");
            let observation = processed.observation.unwrap();
            assert_eq!(observation.profile, "Clean up what I say");
            assert_eq!(observation.fallback.as_deref(), Some(why));
        }
        crate::dictation::cleanup::stand_in_v2(None);
    }

    /// A transcript of nothing but numbers gets no cleanup pass either: the
    /// guard's digit rule would refuse anything a model could add.
    #[test]
    fn a_numbers_only_dictation_skips_the_cleanup() {
        let profiles = Profiles::new(Profile::new("Global", ""));
        let processed = profiles.process_cancellable(
            "one two three four five",
            "en",
            &context("Zed", None),
            &AtomicBool::new(false),
        );
        assert_eq!(processed.text, "one two three four five");
        assert!(processed.observation.is_none());
    }

    #[test]
    fn shared_pipeline_preserves_the_macos_corpus_output() {
        use crate::app_settings::AppSettings;
        use crate::dictation::text_replacements::TextReplacement;
        let mut settings = AppSettings::default();
        settings.dictation_processing.default_mode.replacements = vec![TextReplacement {
            matched_phrase: "notes".into(),
            output: "documents".into(),
        }];
        // The former macOS compiler, independent of the shared settings entry point.
        let global = &settings.dictation_processing.default_mode;
        let reference = Profiles::new(Profile::configured(
            "Global",
            ReplacementSet::new(&global.replacements),
            &global.post_processing,
        ));
        let runtime = crate::dictation::modes::ModeRuntime::from_settings(&settings);
        let corpus: serde_json::Value = serde_json::from_str(include_str!(
            "../../tests/fixtures/vocabulary/manifest.json"
        ))
        .unwrap();
        for clip in corpus["clips"].as_array().unwrap() {
            let text = clip["expected"].as_str().unwrap();
            let context = context("Notes", Some("https://example.com/page"));
            let expected =
                reference.process_cancellable(text, "en", &context, &AtomicBool::new(false));
            let actual = runtime.process(text, "en", &context);
            assert_eq!(actual.text, expected.text, "{}", clip["id"]);
            assert_eq!(
                actual
                    .observation
                    .as_ref()
                    .and_then(|value| value.fallback.as_ref()),
                None
            );
        }
    }

    #[test]
    fn numbers_only_transcripts_skip_the_rewrite() {
        for numbers in [
            "One, two, three, four, five, six, seven, eight, nine, ten.",
            "1355",
            "Twenty-one point five.",
            "one hundred and forty two",
        ] {
            assert!(numbers_only(numbers), "{numbers}");
        }
        for speech in [
            "",
            "And.",
            "Point one, the dataset has 1355 evaluation windows.",
            "Call me at five.",
        ] {
            assert!(!numbers_only(speech), "{speech}");
        }

        let profiles = Profiles::new(Profile::new("default", "Rewrite freely.").ai_enabled(true));
        let processed = profiles.process_cancellable(
            "one two three four five",
            "en",
            &context("Zed", None),
            &AtomicBool::new(false),
        );
        assert_eq!(processed.text, "one two three four five");
        assert!(processed.observation.is_none());
    }

    /// A processing observation names the model that was asked, so the log
    /// line and the retained event say which one it was.
    #[test]
    fn a_processing_observation_names_the_model_that_was_asked() {
        let model = claude_code::default_model();
        let seen = |result| observed(result, &model, "Chat", Duration::from_millis(120));

        let (text, observation) = seen(Ok("  rewritten  ".into()));
        assert_eq!(text.as_deref(), Some("rewritten"));
        assert_eq!(observation.model.as_deref(), Some("claude-code/sonnet"));
        assert_eq!(observation.fallback, None);
        assert_eq!(observation.latency_ms, 120);

        let (text, observation) = seen(Err(eyre!("boom")));
        assert_eq!(text, None);
        assert_eq!(observation.model.as_deref(), Some("claude-code/sonnet"));
        assert_eq!(observation.fallback.as_deref(), Some("boom"));

        let (text, observation) = seen(Ok("   ".into()));
        assert_eq!(text, None);
        assert_eq!(observation.model.as_deref(), Some("claude-code/sonnet"));
        assert_eq!(
            observation.fallback.as_deref(),
            Some("processor returned empty text")
        );
    }

    /// What the chosen model wrote is pasted with the vocabulary's spelling.
    /// When it fails, Claude writes it, and with that off the words heard do.
    #[test]
    fn a_rewrite_pastes_the_model_then_the_backup_then_the_words_heard() {
        let run = |backup: bool, write: TestWriter| {
            let mode = crate::app_settings::DictationMode {
                post_processing: PostProcessingSettings {
                    enabled: true,
                    model: Some(crate::dictation::local_model::KEY.into()),
                    claude_backup: backup,
                    ..PostProcessingSettings::default()
                },
                vocabulary: vec![VocabularyEntry {
                    term: "Qdrant".into(),
                    sounds_like: vec!["quadrant db".into()],
                    ..VocabularyEntry::default()
                }],
                ..Default::default()
            };
            TEST_WRITER.set(Some(write));
            let processed = Profiles::new(Profile::from_mode(&mode)).process_cancellable_inner(
                "heard words",
                "en",
                &context("Zed", None),
                &AtomicBool::new(false),
                false,
                false,
            );
            TEST_WRITER.set(None);
            let seen = processed.observation.unwrap();
            (processed.text, seen.model.unwrap(), seen.fallback)
        };
        let gemma_fails: TestWriter = |model| {
            if model.provider == claude_code::PROVIDER {
                Ok("Claude wrote this.".into())
            } else {
                Err(eyre!("Gemma stopped"))
            }
        };

        let (text, model, fallback) = run(true, |_| Ok("Open quadrant db.".into()));
        assert_eq!(text, "Open Qdrant.");
        assert_eq!(model, crate::dictation::local_model::KEY);
        assert_eq!(fallback, None);

        let (text, model, fallback) = run(true, gemma_fails);
        assert_eq!(text, "Claude wrote this.");
        assert_eq!(model, claude_code::DEFAULT_KEY);
        assert_eq!(fallback, None);

        let (text, model, fallback) = run(false, gemma_fails);
        assert_eq!(text, "heard words");
        assert_eq!(model, crate::dictation::local_model::KEY);
        assert_eq!(fallback.as_deref(), Some("Gemma stopped"));
    }

    #[test]
    fn english_casing_postpass_runs_with_cleanup_v2_both_off_and_on() {
        let profiles = Profiles::new(Profile::new("Global", ""));
        let ctx = context("Zed", None);
        let cancelled = AtomicBool::new(false);
        let said = "yeah i don't know. and the canvas UI could be nicer And sort of clean";
        let expected = "yeah I don't know. And the canvas UI could be nicer and sort of clean";

        // Cleanup v2 OFF.
        let off = profiles.process_cancellable_inner(said, "en", &ctx, &cancelled, true, false);
        assert_eq!(off.text, expected);
        assert!(off.observation.is_none());

        // Cleanup v2 ON.
        crate::dictation::cleanup::stand_in_v2(Some(Ok(&["um"])));
        let v2_on = true;
        let on = profiles.process_cancellable_inner(
            "um, yeah i don't know. and the canvas UI could be nicer And sort of clean",
            "en-US",
            &ctx,
            &cancelled,
            true,
            v2_on,
        );
        assert_eq!(
            on.text,
            "yeah I don't know. And the canvas UI could be nicer and sort of clean"
        );
        crate::dictation::cleanup::stand_in_v2(None);

        // Another language keeps its casing.
        let italian = profiles.process_cancellable_inner(
            "dimmi i nomi. e poi And vai",
            "it",
            &ctx,
            &cancelled,
            true,
            false,
        );
        assert_eq!(italian.text, "dimmi i nomi. e poi And vai");
    }

    /// An Auto dictation the model heard as English runs Clean up what I
    /// say; another language or no report leave it as heard.
    #[test]
    fn an_auto_dictation_heard_as_english_is_cleaned() {
        let profiles = Profiles::new(Profile::new("Global", ""));
        let cancelled = AtomicBool::new(false);
        let said = "Um, so we go";
        let run = |heard: Option<&str>| {
            let context = ContextSnapshot {
                heard_language: heard.map(str::to_owned),
                ..context("Zed", None)
            };
            let clean_up = true;
            profiles
                .process_cancellable_inner(said, "auto", &context, &cancelled, true, clean_up)
                .text
        };
        crate::dictation::cleanup::stand_in_v2(Some(Ok(&["um", "so"])));
        assert_eq!(run(Some("en")), "We go");
        assert_eq!(run(Some("es")), said);
        assert_eq!(run(None), said);
        crate::dictation::cleanup::stand_in_v2(None);
    }
}
