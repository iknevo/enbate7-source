//! The live-knobs inspector over the settings window.

use rune::text::TextSystem;
use rune::{Env, Key, KeyEvent, Mods, Runtime};

use super::*;

const PANE: (f32, f32) = (980.0, 760.0);

fn runtime(scene: &str, size: (f32, f32)) -> Runtime<Ui> {
    let mut state = Ui::with(AppSettings::default(), Service::Fixture(Vec::new()));
    let (_, apply) = SCENES
        .iter()
        .find(|(name, _)| *name == scene)
        .unwrap_or_else(|| panic!("no scene {scene}"));
    apply(&mut state);
    let env = Env {
        system_dark: false,
        scale: 2.0,
    };
    let text = TextSystem::new(rune_theme_opencode::FONTS, rune_theme_opencode::FAMILIES);
    let mut rt = offscreen::runtime(state, view, size, env, text);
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

#[cfg(hex_live_knobs)]
fn element(rt: &Runtime<Ui>, key: &str) -> rune::ElementInfo {
    let suffix = format!("/{key}");
    rt.elements()
        .into_iter()
        .find(|e| !e.exiting && (e.key.as_deref() == Some(key) || e.path.ends_with(&suffix)))
        .unwrap_or_else(|| panic!("no element {key}"))
}

#[cfg(hex_live_knobs)]
fn rect(rt: &Runtime<Ui>, key: &str) -> [f32; 4] {
    element(rt, key).rect
}

#[cfg(hex_live_knobs)]
fn press(rt: &mut Runtime<Ui>, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    rt.frame(1.0 / 60.0);
}

#[cfg(hex_live_knobs)]
fn tap(rt: &mut Runtime<Ui>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no element {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(rt);
}

#[cfg(any(hex_live_knobs, target_os = "linux", target_os = "macos"))]
fn knobs_chord(rt: &mut Runtime<Ui>) {
    rt.key(KeyEvent {
        key: Key::Command('k'),
        mods: Mods {
            ctrl: true,
            alt: true,
            logo: cfg!(target_os = "macos"),
            shift: !cfg!(target_os = "macos"),
            ..Mods::default()
        },
    });
    settle(rt);
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn stable_ignores_knobs_chord() {
    let _stable = crate::dev_build::pretend_stable();
    let mut rt = runtime("mac-settings", PANE);
    knobs_chord(&mut rt);
    assert!(rt.find("knobs-layer").is_none());
    assert!(!rt.state.find.open);
}

#[cfg(hex_live_knobs)]
#[test]
fn live_knobs_edit_copy_reset_undo_and_pick() {
    {
        let scene = "mac-settings";
        let mut rt = runtime(scene, PANE);
        let clipboard = rune::clipboard::memory();
        rt.use_clipboard(&clipboard);
        let initial = rt.state.settings.clone();
        let width = rect(&rt, "sidebar")[2];
        assert!(rt.find("knobs-panel").is_none());
        knobs_chord(&mut rt);
        assert!(rt.find("knobs-panel").is_some());
        assert_eq!(rect(&rt, "sidebar")[2], width);
        tap(&mut rt, "knobs-knob-0");
        let edited = rect(&rt, "sidebar")[2];
        assert!(edited > width);
        tap(&mut rt, "knobs-copy");
        assert!(
            clipboard
                .text()
                .unwrap()
                .contains(&format!("Sidebar width = {edited}"))
        );
        tap(&mut rt, "knobs-reset");
        assert_eq!(rect(&rt, "sidebar")[2], width);
        tap(&mut rt, "knobs-undo");
        assert_eq!(rect(&rt, "sidebar")[2], edited);
        tap(&mut rt, "knobs-repick");
        let search = "find-settings";
        let (x, y) = rt.find(search).unwrap();
        rt.pointer_move(x, y);
        settle(&mut rt);
        tap(&mut rt, search);
        assert_eq!(rt.state.knobs.group.as_deref(), Some("Search"));
        tap(&mut rt, "knobs-knob-0");
        assert_eq!(rect(&rt, search)[3], 38.0);
        press(&mut rt, Key::Escape);
        settle(&mut rt);
        assert!(rt.find("knobs-panel").is_none());
        assert_eq!(rect(&rt, "sidebar")[2], edited);
        assert!(initial == rt.state.settings);
        assert_eq!(rect(&runtime(scene, PANE), "sidebar")[2], width);
    }
}

#[cfg(hex_live_knobs)]
#[test]
fn live_knobs_dock_beside_the_window_and_keep_edits_on_resize() {
    let wide = (PANE.0 + rune_knobs::SIDE_W, PANE.1);
    let mut rt = runtime("mac-settings", wide);
    assert_eq!(rect(&rt, "window")[2], wide.0);
    knobs_chord(&mut rt);
    assert_eq!(rect(&rt, "window")[2], PANE.0);
    assert_eq!(rect(&rt, "knobs-panel")[0], PANE.0);
    tap(&mut rt, "knobs-sec-0/head");
    tap(&mut rt, "knobs-knob-0");
    let width = rect(&rt, "sidebar")[2];
    assert!(width > METRICS.sidebar_w);
    rt.set_viewport(PANE, 2.0);
    settle(&mut rt);
    assert!(rt.find("knobs-layer").is_some());
    assert_eq!(rect(&rt, "sidebar")[2], width);
    rt.set_viewport(wide, 2.0);
    settle(&mut rt);
    assert_eq!(rect(&rt, "sidebar")[2], width);
    knobs_chord(&mut rt);
    assert_eq!(rect(&rt, "window")[2], wide.0);
}

#[cfg(hex_live_knobs)]
#[test]
fn live_knobs_can_tune_the_open_search_palette() {
    let mut rt = runtime("mac-settings-search", PANE);
    knobs_chord(&mut rt);
    assert!(rt.state.find.open);
    tap(&mut rt, "knobs-group");
    tap(&mut rt, "knobs-group-hit-4");
    tap(&mut rt, "knobs-knob-4");
    assert!(rt.state.find.open);
    assert_eq!(rect(&rt, "find-field")[3], 36.0);
}

#[cfg(hex_live_knobs)]
fn pick_at(rt: &mut Runtime<Ui>, x: f32, y: f32, group: &str) -> [f32; 4] {
    tap(rt, "knobs-repick");
    rt.pointer_move(x, y);
    settle(rt);
    let outline = rect(rt, "settings-outline");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(rt);
    assert_eq!(rt.state.knobs.group.as_deref(), Some(group), "at {x}, {y}");
    assert!(!rt.state.knobs.picking);
    outline
}

#[cfg(hex_live_knobs)]
fn pick_part(rt: &mut Runtime<Ui>, key: &str, group: &str) {
    let [x, y, w, h] = rect(rt, key);
    pick_at(rt, x + w / 2.0, y + h / 2.0, group);
}

#[cfg(hex_live_knobs)]
#[test]
fn live_knobs_shared_controls_pick_edit_and_reset() {
    for (scene, target, group, measured, axis) in [
        #[cfg(all(target_os = "macos", hex_capture))]
        (
            "mac-history",
            "history-entry2",
            "List rows",
            "history-entry2",
            3,
        ),
        #[cfg(all(target_os = "macos", hex_capture))]
        (
            "mac-history",
            "search-row",
            "Reading panes",
            "list-column",
            2,
        ),
        (
            "history-empty",
            "history-empty/badge",
            "Empty states",
            "history-empty/badge",
            2,
        ),
        (
            "output-english-local",
            "local-delete",
            "Buttons",
            "local-delete",
            3,
        ),
        (
            "output-english-local",
            "claude-backup/copy/description",
            "Descriptions",
            "claude-backup/copy/description",
            1,
        ),
    ] {
        let mut rt = runtime(scene, (1120.0, 840.0));
        let settings = rt.state.settings.clone();
        knobs_chord(&mut rt);
        let original = rect(&rt, measured);
        pick_part(&mut rt, target, group);
        tap(&mut rt, "knobs-knob-0");
        assert_ne!(
            rect(&rt, measured)[axis],
            original[axis],
            "{scene}: {target}"
        );
        tap(&mut rt, "knobs-reset");
        assert_eq!(rect(&rt, measured), original, "{scene}: {target}");
        assert!(settings == rt.state.settings);
    }
}

#[cfg(hex_live_knobs)]
#[test]
fn live_knobs_pick_heading_gap_edit_and_reset() {
    {
        let (scene, group, heading) = ("mac-settings", "audio", "header");
        let mut rt = runtime(scene, (1100.0, 880.0));
        settle(&mut rt);
        let settings = rt.state.settings.clone();
        knobs_chord(&mut rt);
        let key = format!("{group}/card");
        let [x, y, w, _] = rect(&rt, &key);
        let [_, top, _, h] = rect(&rt, &format!("{group}/{heading}"));
        let gap = 8.0;
        assert_eq!(y - top - h, gap, "{scene} {group}");
        // Near the edge, away from the heading's text and any accessories.
        let band = pick_at(&mut rt, x + 2.0, y - 2.0, "Groups");
        assert_eq!(band, [x, y - gap, w, gap], "{scene} {group}");
        let (sx, sy) = rt.find("knobs-knob-1").unwrap();
        rt.pointer_down(sx, sy);
        rt.pointer_move(sx + 80.0, sy);
        rt.pointer_up(sx + 80.0, sy);
        settle(&mut rt);
        assert!(rect(&rt, &key)[1] > y, "{scene} {group}");
        assert!(rt.state.knobs.values.contains_key("Heading to group gap"));
        assert!(!rt.state.knobs.values.contains_key("Gap between groups"));
        tap(&mut rt, "knobs-reset");
        assert_eq!(rect(&rt, &key)[1], y, "{scene} {group}");
        assert!(settings == rt.state.settings);
    }
}

#[cfg(hex_live_knobs)]
#[test]
fn live_knobs_pick_view_title_gap_edit_and_reset() {
    {
        let (scene, first, next) = ("mac-settings", "basics", "audio/header");
        let mut rt = runtime(scene, (1100.0, 880.0));
        settle(&mut rt);
        knobs_chord(&mut rt);
        let title = rect(&rt, "pane-title");
        let bottom = title[1] + title[3];
        let [x, y, w, h] = rect(&rt, first);
        let following = rect(&rt, next)[1] - y;
        let settings = rt.state.settings.clone();
        for py in [bottom + 2.0, y - 2.0] {
            let band = pick_at(&mut rt, x + 4.0, py, "Groups");
            assert_eq!(band, [x, bottom, w, y - bottom], "{scene}");
        }
        tap(&mut rt, "knobs-knob-2");
        let moved = rect(&rt, first)[1];
        assert_ne!(moved - bottom, y - bottom, "{scene}");
        assert_eq!(rect(&rt, first), [x, moved, w, h]);
        assert_eq!(rect(&rt, next)[1] - moved, following);
        assert_eq!(rect(&rt, "pane-title"), title);
        assert!(rt.state.knobs.values.contains_key("Gap below view title"));
        tap(&mut rt, "knobs-reset");
        assert_eq!(rect(&rt, first), [x, y, w, h]);
        assert!(settings == rt.state.settings);
    }
}
