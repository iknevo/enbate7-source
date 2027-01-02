//! Enbate7: writes a sentence again after a word in what was heard was fixed.
//! The corrected transcript takes the way a dictation does, to the AI model
//! the person chose. The worker saves the new sentence itself, so closing the
//! window loses nothing.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use rune::{El, TextEdit, col, row, text};

use crate::dictation::context::ContextSnapshot;
use crate::dictation::processor::Profiles;
use crate::history::HistoryKind;
use crate::rune_ui::Ui;
use crate::rune_ui::controls::Paint;
use crate::rune_ui::list_detail as ld;
use crate::rune_ui::lists::small_button;

type Answer = Result<String, String>;

struct Rewrite {
    id: u64,
    /// Set when a later fix replaces this one, or Undo takes its fix back, so
    /// it saves nothing.
    cancelled: Arc<AtomicBool>,
    worker: Option<Receiver<Answer>>,
    error: Option<String>,
}

#[derive(Default)]
pub(in crate::rune_ui) struct Rewrites {
    list: Vec<Rewrite>,
    /// Stands in for the AI model in a test.
    #[cfg(test)]
    pub(in crate::rune_ui) writer: Option<fn(&str) -> Answer>,
}

fn find(ui: &Ui, id: u64) -> Option<&Rewrite> {
    ui.history.rewriting.list.iter().find(|one| one.id == id)
}

/// Whether `id`'s sentence is being written again.
pub(in crate::rune_ui) fn pending(ui: &Ui, id: u64) -> bool {
    find(ui, id).is_some_and(|one| one.worker.is_some())
}

/// Copy is faint while the sentence it would copy is being written.
pub(in crate::rune_ui) fn copy_opacity(ui: &Ui, id: u64) -> f32 {
    if pending(ui, id) { 0.45 } else { 1.0 }
}

/// Stops writing `id` again, and forgets why it last failed.
pub(super) fn stop(ui: &mut Ui, id: u64) {
    ui.history.rewriting.list.retain(|one| {
        if one.id == id {
            one.cancelled.store(true, Ordering::Release);
        }
        one.id != id
    });
}

/// Writes dictation or annotation `id` again from what was heard.
pub(super) fn start(ui: &mut Ui, id: u64) {
    stop(ui, id);
    let cancelled = Arc::new(AtomicBool::new(false));
    let Some(job) = job(ui, id, cancelled.clone()) else {
        return;
    };
    let (sender, receiver) = channel();
    let waker = ui.waker.clone();
    let started = std::thread::Builder::new()
        .name("enbate7-rewrite".into())
        .spawn(move || {
            let _ = sender.send(job());
            if let Some(waker) = &waker {
                waker();
            }
        });
    ui.history.rewriting.list.push(Rewrite {
        id,
        cancelled,
        worker: started.is_ok().then_some(receiver),
        error: started.err().map(|error| error.to_string()),
    });
}

/// The work for `id`, or `None` when the AI doesn't write it.
fn job(ui: &Ui, id: u64, cancelled: Arc<AtomicBool>) -> Option<Box<dyn FnOnce() -> Answer + Send>> {
    let processing = &ui.settings.dictation_processing;
    if !processing.default_mode.post_processing.enabled {
        return None;
    }
    #[cfg(test)]
    let writer = ui.history.rewriting.writer;
    if let Some(entry) = ui.history.entry(id) {
        if !matches!(entry.kind, HistoryKind::Dictation | HistoryKind::Send) {
            return None;
        }
        let store = ui.history.store.clone();
        // The entry in the list may be older than the fix just saved.
        let entry = match &store {
            Some(store) => store.entry(id)?,
            None => entry.clone(),
        };
        #[cfg(test)]
        if let Some(writer) = writer {
            return Some(Box::new(move || {
                let text = writer(&entry.raw_text)?;
                keep(store.as_ref(), id, &entry.raw_text, text, &cancelled)
            }));
        }
        // A drawn page asks no AI.
        store.as_ref()?;
        let profiles = Profiles::from_settings(processing);
        return Some(Box::new(move || {
            let context = ContextSnapshot {
                application: entry.application.clone(),
                ..ContextSnapshot::default()
            };
            let written = profiles.process_api_cancellable(
                &entry.raw_text,
                entry.language.as_deref().unwrap_or("auto"),
                &context,
                &cancelled,
            );
            if let Some(reason) = written.observation.and_then(|one| one.fallback) {
                return Err(reason);
            }
            keep(
                store.as_ref(),
                id,
                &entry.raw_text,
                written.text,
                &cancelled,
            )
        }));
    }
    #[cfg(enbate7_capture)]
    if let Some(annotation) = ui.captures.annotation(id) {
        #[cfg(test)]
        if let Some(writer) = writer {
            let heard = annotation.heard.clone()?;
            return Some(Box::new(move || writer(&heard)));
        }
        if ui.captures.fixture {
            return None;
        }
        let bundle = annotation.bundle.clone();
        let profiles = Profiles::from_settings(processing);
        return Some(Box::new(move || {
            crate::capture_host::english::rewrite_heard(&bundle, |parts| {
                let written = profiles.rewrite_parts(parts)?;
                if cancelled.load(Ordering::Acquire) {
                    return Err("a later fix replaced this one".into());
                }
                Ok(written)
            })
            .map_err(|error| format!("{error:#}"))
        }));
    }
    None
}

/// Saves `text`, unless a later fix changed what it was made from.
fn keep(
    store: Option<&crate::history::History>,
    id: u64,
    raw: &str,
    text: String,
    cancelled: &AtomicBool,
) -> Answer {
    if text.trim().is_empty() {
        return Err("The AI model wrote nothing".into());
    }
    if let Some(store) = store {
        store
            .rewrite_text(id, raw, &text, cancelled)
            .map_err(|error| error.to_string())?;
    }
    Ok(text)
}

/// Shows each sentence once it is written.
pub(super) fn poll(ui: &mut Ui) -> bool {
    let mut answers = Vec::new();
    let mut failed = false;
    for one in &mut ui.history.rewriting.list {
        let answer = match one.worker.as_ref().map(Receiver::try_recv) {
            Some(Ok(answer)) => answer,
            Some(Err(TryRecvError::Disconnected)) => Err("It stopped".into()),
            Some(Err(TryRecvError::Empty)) | None => continue,
        };
        one.worker = None;
        match answer {
            Ok(text) => answers.push((one.id, text)),
            Err(error) => {
                one.error = Some(error);
                failed = true;
            }
        }
    }
    ui.history
        .rewriting
        .list
        .retain(|one| one.worker.is_some() || one.error.is_some());
    let changed = !answers.is_empty();
    for (id, text) in answers {
        if ui.history.store.is_some() && ui.history.entry(id).is_some() {
            ui.history.reload(ui.settings.labs.history_stats);
        } else if let Some(entry) = ui.history.entries.iter_mut().find(|entry| entry.id == id) {
            entry.final_text = text;
        } else {
            #[cfg(enbate7_capture)]
            {
                ui.captures.rewritten(id, text);
                super::unified::reread(ui);
            }
        }
        if ui.history.copied == Some(id) {
            ui.history.copied = None;
        }
    }
    changed || failed
}

/// Reads the list again and keeps `id` open in it, where Copy is: a search for
/// the word that was wrong no longer finds it.
pub(super) fn keep_open(ui: &mut Ui, id: u64, rewriting: bool) {
    let selected = ui.history.selected;
    let dictation = ui.history.entry(id).is_some();
    ui.history.reload(ui.settings.labs.history_stats);
    let gone = !dictation || ui.history.entry(id).is_none();
    if (gone || rewriting) && !ui.history.search.text.is_empty() {
        ui.history.search = TextEdit::default();
        // Reading the list keeps the open dictation in it, however old it is.
        ui.history.selected = selected;
        ui.history.reload(ui.settings.labs.history_stats);
    }
    ui.history.selected = selected;
}

/// The line under a sentence being written again, or why it wasn't.
pub(super) fn hint(ui: &Ui, p: Paint, id: u64) -> Option<El> {
    let one = find(ui, id)?;
    let Some(error) = &one.error else {
        let line = ld::meta_text(p, "Updating the sentence…");
        return Some(super::fix::beside_undo(ui, p, id, line));
    };
    let reason = error.trim().trim_end_matches('.');
    Some(
        col()
            .gap(8.0)
            .child(
                text(format!(
                    "The word is saved, but the sentence wasn't updated. {reason}."
                ))
                .key("rewrite-error")
                .font(p.description())
                .color(p.danger())
                .wrap(),
            )
            .child(super::fix::beside_undo(
                ui,
                p,
                id,
                row().key("again").child(small_button(
                    p,
                    "rewrite-again",
                    "Try again",
                    move |ui: &mut Ui, _| start(ui, id),
                )),
            )),
    )
}
