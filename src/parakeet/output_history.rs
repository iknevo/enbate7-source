//! macOS insertion and Paste Last adapter over the shared finished-dictation
//! output policy (`crate::dictation::modes::output`).
use super::*;
use crate::dictation::modes::output::{
    DeliveryInput, DeliveryOutcome, InsertPlan, InsertResult, OutputAdapter, deliver,
    resolve_paste_last,
};
use crate::dictation::paste_last::LastDictation;
use crate::paste::PasteMode;

/// Delivers a finished dictation.
pub(super) fn deliver_completed(
    target: TranscriptionTarget,
    completed: CompletedTranscript,
    paste: &mut impl FnMut(&str, PasteMode) -> Result<String>,
    last_transcript: &mut Option<LastDictation>,
    history: Option<&History>,
) -> Result<String, String> {
    let paste_started = Instant::now();
    let timings = completed.timings;
    let input = DeliveryInput {
        target,
        raw_text: completed.raw,
        text: completed.text,
        application: completed.application,
        processing: completed.processing,
        audio_ms: timings.audio_ms,
        inference_ms: timings.inference_ms as u64,
        total_started: timings.total_started,
        recording: completed.recording,
    };
    let mut adapter = MacOutputAdapter {
        target,
        paste,
        last_transcript,
        history,
        text_paste_ms: None,
        inserted_at: None,
        history_ms: None,
    };
    let outcome = deliver(input, history, &mut adapter)?;
    let (text_paste_ms, history_ms) = (adapter.text_paste_ms, adapter.history_ms);
    let text = match outcome {
        DeliveryOutcome::EmptyOutput => String::new(),
        DeliveryOutcome::Delivered { text, .. } => text,
    };
    // `paste_ms` covers the whole output step. `text_paste_ms` is the
    // insertion alone, and `history_ms` the History record after it.
    tracing::info!(
        audio_ms = timings.audio_ms,
        queue_ms = timings.queue_ms,
        prepare_ms = timings.prepare_ms,
        inference_ms = timings.inference_ms,
        paste_ms = paste_started.elapsed().as_millis(),
        text_paste_ms,
        history_ms,
        total_ms = timings.total_started.elapsed().as_millis(),
        "dictation pipeline completed"
    );
    Ok(text)
}

struct MacOutputAdapter<'a, F> {
    target: TranscriptionTarget,
    paste: &'a mut F,
    last_transcript: &'a mut Option<LastDictation>,
    history: Option<&'a History>,
    text_paste_ms: Option<u128>,
    inserted_at: Option<Instant>,
    history_ms: Option<u128>,
}

impl<F: FnMut(&str, PasteMode) -> Result<String>> OutputAdapter for MacOutputAdapter<'_, F> {
    fn insert(&mut self, text: &str, plan: InsertPlan) -> Result<InsertResult, String> {
        let mode = match plan {
            InsertPlan::CopyOnly => PasteMode::CopyOnly,
            InsertPlan::Paste => PasteMode::Continue,
        };
        // A posting refusal means no keystroke can land, so say so before
        // the clipboard is touched (macOS 27.3's keystroke grant).
        if !matches!(mode, PasteMode::CopyOnly) {
            crate::paste::ensure_keystroke_access().map_err(|error| error.to_string())?;
        }
        let started = Instant::now();
        let pasted = (self.paste)(text, mode).map_err(|error| error.to_string())?;
        let pasted_at = Instant::now();
        self.text_paste_ms = Some(pasted_at.duration_since(started).as_millis());
        self.inserted_at = Some(pasted_at);
        let generation = crate::paste::paste_generation();
        correction_watch::watch_paste(&pasted, self.target, mode, generation);
        Ok(InsertResult {
            copied: matches!(mode, PasteMode::CopyOnly),
        })
    }

    fn remember_last(&mut self, last: LastDictation, recorded_in_history: bool) {
        self.history_ms = self.inserted_at.map(|at| at.elapsed().as_millis());
        if recorded_in_history {
            *self.last_transcript = Some(last);
        } else {
            recover_output(self.history, self.last_transcript, last);
        }
    }
}

pub(super) fn recover_output(
    history: Option<&History>,
    last: &mut Option<LastDictation>,
    kept: LastDictation,
) {
    if let Some(history) = history {
        history.recover_output(kept);
        *last = None;
    } else {
        *last = Some(kept);
    }
}

/// Paste Last: reinsert the remembered dictation.
pub(super) fn paste_last(
    last: Option<&LastDictation>,
    recovered: Option<LastDictation>,
    paste: &mut impl FnMut(&str, PasteMode) -> Result<String>,
) -> Result<String, String> {
    let last = resolve_paste_last(last, recovered).map_err(str::to_owned)?;
    paste(last.text(), PasteMode::Continue).map_err(|error| error.to_string())?;
    Ok(last.text().to_owned())
}
