use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use color_eyre::eyre::Result;
#[cfg(test)]
use color_eyre::eyre::eyre;

use crate::app_settings::DictationStyle;
use crate::dictation::claude_code;
use crate::dictation::context::ContextSnapshot;
use crate::dictation::numbers::numbers_only;
use crate::dictation::text_replacements::ReplacementSet;
use crate::dictation::vocabulary::VocabularyEntry;

mod catalog;
mod processed;
mod short_rewrite;
mod voice_prompt;

#[cfg(test)]
use self::catalog::enbate7_catalog;
pub use self::catalog::{ModelCatalog, ModelChoice, load_model_catalog};
pub use self::processed::{Processed, ProcessingObservation};
use self::voice_prompt::voice_prompt_processed;
#[cfg(test)]
use self::voice_prompt::{voice_prompt_answer, voice_prompt_fallback, voice_prompt_request};

const PROTOCOL_PROMPT: &str = "You transform dictated speech into replacement text. Return only the text that should be pasted. Do not add an explanation, label, alternative, or Markdown fence.\n\nNumbers: keep every number the speaker said. Never drop, merge, reorder, round, or reinterpret a number, and never add thousands separators or other formatting to a number that the transcript already writes in digits.\n\nLists: unless the profile instructions say otherwise, when the speaker enumerates items (for example \"point one ... point two ...\", \"first ... second ...\", or \"number one ... number two ...\"), keep every item and write them as a numbered list, one item per line (\"1. ...\", \"2. ...\"), without the spoken cue words.";

pub use crate::app_settings::DictationPostProcessing as PostProcessingSettings;

/// The speech-only Labs steps, read once per processing run.
#[derive(Clone, Copy, Debug, Default)]
struct DictationLabs {
    spoken_formatting: bool,
    spoken_symbols: bool,
    filler_words: bool,
    /// Labs › Clean up Italian: hesitations leave Italian dictations and
    /// accent and apostrophe slips are respelled.
    italian_cleanup: bool,
    /// Clean up what I say: the on-device tagger removes disfluencies and
    /// formats spoken numbers, emails, and links in English dictations.
    clean_up_what_i_say: bool,
    /// Labs › Dictation style's choice while on; None leaves the text as
    /// the corrections and rewrite wrote it.
    dictation_style: Option<DictationStyle>,
    /// Labs › Paste short dictations fast: a mode's word cutoff
    /// applies.
    skip_short_rewrites: bool,
    /// Labs › Tech terms: spoken letters and listed tech words take their
    /// standard spelling in English dictations.
    tech_words: bool,
}

impl DictationLabs {
    /// The switches as this process holds them now.
    fn current() -> Self {
        Self {
            spoken_formatting: crate::labs::spoken_formatting(),
            spoken_symbols: crate::labs::spoken_symbols(),
            filler_words: crate::labs::filler_words(),
            italian_cleanup: crate::labs::italian_cleanup(),
            clean_up_what_i_say: crate::app_settings::clean_up_what_i_say(),
            dictation_style: crate::labs::dictation_style(),
            skip_short_rewrites: crate::labs::skip_short_rewrites(),
            tech_words: crate::labs::tech_words(),
        }
    }
}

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
    /// Dictations under this many words skip the rewrite while Labs › Paste
    /// short dictations fast is on; 0 never skips.
    skip_under_words: u32,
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
            skip_under_words: 0,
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
        profile.skip_under_words = settings.skip_under_words;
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
    #[cfg(enbate7_capture)]
    pub(crate) fn rewrite_parts(&self, parts: &[String]) -> Result<Vec<String>, String> {
        let profile = &self.default;
        let labs = DictationLabs::current();
        let heard: Vec<String> = parts
            .iter()
            .map(|part| corrected(profile, part, "auto", labs))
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

    /// Whether processing `transcript` would run a voice prompt request: the
    /// lab is on, and the phrase is there after
    /// preparation and replacements. The `Nothing` outcome asks nothing, so
    /// it shows no stage either.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub(crate) fn voice_prompts(&self, transcript: &str, language: &str) -> bool {
        use crate::dictation::voice_prompt::Instruction;
        let Some(phrase) = crate::labs::voice_prompt().then(crate::labs::voice_prompt_phrase)
        else {
            return false;
        };
        let corrected = corrected(
            &self.default,
            transcript,
            language,
            DictationLabs::current(),
        );
        matches!(
            crate::dictation::voice_prompt::instruction(&corrected, &phrase),
            Some(instruction) if !matches!(instruction, Instruction::Nothing)
        )
    }

    pub fn process_cancellable(
        &self,
        transcript: &str,
        language: &str,
        context: &ContextSnapshot,
        cancelled: &AtomicBool,
    ) -> Processed {
        let voice_prompt = crate::labs::voice_prompt().then(crate::labs::voice_prompt_phrase);
        self.process_cancellable_with(
            transcript,
            language,
            context,
            cancelled,
            voice_prompt.as_deref(),
        )
    }

    /// [`Self::process_cancellable`] with the voice prompt phrase already
    /// resolved: `None` is Labs › Rewrite by voice off, or locked.
    fn process_cancellable_with(
        &self,
        transcript: &str,
        language: &str,
        context: &ContextSnapshot,
        cancelled: &AtomicBool,
        voice_prompt: Option<&str>,
    ) -> Processed {
        self.process_cancellable_inner(
            transcript,
            language,
            context,
            cancelled,
            voice_prompt,
            true,
            DictationLabs::current(),
        )
    }

    /// The local API's `process=global`: Global mode's corrections
    /// and rewrite, without the dictation style, which belongs to a dictation's own paste.
    pub fn process_api_cancellable(
        &self,
        transcript: &str,
        language: &str,
        context: &ContextSnapshot,
        cancelled: &AtomicBool,
    ) -> Processed {
        let voice_prompt = crate::labs::voice_prompt().then(crate::labs::voice_prompt_phrase);
        self.process_cancellable_inner(
            transcript,
            language,
            context,
            cancelled,
            voice_prompt.as_deref(),
            false,
            DictationLabs::current(),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn process_cancellable_inner(
        &self,
        transcript: &str,
        language: &str,
        context: &ContextSnapshot,
        cancelled: &AtomicBool,
        voice_prompt: Option<&str>,
        style_dictation: bool,
        labs: DictationLabs,
    ) -> Processed {
        let profile = &self.default;
        let corrected = corrected(profile, transcript, language, labs);
        // Labs › Dictation style writes a dictation's final text, after the
        // corrections and any rewrite.
        let style = labs.dictation_style.filter(|_| style_dictation);
        // Labs › Tech terms spells the final text's tech words, with the
        // vocabulary's own spellings first.
        let tech_terms: Option<Vec<String>> = labs.tech_words.then(|| {
            crate::dictation::vocabulary::merged(
                &profile.vocabulary,
                &crate::dictation::vocabulary::entries(),
            )
            .into_iter()
            .map(|entry| entry.term)
            .collect()
        });
        let tech_terms = tech_terms.as_deref();
        // A transcript of numbers alone has nothing to rewrite; a model only
        // turns it into digits and re-punctuates it (#949).
        let numbers_only = numbers_only(&corrected);
        // Labs › Rewrite by voice: heard speech may carry a spoken instruction
        // that replaces the mode's rewrite with one request of its own.
        if let Some(phrase) = voice_prompt
            && let Some(instruction) =
                crate::dictation::voice_prompt::instruction(&corrected, phrase)
        {
            return with_style(
                voice_prompt_processed(profile, &instruction, &corrected, context, cancelled),
                style,
                style_dictation,
                language,
                tech_terms,
            );
        }
        // Labs › Clean up what I say: the tagger takes the ums, repeats, and
        // spoken corrections out of what was heard, ahead of the mode's
        // rewrite. Verbatim and numbers alone stay as they are.
        let (cleaned, tagged) = crate::dictation::cleanup::stage(
            labs.clean_up_what_i_say,
            &corrected,
            &crate::dictation::cleanup::Dictation {
                model: context.transcription_model,
                language,
                heard: context.heard_language.as_deref(),
                style,
                numbers_only,
                cancelled,
                vocabulary: &profile.vocabulary,
                screen_terms: &context.screen_terms,
            },
        );
        let corrected = crate::dictation::english_casing::apply_if(
            &cleaned,
            language,
            style,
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
        // Labs › Paste short dictations fast: under the mode's cutoff a
        // dictation's corrected text pastes now, as a mode without a rewrite.
        let short = profile.ai_enabled
            && !numbers_only
            && short_rewrite::chosen(
                labs.skip_short_rewrites,
                profile.skip_under_words,
                &corrected,
            );
        if short {
            tracing::info!(
                profile = profile.name,
                "dictation post-processing skipped: shorter than the mode's cutoff"
            );
        }
        if !profile.ai_enabled || numbers_only || short {
            return with_style(
                Processed {
                    text: corrected,
                    nothing: false,
                    observation: tagged,
                },
                style,
                style_dictation,
                language,
                tech_terms,
            );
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
            && style_dictation
            && !cancelled.load(std::sync::atomic::Ordering::Acquire)
        {
            crate::rune_ui::live_text::show_failure(&pasted_as_heard(reason));
        }
        with_style(
            Processed {
                text: text.unwrap_or(corrected),
                nothing: false,
                observation: Some(observation),
            },
            style,
            style_dictation,
            language,
            tech_terms,
        )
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

fn with_style(
    mut processed: Processed,
    style: Option<DictationStyle>,
    is_dictation: bool,
    language: &str,
    tech_terms: Option<&[String]>,
) -> Processed {
    processed.text =
        crate::dictation::style::format_dictation(&processed.text, style, is_dictation, language);
    // Verbatim keeps the model's words exactly as heard.
    if let Some(terms) = tech_terms
        && style != Some(DictationStyle::Verbatim)
    {
        processed.text =
            crate::dictation::tech_words::apply_if(&processed.text, language, true, terms);
    }
    processed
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
fn corrected(profile: &Profile, transcript: &str, language: &str, labs: DictationLabs) -> String {
    profile
        .replacements
        .replace(&prepare_transcript(transcript, language, labs))
}

/// The transcript ahead of the mode's corrections.
fn prepare_transcript(transcript: &str, language: &str, labs: DictationLabs) -> String {
    let formatted;
    let transcript = if labs.spoken_formatting {
        formatted = crate::dictation::spoken_formatting::apply(transcript, language);
        formatted.as_str()
    } else if labs.clean_up_what_i_say
        && crate::dictation::cleanup::applies_to(language)
        && labs.dictation_style != Some(DictationStyle::Verbatim)
    {
        formatted = crate::dictation::spoken_formatting::apply_paired_quotes(transcript);
        formatted.as_str()
    } else {
        transcript
    };
    let symbolized;
    let transcript = if labs.spoken_symbols {
        symbolized = crate::dictation::spoken_symbols::apply(transcript, language);
        symbolized.as_str()
    } else {
        transcript
    };
    // Only English dictations drop English fillers: "er" and "um" are
    // ordinary words in other languages, and "auto" says nothing about the
    // language. Russian, French, and "auto" ones drop Russian and French
    // hesitations instead ("heu" only in French: it is German for hay).
    let unfilled =
        crate::dictation::filler_words::strip_if(transcript, language, labs.filler_words)
            .unwrap_or_else(|| transcript.to_owned());
    // The same switch drops stuttered and pause-repeated function words in
    // French and English, after the fillers so "de euh de" closes up too.
    let unfilled = crate::dictation::repeats::strip_if(&unfilled, language, labs.filler_words)
        .unwrap_or(unfilled);
    crate::dictation::italian_cleanup::apply_if(
        &unfilled,
        language,
        labs.italian_cleanup,
        labs.dictation_style == Some(DictationStyle::Verbatim),
    )
    .unwrap_or(unfilled)
}

fn prompt(
    profile: &Profile,
    transcript: &str,
    context: &ContextSnapshot,
    vocabulary: &[VocabularyEntry],
) -> String {
    let application = context.application.as_deref().unwrap_or("unknown");
    let host = context.browser_host().unwrap_or("none");
    let caret = context
        .caret_text
        .as_ref()
        .map(crate::dictation::caret_prompt::section)
        .unwrap_or_default();
    format!(
        "{}\n\n{}Foreground application: {application}\nBrowser host: {host}\n\n{caret}Raw transcript:\n<transcript>\n{transcript}\n</transcript>",
        instructions(&profile.prompt),
        vocabulary_lines(vocabulary)
    )
}

/// What every prompt of a mode starts with, the same for each dictation.
pub(super) fn instructions(profile: &str) -> String {
    format!("{PROTOCOL_PROMPT}\n\nProfile instructions:\n{profile}")
}

/// The longest an annotation waits to be written before it is copied as heard.
#[cfg(enbate7_capture)]
const PARTS_DEADLINE: Duration = Duration::from_secs(60);

#[cfg(enbate7_capture)]
const PARTS_PROMPT: &str = "The speaker is explaining something on their screen. The transcript is split into numbered parts, one for each picture that was showing. Pictures are taken at every click, so the split often falls in the middle of a sentence. Return the same numbered parts: each starts on a new line with its number in square brackets, like [1], followed by its text. Keep every number, in order.\n\nRead all the parts first, and write whole sentences: never break one between two parts. Put each sentence in the part where the speaker starts it, and leave it out of the parts it runs on into. When nothing starts in a part, write only its number. For example, \"[1] open the menu and then\", \"[2] press\", \"[3] save. The colour is wrong\" becomes \"[1] Open the menu and then press save.\", \"[2]\", \"[3] The colour is wrong.\"";

#[cfg(enbate7_capture)]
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
#[cfg(enbate7_capture)]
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
#[cfg(enbate7_capture)]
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
    use crate::dictation::caret_text::CaretText;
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
            caret_text: None,
            bundle_name: None,
        }
    }

    #[cfg(enbate7_capture)]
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
    #[cfg(enbate7_capture)]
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
    #[cfg(enbate7_capture)]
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
    fn a_prompt_without_caret_text_is_byte_for_byte_todays_prompt() {
        let expected = [
            PROTOCOL_PROMPT,
            "\n\nProfile instructions:\nRewrite freely.\n\nForeground application: Slack\n\
             Browser host: none\n\nRaw transcript:\n<transcript>\n\
             This is the current transcript.\n</transcript>",
        ]
        .concat();
        let prompt = prompt(
            &Profile::new("default", "Rewrite freely."),
            "This is the current transcript.",
            &context("Slack", None),
            &[],
        );
        assert_eq!(prompt, expected);
    }

    #[test]
    fn caret_text_joins_the_prompt_ahead_of_the_transcript() {
        let mut with_caret = context("Slack", None);
        with_caret.caret_text = Some(CaretText {
            before: "We ship on ".into(),
            selected: "Friday".into(),
            after: " morning.".into(),
        });
        let prompt = prompt(
            &Profile::new("default", "Rewrite freely."),
            "we ship on friday morning.",
            &with_caret,
            &[],
        );
        assert!(
            prompt.contains("<before_cursor>\nWe ship on \n</before_cursor>"),
            "{prompt}"
        );
        assert!(
            prompt.contains("<selected_text>\nFriday\n</selected_text>"),
            "{prompt}"
        );
        assert!(
            prompt.contains("The selected text will be replaced and will not remain."),
            "{prompt}"
        );
        assert!(
            prompt.contains("<after_cursor>\n morning.\n</after_cursor>"),
            "{prompt}"
        );
        let caret = prompt.find("<before_cursor>").unwrap();
        let raw = prompt.find("Raw transcript:").unwrap();
        assert!(caret < raw, "the context sits before the transcript");
    }

    #[test]
    fn empty_caret_parts_leave_no_tags() {
        let mut with_caret = context("Slack", None);
        with_caret.caret_text = Some(CaretText {
            before: "Only before".into(),
            ..CaretText::default()
        });
        let dictation = prompt(
            &Profile::new("default", "Rewrite freely."),
            "Ship it.",
            &with_caret,
            &[],
        );
        assert!(dictation.contains("<before_cursor>\nOnly before\n</before_cursor>"));
        assert!(!dictation.contains("<selected_text>"));
        assert!(!dictation.contains("<after_cursor>"));
        assert!(!dictation.contains("will be replaced"));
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

    fn voice_prompt(text: &str) -> crate::dictation::voice_prompt::Instruction {
        crate::dictation::voice_prompt::instruction(text, "rewrite this")
            .expect("the phrase is in the transcript")
    }

    #[test]
    fn a_spoken_instruction_replaces_the_rewrite_and_carries_context() {
        let instruction = voice_prompt("We ship Friday. rewrite this make it formal");
        let vocabulary = [VocabularyEntry {
            term: "Rune".into(),
            sounds_like: vec!["roon".into()],
            note: String::new(),
        }];
        let rewrite = Profile::new("Mode", "Keep it short.").ai_enabled(true);
        let request = voice_prompt_request(
            &rewrite,
            &instruction,
            &context("Slack", Some("https://x.com/home")),
            &vocabulary,
        );
        assert!(request.contains("Keep it short."), "{request}");
        assert!(request.contains("make it formal"), "{request}");
        assert!(request.contains("We ship Friday"), "{request}");
        assert!(
            request.contains("Foreground application: Slack"),
            "{request}"
        );
        assert!(request.contains("Browser host: x.com"), "{request}");
        assert!(
            request.contains("Rune (may be transcribed as roon)"),
            "{request}"
        );
        assert!(request.contains(PROTOCOL_PROMPT), "{request}");

        // A mode with its rewrite off uses the same request without its
        // prompt as background.
        let plain = voice_prompt_request(
            &Profile::new("Mode", "Keep it short."),
            &instruction,
            &context("Slack", None),
            &[],
        );
        assert!(!plain.contains("Keep it short."), "{plain}");
        assert!(plain.contains("make it formal"), "{plain}");
    }

    #[test]
    fn a_failed_voice_prompt_pastes_its_text_or_the_whole_transcript() {
        let both = voice_prompt("Ship it. rewrite this make it formal");
        assert_eq!(
            voice_prompt_fallback(&both, "Ship it. rewrite this make it formal"),
            "Ship it."
        );
        let text_only = voice_prompt("Ship it. rewrite this");
        assert_eq!(
            voice_prompt_fallback(&text_only, "Ship it. rewrite this"),
            "Ship it."
        );
        // Nothing before the phrase: the whole corrected transcript falls back.
        let prompt_only = voice_prompt("rewrite this an email to Bob");
        assert_eq!(
            voice_prompt_fallback(&prompt_only, "rewrite this an email to Bob"),
            "rewrite this an email to Bob"
        );
    }

    #[test]
    fn text_only_and_prompt_only_requests_ask_for_the_right_thing() {
        let profile = Profile::new("Mode", "");
        let text_only = voice_prompt("We ship Friday. rewrite this");
        let request = voice_prompt_request(&profile, &text_only, &context("Zed", None), &[]);
        assert!(
            request.contains("Rewrite the dictated text below so it is clear and concise"),
            "{request}"
        );
        assert!(request.contains("We ship Friday."), "{request}");
        assert!(!request.contains("<instruction>"), "{request}");

        let prompt_only = voice_prompt("rewrite this an email to Bob");
        let request = voice_prompt_request(&profile, &prompt_only, &context("Zed", None), &[]);
        assert!(
            request.contains("Write exactly what the spoken instruction asks for"),
            "{request}"
        );
        assert!(request.contains("an email to Bob"), "{request}");
        assert!(!request.contains("<text>"), "{request}");

        // A mode whose rewrite is on but has no prompt adds no empty header.
        let request = voice_prompt_request(
            &Profile::new("Mode", "   ").ai_enabled(true),
            &text_only,
            &context("Zed", None),
            &[],
        );
        assert!(!request.contains("Background instructions"), "{request}");
    }

    #[test]
    fn a_closed_or_locked_voice_prompt_gate_leaves_processing_alone() {
        use crate::policy::{Lock, Policy};
        let profiles = Profiles::new(Profile::new("default", "").ai_enabled(false));
        let context = context("Zed", None);
        let transcript = "We ship Friday. rewrite this make it formal";
        let cancelled = AtomicBool::new(false);

        let dictated_expected = "We ship Friday. Rewrite this make it formal";
        // Labs › Rewrite by voice off: no phrase is even resolved.
        let processed =
            profiles.process_cancellable_with(transcript, "en", &context, &cancelled, None);
        assert_eq!(processed.text, dictated_expected);
        assert!(!processed.nothing);

        // An organization's DisableOpenCodeProcessing lock closes the gate,
        // even with the lab's saved switch on.
        let locked =
            crate::labs::voice_prompt_under(Policy::default().with(Lock::OpenCodeProcessing));
        assert!(!locked);
        let locked_phrase = locked.then(crate::labs::voice_prompt_phrase);
        let processed = profiles.process_cancellable_with(
            transcript,
            "en",
            &context,
            &cancelled,
            locked_phrase.as_deref(),
        );
        assert_eq!(processed.text, dictated_expected);
    }

    #[test]
    fn a_voice_prompt_that_asks_nothing_ends_through_process_cancellable() {
        let profiles = Profiles::new(Profile::new("default", ""));
        let processed = profiles.process_cancellable_with(
            "rewrite this thanks a lot",
            "en",
            &context("Zed", None),
            &AtomicBool::new(false),
            Some("rewrite this"),
        );
        assert_eq!(processed.text, "");
        assert!(processed.nothing, "the listeners finish quietly");
    }

    #[test]
    fn a_voice_prompt_pastes_its_answer_or_the_fallback() {
        let both = voice_prompt("Ship it. rewrite this make it formal");
        let answered = voice_prompt_answer(
            &both,
            Some("Make it formal.".into()),
            "Ship it. rewrite this make it formal",
            None,
        );
        assert_eq!(answered.text, "Make it formal.");
        let failed = voice_prompt_answer(&both, None, "Ship it. rewrite this make it formal", None);
        assert_eq!(failed.text, "Ship it.");
    }

    #[test]
    fn a_voice_prompt_with_nothing_to_ask_pastes_nothing() {
        let processed = voice_prompt_processed(
            &Profile::new("Mode", ""),
            &voice_prompt("rewrite this thanks"),
            "rewrite this thanks",
            &context("Zed", None),
            &AtomicBool::new(false),
        );
        assert_eq!(processed.text, "");
        assert!(processed.observation.is_none());
    }

    #[test]
    fn tech_terms_spell_the_final_text_unless_verbatim() {
        let processed = |_: ()| Processed {
            text: "open a p r for the api".into(),
            nothing: false,
            observation: None,
        };
        let terms: &[String] = &[];
        assert_eq!(
            with_style(processed(()), None, true, "en", Some(terms)).text,
            "open a PR for the API"
        );
        assert_eq!(
            with_style(processed(()), None, true, "en", None).text,
            "open a p r for the api"
        );
        assert_eq!(
            with_style(
                processed(()),
                Some(DictationStyle::Verbatim),
                true,
                "en",
                Some(terms)
            )
            .text,
            "open a p r for the api"
        );
    }

    #[test]
    fn remove_filler_words_closes_up_a_repeat_around_a_hesitation() {
        let labs = DictationLabs {
            spoken_formatting: false,
            spoken_symbols: false,
            filler_words: true,
            italian_cleanup: false,
            clean_up_what_i_say: false,
            dictation_style: None,
            skip_short_rewrites: false,
            tech_words: false,
        };
        let heard = "le prix de euh de la maison";
        assert_eq!(
            prepare_transcript(heard, "fr", labs),
            "le prix de la maison"
        );
        let off = DictationLabs {
            filler_words: false,
            ..labs
        };
        assert_eq!(prepare_transcript(heard, "fr", off), heard);
    }

    #[test]
    fn the_speech_labs_prepare_a_dictation() {
        let labs = DictationLabs {
            spoken_formatting: true,
            spoken_symbols: true,
            filler_words: true,
            italian_cleanup: false,
            clean_up_what_i_say: false,
            dictation_style: None,
            skip_short_rewrites: false,
            tech_words: true,
        };
        let speech = "um first new line done comma thanks";
        let dictated = prepare_transcript(speech, "en", labs);
        assert!(dictated.contains('\n'), "{dictated}");
        assert!(dictated.contains(", "), "{dictated}");
        assert!(!dictated.to_lowercase().contains("um "), "{dictated}");
        assert!(!dictated.contains("new line"), "{dictated}");
        assert!(
            !dictated.contains("comma"),
            "spoken symbols should have replaced it: {dictated}"
        );

        assert_eq!(
            prepare_transcript(speech, "en", DictationLabs::default()),
            speech
        );
    }

    #[test]
    fn clean_up_italian_tidies_italian_dictations_only() {
        let on = DictationLabs {
            italian_cleanup: true,
            ..DictationLabs::default()
        };
        let said = "Ehm, perchè non vieni? Mmm, un pò tardi.";
        let tidied = "Perché non vieni? Un po' tardi.";
        assert_eq!(prepare_transcript(said, "it", on), tidied);
        assert_eq!(prepare_transcript(said, "it-IT", on), tidied);
        for language in ["en", "es", "auto"] {
            assert_eq!(prepare_transcript(said, language, on), said, "{language}");
        }
        assert_eq!(
            prepare_transcript(said, "it", DictationLabs::default()),
            said
        );
        let verbatim = DictationLabs {
            dictation_style: Some(DictationStyle::Verbatim),
            ..on
        };
        assert_eq!(prepare_transcript(said, "it", verbatim), said);
    }

    #[test]
    fn cleanup_applies_only_paired_quotes_without_spoken_formatting() {
        let raw = "quote weekly sync unquote new line period";
        let labs = DictationLabs {
            clean_up_what_i_say: true,
            ..DictationLabs::default()
        };
        assert_eq!(
            prepare_transcript(raw, "en", labs),
            "\"weekly sync\" new line period"
        );
        assert_eq!(prepare_transcript(raw, "en", DictationLabs::default()), raw);
    }

    /// Labs › Dictation style writes a dictation's final text after its
    /// corrections; the local API's process=global keeps its text exactly.
    #[test]
    fn the_dictation_style_writes_a_dictation_and_leaves_the_api_alone() {
        use crate::app_settings::DictationStyle;
        let profiles = Profiles::new(Profile::new("Global", ""));
        let context = context("Zed", None);
        let cancelled = AtomicBool::new(false);
        let casual = DictationLabs {
            dictation_style: Some(DictationStyle::Casual),
            ..DictationLabs::default()
        };
        let dictated = profiles.process_cancellable_inner(
            "Um, I'll call Ravi.",
            "en",
            &context,
            &cancelled,
            None,
            true,
            casual,
        );
        assert_eq!(dictated.text, "i'll call Ravi");
        let api = profiles.process_cancellable_inner(
            "Um, I'll call Ravi.",
            "en",
            &context,
            &cancelled,
            None,
            false,
            casual,
        );
        assert_eq!(api.text, "Um, I'll call Ravi.");
    }

    /// Clean up what I say: the tagger's deletions reach the paste of an
    /// English dictation, after the corrections and ahead of the style,
    /// and nothing else.
    #[test]
    fn the_cleanup_tagger_cleans_an_english_dictation_and_nothing_else() {
        use crate::app_settings::DictationStyle;
        use crate::dictation::text_replacements::TextReplacement;
        let profiles = Profiles::new(Profile::new("Global", "").replacements(ReplacementSet::new(
            &[TextReplacement {
                matched_phrase: "ravi".into(),
                output: "Ravi".into(),
            }],
        )));
        let context = context("Zed", None);
        let cancelled = AtomicBool::new(false);
        let on = DictationLabs {
            clean_up_what_i_say: true,
            ..DictationLabs::default()
        };
        let said = "Um, so call ravi on Thursday.";
        let run = |text: &str, language: &str, labs: DictationLabs| {
            profiles
                .process_cancellable_inner(text, language, &context, &cancelled, None, true, labs)
        };
        crate::dictation::cleanup::stand_in_v2(Some(Ok(&["um", "so"])));

        let cleaned = run(said, "en", on);
        assert_eq!(cleaned.text, "Call Ravi on Thursday.");
        let observation = cleaned.observation.as_ref().unwrap();
        assert_eq!(observation.profile, "Clean up what I say");
        assert_eq!((&observation.model, &observation.fallback), (&None, &None));

        // Turned off, another language, Verbatim, and numbers alone
        // never reach the tagger.
        let as_heard = "Um, so call Ravi on Thursday.";
        let off = run(said, "en", DictationLabs::default());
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
        let detect_off = run(said, "auto", DictationLabs::default());
        assert_eq!(detect_off.observation, None);
        let detect_verbatim = DictationLabs {
            dictation_style: Some(DictationStyle::Verbatim),
            ..on
        };
        let detect_verbatim = run(said, "auto", detect_verbatim);
        assert_eq!(detect_verbatim.observation, None);
        let verbatim = DictationLabs {
            dictation_style: Some(DictationStyle::Verbatim),
            ..on
        };
        let verbatim = run(said, "en", verbatim);
        assert_eq!(verbatim.text, as_heard);
        assert_eq!(verbatim.observation, None);
        let numbers = run("1, 2, 3", "en", on);
        assert_eq!(
            (numbers.text.as_str(), &numbers.observation),
            ("1, 2, 3", &None)
        );

        // The style writes the tagger's text, not the words as heard.
        let casual = DictationLabs {
            dictation_style: Some(DictationStyle::Casual),
            ..on
        };
        assert_eq!(run(said, "en", casual).text, "call Ravi on Thursday");
        crate::dictation::cleanup::stand_in_v2(None);
    }

    #[test]
    fn paired_quote_cleanup_obeys_language_and_verbatim_gates() {
        let raw = "quote hello unquote";
        let on = DictationLabs {
            clean_up_what_i_say: true,
            ..Default::default()
        };
        assert_eq!(prepare_transcript(raw, "en", on), "\"hello\"");
        for language in ["es", "auto"] {
            assert_eq!(prepare_transcript(raw, language, on), raw);
        }
        let verbatim = DictationLabs {
            dictation_style: Some(DictationStyle::Verbatim),
            ..on
        };
        assert_eq!(prepare_transcript(raw, "en", verbatim), raw);
    }

    /// A tagger that is still downloading, late, or broken pastes the
    /// corrected words as heard and says why in History.
    #[test]
    fn a_tagger_that_cannot_answer_keeps_the_corrected_transcript() {
        use crate::dictation::cleanup::Skip;
        let profiles = Profiles::new(Profile::new("Global", ""));
        let on = DictationLabs {
            clean_up_what_i_say: true,
            ..DictationLabs::default()
        };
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
                None,
                true,
                on,
            );
            assert_eq!(processed.text, "Um, so we go");
            assert!(!processed.nothing);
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
    fn speech_preparation_precedes_the_modes_corrections() {
        use crate::dictation::text_replacements::TextReplacement;
        let pair = |from: &str, to: &str| TextReplacement {
            matched_phrase: from.into(),
            output: to.into(),
        };
        let profile = Profile::from_mode(&crate::app_settings::DictationMode {
            replacements: vec![pair("comma", "WRONG"), pair("thanks", "thank you")],
            ..Default::default()
        });
        let labs = DictationLabs {
            spoken_symbols: true,
            ..Default::default()
        };
        assert_eq!(
            corrected(&profile, "done comma thanks", "en", labs),
            "done, thank you"
        );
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
            assert_eq!(actual.nothing, expected.nothing);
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

    /// Labs › Paste short dictations fast: under the mode's cutoff
    /// the corrected text pastes with no request to a model (#3206).
    #[test]
    fn a_dictation_under_the_cutoff_skips_the_rewrite() {
        let mode = crate::app_settings::DictationMode {
            post_processing: PostProcessingSettings {
                enabled: true,
                skip_under_words: 10,
                ..PostProcessingSettings::default()
            },
            ..Default::default()
        };
        let profiles = Profiles::new(Profile::from_mode(&mode));
        let labs = DictationLabs {
            skip_short_rewrites: true,
            ..DictationLabs::default()
        };
        let processed = profiles.process_cancellable_inner(
            "Sounds good, ship it.",
            "en",
            &context("Zed", None),
            &AtomicBool::new(false),
            None,
            false,
            labs,
        );
        assert_eq!(processed.text, "Sounds good, ship it.");
        assert!(processed.observation.is_none(), "no rewrite ran");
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
                None,
                false,
                DictationLabs::default(),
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
        let off = profiles.process_cancellable_inner(
            said,
            "en",
            &ctx,
            &cancelled,
            None,
            true,
            DictationLabs::default(),
        );
        assert_eq!(off.text, expected);
        assert!(off.observation.is_none());

        // Cleanup v2 ON.
        crate::dictation::cleanup::stand_in_v2(Some(Ok(&["um"])));
        let v2_on = DictationLabs {
            clean_up_what_i_say: true,
            ..DictationLabs::default()
        };
        let on = profiles.process_cancellable_inner(
            "um, yeah i don't know. and the canvas UI could be nicer And sort of clean",
            "en-US",
            &ctx,
            &cancelled,
            None,
            true,
            v2_on,
        );
        assert_eq!(
            on.text,
            "yeah I don't know. And the canvas UI could be nicer and sort of clean"
        );
        crate::dictation::cleanup::stand_in_v2(None);

        // Non-English and Verbatim respect their contracts.
        let italian = profiles.process_cancellable_inner(
            "dimmi i nomi. e poi And vai",
            "it",
            &ctx,
            &cancelled,
            None,
            true,
            DictationLabs::default(),
        );
        assert_eq!(italian.text, "dimmi i nomi. e poi And vai");

        let verbatim = profiles.process_cancellable_inner(
            said,
            "en",
            &ctx,
            &cancelled,
            None,
            true,
            DictationLabs {
                dictation_style: Some(DictationStyle::Verbatim),
                ..DictationLabs::default()
            },
        );
        assert_eq!(verbatim.text, said);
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
            let labs = DictationLabs {
                clean_up_what_i_say: true,
                ..DictationLabs::default()
            };
            profiles
                .process_cancellable_inner(said, "auto", &context, &cancelled, None, true, labs)
                .text
        };
        crate::dictation::cleanup::stand_in_v2(Some(Ok(&["um", "so"])));
        assert_eq!(run(Some("en")), "We go");
        assert_eq!(run(Some("es")), said);
        assert_eq!(run(None), said);
        crate::dictation::cleanup::stand_in_v2(None);
    }
}
