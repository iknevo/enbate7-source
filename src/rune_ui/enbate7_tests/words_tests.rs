//! Fix a word, its Undo, and the Words tab, pressed as a person would.

use std::sync::atomic::{AtomicBool, Ordering};

use super::*;
use crate::dictation::vocabulary::{self as saved, VocabularyEntry};
use crate::history::{History, HistoryEntry};
use crate::rune_ui::vocabulary::Field;

fn word(term: &str, heard: &[&str], note: &str) -> VocabularyEntry {
    VocabularyEntry {
        term: term.into(),
        sounds_like: heard.iter().map(|&one| one.into()).collect(),
        note: note.into(),
    }
}

/// Saves `words` as the whole vocabulary, shown by every list of it.
fn with_words(rt: &mut Runtime<Ui>, words: Vec<VocabularyEntry>) {
    rt.update(|ui, _| {
        ui.vocabulary.reload(&words);
        ui.settings.vocabulary = words;
    });
    settle(rt);
}

/// Presses link `link` of the sheet's text on `side`.
fn press_word(rt: &mut Runtime<Ui>, side: &str, link: usize) {
    let suffix = format!("/{side}/words#link-{link}");
    let found = rt
        .elements()
        .into_iter()
        .find(|e| e.path.ends_with(&suffix));
    let [x, y, w, h] = found.unwrap_or_else(|| panic!("no {suffix}")).rect;
    rt.pointer_down(x + w / 2.0, y + h / 2.0);
    rt.pointer_up(x + w / 2.0, y + h / 2.0);
    settle(rt);
}

#[track_caller]
fn says(rt: &Runtime<Ui>, words: &str) {
    let shown = texts(rt);
    assert!(shown.iter().any(|t| t.contains(words)), "{shown:?}");
}

/// Two words around a mark standing alone are fixed as the one phrase they
/// were picked as, here and in the next dictation.
#[test]
fn enbate7_two_words_around_a_mark_are_fixed_together() {
    for (body, want) in [
        ("Open Star - Cell now", "Open Figma now"),
        ("افتح ستار ، سيل دلوقتي", "افتح Figma دلوقتي"),
        ("Open Star , Cell now", "Open Figma now"),
        ("Open Star, Cell now", "Open Figma now"),
    ] {
        let mut rt = runtime("history-words");
        with_words(&mut rt, Vec::new());
        rt.update(|ui, _| {
            let mut entries = ui.history.entries.iter_mut();
            let entry = entries.find(|entry| entry.id == 2).unwrap();
            entry.raw_text = body.into();
            entry.final_text = body.into();
            history::fix::open(ui, 2, history::fix::Side::Written, 1);
        });
        settle(&mut rt);
        press_word(&mut rt, "fix-written", 2);
        typed(&mut rt, "Figma");
        settle(&mut rt);
        tap(&mut rt, "fix-save");
        let mut entries = rt.state.history.entries.iter();
        let entry = entries.find(|entry| entry.id == 2).unwrap();
        assert_eq!(entry.final_text, want);
        assert_eq!(entry.raw_text, want);
        says(&rt, "Saved “Figma”.");
        // The Words tab parts spellings at commas, so none is saved with one.
        let words = &rt.state.settings.vocabulary;
        assert_eq!(&rt.state.vocabulary.project(), words);
        assert_eq!(words[0].sounds_like.len(), 1, "{words:?}");
        let again = if body.contains(',') {
            "Open Star Cell now"
        } else {
            body
        };
        assert_eq!(saved::correct_rewrite(again, words), want);
    }
}

/// The word being edited keeps its card when what is typed no longer matches
/// the search that found it.
#[test]
fn enbate7_a_word_stays_open_while_the_search_no_longer_finds_it() {
    let mut rt = runtime("history-saved-words");
    rt.update(|ui, _| ui.history.search = rune::TextEdit::new("opencode"));
    settle(&mut rt);
    let id = rt.state.history.word.unwrap();
    rt.update(|ui, _| {
        let term = ui.vocabulary.edit(id, Field::Term);
        *term = rune::TextEdit::new("Sig");
        term.focused = true;
    });
    settle(&mut rt);
    assert!(rt.find("word-term").is_some(), "{:?}", texts(&rt));
    typed(&mut rt, "ma");
    settle(&mut rt);
    tap(&mut rt, "history-tab-all");
    assert_eq!(rt.state.settings.vocabulary[0].term, "Sigma");
}

/// With every word there is room for, Add word can't be pressed and says why,
/// so no row shows a word that isn't saved.
#[test]
fn enbate7_a_full_list_of_words_takes_no_more() {
    // Five hundred rows are slow to draw, so a few long frames pass.
    fn wait(rt: &mut Runtime<Ui>) {
        for _ in 0..5 {
            rt.frame(0.2);
        }
    }
    fn press(rt: &mut Runtime<Ui>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no element {key}"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        wait(rt);
    }
    let mut rt = runtime("history-saved-words");
    let words = (0..saved::MAX_ENTRIES).map(|n| word(&format!("Word {n}"), &[], ""));
    let words: Vec<_> = words.collect();
    rt.update(|ui, _| {
        ui.vocabulary.reload(&words);
        ui.settings.vocabulary = words;
    });
    wait(&mut rt);
    says(&rt, "Up to 500 words are saved");
    press(&mut rt, "history-add-word");
    typed(&mut rt, "One too many");
    wait(&mut rt);
    let listed = |rt: &Runtime<Ui>| -> Vec<String> {
        let words = rt.state.vocabulary.saved_words();
        words.map(|word| word.term.to_owned()).collect()
    };
    assert_eq!(listed(&rt).len(), saved::MAX_ENTRIES);
    assert!(listed(&rt).iter().all(|term| term != "One too many"));

    // With one gone there is room again.
    rt.update(|ui, _| {
        let last = ui.vocabulary.saved_words().last().unwrap().id;
        crate::rune_ui::vocabulary::remove_row(ui, last);
    });
    wait(&mut rt);
    assert!(!texts(&rt).iter().any(|t| t.contains("Up to 500")));
    press(&mut rt, "history-add-word");
    typed(&mut rt, "Just enough");
    wait(&mut rt);
    press(&mut rt, "history-tab-all");
    let kept: Vec<_> = rt.state.settings.vocabulary.iter().collect();
    assert_eq!(kept.len(), saved::MAX_ENTRIES);
    assert_eq!(kept.last().unwrap().term, "Just enough");
}

/// What a word has no room for is said beside it, and the tab shows only what
/// was saved once it is left.
#[test]
fn enbate7_a_word_past_its_limits_says_so() {
    let limits = "Up to 16 spellings per term are saved";
    let note_limit = "Up to 200 characters of a note are saved";
    let mut rt = runtime("history-saved-words");
    let id = rt.state.history.word.unwrap();
    let set = |rt: &mut Runtime<Ui>, field: Field, value: String| {
        rt.update(|ui, _| *ui.vocabulary.edit(id, field) = rune::TextEdit::new(value));
        settle(rt);
    };
    let has = |rt: &Runtime<Ui>, copy: &str| texts(rt).iter().any(|t| t.starts_with(copy));
    assert!(!has(&rt, limits) && !has(&rt, note_limit));
    set(&mut rt, Field::Term, "x".repeat(65));
    assert!(has(&rt, limits));
    set(&mut rt, Field::Term, "OpenCode".into());
    assert!(!has(&rt, limits));
    set(&mut rt, Field::Note, "n".repeat(201));
    assert!(has(&rt, note_limit) && !has(&rt, limits));
    let spellings: Vec<_> = (0..17).map(|n| format!("open {n}")).collect();
    set(&mut rt, Field::Heard, spellings.join(", "));
    assert!(has(&rt, limits));

    tap(&mut rt, "history-tab-all");
    tap(&mut rt, "history-tab-words");
    let first = rt.state.vocabulary.saved_words().next().unwrap();
    assert_eq!(first.heard, spellings[..16].join(", "));
    assert_eq!(first.note.len(), 200);
}

/// The card of dictation `id` in `store`, with the AI on.
fn opened(store: &History, id: u64) -> Runtime<Ui> {
    let mut rt = runtime("history-words");
    rt.update(|ui, _| {
        ui.settings
            .dictation_processing
            .default_mode
            .post_processing
            .enabled = true;
        ui.history.store = Some(store.clone());
        ui.history.reload(false);
        ui.history.selected = Some(id);
    });
    settle(&mut rt);
    rt
}

fn fix(rt: &mut Runtime<Ui>, id: u64, side: history::fix::Side, index: usize, term: &str) {
    rt.update(|ui, _| history::fix::open(ui, id, side, index));
    settle(rt);
    typed(rt, term);
    settle(rt);
    tap(rt, "fix-save");
}

const HEARD: &str = "عايز أجرب فيجما النهارده في Chrome";
const WRITTEN: &str = "I want to try Excel today in Chrome.";

/// Undo puts both texts back as they were, keeps no version of the undone one,
/// and takes the word the fix made out of Words.
#[test]
fn enbate7_undo_takes_back_a_fixed_word() {
    let (dir, store) = history_store("undo");
    let id = dictated(&store, HEARD, WRITTEN);
    let mut rt = opened(&store, id);
    let words = rt.state.settings.vocabulary.clone();
    let before: HistoryEntry = store.entry(id).unwrap();
    assert!(rt.find("fix-undo").is_none());

    fix_heard(&mut rt, id, 5, "Safari");
    let fixed = store.entry(id).unwrap();
    assert!(fixed.raw_text.ends_with("Safari"));
    assert_eq!(fixed.final_text, "I want to try Excel today in Safari.");
    assert_eq!(rt.state.settings.vocabulary.len(), words.len() + 1);
    tap(&mut rt, "fix-undo");
    assert_eq!(store.entry(id).unwrap(), before);
    assert_eq!(rt.state.history.entries[0], before, "and where Copy reads");
    assert_eq!(rt.state.settings.vocabulary, words);
    assert_eq!(rt.state.vocabulary.project(), words);
    assert!(rt.find("fix-undo").is_none());
    assert_eq!(rt.state.history.selected, Some(id));
    says(&rt, "Wrong word?");

    // And after the sentence was written again from it.
    rt.state.history.rewriting.writer = Some(figma);
    fix_heard(&mut rt, id, 2, "Figma");
    rewritten(&mut rt, id);
    assert_eq!(
        store.entry(id).unwrap().final_text,
        "I want to try Figma today."
    );
    // From the keyboard too, which goes on from Copy once the link is gone.
    let focused = |rt: &Runtime<Ui>| {
        let on = rt.elements().into_iter().find(|e| e.focused);
        on.map(|e| e.path).unwrap_or_default()
    };
    let press = |rt: &mut Runtime<Ui>, key: Key| {
        rt.key(KeyEvent {
            key,
            mods: Mods::default(),
        });
        settle(rt);
    };
    for _ in 0..60 {
        if focused(&rt).ends_with("fix-undo#link-0") {
            break;
        }
        press(&mut rt, Key::Tab);
    }
    press(&mut rt, Key::Enter);
    assert!(focused(&rt).ends_with("history-copy"), "{}", focused(&rt));
    assert_eq!(store.entry(id).unwrap(), before);
    assert_eq!(rt.state.settings.vocabulary, words);
    drop(rt);
    drop(store);
    let _ = std::fs::remove_dir_all(dir);
}

/// A word that was already saved loses only the spelling the fix gave it, and
/// what was changed in Words since stays.
#[test]
fn enbate7_undo_takes_only_its_spelling_from_a_saved_word() {
    let (dir, store) = history_store("undo-spelling");
    let id = dictated(&store, HEARD, WRITTEN);
    let mut rt = opened(&store, id);
    let words = vec![
        word("OpenCode", &["open code"], "an AI coding app"),
        word("Safari", &["suffer e"], "a browser"),
    ];
    with_words(&mut rt, words.clone());
    fix_heard(&mut rt, id, 5, "Safari");
    let heard = |rt: &Runtime<Ui>| rt.state.settings.vocabulary[1].sounds_like.clone();
    assert_eq!(heard(&rt), ["suffer e", "Chrome"]);
    tap(&mut rt, "fix-undo");
    assert_eq!(rt.state.settings.vocabulary, words);

    fix_heard(&mut rt, id, 5, "Safari");
    rt.update(|ui, _| {
        let mut list = ui.settings.vocabulary.clone();
        list[0].note = "changed since".into();
        list[1].note = "changed too".into();
        list[1].sounds_like.push("safary".into());
        list.push(word("Rune", &[], ""));
        ui.vocabulary.reload(&list);
        ui.settings.vocabulary = list;
    });
    tap(&mut rt, "fix-undo");
    assert_eq!(
        rt.state.settings.vocabulary,
        [
            word("OpenCode", &["open code"], "changed since"),
            word("Safari", &["suffer e", "safary"], "changed too"),
            word("Rune", &[], ""),
        ]
    );
    assert_eq!(store.entry(id).unwrap().raw_text, HEARD);
    drop(rt);
    drop(store);
    let _ = std::fs::remove_dir_all(dir);
}

/// Undo while the sentence is being written again leaves the restored text,
/// whenever the AI answers. A sentence that was being written before the fix
/// is written after it is undone.
#[test]
fn enbate7_undo_stops_the_sentence_being_written_again() {
    static ANSWER: AtomicBool = AtomicBool::new(false);
    let (dir, store) = history_store("undo-rewrite");
    let id = dictated(&store, HEARD, WRITTEN);
    let before = store.entry(id).unwrap();
    let mut rt = opened(&store, id);
    rt.state.history.rewriting.writer = Some(|heard| {
        while !ANSWER.load(Ordering::Acquire) {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        Ok(format!("Written from: {heard}"))
    });
    fix_heard(&mut rt, id, 2, "Figma");
    assert!(history::rewrite::pending(&rt.state, id));
    tap(&mut rt, "fix-undo");
    assert!(!history::rewrite::pending(&rt.state, id));
    ANSWER.store(true, Ordering::Release);
    std::thread::sleep(std::time::Duration::from_millis(200));
    settle(&mut rt);
    assert_eq!(store.entry(id).unwrap(), before);

    ANSWER.store(false, Ordering::Release);
    fix_heard(&mut rt, id, 2, "Figma");
    fix_heard(&mut rt, id, 3, "بكره");
    tap(&mut rt, "fix-undo");
    ANSWER.store(true, Ordering::Release);
    rewritten(&mut rt, id);
    let heard = HEARD.replace("فيجما", "Figma");
    let entry = store.entry(id).unwrap();
    assert_eq!(entry.final_text, format!("Written from: {heard}"));
    assert_eq!(entry.raw_text, heard);
    drop(rt);
    drop(store);
    let _ = std::fs::remove_dir_all(dir);
}

/// Undo is only for the latest fix of the open dictation: it takes back one,
/// and is gone once the dictation is left.
#[test]
fn enbate7_undo_is_only_for_the_latest_fix_of_the_open_dictation() {
    let (dir, store) = history_store("undo-once");
    let other = dictated(&store, "Another one", "Another one");
    let id = dictated(&store, HEARD, WRITTEN);
    let mut rt = opened(&store, id);
    fix_heard(&mut rt, id, 5, "Safari");
    let first = store.entry(id).unwrap();
    // A sheet that saves nothing leaves it there.
    rt.update(|ui, _| history::fix::open(ui, id, history::fix::Side::Written, 4));
    settle(&mut rt);
    tap(&mut rt, "fix-cancel");
    assert!(rt.find("fix-undo").is_some());

    fix(&mut rt, id, history::fix::Side::Written, 5, "tomorrow");
    tap(&mut rt, "fix-undo");
    assert_eq!(store.entry(id).unwrap(), first);
    assert!(rt.find("fix-undo").is_none(), "the first fix stays");

    fix(&mut rt, id, history::fix::Side::Written, 5, "tomorrow");
    assert!(rt.find("fix-undo").is_some());
    tap(&mut rt, &format!("history-entry{other}"));
    tap(&mut rt, &format!("history-entry{id}"));
    assert!(rt.find("fix-hint").is_some());
    assert!(rt.find("fix-undo").is_none());
    assert!(store.entry(id).unwrap().final_text.contains("tomorrow"));
    drop(rt);
    drop(store);
    let _ = std::fs::remove_dir_all(dir);
}

/// An annotation's files keep no earlier text, so its fix offers no Undo.
#[cfg(enbate7_capture)]
#[test]
fn enbate7_offers_no_undo_in_an_annotation() {
    let mut rt = runtime("history-annotation");
    fix(&mut rt, 4, history::fix::Side::Written, 9, "Figma");
    says(&rt, "Saved “Figma”.");
    assert!(rt.find("fix-undo").is_none());
}
