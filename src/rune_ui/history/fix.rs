//! Enbate7's Fix a word: every word of a dictation can be pressed, in what was
//! written or in what was heard, to say what it should have been and what
//! that word is. It saves to the vocabulary, so it needs no list of
//! spellings to fill in, and puts the word right in this dictation too.

use std::ops::Range;
use std::sync::atomic::AtomicBool;

use rune::{Direction, El, Link, LinkPaint, Span, TextEdit, Tx, col, el, row, text};
use rune_kit::TextInput;

use crate::desktop::i18n::tr;
use crate::dictation::text_replacements::particles::Particles;
use crate::dictation::vocabulary::unfix::WordFix;
use crate::dictation::vocabulary::{self, VocabularyEntry};
#[cfg(enbate7_capture)]
use crate::rune_ui::controls::{
    ButtonKind, METRICS, ModalWidth, Paint, button, modal_panel, modal_sheet, note,
};
use crate::rune_ui::list_detail as ld;
use crate::rune_ui::lists::section_label;
use crate::rune_ui::{Modal, Pane, Ui};

use super::rewrite;

/// How many words of one text can be pressed.
const MAX_WORDS: usize = 1_000;
/// The dictation scrolls past this height in the sheet.
const TEXT_HEIGHT: f32 = 220.0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::rune_ui) enum Side {
    /// The text that was pasted.
    Written,
    /// The transcript before the AI wrote it.
    Heard,
}

/// The open sheet: one dictation, the words picked in it, and the fields.
#[derive(Default)]
pub(in crate::rune_ui) struct Fix {
    id: u64,
    /// The first and last picked word.
    picked: Option<(Side, usize, usize)>,
    to: TextEdit,
    note: TextEdit,
    /// What the fields were filled with for a word that is already saved, so
    /// picking another replaces that but never what was typed.
    filled: (String, String),
    /// The picked words are themselves a saved word.
    saved: bool,
    error: Option<String>,
}

/// The latest fix, for the line under what it was made in.
pub(in crate::rune_ui) struct Fixed {
    id: u64,
    term: String,
    /// The text says `term` now, or said it before.
    here: bool,
    /// What puts it back, while its dictation is open.
    undo: Option<Undo>,
}

/// A dictation and the saved words from before a fix.
struct Undo {
    /// The transcript the fix left, as the entry has it until another fix.
    raw: String,
    /// The English from before, when the fix changed neither text: the entry
    /// kept no version, and the sentence may still be written again.
    written: Option<String>,
    words: Option<WordFix>,
    /// The sentence was already being written again, for an earlier fix, and
    /// this one stopped that.
    rewriting: bool,
}

/// Where each word is, without the punctuation around it.
fn words(body: &str) -> Vec<Range<usize>> {
    const EDGE: &[char] = &[
        '.', ',', ';', ':', '!', '?', '(', ')', '[', ']', '{', '}', '<', '>', '"', '\'', '`', '*',
        '“', '”', '‘', '’', '«', '»', '…', '—', '–', '-', '،', '؛', '؟',
    ];
    body.split_whitespace()
        .filter_map(|part| {
            let word = part.trim_matches(EDGE);
            let start = word.as_ptr() as usize - body.as_ptr() as usize;
            (!word.is_empty()).then(|| start..start + word.len())
        })
        .take(MAX_WORDS)
        .collect()
}

fn phrase(body: &str, first: usize, last: usize) -> Option<String> {
    let words = words(body);
    Some(vocabulary::clean(
        &body[words.get(first)?.start..words.get(last)?.end],
    ))
}

/// `heard` as the Words tab can keep it: a comma there parts two spellings,
/// and would make each half of this one change on its own.
fn spelling(heard: &str) -> String {
    vocabulary::clean(&heard.replace(',', " "))
}

/// `body` with every occurrence of `from` as whole words written as `to`. An
/// Arabic particle on the word stays, as it does in the next dictation. `from`
/// is counted in the words of `body`, which leave out a mark standing alone.
fn replaced(body: &str, from: &str, to: &str) -> String {
    let count = words(from).len().max(1);
    let words = words(body);
    let particles = Particles::new([(0, from)]);
    let (mut out, mut at, mut index) = (String::new(), 0, 0);
    while index + count <= words.len() {
        let range = words[index].start..words[index + count - 1].end;
        let heard = vocabulary::clean(&body[range.clone()]);
        let fixed = if vocabulary::same(&heard, from) {
            Some(to.to_owned())
        } else {
            particles.corrected(&heard, to)
        };
        if let Some(fixed) = fixed {
            out.push_str(&body[at..range.start]);
            out.push_str(&fixed);
            at = range.end;
            index += count;
        } else {
            index += 1;
        }
    }
    out + &body[at..]
}

/// The dictation or annotation a word is fixed in.
pub(super) struct Subject<'a> {
    id: u64,
    written: &'a str,
    heard: &'a str,
}

impl<'a> Subject<'a> {
    pub(super) fn find(ui: &'a Ui, id: u64) -> Option<Self> {
        if let Some(entry) = ui.history.entry(id) {
            return Some(Self {
                id,
                written: &entry.final_text,
                heard: &entry.raw_text,
            });
        }
        let annotation = ui.captures.annotation(id)?;
        Some(Self {
            id,
            written: &annotation.words,
            heard: annotation.heard.as_deref().unwrap_or(&annotation.words),
        })
    }

    fn text(&self, side: Side) -> &'a str {
        match side {
            Side::Written => self.written,
            Side::Heard => self.heard,
        }
    }

    /// Whether what was heard says something else.
    pub(super) fn rewritten(&self) -> bool {
        self.written.trim() != self.heard.trim()
    }
}

/// Opens the sheet for dictation or annotation `id` on the word pressed.
pub(in crate::rune_ui) fn open(ui: &mut Ui, id: u64, side: Side, index: usize) {
    if Subject::find(ui, id).is_none() {
        return;
    }
    ui.open_modal(Modal::FixWord);
    // Closing the sheet without saving leaves the last fix its Undo.
    ui.history.fixed.take_if(|fixed| fixed.id != id);
    ui.history.fix = Some(Fix {
        id,
        ..Fix::default()
    });
    pick(ui, side, index);
}

pub(in crate::rune_ui) fn close(ui: &mut Ui) {
    ui.close_modal_if(Modal::FixWord);
}

pub(in crate::rune_ui) fn on_close(ui: &mut Ui) {
    ui.history.fix = None;
}

/// Picks a word. One beside the picked words joins them, for a name heard as
/// two; any other word starts over.
fn pick(ui: &mut Ui, side: Side, index: usize) {
    let Some(fix) = &ui.history.fix else { return };
    let picked = match fix.picked {
        Some((from, first, last)) if from == side && index + 1 == first => (side, index, last),
        Some((from, first, last)) if from == side && index == last + 1 => (side, first, index),
        _ => (side, index, index),
    };
    let known = Subject::find(ui, fix.id)
        .and_then(|subject| phrase(subject.text(side), picked.1, picked.2))
        .and_then(|heard| {
            vocabulary::known(&ui.settings.vocabulary, &heard)
                .map(|word| (word.clone(), vocabulary::same(&word.term, &heard)))
        });
    let Some(fix) = &mut ui.history.fix else {
        return;
    };
    fix.picked = Some(picked);
    fix.error = None;
    fix.saved = known.as_ref().is_some_and(|(_, itself)| *itself);
    if fix.to.text == fix.filled.0 && fix.note.text == fix.filled.1 {
        fix.filled = known
            .map(|(word, _)| (word.term, word.note))
            .unwrap_or_default();
        fix.to = TextEdit::new(fix.filled.0.clone());
        fix.note = TextEdit::new(fix.filled.1.clone());
    }
    fix.note.focused = false;
    fix.to.focused = true;
}

/// The picked words and what they should be, once both are there.
fn ready(ui: &Ui) -> Option<(u64, Side, String, String)> {
    let fix = ui.history.fix.as_ref()?;
    let (side, first, last) = fix.picked?;
    let heard = phrase(Subject::find(ui, fix.id)?.text(side), first, last)?;
    let term = vocabulary::clean(&fix.to.text);
    (!term.is_empty()).then_some((fix.id, side, heard, term))
}

fn save(ui: &mut Ui) {
    let Some((id, side, heard, term)) = ready(ui) else {
        return;
    };
    let note = ui
        .history
        .fix
        .as_ref()
        .map(|fix| fix.note.text.clone())
        .unwrap_or_default();
    let mut list: Vec<VocabularyEntry> = ui.drafted().vocabulary;
    let before = list.clone();
    let saved = vocabulary::fix(&mut list, &spelling(&heard), &term, &note).and_then(|()| {
        ui.update(|settings| settings.vocabulary = list)
            .then_some(())
            .ok_or_else(|| ui.error.clone().unwrap_or_default())
    });
    if let Err(error) = saved {
        if let Some(fix) = &mut ui.history.fix {
            fix.error = Some(error);
        }
        return;
    }
    // The Saved words sheet edits its own copy, which would undo this.
    ui.vocabulary.reload(&ui.settings.vocabulary);
    let words = WordFix::new(before, ui.settings.vocabulary.clone());
    let rewriting = rewrite::pending(ui, id);
    let was = ui.history.entry(id).map(|entry| entry.final_text.clone());
    let changed = apply(ui, id, side, &heard, &term);
    let undo = was
        .filter(|_| changed || words.is_some() || rewrite::pending(ui, id))
        .zip(ui.history.entry(id))
        .map(|(written, entry)| Undo {
            raw: entry.raw_text.clone(),
            written: (!changed).then_some(written),
            words,
            rewriting,
        });
    ui.history.fixed = Some(Fixed {
        id,
        here: changed || heard == term,
        term,
        undo,
    });
    close(ui);
}

/// Takes the latest fix back: the dictation says what it did before it, and
/// the saved words lose what it added.
fn undo(ui: &mut Ui) {
    let Some(mut fixed) = ui.history.fixed.take() else {
        return;
    };
    let id = fixed.id;
    let Some(undo) = fixed.undo.take() else {
        return;
    };
    if let Some(words) = &undo.words {
        let mut list = ui.drafted().vocabulary;
        words.take_back(&mut list);
        if !ui.update(|settings| settings.vocabulary = list) {
            ui.history.error = ui.error.clone();
            fixed.undo = Some(undo);
            ui.history.fixed = Some(fixed);
            return;
        }
        ui.vocabulary.reload(&ui.settings.vocabulary);
    }
    // First, so that a sentence written for the fix can't land after this.
    rewrite::stop(ui, id);
    if let Some(store) = &ui.history.store {
        let done = match &undo.written {
            Some(written) => store.rewrite_text(id, &undo.raw, written, &AtomicBool::new(false)),
            None => store.undo_fix(id, &undo.raw),
        };
        if let Err(error) = done {
            ui.history.error = Some(error.to_string());
        }
    } else if let Some(entry) = ui.history.entries.iter_mut().find(|entry| entry.id == id) {
        match undo.written {
            Some(written) => entry.final_text = written,
            None => {
                entry.undo_fix(&undo.raw);
            }
        }
    }
    ui.history.copied = None;
    if undo.rewriting {
        rewrite::start(ui, id);
    }
    rewrite::keep_open(ui, id, undo.rewriting);
}

/// Undo goes once its dictation is left. Returns whether it just did.
pub(super) fn leave(ui: &mut Ui) -> bool {
    let open = ui
        .history
        .selected
        .filter(|_| ui.pane == Pane::History && !ui.labs_open && ui.history.selection.len() < 2);
    ui.history
        .fixed
        .as_mut()
        .filter(|fixed| open != Some(fixed.id))
        .is_some_and(|fixed| fixed.undo.take().is_some())
}

/// Puts the word right in the dictation or annotation it was picked from, on
/// both sides where the word is there. A word that only what was heard has, as
/// Arabic under English, has the sentence written again from it. Returns
/// whether either text changed.
fn apply(ui: &mut Ui, id: u64, side: Side, heard: &str, term: &str) -> bool {
    let fix = |body: &str| replaced(body, heard, term);
    let Some(subject) = Subject::find(ui, id) else {
        return false;
    };
    let same = !subject.rewritten();
    let written = same || side == Side::Written || fix(subject.written) != subject.written;
    let in_heard = same || side == Side::Heard;
    let again = !written || rewrite::pending(ui, id);
    let changed;
    if let Some(entry) = ui.history.entry(id) {
        let raw = if in_heard {
            fix(&entry.raw_text)
        } else {
            entry.raw_text.clone()
        };
        let body = if written {
            fix(&entry.final_text)
        } else {
            entry.final_text.clone()
        };
        if let Some(store) = &ui.history.store {
            changed = match store.fix_text(id, &raw, &body) {
                Ok(changed) => changed,
                Err(error) => {
                    ui.history.error = Some(error.to_string());
                    return false;
                }
            };
        } else {
            let mut entries = ui.history.entries.iter_mut();
            changed = entries
                .find(|entry| entry.id == id)
                .is_some_and(|entry| entry.fix(&raw, &body, crate::history::now_ms()));
        }
        ui.history.copied = None;
    } else {
        #[cfg(enbate7_capture)]
        {
            changed = (in_heard && fix(subject.heard) != subject.heard)
                || (written && fix(subject.written) != subject.written);
            let mut done = Ok(());
            if in_heard && !same {
                done = ui.captures.fix_heard(id, fix);
            }
            if written {
                done = done.and_then(|()| ui.captures.fix_annotation(id, fix));
            }
            if let Err(error) = done {
                ui.history.error = Some(format!("{error:#}"));
                return false;
            }
            super::unified::reread(ui);
        }
        #[cfg(not(enbate7_capture))]
        {
            changed = false;
        }
    }
    if again {
        rewrite::start(ui, id);
    } else {
        rewrite::stop(ui, id);
    }
    rewrite::keep_open(ui, id, again);
    changed
}

/// A dictation's or annotation's text with each word pressable. In the card
/// the words are no Tab stops: a long text would take a hundred of them.
pub(super) fn pressable(ui: &Ui, p: Paint, subject: &Subject, side: Side, in_sheet: bool) -> El {
    let body = subject.text(side);
    let id = subject.id;
    let words = words(body);
    let picked = ui
        .history
        .fix
        .as_ref()
        .filter(|_| in_sheet)
        .and_then(|fix| fix.picked)
        .filter(|(from, ..)| *from == side)
        .and_then(|(_, first, last)| Some(words.get(first)?.start..words.get(last)?.end));
    let look = link_look(p);
    let mut words_el = text(body.to_owned())
        .font(p.k.ty.body)
        .color(match side {
            Side::Written => p.text(),
            Side::Heard => p.muted(),
        })
        .dir(Direction::Auto)
        .wrap();
    if !in_sheet {
        words_el = words_el.focusable(false);
    }
    if let Some(range) = picked {
        words_el = words_el.spans(vec![
            Span::new(range.start, range.end)
                .color(p.accent())
                .underline(p.accent()),
        ]);
    }
    for (index, range) in words.into_iter().enumerate() {
        words_el = words_el.link(
            Link::new(range, index.to_string())
                .role("button")
                .hover(look),
        );
    }
    words_el.on_link(move |ui: &mut Ui, index: &str, _: &mut Tx| {
        let Ok(index) = index.parse() else { return };
        if in_sheet {
            pick(ui, side, index);
        } else {
            open(ui, id, side, index);
        }
    })
}

/// A card's words to press, and what was heard under them when it differs.
pub(super) fn card(ui: &Ui, p: Paint, id: u64) -> Vec<El> {
    let Some(subject) = Subject::find(ui, id) else {
        return Vec::new();
    };
    let written = col()
        .key("fixable")
        .gap(8.0)
        .child(pressable(ui, p, &subject, Side::Written, false).key("final"))
        .child(hint(ui, p, id));
    let heard = subject.rewritten().then(|| {
        col()
            .key("raw")
            .gap(6.0)
            .child(section_label(p, "label", tr("Raw transcript")))
            .child(pressable(ui, p, &subject, Side::Heard, false).key("value"))
    });
    std::iter::once(written).chain(heard).collect()
}

/// How to fix a word, then that it was saved, and when that is all it did.
fn said(ui: &Ui, id: u64) -> String {
    match &ui.history.fixed {
        Some(fixed) if fixed.id == id && fixed.here => {
            format!("Saved “{}”. You can find it in Words.", fixed.term)
        }
        Some(fixed) if fixed.id == id => {
            format!(
                "Saved “{}” in Words, but this text didn't change.",
                fixed.term
            )
        }
        _ => "Wrong word? Press it to fix it.".to_owned(),
    }
}

/// The line under a dictation: [`said`], or how writing it again goes.
pub(super) fn hint(ui: &Ui, p: Paint, id: u64) -> El {
    if let Some(progress) = rewrite::hint(ui, p, id) {
        return progress.key("fix-hint");
    }
    let line = said(ui, id);
    beside_undo(ui, p, id, ld::meta_text(p, &line)).key("fix-hint")
}

/// `line` with Undo after it while the fix it speaks of can be taken back.
pub(super) fn beside_undo(ui: &Ui, p: Paint, id: u64, line: El) -> El {
    let fixed = ui.history.fixed.as_ref();
    if !fixed.is_some_and(|fixed| fixed.id == id && fixed.undo.is_some()) {
        return line;
    }
    let label = tr("Undo");
    let link = text(label.to_owned())
        .key("fix-undo")
        .font(p.description())
        .color(p.accent())
        .link(
            Link::new(0..label.len(), "undo")
                .role("button")
                .hover(link_look(p)),
        )
        .on_link(|ui: &mut Ui, _: &str, tx: &mut Tx| {
            undo(ui);
            // The link is gone, and a keyboard would start over at the top.
            if tx.focus_visible() {
                tx.focus("history-copy", true);
            }
        });
    row().gap(8.0).center_y().child(line.shrink()).child(link)
}

/// A word or Undo under the pointer, or with the keyboard on it.
fn link_look(p: Paint) -> LinkPaint {
    LinkPaint::default().bg(p.k.c.pressed).underline(p.accent())
}

/// The header's word action: Add word in the Words tab. A build without the
/// tabs opens the Saved words sheet instead.
pub(super) fn words_action(ui: &Ui, p: Paint) -> Option<El> {
    #[cfg(enbate7_capture)]
    if ui.history.unified.enabled {
        return super::unified::shows_words(ui).then(|| super::words::add(ui, p));
    }
    let _ = ui;
    Some(button(
        p,
        "history-words",
        "Saved words",
        ButtonKind::Secondary,
        |ui: &mut Ui, _| crate::rune_ui::vocabulary::open(ui),
    ))
}

pub(in crate::rune_ui) fn modal(ui: &Ui, p: Paint) -> Option<[El; 2]> {
    let fix = ui.history.fix.as_ref()?;
    let subject = Subject::find(ui, fix.id)?;
    let side = |key: &'static str, label: &str, side| {
        col()
            .key(key)
            .gap(6.0)
            .child(section_label(p, "label", label))
            .child(pressable(ui, p, &subject, side, true).key("words"))
    };
    let mut texts = col()
        .key("fix-texts")
        .px(METRICS.row_px)
        .gap(16.0)
        .child(side("fix-written", "What was written", Side::Written));
    if subject.rewritten() {
        texts = texts.child(side("fix-heard", "What Enbate7 heard", Side::Heard));
    }
    let picked = fix
        .picked
        .and_then(|(side, first, last)| phrase(subject.text(side), first, last));
    let help = match &picked {
        None => "Press the word that came out wrong".to_owned(),
        Some(_) if fix.saved => "You saved this word before. Saving changes it.".to_owned(),
        Some(heard) => {
            format!("Fixing “{heard}”. Press the word next to it to add it too.")
        }
    };
    let field = |key: &'static str, label: &str, input: El| {
        col()
            .key(key)
            .px(METRICS.row_px)
            .gap(6.0)
            .child(section_label(p, "label", label))
            .child(input)
    };
    let mut body = vec![
        note("fix-help", &help, p.muted()).py(0.0),
        col()
            .key("fix-text")
            .max_h(TEXT_HEIGHT)
            .shrink()
            .min_h(0.0)
            .child(ld::fit_scroll_body(p.k, "fix-scroll", texts)),
        field(
            "fix-to-field",
            "It should be",
            TextInput::new(&fix.to)
                .label("It should be")
                .placeholder("The right word")
                .width(None)
                .on_edit(|ui: &mut Ui| field_of(ui, false))
                .on_submit(|ui: &mut Ui, _| save(ui))
                .build(p.k)
                .key("fix-to"),
        ),
        field(
            "fix-note-field",
            "Note (optional)",
            TextInput::new(&fix.note)
                .label("Note")
                .placeholder("What it is, like a person or an app")
                .width(None)
                .on_edit(|ui: &mut Ui| field_of(ui, true))
                .on_submit(|ui: &mut Ui, _| save(ui))
                .build(p.k)
                .key("fix-note"),
        )
        .child(
            text(
                "With a note, it changes only where the sentence fits the note. Without one, it always changes.",
            )
            .key("about")
            .font(p.description())
            .color(p.muted())
            .wrap(),
        ),
    ];
    if let Some(error) = &fix.error {
        body.push(note("fix-error", error, p.danger()));
    }
    let can_save = ready(ui).is_some();
    let mut save_button = button(
        p,
        "fix-save",
        tr("Save"),
        ButtonKind::Primary,
        |ui: &mut Ui, _| save(ui),
    );
    if !can_save {
        save_button = save_button.disabled(true).opacity(0.45);
    }
    let footer = vec![
        el().key("spacer").grow(1.0),
        button(
            p,
            "fix-cancel",
            tr("Cancel"),
            ButtonKind::Secondary,
            |ui: &mut Ui, _| close(ui),
        ),
        save_button,
    ];
    let panel = modal_panel(
        p,
        "fix-word",
        "Fix a word",
        ModalWidth::Medium,
        body,
        footer,
    );
    Some(modal_sheet(p, "fix-word", panel, close))
}

/// The sheet's field; once it is gone, a late edit lands in one never read.
fn field_of(ui: &mut Ui, note: bool) -> &mut TextEdit {
    let fix = ui.history.fix.get_or_insert_with(Fix::default);
    if note { &mut fix.note } else { &mut fix.to }
}

/// A dictation in both languages, with words fixed before it.
pub(in crate::rune_ui) fn fixture(ui: &mut Ui) {
    ui.history.words = true;
    #[cfg(enbate7_capture)]
    {
        ui.history.unified.enabled = true;
        // Never the person's own annotations.
        ui.captures = crate::rune_ui::captures::CapturesPane::fixture();
        for annotation in &mut ui.captures.entries {
            annotation.words = "This button is too big, make it smaller in Excel.".into();
            annotation.heard = Some("الزرار ده كبير أوي، صغره في فيجما".into());
        }
    }
    if let Some(entry) = ui.history.entries.iter_mut().find(|entry| entry.id == 2) {
        entry.raw_text = "عايز أجرب فيجما النهارده وبعدين أبعت الـ report لكريم".into();
        entry.final_text = "I want to try Excel today, then send the report to Karim.".into();
    }
    ui.settings.vocabulary = vec![
        VocabularyEntry {
            term: "OpenCode".into(),
            sounds_like: vec!["open code".into()],
            note: "an AI coding app".into(),
        },
        VocabularyEntry {
            term: "Karim".into(),
            sounds_like: vec!["Kareem".into()],
            note: String::new(),
        },
    ];
    ui.vocabulary.reload(&ui.settings.vocabulary);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_leave_out_the_punctuation_around_them() {
        let read = |body: &str| -> Vec<String> {
            words(body)
                .into_iter()
                .map(|w| body[w].to_owned())
                .collect()
        };
        assert_eq!(
            read("Open “Excel”, don't — run feature/login-page."),
            ["Open", "Excel", "don't", "run", "feature/login-page"]
        );
        assert_eq!(read("ليه، فيجما؟"), ["ليه", "فيجما"]);
        assert!(read(" … ").is_empty());
        assert_eq!(
            phrase("send it, to  Star Cell.", 3, 4).unwrap(),
            "Star Cell"
        );
        assert_eq!(phrase("one", 0, 1), None);
    }

    #[test]
    fn a_fix_changes_whole_words_only() {
        assert_eq!(
            replaced("Excel, excel! Excellent (EXCEL)", "excel", "Figma"),
            "Figma, Figma! Excellent (Figma)"
        );
        assert_eq!(
            replaced("open star cell and star", "star cell", "Figma"),
            "open Figma and star"
        );
        assert_eq!(replaced("nothing", "excel", "x"), "nothing");
        // A mark standing alone is no word, in the text or in what was picked.
        let body = "send Star - Cell and Star Cell";
        assert_eq!(phrase(body, 1, 2).unwrap(), "Star - Cell");
        assert_eq!(
            replaced(body, "Star - Cell", "Figma"),
            "send Figma and Star Cell"
        );
    }

    #[test]
    fn a_fix_changes_the_word_behind_a_particle_too() {
        assert_eq!(
            replaced("كلم كريم، وابعت لكريم وكريمة", "كريم", "Karim"),
            "كلم Karim، وابعت لـ Karim وكريمة"
        );
        assert_eq!(
            replaced("الأهلي وللأهلي فريق", "اهلي", "أهلى"),
            "الأهلى وللأهلى فريق"
        );
        assert_eq!(
            replaced("في (الكول سنتر) هنا", "كول سنتر", "call center"),
            "في (الـ call center) هنا"
        );
    }

    /// An annotation whose files are gone can't be changed. The word is saved
    /// all the same, and that is all the line may say.
    #[cfg(enbate7_capture)]
    #[test]
    fn a_fix_that_changed_no_text_does_not_say_it_did() {
        let settings = crate::app_settings::AppSettings::default();
        let mut ui = Ui::with(settings, crate::rune_ui::Service::Fixture(Vec::new()));
        fixture(&mut ui);
        let mut save_as = |files: bool, term: &str| {
            ui.captures.fixture = !files;
            open(&mut ui, 4, Side::Written, 9);
            ui.history.fix.as_mut().unwrap().to = TextEdit::new(term);
            save(&mut ui);
            (
                said(&ui, 4),
                ui.captures.annotation(4).unwrap().words.clone(),
            )
        };
        let before = "This button is too big, make it smaller in Excel.";
        let (line, words) = save_as(true, "Figma");
        assert_eq!(line, "Saved “Figma” in Words, but this text didn't change.");
        assert_eq!(words, before);
        // A note added to a word that is right has nothing to change.
        let (line, _) = save_as(false, "Excel");
        assert_eq!(line, "Saved “Excel”. You can find it in Words.");
        let (line, words) = save_as(false, "Figma");
        assert_eq!(line, "Saved “Figma”. You can find it in Words.");
        assert_eq!(words, before.replace("Excel", "Figma"));
    }
}
