//! The History pane: retained dictations (newest first) with search, one
//! menu for retention and two-step Clear all history, and a detail view with
//! Copy and Delete. It shares the host's store, which the listener records
//! into. Every entry names the model that made its text, when it is known.

use std::sync::mpsc::{Receiver, TryRecvError, channel};

use rune::{El, TextEdit, Tx, col, row, text};

use super::controls::{ButtonKind, Paint, button};
use super::list_detail::{self as ld, Item};
use super::lists::{Tone, error_panel, section_label};
use super::{Pane, Ui};
use crate::desktop::i18n::{event_age, tr, tr_fill, tr_named};
use crate::history::{History, HistoryEntry, HistoryKind, HistoryRetention};

pub(super) mod fix;
pub(super) mod rewrite;
mod selection;
pub(super) mod unified;
pub(super) mod words;

#[derive(Default)]
pub(super) struct HistoryPane {
    pub(super) unified: unified::Pane,
    pub(super) store: Option<History>,
    /// Enbate7: dictations' words can be fixed here, and Saved words opens
    /// from here instead of General.
    pub(super) words: bool,
    pub(super) fix: Option<fix::Fix>,
    /// Sentences being written again after a word in what was heard was fixed.
    pub(super) rewriting: rewrite::Rewrites,
    /// The Words tab's chosen row in the vocabulary editor.
    pub(super) word: Option<u64>,
    /// The word just fixed, and where.
    pub(super) fixed: Option<fix::Fixed>,
    pub(super) entries: Vec<HistoryEntry>,
    pub(super) search: TextEdit,
    /// The query the entries were loaded for.
    searched: String,
    /// The store's revision the entries were loaded at; `None` before the
    /// first load.
    revision: Option<u64>,
    pub(super) selected: Option<u64>,
    pub(super) clear_armed: bool,
    /// The shown entry whose Delete… was pressed, waiting for its
    /// confirmation.
    pub(super) delete_armed: Option<u64>,
    pub(super) copied: Option<u64>,
    error: Option<String>,
    /// Every selected entry, when several are, and the Delete confirmation
    /// while the card shows one.
    pub(super) selection: selection::Selection,
}

impl HistoryPane {
    /// The host's store; `None` when it could not open one.
    pub(super) fn shared(store: Option<History>) -> Self {
        Self {
            error: store
                .is_none()
                .then(|| tr("History could not be loaded.").to_string()),
            store,
            words: crate::app_paths::is_enbate7(),
            ..Self::default()
        }
    }

    /// Refreshes the bounded snapshot for the current query. A reload, as
    /// entering the pane does, stops any Delete… confirmation.
    pub(super) fn reload(&mut self) {
        self.delete_armed = None;
        self.reload_entries();
    }

    fn reload_entries(&mut self) {
        let requery = self.searched != self.search.text;
        self.searched = self.search.text.clone();
        if requery {
            self.delete_armed = None;
        }
        let Some(store) = &self.store else {
            return;
        };
        let (revision, entries) = store.search_at(&self.searched);
        self.revision = Some(revision);
        self.entries = entries;
        // The open dictation may be older than the newest ones: a search found
        // it and was cleared. It stays, as the oldest, until it is left.
        if let Some(id) = self.selected
            && self.searched.trim().is_empty()
            && !self.entries.iter().any(|entry| entry.id == id)
        {
            self.entries.extend(store.entry(id));
        }
        if self
            .selected
            .is_some_and(|id| !self.entries.iter().any(|entry| entry.id == id))
        {
            self.selected = None;
        }
        // A search, a delete, or new dictations leave no selected id behind.
        selection::prune(self);
        if self
            .delete_armed
            .is_some_and(|id| self.selected != Some(id))
        {
            self.delete_armed = None;
        }
    }

    pub(super) fn cancel_clear(&mut self, tx: &mut Tx) -> bool {
        let armed = std::mem::take(&mut self.clear_armed);
        if armed {
            tx.focus("history-clear", tx.focus_visible());
        }
        armed
    }

    /// Escape or Cancel: Delete… stops asking and returns focus to it.
    pub(super) fn cancel_delete(&mut self, tx: &mut Tx) -> bool {
        if std::mem::take(&mut self.selection.delete_armed) {
            tx.focus("history-selection-delete", tx.focus_visible());
            true
        } else if self.delete_armed.take().is_some() {
            tx.focus("history-delete", tx.focus_visible());
            true
        } else {
            false
        }
    }

    /// Delete… asks for `id`, and stops any other confirmation.
    pub(super) fn arm_delete(&mut self, id: u64) {
        self.clear_armed = false;
        self.delete_armed = Some(id);
    }

    /// While the pane shows, picks up new dictations and search edits. It
    /// searches again only when the query or the store's revision changed.
    pub(super) fn poll(&mut self, visible: bool) -> bool {
        let Some(store) = self.store.as_ref().filter(|_| visible) else {
            return false;
        };
        let revision_changed = self.revision != Some(store.revision());
        if self.search.text == self.searched && !revision_changed {
            return false;
        }
        let previous = std::mem::take(&mut self.entries);
        self.reload_entries();
        revision_changed || self.entries != previous
    }

    fn entry(&self, id: u64) -> Option<&HistoryEntry> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    /// Whether row `id` draws as selected: the one entry, or any of several.
    pub(super) fn is_selected(&self, id: u64) -> bool {
        self.selected == Some(id) || self.selection.contains(id)
    }

    pub(super) fn fixture() -> Self {
        let now = crate::history::now_ms();
        let entry =
            |id: u64, minutes: u64, kind, raw: &str, final_text: &str, app: Option<&str>| {
                HistoryEntry {
                    id,
                    timestamp_ms: now - minutes * 60_000 - 30_000,
                    kind,
                    raw_text: raw.into(),
                    final_text: final_text.into(),
                    application: app.map(str::to_owned),
                    processing: None,
                    audio_ms: 4200,
                    inference_ms: 180,
                    total_ms: 640,
                    model: Some("Parakeet v3".into()),
                    text_ms: None,
                    versions: Vec::new(),
                }
            };
        let mut rewritten = entry(
            2,
            42,
            HistoryKind::Dictation,
            "so um the deploy failed because the the cache key changed",
            "The deploy failed because the cache key changed.",
            Some("Slack"),
        );
        rewritten.processing = Some(crate::desktop::events::DictationProcessing {
            profile: "Chat".into(),
            latency_ms: 910,
            model: Some("anthropic/claude-haiku-4-5".into()),
            fallback: None,
        });
        Self {
            entries: vec![
                entry(
                    3,
                    2,
                    HistoryKind::Dictation,
                    "Let's move the standup to ten thirty tomorrow.",
                    "Let's move the standup to ten thirty tomorrow.",
                    Some("WezTerm"),
                ),
                rewritten,
                entry(
                    1,
                    180,
                    HistoryKind::Dictation,
                    "Thanks for sending this over! I'll review it today and follow up with comments.",
                    "Thanks for sending this over! I'll review it today and follow up with comments.",
                    Some("Firefox"),
                ),
            ],
            selected: Some(2),
            ..Self::default()
        }
    }

    pub(super) fn fixture_empty() -> Self {
        Self::default()
    }

    /// Two entries selected, for the preview's card.
    pub(super) fn fixture_selection() -> Self {
        let mut pane = Self::fixture();
        pane.selected = Some(2);
        pane.selection.select(&[3, 2]);
        pane
    }
}

/// Saves how long dictations are kept (General › History).
pub(super) fn set_retention(ui: &mut Ui, retention: HistoryRetention) {
    ui.open = None;
    if ui.settings.history_retention == retention {
        return;
    }
    if !ui.update(|settings| settings.history_retention = retention) {
        return;
    }
    ui.history.reload();
}

/// Clear all history: the first call asks, the second clears (General ›
/// History's button and its confirmation).
pub(super) fn clear(ui: &mut Ui) {
    ui.history.delete_armed = None;
    if !ui.history.clear_armed {
        ui.history.clear_armed = true;
        return;
    }
    ui.history.clear_armed = false;
    if let Some(store) = &ui.history.store {
        if let Err(error) = store.clear() {
            ui.history.error = Some(error.to_string());
        }
        ui.history.reload();
    } else {
        ui.history.entries.clear();
        ui.history.selected = None;
        ui.history.selection.clear();
    }
}

fn delete(ui: &mut Ui, id: u64) {
    ui.history.delete_armed = None;
    if let Some(store) = &ui.history.store {
        if let Err(error) = store.delete(id) {
            ui.history.error = Some(error.to_string());
        }
        ui.history.reload();
    } else {
        ui.history.entries.retain(|entry| entry.id != id);
        ui.history.selected = None;
        ui.history.selection.clear();
    }
}

/// Polls History while it shows.
pub(super) fn poll(ui: &mut Ui) -> bool {
    let visible =
        ui.pane == Pane::History && ui.window.as_ref().is_none_or(rune::AppHandle::is_visible);
    let mut changed = rewrite::poll(ui);
    changed |= ui.history.poll(visible);
    changed |= fix::leave(ui);
    changed
}

/// The header's actions and the list + detail body.
pub(super) fn pane(ui: &Ui, p: Paint) -> (Vec<El>, El) {
    unified::view(ui, p)
}

/// What Clear all is called: its row's title, and the button that confirms
/// it. With annotations in the list too, it says it clears only dictations.
pub(super) fn clear_label() -> &'static str {
    tr("Clear dictation history")
}

/// History links to its single retention control, including when it is off.
fn header_actions(ui: &Ui, p: Paint) -> Vec<El> {
    let mut actions = Vec::new();
    if ui.history.words {
        actions.extend(fix::words_action(ui, p));
    }
    actions.push(
        button(
            p,
            "history-settings",
            tr("Retention"),
            ButtonKind::Secondary,
            |ui: &mut Ui, tx| {
                ui.select_pane(Pane::General, tx);
                tx.scroll_into_view("history-retention-row");
                tx.focus("history-retention-row", true);
            },
        )
        .label(tr("History retention"))
        .help(tr("History retention")),
    );
    actions
}

/// What a dictation's row offers under the pointer.
fn row_actions(ui: &Ui, p: Paint, id: u64) -> Vec<El> {
    vec![copy_action(ui, p, id, true)]
}

/// Copy as an icon: a row's hover action, or the card's.
fn copy_action(ui: &Ui, p: Paint, id: u64, in_row: bool) -> El {
    let glyph = if ui.history.copied == Some(id) {
        p.k.glyph.check_small
    } else {
        ld::COPY_ICON
    };
    let press = move |ui: &mut Ui, tx: &mut Tx| {
        // A sentence being written again is copied once it is.
        if rewrite::pending(ui, id) {
            return;
        }
        if let Some(entry) = ui.history.entry(id) {
            tx.copy(entry.final_text.clone());
            ui.history.copied = Some(id);
            ui.history.error = None;
        }
    };
    if in_row {
        ld::row_action(p, "row-copy", glyph, tr("Copy"), press)
    } else {
        ld::ghost_icon(p, "history-copy", glyph, tr("Copy"), press)
    }
    .opacity(rewrite::copy_opacity(ui, id))
}

/// The chosen dictation's card, or the card for several.
fn detail(ui: &Ui, p: Paint, entry: &HistoryEntry) -> El {
    let pane = &ui.history;
    if pane.selection.len() >= 2 {
        return selection::card(ui, p);
    }
    let id = entry.id;
    // One number: from the end of speech to the paste, or the model's own
    // time when the whole wasn't measured.
    let latency = format!(
        "{} ms",
        if entry.total_ms > 0 {
            entry.total_ms
        } else {
            entry.inference_ms
        }
    );
    // The parts behind that number, for whoever rests the pointer on it.
    let mut timings = tr_named(
        "{audio} ms audio · {inference} ms inference",
        &[
            ("audio", &entry.audio_ms.to_string()),
            ("inference", &entry.inference_ms.to_string()),
        ],
    );
    if entry.total_ms > 0 {
        timings.push_str(&format!(
            " · {}",
            tr_fill("{} ms total", &entry.total_ms.to_string())
        ));
    }
    let mut facts = Vec::new();
    if let Some(application) = &entry.application {
        facts.push((tr("Application"), application.clone(), None));
    }
    if let Some(processing) = &entry.processing {
        let mut summary = format!("{} · {} ms", processing.profile, processing.latency_ms);
        if let Some(fallback) = &processing.fallback {
            summary.push_str(&format!(" · {}", tr_fill("fell back: {}", fallback)));
        }
        facts.push((tr("Processing"), summary, None));
    }
    if let Some(model) = entry.model.clone() {
        facts.push((tr("Speech model"), model, None));
    }
    facts.push((tr("Latency"), latency, Some(timings)));
    let changed = entry.raw_text.trim() != entry.final_text.trim();
    let mut body = col().key("detail-body").gap(20.0);
    if pane.words {
        body = body.children(fix::card(ui, p, id));
    } else {
        body = body.child(
            text(entry.final_text.clone())
                .key("final")
                .font(p.k.ty.body)
                .color(p.text())
                .wrap(),
        );
    }
    if changed && !pane.words {
        body = body.child(
            col()
                .key("raw")
                .gap(6.0)
                .child(section_label(p, "label", tr("Raw transcript")))
                .child(
                    text(entry.raw_text.clone())
                        .key("value")
                        .font(p.k.ty.body)
                        .color(p.muted())
                        .wrap(),
                ),
        );
    }
    body = body.child(ld::facts(p, facts));
    let armed = pane.delete_armed == Some(id);
    let mut actions = Vec::new();
    let confirm = armed.then(|| {
        row()
            .key("delete-confirm")
            .gap(8.0)
            .pt(12.0)
            .child(button(
                p,
                "history-confirm-delete",
                tr("Confirm delete"),
                ButtonKind::Danger,
                move |ui: &mut Ui, _| delete(ui, id),
            ))
            .child(button(
                p,
                "history-cancel-delete",
                tr("Cancel"),
                ButtonKind::Secondary,
                |ui: &mut Ui, tx| {
                    ui.history.cancel_delete(tx);
                },
            ))
    });
    if !armed {
        actions.push(copy_action(ui, p, id, false));
        actions.push(ld::ghost_icon(
            p,
            "history-delete",
            ld::TRASH_ICON,
            tr("Delete…"),
            move |ui: &mut Ui, tx| {
                ui.history.arm_delete(id);
                tx.focus("history-cancel-delete", tx.focus_visible());
            },
        ));
    }
    col()
        .key("history-detail")
        .grow(1.0)
        .shrink()
        .child(ld::card_header(
            ld::card_title(p, tr(entry.kind.label())),
            vec![ld::meta_text(p, &event_age(entry.timestamp_ms))],
            actions,
        ))
        .children(confirm)
        .child(ld::card_scroll(p, "detail-scroll", body))
}
