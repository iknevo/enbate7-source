//! Vocabulary: a sheet from General's Vocabulary row with one row per term
//! ("Spell as") and its "sounds like" spellings ("Misheard as"), edited in
//! place and saved when typing pauses, like a mode's corrections. The boost
//! has no control here; it stays a setting
//! (`enbate7 settings set vocabulary_boost`).

use rune::tok::motion::{SETTLE, SETTLE_EXIT};
use rune::{El, SpringPair, TextEdit, Transition, Tx, col, edit_access, el, row, text};
use rune_kit::{ControlSize, TextInput};

use super::controls::{
    ButtonKind, METRICS, MODAL, ModalWidth, Paint, button, modal_panel, modal_sheet, note,
};
use super::lists::remove_button;
use super::{Modal, Ui};
use crate::desktop::i18n::{tr, tr_fill, tr_named};
use crate::dictation::vocabulary::{self, VocabularyEntry};
/// One term row: a regular text field and its padding.
const ROW_HEIGHT: f32 = 36.0;
/// The term list's fades; the bottom one is the gap before the footer at
/// rest.
const FADES: (f32, f32) = (0.0, 6.0);
/// The term rows scroll past eight whole rows, so a list scrolled to its
/// end shows no sliver of a row above.
const ROWS_HEIGHT: f32 = 8.0 * ROW_HEIGHT + FADES.0 + FADES.1;
/// Room beside the rows inside the list's clip, so the fields' borders
/// aren't cut at its left.
const SIDE_ROOM: f32 = 2.0;
const TERM_WIDTH: f32 = 200.0;
/// From the column labels to the first row; with the row's own padding,
/// the labels sit `METRICS.label_gap` above the first field.
const LABEL_GAP: f32 = 4.0;

/// One term row: its term and "sounds like" fields, and an identity that
/// stays with the row as rows before it are removed, so a callback built
/// for a removed row never reaches another one.
struct TermRow {
    id: u64,
    term: TextEdit,
    sounds_like: TextEdit,
    /// What the word is; its field shows in Enbate7's Saved words.
    note: TextEdit,
}

impl TermRow {
    /// Nothing was typed that could be saved, so leaving drops the row.
    fn blank(&self) -> bool {
        self.term.text.trim().is_empty() && self.sounds_like.text.trim().is_empty()
    }
}

/// One of a row's three fields.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Field {
    Term,
    Heard,
    Note,
}

/// A row as History's Words tab lists it.
pub(super) struct SavedWord<'a> {
    pub(super) id: u64,
    pub(super) term: &'a str,
    pub(super) heard: &'a str,
    pub(super) note: &'a str,
}

struct CachedProjection {
    inputs: Vec<(String, String, String)>,
    entries: Vec<VocabularyEntry>,
    clamped: bool,
}

/// The term rows.
#[derive(Default)]
pub(super) struct VocabularyEditor {
    rows: Vec<TermRow>,
    next_id: u64,
    pub(super) drafts_dirty: bool,
    cache: std::cell::RefCell<Option<CachedProjection>>,
    /// What an edit for a row that is gone lands in; never saved.
    detached: TextEdit,
    /// The row Add term made last while the sheet is open: only it arrives
    /// with motion, so opening the sheet never animates its rows.
    added: Option<u64>,
}

impl VocabularyEditor {
    pub(super) fn new(entries: &[VocabularyEntry]) -> Self {
        let mut editor = Self::default();
        editor.reload(entries);
        editor
    }

    /// Replaces the rows with `entries`, keeping the sheet open or shut.
    pub(super) fn reload(&mut self, entries: &[VocabularyEntry]) {
        self.rows.clear();
        self.added = None;
        for entry in entries {
            let id = self.next_id;
            self.next_id += 1;
            self.rows.push(TermRow {
                id,
                term: TextEdit::new(entry.term.clone()),
                sounds_like: TextEdit::new(entry.sounds_like.join(", ")),
                note: TextEdit::new(entry.note.clone()),
            });
        }
        self.drafts_dirty = false;
        *self.cache.borrow_mut() = None;
    }

    pub(super) fn committed(&mut self) {
        self.drafts_dirty = false;
    }

    /// Adds a row at the end and returns its identity.
    pub(super) fn push(&mut self, term: TextEdit, sounds_like: TextEdit) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        if !term.text.trim().is_empty() || !sounds_like.text.trim().is_empty() {
            self.drafts_dirty = true;
        }
        self.rows.push(TermRow {
            id,
            term,
            sounds_like,
            note: TextEdit::default(),
        });
        id
    }

    /// The term (or, with `sounds_like`, the spellings) field of row `id`.
    /// A row already removed gets a detached field instead, so a late edit
    /// or focus change for it touches nothing that is saved.
    fn field(&mut self, id: u64, sounds_like: bool) -> &mut TextEdit {
        match self.rows.iter_mut().find(|row| row.id == id) {
            Some(row) => {
                self.drafts_dirty = true;
                if sounds_like {
                    &mut row.sounds_like
                } else {
                    &mut row.term
                }
            }
            None => {
                self.detached = TextEdit::default();
                &mut self.detached
            }
        }
    }

    pub(super) fn saved_words(&self) -> impl Iterator<Item = SavedWord<'_>> {
        self.rows.iter().map(|row| SavedWord {
            id: row.id,
            term: &row.term.text,
            heard: &row.sounds_like.text,
            note: &row.note.text,
        })
    }

    pub(super) fn value(&self, id: u64, field: Field) -> Option<&TextEdit> {
        let row = self.rows.iter().find(|row| row.id == id)?;
        Some(match field {
            Field::Term => &row.term,
            Field::Heard => &row.sounds_like,
            Field::Note => &row.note,
        })
    }

    pub(super) fn edit(&mut self, id: u64, field: Field) -> &mut TextEdit {
        match field {
            Field::Term => self.field(id, false),
            Field::Heard => self.field(id, true),
            Field::Note => self.note(id),
        }
    }

    /// Row `id`'s note, as [`Self::field`] finds the others.
    fn note(&mut self, id: u64) -> &mut TextEdit {
        self.drafts_dirty = true;
        match self.rows.iter_mut().find(|row| row.id == id) {
            Some(row) => &mut row.note,
            None => {
                self.detached = TextEdit::default();
                &mut self.detached
            }
        }
    }

    #[cfg(all(test, target_os = "linux"))]
    pub(super) fn last_row(&self) -> Option<u64> {
        self.rows.last().map(|row| row.id)
    }

    /// The rows as saved entries: blank terms are left out and repeated
    /// terms merge, as `enbate7 vocabulary add` does.
    pub(super) fn project(&self) -> Vec<VocabularyEntry> {
        self.with_projection(|entries, _| entries.to_vec())
    }

    pub(super) fn matches_saved(&self, saved: &[VocabularyEntry]) -> bool {
        self.with_projection(|entries, _| entries == saved)
    }

    /// Whether the list has every word there is room for.
    pub(super) fn full(&self) -> bool {
        self.rows.iter().filter(|row| !row.blank()).count() >= vocabulary::MAX_ENTRIES
    }

    /// What row `id`'s `field` holds too much of, when saving cuts it or
    /// leaves some out.
    pub(super) fn past_limits(&self, id: u64, field: Field) -> Option<String> {
        let row = self.rows.iter().find(|row| row.id == id)?;
        let term = vocabulary::clean(&row.term.text);
        let long = |text: &str| text.chars().count() > vocabulary::MAX_TERM_CHARS;
        match field {
            Field::Term => long(&term).then(|| limits().to_owned()),
            Field::Heard => {
                let spellings = vocabulary::parse_sounds_like(&row.sounds_like.text);
                let mut kept = std::collections::HashSet::new();
                kept.extend(spellings.iter().map(|spelling| spelling.to_lowercase()));
                kept.remove(&term.to_lowercase());
                (kept.len() > vocabulary::MAX_SOUNDS_LIKE
                    || spellings.iter().any(|spelling| long(spelling)))
                .then(|| limits().to_owned())
            }
            Field::Note => {
                let limit = vocabulary::MAX_NOTE_CHARS;
                (vocabulary::clean(&row.note.text).chars().count() > limit)
                    .then(|| format!("Up to {limit} characters of a note are saved."))
            }
        }
    }

    /// Whether saving cuts or leaves out text that doesn't fit the limits.
    fn clamped(&self) -> bool {
        self.with_projection(|_, clamped| clamped)
    }

    fn with_projection<R>(&self, read: impl FnOnce(&[VocabularyEntry], bool) -> R) -> R {
        let fresh = self.cache.borrow().as_ref().is_some_and(|cached| {
            cached.inputs.len() == self.rows.len()
                && cached
                    .inputs
                    .iter()
                    .zip(&self.rows)
                    .all(|((t, s, n), row)| {
                        *t == row.term.text && *s == row.sounds_like.text && *n == row.note.text
                    })
        });
        if !fresh {
            let (entries, clamped) = self.compute_projection();
            let inputs = self
                .rows
                .iter()
                .map(|row| {
                    (
                        row.term.text.clone(),
                        row.sounds_like.text.clone(),
                        row.note.text.clone(),
                    )
                })
                .collect();
            *self.cache.borrow_mut() = Some(CachedProjection {
                inputs,
                entries,
                clamped,
            });
        }
        let borrow = self.cache.borrow();
        let cached = borrow.as_ref().expect("projection cached");
        read(&cached.entries, cached.clamped)
    }

    fn compute_projection(&self) -> (Vec<VocabularyEntry>, bool) {
        use std::collections::{HashMap, HashSet};
        let mut entries: Vec<VocabularyEntry> = Vec::with_capacity(self.rows.len());
        let mut by_term: HashMap<String, (usize, HashSet<String>)> =
            HashMap::with_capacity(self.rows.len());
        let mut clamped = false;
        for row in &self.rows {
            let mut term = vocabulary::clean(&row.term.text);
            if term.chars().count() > vocabulary::MAX_TERM_CHARS {
                term = vocabulary::clean(
                    &term
                        .chars()
                        .take(vocabulary::MAX_TERM_CHARS)
                        .collect::<String>(),
                );
                clamped = true;
            }
            if term.is_empty() {
                continue;
            }
            let term_lower = term.to_lowercase();
            let index = match by_term.get(&term_lower) {
                Some(&(index, _)) => index,
                None if entries.len() >= vocabulary::MAX_ENTRIES => {
                    clamped = true;
                    continue;
                }
                None => {
                    let index = entries.len();
                    entries.push(VocabularyEntry {
                        term,
                        sounds_like: Vec::new(),
                        note: String::new(),
                    });
                    by_term.insert(term_lower.clone(), (index, HashSet::new()));
                    index
                }
            };
            if entries[index].note.is_empty() {
                let note = vocabulary::clean(&row.note.text);
                clamped |= note.chars().count() > vocabulary::MAX_NOTE_CHARS;
                entries[index].note = note.chars().take(vocabulary::MAX_NOTE_CHARS).collect();
            }
            let (_, seen) = by_term.get_mut(&term_lower).expect("inserted above");
            for spelling in vocabulary::parse_sounds_like(&row.sounds_like.text) {
                if spelling.chars().count() > vocabulary::MAX_TERM_CHARS {
                    clamped = true;
                    continue;
                }
                let lower = spelling.to_lowercase();
                if lower == term_lower || seen.contains(&lower) {
                    continue;
                }
                if entries[index].sounds_like.len() >= vocabulary::MAX_SOUNDS_LIKE {
                    clamped = true;
                    continue;
                }
                seen.insert(lower);
                entries[index].sounds_like.push(spelling);
            }
        }
        (entries, clamped)
    }
}

/// What a word and its spellings have room for, said where there is too much.
fn limits() -> &'static str {
    tr("Up to 16 spellings per term are saved, and 64 characters per term or spelling.")
}

/// What General's Vocabulary row shows: how many terms are saved.
pub(super) fn summary(ui: &Ui) -> String {
    match ui.settings.vocabulary.len() {
        0 => tr("None").to_string(),
        1 => tr("1 term").to_string(),
        count => tr_fill("{} terms", &count.to_string()),
    }
}

/// Why the list doesn't reach transcription, when the selected model takes
/// none (Parakeet and TinyASR bias toward it; Whisper and Qwen3-ASR read it as
/// a prompt).
pub(super) fn unused_note(ui: &Ui) -> Option<String> {
    let model = crate::transcription::models::definition(ui.settings.transcription.model);
    (!model.uses_vocabulary()).then(|| {
        tr_fill(
            "{} doesn't use these terms. Rewriting and search still do.",
            &model.name,
        )
    })
}

/// How many terms the selected model reads, when that is fewer than the
/// list holds: Parakeet's or TinyASR's bias cap, or Whisper's and Qwen3-ASR's
/// prompt budget, as transcription applies them.
fn budget_note(ui: &Ui) -> Option<String> {
    ui.vocabulary.with_projection(|entries, _| {
        let read = crate::transcription::models::definition(ui.settings.transcription.model)
            .vocabulary_terms_read(entries);
        (read < entries.len()).then(|| {
            tr_named(
                "This model reads the first {read} of {total} terms",
                &[
                    ("read", &read.to_string()),
                    ("total", &entries.len().to_string()),
                ],
            )
        })
    })
}

/// Opens the sheet alone, with an empty row to type into when the list is
/// empty.
pub(crate) fn open(ui: &mut Ui) {
    ui.open_modal(Modal::Vocabulary);
    // The field typed in last time keeps its focus flag after the sheet
    // closes, so without this it reopens showing a caret nobody put there.
    blur(ui);
    if ui.vocabulary.rows.is_empty() {
        add_row(ui);
    }
}

/// Saves what was typed, drops rows left blank, and closes the sheet.
pub(super) fn close(ui: &mut Ui) {
    ui.close_modal_if(Modal::Vocabulary);
}

pub(super) fn on_close(ui: &mut Ui) {
    ui.vocabulary.added = None;
    settle(ui);
}

/// Saves what was typed and drops rows left blank.
pub(super) fn settle(ui: &mut Ui) {
    blur(ui);
    ui.flush_drafts();
    ui.vocabulary.rows.retain(|row| !row.blank());
}

/// Shows what was saved of text past the limits, once nobody is typing it and
/// has been told.
pub(super) fn show_saved(ui: &mut Ui) {
    if ui.vocabulary.clamped() && ui.vocabulary.matches_saved(&ui.settings.vocabulary) {
        ui.vocabulary.reload(&ui.settings.vocabulary);
    }
}

pub(super) fn blur(ui: &mut Ui) {
    for row in &mut ui.vocabulary.rows {
        row.term.focused = false;
        row.sounds_like.focused = false;
        row.note.focused = false;
    }
}

pub(super) fn add_row(ui: &mut Ui) -> u64 {
    blur(ui);
    let mut term = TextEdit::default();
    term.focused = true;
    ui.vocabulary.push(term, TextEdit::default())
}

/// Add term: a new focused row at the end, which the list glides down to
/// as the row arrives.
fn add_term(ui: &mut Ui, tx: &mut Tx) {
    ui.vocabulary.added = Some(add_row(ui));
    tx.scroll_to_bottom("term-scroll");
}

fn row_key(id: u64) -> String {
    format!("term{id}")
}

/// A new row rises a few points into place as it fades in; under Reduce
/// Motion only the fade remains. Its removal is the usual fade.
fn arrival() -> Transition {
    Transition::asymmetric(
        Transition::offset(0.0, 8.0).combined(Transition::opacity()),
        Transition::opacity(),
    )
    .springs(SpringPair::new(SETTLE, SETTLE_EXIT))
}

/// Removes row `id`; a second press for a row already gone does nothing.
pub(super) fn remove_row(ui: &mut Ui, id: u64) {
    if let Some(index) = ui.vocabulary.rows.iter().position(|row| row.id == id) {
        ui.vocabulary.rows.remove(index);
        ui.vocabulary.drafts_dirty = true;
        ui.flush_drafts();
    }
}

fn term_row(p: Paint, entry: &TermRow, added: bool, notes: bool) -> El {
    let id = entry.id;
    let term_row = row()
        .key(row_key(id))
        .h(ROW_HEIGHT)
        .gap(8.0)
        .center_y()
        .child(
            TextInput::new(&entry.term)
                .label(term_label(notes))
                .placeholder(tr("e.g. cappuccino"))
                .width(Some(term_width(notes)))
                .on_edit(edit_access(move |ui: &mut Ui| {
                    ui.vocabulary.field(id, false)
                }))
                .build(p.k)
                .key("term")
                .shrink()
                .min_w(120.0),
        )
        .child(
            TextInput::new(&entry.sounds_like)
                .label(heard_label(notes))
                .placeholder(tr("e.g. capuchin, cap a chino"))
                .width(None)
                .on_edit(edit_access(move |ui: &mut Ui| {
                    ui.vocabulary.field(id, true)
                }))
                .build(p.k)
                .key("sounds-like")
                .grow(1.0)
                .shrink(),
        )
        .children(notes.then(|| {
            TextInput::new(&entry.note)
                .label("Note")
                .placeholder("What it is")
                .width(None)
                .on_edit(edit_access(move |ui: &mut Ui| ui.vocabulary.note(id)))
                .build(p.k)
                .key("note")
                .grow(1.0)
                .shrink()
        }))
        .child(remove_button(
            p,
            ControlSize::Regular,
            move |ui: &mut Ui| remove_row(ui, id),
        ));
    if added {
        term_row.transition(arrival())
    } else {
        term_row
    }
}

/// Saved words (Enbate7) says what each column is in plainer words, and makes
/// room for the note.
fn term_label(notes: bool) -> &'static str {
    if notes { "Word" } else { tr("Spell as") }
}

fn heard_label(notes: bool) -> &'static str {
    if notes { "Heard as" } else { tr("Misheard as") }
}

fn term_width(notes: bool) -> f32 {
    if notes { 140.0 } else { TERM_WIDTH }
}

/// The columns' names, over the fields they name. They stay while rows
/// are filled in, when no placeholder is left to say which column is which.
fn column_labels(p: Paint, notes: bool) -> El {
    let label = |key: &str, copy: &str, color| text(copy).key(key).font(p.label()).color(color);
    let labels = row()
        .key("columns")
        .pl(SIDE_ROOM)
        .mb(LABEL_GAP)
        .gap(8.0)
        .child(
            label("term-label", term_label(notes), p.muted())
                .w(term_width(notes))
                .shrink()
                .min_w(120.0),
        );
    if notes {
        // The remove button's place, so each name starts over its field.
        return labels
            .pr(METRICS.row_px + ROW_HEIGHT)
            .child(
                label("sounds-like-label", heard_label(notes), p.muted())
                    .grow(1.0)
                    .w(0.0),
            )
            .child(label("note-label", "Note", p.muted()).grow(1.0).w(0.0));
    }
    labels
        .child(label("sounds-like-label", heard_label(notes), p.muted()))
        .child(label("optional", tr("optional"), p.faint()))
}

pub(super) fn modal(ui: &Ui, p: Paint) -> [El; 2] {
    let notes = ui.history.words;
    let rows = col()
        .key("terms")
        .pl(SIDE_ROOM)
        .pr(METRICS.row_px)
        .children(
            ui.vocabulary
                .rows
                .iter()
                .map(|entry| term_row(p, entry, ui.vocabulary.added == Some(entry.id), notes)),
        );
    let height = ui.vocabulary.rows.len() as f32 * ROW_HEIGHT + FADES.0 + FADES.1;
    // The list reaches the panel's card edge on the right, so its scroll bar
    // sits past the remove buttons instead of over them.
    let terms = col()
        .key("term-column")
        .shrink()
        .min_h(0.0)
        .pl(METRICS.row_px - SIDE_ROOM)
        .child(column_labels(p, notes))
        .child(
            col()
                .key("term-list")
                .h(height.min(ROWS_HEIGHT))
                .shrink()
                .min_h(0.0)
                .child(super::faded_body(p.k, "term-scroll", rows, FADES)),
        );
    let footer = vec![
        button(
            p,
            "add-term",
            if notes { "Add word" } else { tr("Add term") },
            ButtonKind::Secondary,
            add_term,
        ),
        el().key("spacer").grow(1.0),
        button(
            p,
            "close-vocabulary",
            tr("Done"),
            ButtonKind::Secondary,
            |ui: &mut Ui, _| close(ui),
        )
        .default_button(),
    ];
    let mut heading = col()
        .key("heading")
        .px(METRICS.row_px)
        .mt(4.0 - MODAL.gap)
        .gap(4.0)
        .child(
            text(if notes {
                "Words you fixed in History. With a note, a word changes only where the sentence fits it."
            } else {
                tr("Names and words Enbate7 should spell right. Phrases match only when said in full.")
            })
            .key("description")
            .font(p.description())
            .color(p.muted())
            .wrap(),
        );
    let unused = unused_note(ui).or_else(|| budget_note(ui));
    if let Some(unused) = unused {
        heading = heading.child(
            text(unused)
                .key("unused")
                .font(p.description())
                .color(p.muted())
                .wrap(),
        );
    }
    let mut body = vec![heading, terms];
    if ui.vocabulary.clamped() {
        body.push(note("limits", limits(), p.danger()));
    }
    let panel = modal_panel(
        p,
        "vocabulary",
        if notes {
            "Saved words"
        } else {
            tr("Vocabulary")
        },
        ModalWidth::Wide,
        body,
        footer,
    );
    modal_sheet(p, "vocabulary", panel, close)
}

/// A few terms, some with spellings, with the sheet open.
pub(super) fn fixture(ui: &mut Ui, filled: bool) {
    ui.settings.vocabulary = if filled {
        let mut entries = Vec::new();
        for (term, sounds_like) in [
            ("Claude", "clawed"),
            ("OpenCode", "open code"),
            ("Enbate7", ""),
            ("Rune", ""),
            ("cappuccino", "capuchin, cap a chino"),
            ("Scrawl", ""),
            ("Parakeet", ""),
        ] {
            let _ = vocabulary::add(
                &mut entries,
                term,
                &vocabulary::parse_sounds_like(sounds_like),
            );
        }
        entries
    } else {
        Vec::new()
    };
    ui.vocabulary = VocabularyEditor::new(&ui.settings.vocabulary);
    open(ui);
    if let Some(row) = ui.vocabulary.rows.last_mut() {
        row.term.focused = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ui() -> Ui {
        Ui::with(
            crate::app_settings::AppSettings::default(),
            super::super::Service::Fixture(Vec::new()),
        )
    }

    #[test]
    fn the_sheet_starts_empty_lists_with_a_row_and_saves_on_close() {
        let mut ui = ui();
        open(&mut ui);
        assert!(ui.is_modal(Modal::Vocabulary));
        assert_eq!(ui.vocabulary.rows.len(), 1);
        close(&mut ui);
        assert!(!ui.is_modal(Modal::Vocabulary));
        assert!(ui.vocabulary.rows.is_empty());
        assert_eq!(summary(&ui), "None");

        open(&mut ui);
        ui.vocabulary.rows[0].term = TextEdit::new("cappuccino");
        add_row(&mut ui);
        close(&mut ui);
        assert_eq!(ui.vocabulary.rows.len(), 1);
        assert_eq!(ui.settings.vocabulary[0].term, "cappuccino");
        assert_eq!(summary(&ui), "1 term");

        open(&mut ui);
        assert_eq!(ui.vocabulary.rows.len(), 1);
    }

    #[test]
    fn reopening_the_sheet_focuses_no_field() {
        let mut ui = ui();
        open(&mut ui);
        ui.vocabulary.rows[0].term.text = "pure win".into();
        ui.vocabulary.rows[0].sounds_like.focused = true;
        ui.vocabulary.rows[0].term.focused = false;
        close(&mut ui);

        open(&mut ui);
        assert_eq!(ui.vocabulary.rows.len(), 1);
        assert!(!ui.vocabulary.rows[0].term.focused);
        assert!(!ui.vocabulary.rows[0].sounds_like.focused);
    }

    #[test]
    fn rows_project_to_cleaned_merged_entries() {
        let mut editor = VocabularyEditor::new(&[VocabularyEntry {
            term: "cappuccino".into(),
            sounds_like: vec!["capuchin".into(), "cap a chino".into()],
            note: String::new(),
        }]);
        assert_eq!(editor.rows[0].sounds_like.text, "capuchin, cap a chino");
        editor.push(TextEdit::default(), TextEdit::new("ignored"));
        editor.push(
            TextEdit::new(" Cappuccino "),
            TextEdit::new("cap you chino,"),
        );
        editor.push(TextEdit::new("Rune"), TextEdit::new(" roon "));
        assert_eq!(
            editor.project(),
            [
                VocabularyEntry {
                    term: "cappuccino".into(),
                    sounds_like: vec![
                        "capuchin".into(),
                        "cap a chino".into(),
                        "cap you chino".into()
                    ],
                    note: String::new(),
                },
                VocabularyEntry {
                    term: "Rune".into(),
                    sounds_like: vec!["roon".into()],
                    note: String::new(),
                },
            ]
        );
        assert!(!editor.clamped());
    }

    #[test]
    fn rows_past_the_limits_keep_their_term_and_what_fits() {
        let spellings: Vec<String> = (0..17).map(|index| format!("spelling {index}")).collect();
        let mut editor = VocabularyEditor::new(&[]);
        editor.push(
            TextEdit::new("cappuccino"),
            TextEdit::new(format!("{}, {}", spellings.join(", "), "y".repeat(65))),
        );
        editor.push(TextEdit::new("Rune"), TextEdit::new("roon"));
        let entries = editor.project();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].term, "cappuccino");
        assert_eq!(entries[0].sounds_like, spellings[..16]);
        assert_eq!(entries[1].sounds_like, ["roon"]);
        assert!(editor.clamped());
    }

    /// The sheet open on four terms, and their row identities.
    fn four_terms() -> (Ui, Vec<u64>) {
        let mut ui = ui();
        fixture(&mut ui, false);
        ui.vocabulary.rows.clear();
        for term in ["one", "two", "three", "four"] {
            let sounds_like = TextEdit::new(format!("{term} sound"));
            ui.vocabulary.push(TextEdit::new(term), sounds_like);
        }
        let ids = ui.vocabulary.rows.iter().map(|row| row.id).collect();
        (ui, ids)
    }

    fn terms(ui: &Ui) -> Vec<&str> {
        ui.vocabulary
            .rows
            .iter()
            .map(|row| row.term.text.as_str())
            .collect()
    }

    #[test]
    fn removing_a_focused_row_leaves_the_others_and_late_edits_touch_nothing() {
        let (mut ui, ids) = four_terms();
        ui.vocabulary.rows[1].term.focused = true;
        remove_row(&mut ui, ids[1]);
        assert_eq!(terms(&ui), ["one", "three", "four"]);
        // The removed field's queued edit and focus loss arrive afterwards.
        let stale = ui.vocabulary.field(ids[1], false);
        stale.text = "edited".into();
        stale.focused = false;
        let stale = ui.vocabulary.field(ids[1], true);
        stale.text = "edited".into();
        assert_eq!(terms(&ui), ["one", "three", "four"]);
        assert_eq!(ui.vocabulary.rows[1].sounds_like.text, "three sound");
        assert_eq!(
            ui.settings
                .vocabulary
                .iter()
                .map(|entry| entry.term.as_str())
                .collect::<Vec<_>>(),
            ["one", "three", "four"]
        );
    }

    #[test]
    fn removing_the_last_row_then_editing_it_is_harmless() {
        let (mut ui, ids) = four_terms();
        remove_row(&mut ui, ids[3]);
        ui.vocabulary.field(ids[3], false).text = "late".into();
        ui.vocabulary.field(ids[3], true).text = "late".into();
        assert_eq!(terms(&ui), ["one", "two", "three"]);
        remove_row(&mut ui, ids[3]);
        assert_eq!(terms(&ui), ["one", "two", "three"]);
    }

    #[test]
    fn rapid_removals_from_one_frame_remove_only_their_own_rows() {
        let (mut ui, ids) = four_terms();
        // Presses built in one frame, run before the next: the same row
        // twice, then the rows after it.
        remove_row(&mut ui, ids[1]);
        remove_row(&mut ui, ids[1]);
        remove_row(&mut ui, ids[2]);
        remove_row(&mut ui, ids[3]);
        assert_eq!(terms(&ui), ["one"]);
        ui.vocabulary.field(ids[3], false).text = "late".into();
        remove_row(&mut ui, ids[0]);
        assert!(ui.vocabulary.rows.is_empty());
        ui.vocabulary.field(ids[0], true).text = "late".into();
        assert!(ui.vocabulary.project().is_empty());
    }

    #[test]
    fn the_sheet_says_how_many_terms_the_model_reads() {
        use crate::transcription::models::TranscriptionModelId;
        let mut ui = ui();
        let entries: Vec<_> = (0..52)
            .map(|n| VocabularyEntry {
                term: format!("A longer project name {n}"),
                sounds_like: Vec::new(),
                note: String::new(),
            })
            .collect();
        ui.vocabulary = VocabularyEditor::new(&entries);
        ui.settings.transcription.model = TranscriptionModelId::WhisperLargeV3Turbo;
        let read = vocabulary::terms_read(&entries, "whisper");
        assert!(read < entries.len());
        assert_eq!(
            budget_note(&ui).unwrap(),
            format!("This model reads the first {read} of 52 terms")
        );
        ui.settings.transcription.model = TranscriptionModelId::ParakeetV3;
        assert_eq!(budget_note(&ui), None);
        for n in 52..140 {
            ui.vocabulary
                .push(TextEdit::new(format!("Extra {n}")), TextEdit::default());
        }
        assert_eq!(
            budget_note(&ui).unwrap(),
            "This model reads the first 128 of 140 terms"
        );
        ui.settings.transcription.model = TranscriptionModelId::GigaAmV3;
        assert!(unused_note(&ui).is_some());
    }

    #[test]
    fn a_reload_retires_the_old_rows() {
        let (mut ui, ids) = four_terms();
        ui.vocabulary.reload(&[VocabularyEntry {
            term: "Rune".into(),
            sounds_like: vec!["roon".into()],
            note: String::new(),
        }]);
        ui.vocabulary.field(ids[0], false).text = "late".into();
        assert_eq!(terms(&ui), ["Rune"]);
    }

    #[test]
    fn linear_memoized_projection_matches_add_clamped_and_skips_clean_save_drafts() {
        let mut editor = VocabularyEditor::default();
        let long = "x".repeat(vocabulary::MAX_TERM_CHARS + 5);
        let many_spellings = (0..20)
            .map(|i| format!("s{i}"))
            .collect::<Vec<_>>()
            .join(", ");
        let cases = [
            ("OpenCode", "open code, opencode, OPEN CODE"),
            ("opencode", "open coat, open code"),
            ("   ", "ignored"),
            (long.as_str(), "short"),
            ("Many", many_spellings.as_str()),
            ("TooLongSpelling", long.as_str()),
        ];
        let mut expected = Vec::new();
        let mut expected_clamped = false;
        for (term, sounds) in cases {
            editor.push(TextEdit::new(term), TextEdit::new(sounds));
            expected_clamped |= vocabulary::add_clamped(
                &mut expected,
                term,
                &vocabulary::parse_sounds_like(sounds),
            );
        }
        assert_eq!(editor.project(), expected);
        assert_eq!(editor.clamped(), expected_clamped);

        // Reloading 500 terms leaves drafts_dirty false so save_drafts is O(1).
        let mut ui = ui();
        ui.settings.vocabulary = (0..500)
            .map(|i| VocabularyEntry {
                term: format!("Term{i}"),
                sounds_like: vec![format!("sound {i}")],
                note: String::new(),
            })
            .collect();
        ui.vocabulary.reload(&ui.settings.vocabulary);
        assert!(!ui.vocabulary.drafts_dirty);
        assert!(!ui.save_drafts(std::time::Instant::now()));
        assert!(
            ui.vocabulary.cache.borrow().is_none(),
            "idle save_drafts skips vocabulary projection entirely when !drafts_dirty"
        );
    }
}
