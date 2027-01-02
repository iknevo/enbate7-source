//! Platform-neutral finished-dictation output policy shared by macOS
//! (`parakeet`), Linux (`linux::dictation::output`), and Windows
//! (`windows::dictation::output`).
//!
//! Owns the single source of truth for:
//! - target classification (`OutputTarget`) and its exhaustive `HistoryKind` mapping,
//! - empty-transcript classification,
//! - whether a dictation is pasted or only copied (`InsertPlan`),
//! - Paste Last recovery on failure and update after insertion,
//! - dictation History recording.
//!
//! Each OS supplies only its thin insertion adapter (`OutputAdapter`).

use std::time::Instant;

use crate::dictation::paste_last::LastDictation;
use crate::history::{History, HistoryDraft, HistoryKind, HistoryProcessing, Recording};

/// Error reported when the speech model returned empty or whitespace-only text
/// from the capture.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(crate) const EMPTY_TRANSCRIPT_ERROR: &str = "transcription was empty";

/// Error reported when text replacements or other processing reduced a
/// non-empty transcript to empty text.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(crate) const EMPTY_PROCESSED_ERROR: &str = "text replacements produced empty output";

/// Error reported when Paste Last runs before any dictation has completed.
pub(crate) const NO_LAST_DICTATION_ERROR: &str = "there is no completed dictation to paste";

/// Where a finished dictation's text goes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OutputTarget {
    /// Normal dictation: process, paste, update Paste Last, record History.
    Paste,
    /// A recording microphone interrupted a shortcut dictation: processed like
    /// a paste, copied to the clipboard instead of pasted, still available to
    /// Paste Last Dictation and kept in History.
    CopyOnlyPaste,
    /// The same interrupted recording from Dictate without processing: copied
    /// as heard, skipping the Output pane's steps.
    RawCopyOnlyPaste,
    /// Dictate without processing: pasted as heard, skipping the Output pane's
    /// steps.
    RawPaste,
    /// Programmatic `/dictations` API capture: no processing, no insertion, no
    /// Paste Last, no History.
    Service,
    /// `enbate7 dictation stop --print`: processed as a paste, then handed to the
    /// waiting command instead of pasted. Paste Last skips it.
    Print,
    /// A printing stop of a raw dictation: the transcript as heard.
    RawPrint,
}

impl OutputTarget {
    /// Maps a listener's flavour and print flag to the canonical target.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    pub fn from_flavour(flavour: crate::dictation::DictationFlavour, printed: bool) -> Self {
        match (flavour.raw(), printed) {
            (true, true) => Self::RawPrint,
            (false, true) => Self::Print,
            (true, false) => Self::RawPaste,
            (false, false) => Self::Paste,
        }
    }

    /// Whether Output-pane mode processing (corrections, rewrite, transforms)
    /// runs on this target.
    pub const fn processes(self) -> bool {
        matches!(self, Self::Paste | Self::CopyOnlyPaste | Self::Print)
    }

    /// Whether this target inserts or copies text for the user (and updates
    /// Paste Last).
    pub const fn inserts(self) -> bool {
        matches!(
            self,
            Self::Paste | Self::CopyOnlyPaste | Self::RawPaste | Self::RawCopyOnlyPaste
        )
    }

    /// Whether microphone loss forced this capture to copy-only.
    pub const fn is_rescued_copy_only(self) -> bool {
        matches!(self, Self::CopyOnlyPaste | Self::RawCopyOnlyPaste)
    }

    /// Whether this target answers a printing command.
    pub const fn is_print(self) -> bool {
        matches!(self, Self::Print | Self::RawPrint)
    }

    /// The History entry kind for this target, or `None` for API captures.
    pub const fn history_kind(self) -> Option<HistoryKind> {
        match self {
            Self::Paste | Self::CopyOnlyPaste => Some(HistoryKind::Dictation),
            Self::RawPaste | Self::RawCopyOnlyPaste => Some(HistoryKind::Raw),
            Self::Print | Self::RawPrint => Some(HistoryKind::Printed),
            Self::Service => None,
        }
    }
}

/// A model transcript, classified before processing runs.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum PreparedTranscript {
    /// The model returned empty or whitespace-only text.
    Empty,
    /// Transcript ready for optional processing (trimmed unless `Service`).
    Ready(String),
}

/// Classifies empty or whitespace-only model output consistently across every
/// OS.
pub(crate) fn prepare_transcript(raw_text: String, target: OutputTarget) -> PreparedTranscript {
    if matches!(target, OutputTarget::Service) {
        return PreparedTranscript::Ready(raw_text);
    }
    let trimmed = raw_text.trim();
    if trimmed.is_empty() {
        return PreparedTranscript::Empty;
    }
    PreparedTranscript::Ready(trimmed.to_string())
}

/// How the OS adapter should insert a non-empty finished dictation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum InsertPlan {
    /// Leave the text on the clipboard without pasting: a rescued capture.
    CopyOnly,
    /// Paste (or type) the text.
    Paste,
}

impl InsertPlan {
    /// How `target`'s text reaches the user: a rescued capture is copied, a
    /// dictation is pasted, and any other target inserts nothing.
    pub(crate) fn decide(target: OutputTarget) -> Option<Self> {
        if !target.inserts() {
            None
        } else if target.is_rescued_copy_only() {
            Some(Self::CopyOnly)
        } else {
            Some(Self::Paste)
        }
    }
}

/// Outcome of one OS insertion attempt.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct InsertResult {
    /// Whether the text was left on the clipboard without pasting.
    pub(crate) copied: bool,
}

/// Platform-specific hooks executed by [`deliver`].
pub(crate) trait OutputAdapter {
    /// Executes [`InsertPlan::CopyOnly`] or [`InsertPlan::Paste`].
    fn insert(&mut self, text: &str, plan: InsertPlan) -> Result<InsertResult, String>;

    /// Updates Paste Last after insertion succeeds or fails. `recorded_in_history`
    /// is true only when History persisted an entry for this dictation.
    fn remember_last(&mut self, last: LastDictation, recorded_in_history: bool);
}

/// Everything the shared delivery policy needs once transcription and optional
/// processing have completed.
pub(crate) struct DeliveryInput {
    pub(crate) target: OutputTarget,
    pub(crate) raw_text: String,
    pub(crate) text: String,
    pub(crate) application: Option<String>,
    pub(crate) processing: Option<HistoryProcessing>,
    pub(crate) audio_ms: u64,
    pub(crate) inference_ms: u64,
    pub(crate) total_started: Instant,
    pub(crate) recording: Option<Recording>,
}

/// Outcome of running the shared delivery policy.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum DeliveryOutcome {
    /// Processed text was empty or whitespace-only: nothing was pasted, remembered for Paste Last, or recorded in
    /// History.
    EmptyOutput,
    /// Text was delivered according to `target`.
    Delivered {
        text: String,
        #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
        copied: bool,
    },
}

/// Runs the canonical finished-dictation delivery policy: empty-output check,
/// `InsertPlan`, insertion (with Paste Last recovery on error), History
/// recording, and Paste Last update.
pub(crate) fn deliver(
    mut input: DeliveryInput,
    history: Option<&History>,
    adapter: &mut impl OutputAdapter,
) -> Result<DeliveryOutcome, String> {
    if !matches!(input.target, OutputTarget::Service) && input.text.trim().is_empty() {
        return Ok(DeliveryOutcome::EmptyOutput);
    }

    let inserted = match InsertPlan::decide(input.target) {
        None => InsertResult::default(),
        Some(plan) => match adapter.insert(&input.text, plan) {
            Ok(result) => result,
            Err(error) => {
                // A failed paste still keeps the finished text: History
                // records it, so it outlives the next dictation, and Paste
                // Last reinserts it.
                let recorded =
                    history.and_then(|history| record_history(history, input.target, &mut input));
                adapter.remember_last(
                    LastDictation::new(input.text).kept_as(recorded),
                    recorded.is_some(),
                );
                return Err(error);
            }
        },
    };

    let recorded = history.and_then(|history| record_history(history, input.target, &mut input));

    if input.target.inserts() {
        adapter.remember_last(
            LastDictation::new(input.text.clone()).kept_as(recorded),
            recorded.is_some(),
        );
    }

    Ok(DeliveryOutcome::Delivered {
        text: input.text,
        copied: inserted.copied,
    })
}

/// Records one finished dictation in History, delivered or kept after a
/// failed paste. History failures are logged and never fail the delivery.
pub(crate) fn record_history(
    history: &History,
    target: OutputTarget,
    input: &mut DeliveryInput,
) -> Option<u64> {
    let kind = target.history_kind()?;
    let draft = HistoryDraft {
        kind,
        raw_text: input.raw_text.clone(),
        final_text: input.text.clone(),
        application: input.application.clone(),
        processing: input.processing.clone(),
        audio_ms: input.audio_ms,
        inference_ms: input.inference_ms,
        total_ms: input.total_started.elapsed().as_millis() as u64,
        recording: input.recording.take(),
        model: crate::history::dictation_model(),
    };
    match history.record(draft) {
        Ok(id) => id,
        Err(error) => {
            tracing::warn!(%error, "could not record dictation history");
            None
        }
    }
}

/// Resolves the dictation Paste Last should reinsert, or the canonical error
/// message when none exists.
pub(crate) fn resolve_paste_last(
    last: Option<&LastDictation>,
    recovered: Option<LastDictation>,
) -> Result<LastDictation, &'static str> {
    last.cloned().or(recovered).ok_or(NO_LAST_DICTATION_ERROR)
}

/// The kept dictation as History's entry reads now, so a Replace or Use
/// this version on it is what Paste Last reinserts (Windows and Linux; the
/// macOS picker reads History itself).
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(crate) fn current_last(
    last: Option<&LastDictation>,
    history: Option<&History>,
) -> Option<LastDictation> {
    let last = last?;
    let current = last
        .entry()
        .zip(history)
        .and_then(|(id, history)| history.changed_paste_text(id, last.text()));
    Some(last.following(current.as_deref()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dictation::DictationFlavour;

    #[derive(Default)]
    struct MockAdapter {
        calls: Vec<(String, InsertPlan)>,
        remembered: Vec<(LastDictation, bool)>,
        fail_with: Option<&'static str>,
        result: InsertResult,
    }

    impl OutputAdapter for MockAdapter {
        fn insert(&mut self, text: &str, plan: InsertPlan) -> Result<InsertResult, String> {
            self.calls.push((text.to_owned(), plan));
            if let Some(error) = self.fail_with {
                return Err(error.to_owned());
            }
            let copied = matches!(plan, InsertPlan::CopyOnly) || self.result.copied;
            Ok(InsertResult { copied })
        }

        fn remember_last(&mut self, last: LastDictation, recorded_in_history: bool) {
            self.remembered.push((last, recorded_in_history));
        }
    }

    fn input(target: OutputTarget, text: &str) -> DeliveryInput {
        DeliveryInput {
            target,
            raw_text: text.to_owned(),
            text: text.to_owned(),
            application: Some("Slack".into()),
            processing: None,
            audio_ms: 1_000,
            inference_ms: 50,
            total_started: Instant::now(),
            recording: None,
        }
    }

    fn temp_history(tag: &str) -> (History, std::path::PathBuf) {
        let dir =
            std::env::temp_dir().join(format!("hex-output-policy-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let history = History::new(crate::history::HistoryStore::open(
            dir.join("history.json"),
            crate::history::HistoryRetention::Week,
            crate::history::now_ms(),
        ));
        (history, dir)
    }

    #[test]
    fn target_from_flavour_maps_all_four_combinations() {
        assert_eq!(
            OutputTarget::from_flavour(DictationFlavour::Normal, false),
            OutputTarget::Paste
        );
        assert_eq!(
            OutputTarget::from_flavour(DictationFlavour::Normal, true),
            OutputTarget::Print
        );
        assert_eq!(
            OutputTarget::from_flavour(DictationFlavour::Raw, false),
            OutputTarget::RawPaste
        );
        assert_eq!(
            OutputTarget::from_flavour(DictationFlavour::Raw, true),
            OutputTarget::RawPrint
        );
        assert_eq!(
            OutputTarget::from_flavour(DictationFlavour::TerminalPaste, false),
            OutputTarget::Paste
        );
    }

    #[test]
    fn history_kind_is_exhaustive_across_every_target() {
        assert_eq!(
            OutputTarget::Paste.history_kind(),
            Some(HistoryKind::Dictation)
        );
        assert_eq!(
            OutputTarget::CopyOnlyPaste.history_kind(),
            Some(HistoryKind::Dictation)
        );
        assert_eq!(
            OutputTarget::RawPaste.history_kind(),
            Some(HistoryKind::Raw)
        );
        assert_eq!(
            OutputTarget::RawCopyOnlyPaste.history_kind(),
            Some(HistoryKind::Raw)
        );
        assert_eq!(
            OutputTarget::Print.history_kind(),
            Some(HistoryKind::Printed)
        );
        assert_eq!(
            OutputTarget::RawPrint.history_kind(),
            Some(HistoryKind::Printed)
        );
        assert_eq!(OutputTarget::Service.history_kind(), None);
    }

    #[test]
    fn prepare_transcript_classifies_whitespace_consistently() {
        assert_eq!(
            prepare_transcript("   \n\t ".into(), OutputTarget::Paste),
            PreparedTranscript::Empty
        );
        assert_eq!(
            prepare_transcript("  hello world  ".into(), OutputTarget::Paste),
            PreparedTranscript::Ready("hello world".into())
        );
        // Service preserves raw whitespace without trimming.
        assert_eq!(
            prepare_transcript("  hi  ".into(), OutputTarget::Service),
            PreparedTranscript::Ready("  hi  ".into())
        );
    }

    #[test]
    fn rescued_captures_are_copied_and_dictations_pasted() {
        for (target, plan) in [
            (OutputTarget::Paste, Some(InsertPlan::Paste)),
            (OutputTarget::RawPaste, Some(InsertPlan::Paste)),
            (OutputTarget::CopyOnlyPaste, Some(InsertPlan::CopyOnly)),
            (OutputTarget::RawCopyOnlyPaste, Some(InsertPlan::CopyOnly)),
            (OutputTarget::Print, None),
            (OutputTarget::RawPrint, None),
            (OutputTarget::Service, None),
        ] {
            assert_eq!(InsertPlan::decide(target), plan, "{target:?}");
        }
    }

    #[test]
    fn empty_processed_output_inserts_nothing() {
        let mut adapter = MockAdapter::default();
        let outcome = deliver(input(OutputTarget::Paste, "   \t "), None, &mut adapter).unwrap();

        assert_eq!(outcome, DeliveryOutcome::EmptyOutput);
        assert!(adapter.calls.is_empty());
        assert!(adapter.remembered.is_empty());
    }

    #[test]
    fn a_delivered_dictation_is_inserted_and_kept_for_paste_last() {
        for (target, expected_plan) in [
            (OutputTarget::Paste, Some(InsertPlan::Paste)),
            (OutputTarget::CopyOnlyPaste, Some(InsertPlan::CopyOnly)),
            (OutputTarget::RawPaste, Some(InsertPlan::Paste)),
            (OutputTarget::Print, None),
        ] {
            let mut adapter = MockAdapter::default();
            let outcome = deliver(input(target, "ship it"), None, &mut adapter).unwrap();
            assert_eq!(
                outcome,
                DeliveryOutcome::Delivered {
                    text: "ship it".to_owned(),
                    copied: matches!(expected_plan, Some(InsertPlan::CopyOnly)),
                }
            );
            match expected_plan {
                Some(plan) => {
                    assert_eq!(adapter.calls, vec![("ship it".to_owned(), plan)]);
                    assert_eq!(
                        adapter.remembered,
                        vec![(LastDictation::new("ship it".to_owned()), false)]
                    );
                }
                None => {
                    assert!(adapter.calls.is_empty());
                    assert!(adapter.remembered.is_empty());
                }
            }
        }
    }

    #[test]
    fn failed_insert_records_history_and_keeps_text_for_paste_last() {
        let (history, dir) = temp_history("failed-insert");
        let mut adapter = MockAdapter {
            fail_with: Some("couldn't switch back"),
            ..Default::default()
        };

        let error = deliver(
            input(OutputTarget::Paste, "keep this"),
            Some(&history),
            &mut adapter,
        )
        .unwrap_err();

        assert_eq!(error, "couldn't switch back");
        let (last, recorded) = adapter.remembered.pop().unwrap();
        assert!(recorded, "a failed paste is still kept in History");
        assert_eq!(last.text(), "keep this");
        let entries = history.recent(5);
        assert_eq!(entries.len(), 1);
        assert_eq!(Some(entries[0].id), last.entry());
        assert_eq!(entries[0].final_text, "keep this");
        assert_eq!(entries[0].kind, HistoryKind::Dictation);

        // A later dictation that pastes doesn't take the kept one's place.
        let mut ok = MockAdapter::default();
        deliver(
            input(OutputTarget::Paste, "next one"),
            Some(&history),
            &mut ok,
        )
        .unwrap();
        assert_eq!(history.recent(5).len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn failed_insert_without_history_still_keeps_text_for_paste_last() {
        let mut adapter = MockAdapter {
            fail_with: Some("clipboard changed"),
            ..Default::default()
        };
        deliver(input(OutputTarget::Paste, "keep this"), None, &mut adapter).unwrap_err();
        assert_eq!(
            adapter.remembered,
            vec![(LastDictation::new("keep this".into()), false)]
        );
    }

    #[test]
    fn paste_last_follows_a_replace_on_the_kept_entry() {
        let (history, dir) = temp_history("paste-last-replace");
        let mut adapter = MockAdapter::default();
        deliver(
            input(OutputTarget::Paste, "we ship friday"),
            Some(&history),
            &mut adapter,
        )
        .unwrap();
        let (last, recorded) = adapter.remembered.pop().unwrap();
        assert!(recorded);
        let id = last.entry().unwrap();
        assert_eq!(
            current_last(Some(&last), Some(&history)).unwrap().text(),
            "we ship friday"
        );

        history
            .replace_text(
                id,
                crate::history::Transcript {
                    text: "we ship Thursday".into(),
                    model: None,
                    language: None,
                },
            )
            .unwrap();
        assert_eq!(
            current_last(Some(&last), Some(&history)).unwrap().text(),
            "we ship Thursday"
        );
        assert_eq!(current_last(Some(&last), None), Some(last.clone()));

        // Use this version back to the original pastes what was kept.
        assert!(history.restore_version(id, 0).unwrap());
        assert_eq!(
            current_last(Some(&last), Some(&history)),
            Some(last.clone())
        );

        history.delete(id).unwrap();
        assert_eq!(current_last(Some(&last), Some(&history)), Some(last));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn paste_last_keeps_a_long_dictation_history_shortened() {
        let (history, dir) = temp_history("paste-last-long");
        let mut adapter = MockAdapter::default();
        let long = "word ".repeat(4_000);
        deliver(
            input(OutputTarget::Paste, &long),
            Some(&history),
            &mut adapter,
        )
        .unwrap();
        let (last, recorded) = adapter.remembered.pop().unwrap();
        assert!(recorded && last.text().len() > 16 * 1024);
        // History keeps only its first 16 KiB, but nothing was replaced.
        assert_eq!(current_last(Some(&last), Some(&history)), Some(last));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pasted_and_printed_dictations_record_their_history_kinds() {
        let (history, dir) = temp_history("history-kinds");

        let mut adapter = MockAdapter::default();
        deliver(
            input(OutputTarget::Paste, "pasted"),
            Some(&history),
            &mut adapter,
        )
        .unwrap();
        assert_eq!(adapter.calls[0].1, InsertPlan::Paste);
        assert!(adapter.remembered[0].1);

        let mut print_adapter = MockAdapter::default();
        deliver(
            input(OutputTarget::Print, "printed"),
            Some(&history),
            &mut print_adapter,
        )
        .unwrap();
        assert!(print_adapter.calls.is_empty());
        assert!(print_adapter.remembered.is_empty());

        let entries = history.search("");
        assert_eq!(entries.len(), 2);
        let kinds: Vec<_> = entries.iter().map(|entry| entry.kind).collect();
        assert!(kinds.contains(&HistoryKind::Dictation));
        assert!(kinds.contains(&HistoryKind::Printed));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn resolve_paste_last_prefers_memory_then_recovered_else_canonical_error() {
        let mem = LastDictation::new("in memory".into());
        let rec = LastDictation::new("recovered".into());
        assert_eq!(resolve_paste_last(Some(&mem), Some(rec.clone())), Ok(mem));
        assert_eq!(resolve_paste_last(None, Some(rec.clone())), Ok(rec));
        assert_eq!(resolve_paste_last(None, None), Err(NO_LAST_DICTATION_ERROR));
    }
}
