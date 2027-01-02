use super::*;
use crate::rune_ui::accessibility_tests::runtime;
use rune::{Key, Mods, Runtime};

fn send(rt: &mut Runtime<Ui>, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    rt.settle_all();
    rt.frame(1.0 / 60.0);
}

fn focus(rt: &Runtime<Ui>) -> Option<String> {
    rt.elements()
        .into_iter()
        .find(|e| e.focused)
        .map(|e| e.path)
}

struct RestoreLanguage;

impl Drop for RestoreLanguage {
    fn drop(&mut self) {
        crate::desktop::i18n::apply(Some("en"));
    }
}

/// Shows `pane` as a result would.
fn show(rt: &mut Runtime<Ui>, pane: Pane) {
    rt.update(move |ui, tx| {
        ui.close_modal();
        ui.select_pane(pane, tx);
    });
    rt.settle_all();
    rt.frame(0.0);
}

/// Rows that show the person's own things or a status, not a setting:
/// each keyboard input source and
/// coding agent on this computer, and status lines.
fn not_a_setting(key: &str) -> bool {
    let numbered = |prefix: &str| {
        key.strip_prefix(prefix)
            .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
    };
    numbered("input-source")
        || (key.starts_with("agent-") && !key.starts_with("agent-prompt"))
        || key == "scrawl-running-row"
}

/// The heading of the section a row at `path` sits in, if any.
fn section_of<'a>(path: &str, headings: &'a [(String, String)]) -> Option<&'a str> {
    let parts: Vec<&str> = path.split('/').collect();
    (1..parts.len()).rev().find_map(|end| {
        let prefix = parts[..end].join("/");
        headings
            .iter()
            .find(|(at, _)| {
                *at == format!("{prefix}/header") || *at == format!("{prefix}/header-row/header")
            })
            .map(|(_, title)| title.as_str())
    })
}

#[test]
fn every_settings_row_can_be_found_by_its_title_and_section() {
    let mut problems = std::collections::BTreeSet::new();
    for (scene, _) in crate::rune_ui::SCENES
        .iter()
        .filter(|(name, _)| *name != "live")
    {
        let mut rt = runtime(scene);
        for pane in sidebar::main_panes(&rt.state) {
            show(&mut rt, pane);
            let index = entries(&rt.state);
            let elements = rt.elements();
            let headings: Vec<(String, String)> = elements
                .iter()
                .filter(|e| e.role == "heading")
                .filter_map(|e| Some((e.path.clone(), e.text.clone().or(e.label.clone())?)))
                .collect();
            for row in elements
                .iter()
                .filter(|e| e.test_id.as_deref() == Some(controls::SETTING_ROW))
            {
                let key = row.key.as_deref().unwrap_or_default();
                if not_a_setting(key) {
                    continue;
                }
                let found: Vec<&Entry> = index
                    .iter()
                    .filter(|e| matches!(e.link, Link::Setting(_, k) if k == key))
                    .collect();
                // Search takes a key's name where the row shows its symbol:
                // nobody types ⌥ into a search field.
                let title = row
                    .label
                    .as_deref()
                    .unwrap_or_default()
                    .replace('⌃', "Control")
                    .replace('⌥', "Option")
                    .replace('⇧', "Shift")
                    .replace('⌘', "Command");
                let title = title.as_str();
                if found.is_empty() {
                    problems.insert(format!(
                        "{pane:?} › {key} ({title:?}) has no entry ({scene})"
                    ));
                    continue;
                }
                // Rows of a feature that is off lead to where it turns on.
                if found.iter().any(|e| e.off.is_some()) {
                    continue;
                }
                let section = section_of(&row.path, &headings);
                if !found
                    .iter()
                    .any(|e| e.title == title && e.section == section)
                {
                    let indexed: Vec<_> = found.iter().map(|e| (e.title, e.section)).collect();
                    problems.insert(format!(
                        "{pane:?} › {key} reads {title:?} under {section:?}, indexed as {indexed:?} ({scene})"
                    ));
                }
            }
        }
    }
    assert!(
        problems.is_empty(),
        "settings rows search can't find as they read:\n{}",
        problems.into_iter().collect::<Vec<_>>().join("\n")
    );
}

#[test]
fn indexed_settings_focus_their_own_control_without_saving() {
    for scene in [
        "mac-settings",
        "windows-settings",
        "portal",
        "commands",
        #[cfg(hex_capture)]
        "mac-annotate",
        #[cfg(hex_capture)]
        "mac-scrawl-off",
    ] {
        let mut rt = runtime(scene);
        let before = rt.state.settings.clone();
        let writes = rt.state.saved;
        for entry in entries(&rt.state) {
            let target = match entry.link {
                Link::Setting(_, row) => row,
                Link::Pane(pane) => pane.key(),
            };
            let link = entry.link;
            rt.update(move |ui, tx| {
                assert!(reveal(ui, tx, link), "{scene}: {link:?} didn't open");
            });
            rt.settle_all();
            rt.frame(0.0);
            // A row whose control can't take focus (a status, a command to
            // bind) is shown instead.
            let reachable = rt
                .elements()
                .iter()
                .any(|e| e.focusable && e.path.split('/').any(|part| part == target));
            if reachable {
                let path = focus(&rt).unwrap_or_default();
                assert!(
                    path.split('/').any(|part| part == target),
                    "{scene}: {target} focused {path}"
                );
            } else {
                assert!(rt.find(target).is_some(), "{scene}: {target} isn't shown");
            }
            assert!(rt.state.capture == settings::Capture::Idle);
            assert!(rt.state.settings == before);
            assert_eq!(rt.state.saved, writes);
        }
    }
}

fn top(all: &[Entry], query: &str) -> Option<Link> {
    rank(all, query).first().map(|e| e.link)
}

#[test]
fn old_names_and_other_words_find_their_rows() {
    let rt = runtime("mac-settings");
    let all = entries(&rt.state);
    let general = |key| Some(Link::Setting(Pane::General, key));
    assert_eq!(top(&all, "hotkey"), general("dictation-shortcut"));
    assert_eq!(
        top(&all, "history retention"),
        general("history-retention-row")
    );
    assert_eq!(top(&all, "clear history"), general("history-clear-row"));
    assert_eq!(top(&all, "sound volume"), general("sound-set"));
    let startup: Vec<Link> = rank(&all, "startup").into_iter().map(|e| e.link).collect();
    assert!(startup.contains(&Link::Setting(Pane::General, "launch-at-login")));
    // A pane is a result of its own.
    assert_eq!(top(&all, "history"), Some(Link::Pane(Pane::History)));
}

#[test]
fn english_words_find_rows_in_another_interface_language() {
    let _restore = RestoreLanguage;
    let rt = runtime("mac-settings");
    crate::desktop::i18n::apply(Some("de"));
    let all = entries(&rt.state);
    // "Hex Microphone" keeps its name in German, so it reads as a match;
    // the German Mikrofon row follows as the first English hit.
    let mic: Vec<Link> = rank(&all, "mic").iter().take(2).map(|e| e.link).collect();
    assert!(
        mic.contains(&Link::Setting(Pane::General, "microphone")),
        "{mic:?}"
    );
    assert_eq!(
        top(&all, "Mikrofon"),
        Some(Link::Setting(Pane::General, "microphone"))
    );
    assert_eq!(
        top(&all, "hotkey"),
        Some(Link::Setting(Pane::General, "dictation-shortcut"))
    );
}

#[cfg(hex_capture)]
#[test]
fn settings_of_a_feature_that_is_off_lead_to_turning_it_on() {
    let mut rt = runtime("mac-scrawl-off");
    let before = rt.state.settings.clone();
    let all = entries(&rt.state);
    let keep = all
        .iter()
        .find(|e| e.title == "Keep")
        .expect("how long annotations are kept")
        .clone();
    assert_eq!(keep.off, Some("Annotate is off"));
    assert_eq!(keep.link, Link::Setting(Pane::Annotate, "capture-turn-on"));
    // A row the setup screen already has leads there.
    let shortcut = all
        .iter()
        .find(|e| matches!(e.link, Link::Setting(Pane::Annotate, "capture-shortcut")))
        .expect("the setup screen's shortcut");
    assert_eq!(shortcut.off, Some("Annotate is off"));
    rt.update(move |ui, tx| {
        reveal(ui, tx, keep.link);
    });
    rt.settle_all();
    rt.frame(0.0);
    assert!(focus(&rt).unwrap_or_default().ends_with("/capture-turn-on"));
    assert!(rt.state.settings == before);
}

/// Typing that is still waiting to be saved.
fn make_draft(ui: &mut Ui) {
    ui.vocabulary
        .push(TextEdit::new("Enbate7".to_owned()), TextEdit::default());
    assert!(ui.drafted() != ui.settings);
}

#[test]
fn a_draft_waiting_to_save_keeps_the_search_open_and_says_why() {
    let mut rt = runtime("mac-settings");
    send(&mut rt, Key::Command('k'));
    rt.update(|ui, _| make_draft(ui));
    send(&mut rt, Key::Text("Microphone".into()));
    send(&mut rt, Key::Enter);
    assert!(rt.state.find.open && rt.state.find.blocked);
    assert!(rt.find("find-blocked").is_some());
}

#[test]
fn find_restores_focus_and_respects_local_search() {
    let mut rt = runtime("mac-settings");
    send(&mut rt, Key::Tab);
    let initial = focus(&rt);
    assert!(initial.is_some());
    send(&mut rt, Key::Command('f'));
    assert!(rt.state.find.open);
    send(&mut rt, Key::Escape);
    assert_eq!(focus(&rt), initial);
}

#[test]
fn recorder_and_modal_keep_their_keys() {
    let mut recording = runtime("mac-settings-recording");
    send(&mut recording, Key::Command('k'));
    assert!(!recording.state.find.open);
    let mut dialog = runtime("mac-settings");
    let (x, y) = dialog.find("shortcut-mode-control").unwrap();
    dialog.pointer_down(x, y);
    dialog.pointer_up(x, y);
    dialog.frame(0.0);
    assert!(dialog.state.is_modal(Modal::Explainer));
    send(&mut dialog, Key::Command('k'));
    assert!(dialog.state.is_modal(Modal::Explainer) && !dialog.state.find.open);
}

#[test]
fn an_unavailable_shortcut_is_not_a_setting_hit() {
    let rt = runtime("mac-settings");
    let second = Link::Setting(Pane::General, "second-dictation-shortcut");
    assert!(!entries(&rt.state).iter().any(|e| e.link == second));
}

/// What one letter finds, in English and German, for deciding whether
/// search starts at the first letter: `scripts/check one_letter -- --ignored --nocapture`.
#[test]
#[ignore = "a report, not a check"]
fn one_letter_report() {
    let _restore = RestoreLanguage;
    for language in ["en", "de"] {
        let rt = runtime("mac-settings");
        crate::desktop::i18n::apply(Some(language));
        let all = entries(&rt.state);
        println!("## {language}: {} entries", all.len());
        for letter in 'a'..='z' {
            let hits = rank(&all, &letter.to_string());
            let first: Vec<_> = hits.iter().take(5).map(|e| e.title).collect();
            println!("{letter} {:>3}  {}", hits.len(), first.join(" · "));
        }
    }
}
