//! Behaviour and layout tests for the `RefinedNavigation` dev lab.

use super::*;

fn press(rt: &mut rune::Runtime<Ui>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
}

#[test]
fn labs_refined_hides_rail_when_show_enabled_and_restores_category() {
    let mut rt = runtime("mac-labs-refined", true, PANE_SIZE);
    assert!(
        rt.find("labs-tab").is_none(),
        "legacy segmented tabs stay hidden"
    );
    assert!(
        rt.find("labs-rail").is_some(),
        "category rail shows while browsing"
    );
    assert!(rt.find("labs-show-enabled").is_some());

    // Select a category, toggle Show enabled on (rail hides), then toggle off (category restored).
    press(&mut rt, "labs-tab-shortcuts");
    assert_eq!(
        rt.state.lab_store.group,
        Some(crate::labs::Group::Shortcuts)
    );

    press(&mut rt, "labs-show-enabled");
    assert!(rt.state.lab_store.enabled_only);
    assert!(
        rt.find("labs-rail").is_none(),
        "rail hides while Show enabled is active"
    );
    assert_eq!(
        rt.state.lab_store.group,
        Some(crate::labs::Group::Shortcuts),
        "remembered category stays intact while hidden"
    );

    press(&mut rt, "labs-show-enabled");
    assert!(!rt.state.lab_store.enabled_only);
    assert!(rt.find("labs-rail").is_some());
    assert_eq!(
        rt.state.lab_store.group,
        Some(crate::labs::Group::Shortcuts)
    );
}

#[test]
fn labs_refined_empty_state_clears_filters() {
    let mut rt = runtime("mac-labs-refined", true, PANE_SIZE);
    rt.state.lab_store.search = rune::TextEdit::new("zzzz-no-such-lab".to_owned());
    rt.invalidate();
    rt.frame(1.0 / 60.0);
    press(&mut rt, "labs-clear-filters");
    assert!(rt.state.lab_store.search.text.is_empty());
    assert!(!rt.state.lab_store.enabled_only);
    assert_eq!(rt.state.lab_store.group, None);
}

#[test]
fn split_top_rule_applies_to_history_only_when_refined() {
    let off = runtime("history", true, PANE_SIZE);
    assert!(
        off.find("split-top-rule").is_none(),
        "off should stay unchanged"
    );
    let mut on = runtime("history", true, PANE_SIZE);
    on.state.settings.labs.refined_navigation = true;
    on.invalidate();
    on.frame(1.0 / 60.0);
    assert!(
        on.find("split-top-rule").is_some(),
        "on should draw split-top-rule"
    );
}

#[test]
fn stable_build_ignores_saved_refined_navigation() {
    let _stable = crate::dev_build::pretend_stable();
    let rt = runtime("mac-labs-refined", true, PANE_SIZE);
    assert!(
        rt.find("labs-tab").is_some(),
        "stable keeps legacy segmented switch"
    );
    assert!(rt.find("labs-rail").is_none());
    assert!(rt.find("labs-show-enabled").is_none());
}
