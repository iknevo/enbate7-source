//! Enbate7's own screens, pressed as a person would. Enbate7's window tests run
//! only on Linux, against its pictures; these run on every system.

use super::*;
use rune::text::TextSystem;
use rune::{Env, Key, KeyEvent, Mods, Runtime};

mod first_run_tests;
mod words_tests;

const PANE_SIZE: (f32, f32) = (980.0, 760.0);

fn runtime(scene: &str) -> Runtime<Ui> {
    let mut state = Ui::with(AppSettings::default(), Service::Fixture(Vec::new()));
    let (_, apply) = SCENES
        .iter()
        .find(|(name, _)| *name == scene)
        .unwrap_or_else(|| panic!("no scene {scene}"));
    apply(&mut state);
    let env = Env {
        system_dark: true,
        scale: 2.0,
    };
    let text = TextSystem::new(rune_theme_opencode::FONTS, rune_theme_opencode::FAMILIES);
    let mut rt = crate::rune_ui::offscreen::runtime(state, view, PANE_SIZE, env, text);
    rt.poll = Some(poll);
    rt.on_key = Some(on_key);
    rt.settle_all();
    rt.frame(0.0);
    rt
}

fn settle(rt: &mut Runtime<Ui>) {
    for _ in 0..60 {
        rt.frame(1.0 / 60.0);
    }
}

fn tap(rt: &mut Runtime<Ui>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no element {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(rt);
}

fn typed(rt: &mut Runtime<Ui>, words: &str) {
    rt.key(KeyEvent {
        key: Key::Text(words.into()),
        mods: Mods::default(),
    });
}

fn texts(rt: &Runtime<Ui>) -> Vec<String> {
    rt.elements().into_iter().filter_map(|e| e.text).collect()
}

/// Fix a word: press it in the dictation, say what it should be and what it
/// is, and it is saved, put right here, and kept by the Saved words sheet.
#[test]
fn enbate7_fixes_a_word_from_a_dictation() {
    let mut rt = runtime("history-words");
    assert!(rt.find("fix-hint").is_some());
    let written = |rt: &Runtime<Ui>| {
        let entries = &rt.state.history.entries;
        let entry = entries.iter().find(|entry| entry.id == 2).unwrap();
        entry.final_text.clone()
    };
    // Pressing the word is the one way in: no button beside it does the same.
    for key in ["history-fix", "row-fix"] {
        assert!(rt.find(key).is_none(), "{key}");
    }

    // Pressing Excel in the text opens it on that word, ready to type.
    let word = |rt: &Runtime<Ui>, key: &str| {
        let suffix = format!("/{key}");
        let word = rt
            .elements()
            .into_iter()
            .find(|e| e.path.ends_with(&suffix));
        let [x, y, w, h] = word.unwrap_or_else(|| panic!("no {key}")).rect;
        (x + w / 2.0, y + h / 2.0)
    };
    let press = |rt: &mut Runtime<Ui>, key: &str| {
        let (x, y) = word(rt, key);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle(rt);
    };
    press(&mut rt, "final#link-4");
    assert!(rt.state.is_modal(Modal::FixWord), "a word opens the sheet");
    // The word beside it joins; one further away starts over.
    let help = |rt: &Runtime<Ui>, words: &str| {
        let shown = texts(rt);
        let wanted = format!("Fixing “{words}”");
        assert!(shown.iter().any(|t| t.starts_with(&wanted)), "{shown:?}");
    };
    help(&rt, "Excel");
    press(&mut rt, "fix-written/words#link-5");
    help(&rt, "Excel today");
    press(&mut rt, "fix-heard/words#link-2");
    help(&rt, "فيجما");
    press(&mut rt, "fix-written/words#link-4");
    help(&rt, "Excel");
    typed(&mut rt, "Figma");
    settle(&mut rt);
    tap(&mut rt, "fix-note");
    typed(&mut rt, "a design app");
    settle(&mut rt);
    tap(&mut rt, "fix-save");
    assert!(!rt.state.is_modal(Modal::FixWord));
    assert_eq!(
        written(&rt),
        "I want to try Figma today, then send the report to Karim."
    );
    let saved = rt.state.settings.vocabulary.last().unwrap().clone();
    assert_eq!(
        (
            saved.term.as_str(),
            saved.sounds_like.join(","),
            saved.note.as_str()
        ),
        ("Figma", "Excel".into(), "a design app")
    );
    // The other sheet's copy has it too, so its next save keeps it.
    assert_eq!(rt.state.vocabulary.project(), rt.state.settings.vocabulary);

    // The word again shows what was saved, to change.
    press(&mut rt, "final#link-4");
    let shown = texts(&rt);
    assert!(shown.iter().any(|text| text == "a design app"), "{shown:?}");
    tap(&mut rt, "fix-cancel");

    // The Words tab lists it with its note, and edits and removes it.
    tap(&mut rt, "history-tab-words");
    let shown = texts(&rt);
    assert!(
        shown.iter().any(|t| t == "a design app · Heard as Excel"),
        "{shown:?}"
    );
    assert!(
        rt.find("fix-hint").is_none(),
        "no dictation beside the words"
    );
    let id = rt.state.vocabulary.saved_words().last().unwrap().id;
    tap(&mut rt, &format!("history-word{id}"));
    tap(&mut rt, "word-note");
    typed(&mut rt, " for Mac");
    tap(&mut rt, "history-tab-dictations");
    let saved = rt.state.settings.vocabulary.last().unwrap();
    assert!(saved.note.contains("for Mac"), "{saved:?}");
    assert_eq!(saved.sounds_like, ["Excel"]);

    // A new word left blank goes away; a removed one is gone for good.
    tap(&mut rt, "history-tab-words");
    let count = rt.state.settings.vocabulary.len();
    tap(&mut rt, "history-add-word");
    assert_eq!(rt.state.vocabulary.saved_words().count(), count + 1);
    tap(&mut rt, "history-tab-all");
    assert_eq!(rt.state.vocabulary.saved_words().count(), count);
    tap(&mut rt, "history-tab-words");
    tap(&mut rt, "history-add-word");
    typed(&mut rt, "Enbate7");
    tap(&mut rt, "history-tab-all");
    assert_eq!(rt.state.settings.vocabulary.last().unwrap().term, "Enbate7");
    tap(&mut rt, "history-tab-words");
    tap(&mut rt, &format!("history-word{id}"));
    tap(&mut rt, "history-remove-word");
    let terms: Vec<_> = rt
        .state
        .settings
        .vocabulary
        .iter()
        .map(|w| w.term.as_str())
        .collect();
    assert_eq!(terms, ["OpenCode", "Karim", "Enbate7"]);
}

#[test]
fn enbate7_turns_english_off_and_changes_its_model_in_output() {
    let rewrite = |rt: &Runtime<Ui>| {
        let mode = &rt.state.settings.dictation_processing.default_mode;
        (
            mode.post_processing.enabled,
            mode.post_processing.model.clone().unwrap_or_default(),
        )
    };
    let mut rt = runtime("output-english");
    assert_eq!(rewrite(&rt), (true, "claude-code/sonnet".into()));
    tap(&mut rt, "model-value");
    assert!(rt.state.models.picker.is_open());
    tap(&mut rt, "model-picker-option-1");
    assert_eq!(rewrite(&rt), (true, "claude-code/haiku".into()));
    tap(&mut rt, "write-in-english");
    assert_eq!(rewrite(&rt), (false, "claude-code/haiku".into()));
    assert!(rt.find("model-value").is_none(), "no model while off");
    tap(&mut rt, "write-in-english");
    assert_eq!(rewrite(&rt), (true, "claude-code/haiku".into()));

    // The model on this computer comes last, with its own download, and only
    // it has the switch that lets Claude step in.
    assert!(rt.find("claude-backup").is_none());
    assert!(rt.find("local-model").is_none());
    tap(&mut rt, "model-value");
    tap(&mut rt, "model-picker-option-3");
    assert_eq!(rewrite(&rt), (true, "local/gemma-4-e4b".into()));
    let backup = |rt: &Runtime<Ui>| {
        let mode = &rt.state.settings.dictation_processing.default_mode;
        mode.post_processing.claude_backup
    };
    assert!(backup(&rt));
    tap(&mut rt, "claude-backup");
    assert!(!backup(&rt));

    let rt = runtime("output");
    assert!(
        rt.find("write-in-english").is_none(),
        "Enbate7 keeps its pane"
    );
}

/// Presses word `index` of what was heard and saves it as `term`.
fn fix_heard(rt: &mut Runtime<Ui>, id: u64, index: usize, term: &str) {
    rt.update(|ui, _| history::fix::open(ui, id, history::fix::Side::Heard, index));
    settle(rt);
    typed(rt, term);
    settle(rt);
    tap(rt, "fix-save");
}

fn rewritten(rt: &mut Runtime<Ui>, id: u64) {
    for _ in 0..200 {
        settle(rt);
        if !history::rewrite::pending(&rt.state, id) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the sentence is still being written");
}

fn figma(heard: &str) -> Result<String, String> {
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert!(heard.contains("Figma"), "{heard}");
    Ok("I want to try Figma today.".into())
}

/// An empty History of its own, in a folder the test deletes.
fn history_store(name: &str) -> (std::path::PathBuf, crate::history::History) {
    use crate::history::{History, HistoryRetention, HistoryStore};
    let dir = std::env::temp_dir().join(format!("enbate7-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let store = HistoryStore::open(
        dir.join("history.json"),
        HistoryRetention::Week,
        crate::history::now_ms(),
    );
    (dir, History::new(store))
}

fn dictated(store: &crate::history::History, heard: &str, written: &str) -> u64 {
    let draft = crate::history::HistoryDraft {
        kind: crate::history::HistoryKind::Dictation,
        raw_text: heard.into(),
        final_text: written.into(),
        ocr_prompt: None,
        application: None,
        processing: None,
        audio_ms: 1_000,
        inference_ms: 0,
        total_ms: 0,
        recording: None,
        model: None,
    };
    store.record(draft).unwrap().unwrap()
}

/// A word fixed in what was heard corrects the transcript, and the sentence is
/// written again from it, in History itself and where Copy reads it, even when
/// a search for the wrong word had found the dictation.
#[test]
fn enbate7_a_word_fixed_in_what_was_heard_updates_the_sentence() {
    let (dir, store) = history_store("rewrite");
    dictated(
        &store,
        "عايز أجرب فيجما النهارده في Chrome",
        "I want to try Excel today in Chrome.",
    );
    let mut rt = runtime("history-words");
    let id = store.search("")[0].id;
    rt.update(|ui, _| {
        ui.settings
            .dictation_processing
            .default_mode
            .post_processing
            .enabled = true;
        ui.history.store = Some(store.clone());
        ui.history.search = rune::TextEdit::new("excel");
        ui.history.reload(false);
        ui.history.selected = Some(id);
        ui.history.rewriting.writer = Some(figma);
    });
    settle(&mut rt);
    let entry = |rt: &Runtime<Ui>| {
        let shown = rt.state.history.entries.iter().find(|one| one.id == id);
        let shown = shown.expect("still in the list").clone();
        assert_eq!(store.search("")[0], shown, "what is saved is what shows");
        (shown.raw_text, shown.final_text)
    };

    // A word both sides have is put right in both, with no AI.
    fix_heard(&mut rt, id, 5, "Safari");
    assert!(!history::rewrite::pending(&rt.state, id));
    assert_eq!(
        entry(&rt),
        (
            "عايز أجرب فيجما النهارده في Safari".into(),
            "I want to try Excel today in Safari.".into()
        )
    );

    fix_heard(&mut rt, id, 2, "Figma");
    assert_eq!(entry(&rt).0, "عايز أجرب Figma النهارده في Safari");
    rewritten(&mut rt, id);
    assert_eq!(entry(&rt).1, "I want to try Figma today.");
    assert_eq!(rt.state.history.selected, Some(id), "Copy is still there");
    let shown = texts(&rt);
    assert!(
        shown.iter().any(|t| t == "I want to try Figma today."),
        "{shown:?}"
    );

    // One the AI couldn't write keeps the old sentence and says so.
    rt.state.history.rewriting.writer = Some(|_| Err("No answer.".into()));
    fix_heard(&mut rt, id, 3, "بكره");
    rewritten(&mut rt, id);
    assert_eq!(
        entry(&rt),
        (
            "عايز أجرب Figma بكره في Safari".into(),
            "I want to try Figma today.".into()
        )
    );
    rt.state.history.rewriting.writer = Some(|_| Ok("I want to try Figma tomorrow.".into()));
    tap(&mut rt, "rewrite-again");
    rewritten(&mut rt, id);
    assert_eq!(entry(&rt).1, "I want to try Figma tomorrow.");
    assert!(rt.find("rewrite-again").is_none());
    drop(rt);
    drop(store);
    let _ = std::fs::remove_dir_all(dir);
}

/// A dictation found by a search, older than the ones the list shows without
/// one, is written again too, and stays open to say how that went.
#[test]
fn enbate7_an_old_dictation_is_written_again_after_a_fix() {
    let (dir, store) = history_store("rewrite-old");
    let id = dictated(
        &store,
        "عايز أجرب فيجما النهارده",
        "I want to try Excel today.",
    );
    for n in 0..crate::history::MAX_SEARCH_RESULTS {
        dictated(&store, "نص", &format!("Later dictation {n}"));
    }
    let mut rt = runtime("history-words");
    rt.update(|ui, _| {
        ui.settings
            .dictation_processing
            .default_mode
            .post_processing
            .enabled = true;
        ui.history.store = Some(store.clone());
        ui.history.search = rune::TextEdit::new("excel");
        ui.history.reload(false);
        ui.history.selected = Some(id);
        ui.history.rewriting.writer = Some(|_| Err("No answer.".into()));
    });
    settle(&mut rt);
    fix_heard(&mut rt, id, 2, "Figma");
    rewritten(&mut rt, id);
    assert_eq!(rt.state.history.selected, Some(id), "it is still open");
    let shown = texts(&rt);
    assert!(
        shown.iter().any(|t| t.contains("wasn't updated")),
        "{shown:?}"
    );
    rt.state.history.rewriting.writer = Some(figma);
    tap(&mut rt, "rewrite-again");
    rewritten(&mut rt, id);
    let shown = texts(&rt);
    assert!(
        shown.iter().any(|t| t == "I want to try Figma today."),
        "{shown:?}"
    );
    let saved = store.search("Figma today");
    assert_eq!(saved.iter().map(|one| one.id).collect::<Vec<_>>(), [id]);

    // Leaving it lets it go from the list, which has the newest again.
    rt.update(|ui, _| {
        ui.history.selected = ui.history.entries.first().map(|one| one.id);
        ui.history.reload(false);
    });
    let listed = &rt.state.history.entries;
    assert_eq!(listed.len(), crate::history::MAX_SEARCH_RESULTS);
    drop(rt);
    drop(store);
    let _ = std::fs::remove_dir_all(dir);
}

/// The same in an annotation, whose sentence shows once it is written.
#[cfg(hex_capture)]
#[test]
fn enbate7_a_word_fixed_in_what_an_annotation_heard_updates_it() {
    let mut rt = runtime("history-annotation");
    rt.update(|ui, _| {
        ui.settings
            .dictation_processing
            .default_mode
            .post_processing
            .enabled = true;
        ui.history.rewriting.writer = Some(figma);
    });
    fix_heard(&mut rt, 4, 6, "Figma");
    rewritten(&mut rt, 4);
    let annotation = rt.state.captures.annotation(4).unwrap();
    assert_eq!(annotation.words, "I want to try Figma today.");
    let heard = annotation.heard.as_deref().unwrap();
    assert_eq!(heard, "الزرار ده كبير أوي، صغره في Figma");
}

/// An annotation's words are fixed the way a dictation's are.
#[cfg(hex_capture)]
#[test]
fn enbate7_fixes_a_word_from_an_annotation() {
    let mut rt = runtime("history-annotation");
    let shown = texts(&rt);
    assert!(
        shown.iter().any(|t| t.contains("الزرار ده كبير")),
        "{shown:?}"
    );
    for key in ["copy-words", "copy-picture"] {
        assert!(rt.find(key).is_some(), "no {key}");
    }
    assert!(rt.find("history-fix").is_none());
    let excel = rt
        .elements()
        .into_iter()
        .find(|e| e.path.contains("final#link-9"))
        .expect("the word Excel");
    let [x, y, w, h] = excel.rect;
    let (x, y) = (x + w / 2.0, y + h / 2.0);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(&mut rt);
    assert!(rt.state.is_modal(Modal::FixWord));
    typed(&mut rt, "Figma");
    settle(&mut rt);
    tap(&mut rt, "fix-save");
    let words = &rt.state.captures.annotation(4).unwrap().words;
    assert_eq!(words, "This button is too big, make it smaller in Figma.");
    let saved = rt.state.settings.vocabulary.last().unwrap();
    assert_eq!(
        (saved.term.as_str(), saved.sounds_like.as_slice()),
        ("Figma", &["Excel".to_owned()][..])
    );
}

/// Annotations are only copied: nothing offers to send one to a coding agent.
#[cfg(all(hex_capture, target_os = "macos"))]
#[test]
fn enbate7_never_offers_to_send_an_annotation() {
    let mut rt = runtime("mac-annotate");
    rt.state.capture_folds.how_it_works = true;
    for enbate7 in [false, true] {
        rt.state.history.words = enbate7;
        rt.update(|_, _| {});
        settle(&mut rt);
        let shown = texts(&rt).join(" | ");
        assert!(shown.contains("ready to paste"), "{shown}");
        assert_eq!(shown.contains("Auto-send rules"), !enbate7, "{shown}");
        assert_eq!(shown.contains("Send to…"), !enbate7, "{shown}");
        let labs: Vec<_> = labs::search_entries(&rt.state)
            .map(|lab| lab.english)
            .collect();
        for lab in [
            "Agent tools for captures",
            "Suggest the last session",
            "Repeat the last send",
        ] {
            assert_eq!(labs.contains(&lab), !enbate7, "{lab}");
        }
    }
}

/// Enbate7's window has no Meetings or Labs, and no search result or link still
/// leads to them.
#[test]
fn enbate7_leaves_out_meetings_and_labs() {
    for enbate7 in [false, true] {
        let mut rt = runtime("mac-settings");
        rt.state.pared_down = enbate7;
        rt.update(|_, _| {});
        settle(&mut rt);
        let general = texts(&rt);
        let has = |shown: &[String], text: &str| shown.iter().any(|t| t == text);
        for gone in ["Meetings", "Labs", "Voice Filter", "Keep recordings"] {
            assert_eq!(has(&general, gone), !enbate7, "{gone}: {general:?}");
        }
        let credit = general.iter().any(|t| t.starts_with("Built with"));
        assert_eq!(credit, !enbate7, "{general:?}");
        for kept in [
            "General",
            "Output",
            "History",
            "Dictation shortcut",
            "Retention",
        ] {
            assert!(has(&general, kept), "{kept}: {general:?}");
        }
        let found: Vec<_> = find_popover::entry_titles(&rt.state);
        for gone in ["Meetings", "Keep recordings"] {
            assert_eq!(found.contains(&gone), !enbate7, "{gone}: {found:?}");
        }
        rt.update(|ui, tx| ui.select_pane(Pane::Output, tx));
        settle(&mut rt);
        let output = texts(&rt).join(" | ");
        assert_eq!(output.contains("Tell your agent"), !enbate7, "{output}");
        assert_eq!(output.contains("Every dictation"), !enbate7, "{output}");
        assert!(output.contains("Clean up what I say"), "{output}");
        assert!(output.contains("Dictate without processing"), "{output}");
        rt.update(labs::open);
        settle(&mut rt);
        assert_eq!(rt.state.labs_open, !enbate7);
    }
}

/// No page Enbate7 keeps still shows a Labs option or speaks of meetings.
#[cfg(all(hex_capture, target_os = "macos"))]
#[test]
fn enbate7s_pages_show_nothing_from_labs_or_meetings() {
    let mut rt = runtime("mac-annotate");
    rt.state.pared_down = true;
    rt.state.history.words = true;
    assert_eq!(
        labs::main_panes(&rt.state),
        [Pane::General, Pane::Output, Pane::History, Pane::Annotate]
    );
    for pane in labs::main_panes(&rt.state) {
        rt.update(|ui, tx| ui.select_pane(pane, tx));
        settle(&mut rt);
        let shown = texts(&rt);
        assert!(shown.len() > 8, "{pane:?}: {shown:?}");
        for text in &shown {
            let labs = text.split(|c: char| !c.is_alphabetic()).any(|word| {
                let word = word.to_lowercase();
                ["lab", "labs", "meeting", "meetings"].contains(&word.as_str())
            });
            assert!(!labs, "{pane:?} still shows {text:?}");
        }
    }
}

/// Dictate without processing is a switch: on gives it keys no other
/// shortcut uses, shows them, and off and on again keeps the person's own.
#[cfg(target_os = "macos")]
#[test]
fn dictate_without_processing_turns_on_with_keys_and_off_again() {
    use crate::app_settings::{HotkeyBinding, HotkeyKey, HotkeyModifiers, ModifierSide};
    let either = Some(ModifierSide::Either);
    let mut rt = runtime("output-english");
    rt.state.pared_down = true;
    rt.state.settings.dictation_hotkey = HotkeyBinding {
        modifiers: HotkeyModifiers {
            option: either,
            ..Default::default()
        },
        key: Some(HotkeyKey {
            code: 10,
            label: "§".into(),
        }),
    };
    rt.update(|_, _| {});
    settle(&mut rt);
    let caps = |rt: &Runtime<Ui>| {
        let keys = rt.state.settings.raw_dictation_hotkey.as_ref();
        keys.map(HotkeyBinding::keycaps)
    };
    assert_eq!(caps(&rt), None);
    assert!(!texts(&rt).iter().any(|t| t == "Shortcut"));

    tap(&mut rt, "raw-dictation");
    settle(&mut rt);
    assert_eq!(caps(&rt).unwrap(), ["⌥", "⇧", "§"]);
    assert!(texts(&rt).iter().any(|t| t == "Shortcut"));
    let dictation = rt.state.settings.dictation_hotkey.clone();
    let raw = rt.state.settings.raw_dictation_hotkey.clone().unwrap();
    assert!(!raw.overlaps(&dictation), "each starts its own dictation");

    // Its own keys survive a trip through off.
    let mut own = raw.clone();
    own.key = Some(HotkeyKey {
        code: 11,
        label: "B".into(),
    });
    rt.state.settings.raw_dictation_hotkey = Some(own.clone());
    tap(&mut rt, "raw-dictation");
    settle(&mut rt);
    assert_eq!(caps(&rt), None);
    tap(&mut rt, "raw-dictation");
    settle(&mut rt);
    assert_eq!(rt.state.settings.raw_dictation_hotkey, Some(own));

    // A dictation shortcut without a key still gets a full one here.
    rt.state.settings.raw_dictation_hotkey = None;
    rt.state.output = Default::default();
    rt.state.settings.dictation_hotkey.key = None;
    tap(&mut rt, "raw-dictation");
    settle(&mut rt);
    assert_eq!(caps(&rt).unwrap(), ["⌥", "⇧", "D"]);
}

/// Without a shortcuts portal Output gives the command to bind, and no switch:
/// the keys it saves would do nothing. On GNOME it says what adds them.
#[test]
fn dictate_without_processing_is_a_command_without_a_portal() {
    let mut rt = runtime("output-spoken-command");
    let shown = |rt: &Runtime<Ui>| texts(rt).join(" | ");
    for (gnome, hint) in [
        (false, "Bind this command in its keyboard settings"),
        (true, "General › Add GNOME keyboard shortcuts"),
    ] {
        rt.state.platform.gnome = gnome;
        rt.invalidate();
        settle(&mut rt);
        let output = shown(&rt);
        assert!(output.contains("Dictate without processing"), "{output}");
        assert!(output.contains("enbate7 dictation toggle --raw"));
        assert!(output.contains(hint), "{output}");
        tap(&mut rt, "raw-dictation");
        assert_eq!(rt.state.settings.raw_dictation_hotkey, None);
        assert_eq!(raw_dictation_results(&rt), ["raw-dictation"]);
    }
}

/// With Enbate7's own GNOME shortcuts on, the switch is back. GNOME keeps the
/// keys it was given, so they are shown and not recorded.
#[test]
fn dictate_without_processing_is_a_switch_with_gnomes_shortcuts() {
    use crate::app_settings::{HotkeyBinding, HotkeyModifiers, ModifierSide};
    let mut rt = runtime("output-spoken-gnome");
    let on = |rt: &Runtime<Ui>| {
        let shown = texts(rt).join(" | ");
        assert!(!shown.contains("toggle --raw"), "{shown}");
        assert!(rt.find("raw-dictation-hotkey").is_none(), "no recorder");
        let keys = rt.find("raw-dictation-keys").is_some();
        assert_eq!(keys, rt.state.settings.raw_dictation_hotkey.is_some());
        keys
    };
    assert!(on(&rt));
    assert_eq!(
        raw_dictation_results(&rt),
        ["raw-dictation", "raw-dictation-shortcut"]
    );
    let keys = rt.state.settings.raw_dictation_hotkey.clone();
    tap(&mut rt, "raw-dictation");
    assert!(!on(&rt));
    assert_eq!(raw_dictation_results(&rt), ["raw-dictation"]);
    tap(&mut rt, "raw-dictation");
    assert!(on(&rt));
    assert_eq!(rt.state.settings.raw_dictation_hotkey, keys);

    // GNOME can't run modifiers alone, so keys saved elsewhere read as off,
    // and on replaces them.
    let mut modifiers = keys.clone().unwrap();
    modifiers.key = None;
    rt.state.settings.raw_dictation_hotkey = Some(modifiers);
    rt.invalidate();
    settle(&mut rt);
    assert!(rt.find("raw-dictation-keys").is_none());
    tap(&mut rt, "raw-dictation");
    assert!(on(&rt));
    assert_eq!(rt.state.settings.raw_dictation_hotkey, keys);

    // With every suggestion taken there is nothing to turn on: the command
    // shows instead of a recorder GNOME wouldn't follow.
    let either = Some(ModifierSide::Either);
    let option = HotkeyModifiers {
        option: either,
        ..Default::default()
    };
    let d = |modifiers| HotkeyBinding {
        modifiers,
        key: shortcut_rule::hotkey_key_named("d").ok(),
    };
    rt.state.settings.dictation_hotkey = d(HotkeyModifiers {
        shift: either,
        ..option
    });
    rt.state.settings.paste_last_hotkey = Some(d(HotkeyModifiers {
        control: either,
        ..option
    }));
    rt.state.settings.raw_dictation_hotkey = None;
    rt.invalidate();
    settle(&mut rt);
    tap(&mut rt, "raw-dictation");
    assert!(texts(&rt).join(" | ").contains("toggle --raw"));
    assert!(rt.state.capture == settings::Capture::Idle);
}

/// Where settings search finds Dictate without processing in Output, each a
/// row the page draws.
fn raw_dictation_results(rt: &Runtime<Ui>) -> Vec<&'static str> {
    let found = find_popover::setting_keys(&rt.state, Pane::Output);
    let found = found.into_iter().filter(|key| key.starts_with("raw-"));
    found
        .inspect(|key| assert!(rt.find(key).is_some(), "{key} isn't drawn"))
        .collect()
}

/// The sidebar's foot: Enbate7's version with a check beside it, how a check
/// that was asked for went, and the update once there is one. It never offers
/// another channel.
#[test]
fn enbate7_checks_for_updates_from_the_sidebar() {
    let mut rt = runtime("mac-settings");
    rt.state.pared_down = true;
    let status = |rt: &mut Runtime<Ui>, status: DesktopUpdateStatus| {
        rt.state.view.as_mut().unwrap().update_status = status;
        rt.invalidate();
        settle(rt);
        texts(rt)
    };
    let shown = status(&mut rt, DesktopUpdateStatus::Current);
    assert!(shown.iter().any(|t| t == "Enbate7 0.0.0"), "{shown:?}");
    assert!(!shown.iter().any(|t| t == "Enbate7 is up to date"));

    tap(&mut rt, "update-check");
    let Service::Fixture(sent) = &rt.state.service else {
        panic!("a fixture");
    };
    assert!(
        sent.iter()
            .any(|request| matches!(request, Request::Desktop(DesktopAction::CheckForUpdates)))
    );
    let shown = status(&mut rt, DesktopUpdateStatus::Current);
    assert!(shown.iter().any(|t| t == "Enbate7 is up to date"));

    let shown = status(&mut rt, DesktopUpdateStatus::ReadyToRestart);
    assert!(shown.iter().any(|t| t == "Restart to update"), "{shown:?}");
    assert!(rt.find("update-check").is_none());
}

/// Under Restart to update, what the update changes: a link to its page and the
/// first three changes, or nothing when its release says nothing.
#[test]
fn enbate7_says_what_an_update_changes() {
    let mut rt = runtime("enbate7-update-notes");
    let mut notes = |items: &[&str]| {
        let view = rt.state.view.as_mut().unwrap();
        let shown = view.update_notes.as_mut().unwrap();
        shown.items = items.iter().map(|item| item.to_string()).collect();
        rt.invalidate();
        settle(&mut rt);
        assert!(rt.find("sidebar-update").is_some(), "Restart to update");
        let link = rt.find("sidebar-update-notes/whats-new").is_some();
        let changes = texts(&rt).into_iter().filter(|t| t.starts_with("· "));
        (link, changes.collect::<Vec<_>>())
    };
    let (link, changes) = notes(&["One", "Two", "Three", "Four"]);
    assert!(link);
    assert_eq!(changes, ["· One", "· Two", "· Three"]);
    assert_eq!(notes(&[]), (false, Vec::new()));

    rt.state.view.as_mut().unwrap().update_notes = None;
    rt.invalidate();
    settle(&mut rt);
    assert!(rt.find("sidebar-update").is_some());
    assert!(rt.find("sidebar-update-notes").is_none());
}

/// Notes as long as a real release's take two lines at most, fit under the pages
/// in the smallest window, and are read out whole.
#[test]
fn enbate7s_long_notes_fit_in_the_smallest_window() {
    let mut rt = runtime("enbate7-update-notes");
    let items = rt.state.view.as_ref().unwrap().update_notes.clone();
    for size in [PANE_SIZE, MIN_WINDOW_SIZE] {
        rt.set_viewport(size, 2.0);
        rt.invalidate();
        settle(&mut rt);
        let elements = rt.elements();
        let rect = |key: &str| {
            let found = elements.iter().find(|e| e.key.as_deref() == Some(key));
            found.unwrap_or_else(|| panic!("no {key}")).rect
        };
        let end = |key: &str| rect(key)[1] + rect(key)[3];
        let pages = labs::main_panes(&rt.state);
        let last = format!("{}-slot", pages.last().unwrap().key());
        assert!(end(&last) <= rect("sidebar-update")[1], "{size:?}");
        let mut above = end("whats-new");
        for (index, item) in items.iter().flat_map(|notes| &notes.items).enumerate() {
            let key = format!("item{index}");
            let [_, top, _, height] = rect(&key);
            let line = Paint::window(true, 2.0).meta().line_height;
            assert_eq!(height, 2.0 * line, "{size:?} {key}");
            assert!(top >= above + 6.0, "{size:?} {key}");
            above = top + height;
            let read = accessibility_tests::node(&rt, &key);
            assert_eq!(read["name"], format!("· {item}"), "{read}");
        }
        assert!(above <= rect("release-notes")[1], "{size:?}");
        assert!(end("release-notes") <= size.1, "{size:?}");
    }

    // The app Enbate7 came from keeps one line, read out whole as well.
    rt.state.pared_down = false;
    rt.invalidate();
    settle(&mut rt);
    let line = Paint::window(true, 2.0).meta().line_height;
    let elements = rt.elements();
    let first = elements.iter().find(|e| e.key.as_deref() == Some("item0"));
    assert_eq!(first.unwrap().rect[3], line);
    let read = accessibility_tests::node(&rt, "item0");
    assert_eq!(read["name"], format!("· {}", items.unwrap().items[0]));
}

/// The version opens its own release's page, in a released Enbate7 only.
#[test]
fn enbate7s_version_links_to_its_release() {
    let mut rt = runtime("mac-settings");
    rt.state.pared_down = true;
    let local = BuildKind::Local {
        version: "4.4.0",
        commit: None,
    };
    for (kind, released) in [
        (BuildKind::Release, true),
        (BuildKind::Test, false),
        (local, false),
    ] {
        rt.state.build_preview = Some(kind);
        rt.invalidate();
        settle(&mut rt);
        assert_eq!(rt.find("release-notes").is_some(), released);
        assert_eq!(rt.find("version").is_some(), !released);
        assert!(rt.find("build-badge").is_none());
        let url = sidebar::release_notes_url(&rt.state);
        let page = "https://github.com/iknevo/enbate7/releases/tag/v0.0.0";
        assert_eq!(url.as_deref(), released.then_some(page));
        if released {
            let link = accessibility_tests::node(&rt, "release-notes");
            assert_eq!(link["name"], "Release notes");
            assert_eq!(link["role"], "link");
            assert!(texts(&rt).iter().any(|text| text == "Enbate7 0.0.0"));
            tap(&mut rt, "release-notes");
            assert!(rt.state.error.is_none());
        }
    }
}

/// Each stage of the local model's download says what it is and offers the one
/// thing to do about it, and choosing it says the text stays here.
#[test]
fn the_model_on_this_computer_shows_its_download() {
    use crate::dictation::local_model::Status;
    let mut rt = runtime("output-english-local");
    let has = |rt: &Runtime<Ui>, words: &str| texts(rt).iter().any(|t| t == words);
    let on_here = "Turns what you say into English, on this computer";
    assert!(has(&rt, on_here), "{:?}", texts(&rt));
    for (status, title, offered) in [
        (Status::Missing, "Download Gemma 4", "local-download"),
        (
            Status::Downloading(0.5),
            "Downloading Gemma 4",
            "local-cancel",
        ),
        (Status::Checking, "Checking the download", "local-cancel"),
        (
            Status::Failed("Couldn't reach huggingface.co".into()),
            "The download stopped",
            "local-download",
        ),
        // Nothing to press until it is gone.
        (Status::Deleting, "Deleting Gemma 4", ""),
        (Status::Ready, "Gemma 4 is on this computer", "local-delete"),
    ] {
        rt.state.models.local = status;
        rt.invalidate();
        settle(&mut rt);
        assert!(has(&rt, title), "{title}: {:?}", texts(&rt));
        for button in ["local-download", "local-cancel", "local-delete"] {
            assert_eq!(rt.find(button).is_some(), button == offered, "{title}");
        }
    }
    // One press isn't enough to need the download again: it asks, and the ×
    // beside the question takes it back.
    tap(&mut rt, "local-delete");
    assert!(has(&rt, "Delete 4.2 GB?"));
    assert!(rt.find("local-delete").is_none());
    tap(&mut rt, "local-keep");
    assert!(rt.find("local-delete-sure").is_none());
    assert!(has(&rt, "Delete"), "{:?}", texts(&rt));
    // Nor is the second half of a double click, wherever it lands.
    let press = |ui: &mut Ui, ago: u64| {
        ui.output.delete_armed = Instant::now().checked_sub(Duration::from_millis(ago));
    };
    tap(&mut rt, "local-delete");
    press(&mut rt.state, 0);
    let (x, y) = rt.find("local-delete-sure").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    assert!(rt.state.output.delete_armed.is_some());
    press(&mut rt.state, 1_000);
    tap(&mut rt, "local-delete-sure");
    assert!(rt.state.output.delete_armed.is_none());
}

/// Without Claude Code, Claude's models are missing from the list: that is
/// said while one of them is still the chosen one.
#[test]
fn a_missing_claude_code_is_said_beside_its_model() {
    let mut rt = runtime("output-english");
    assert!(rt.find("no-claude").is_none());
    for models in [
        models::Models::fixture_without_claude(),
        models::Models::fixture_not_running(),
    ] {
        rt.state.models = models;
        rt.invalidate();
        settle(&mut rt);
        assert!(rt.find("check-for-ai").is_some(), "{:?}", texts(&rt));
    }
    let mut rt = runtime("output-english-local");
    rt.state.models = models::Models::fixture_without_claude();
    rt.invalidate();
    settle(&mut rt);
    assert!(rt.find("check-for-ai").is_none(), "Gemma needs no Claude");
}
