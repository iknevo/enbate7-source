//! Fixed and contextual shortcuts: keys whose meaning depends on where they
//! are pressed, rather than on a saved shortcut binding.

use super::{Entry, Ui};

mod annotate;
mod in_enbate7;
mod keys;
mod lists;
mod paste_last;

pub(super) fn append(ui: &Ui, rows: &mut Vec<Entry>) {
    // Rows within each group keep this append order; `GROUPS` orders the
    // groups themselves.
    annotate::append(ui, rows);
    paste_last::append(ui, rows);
    in_enbate7::append(ui, rows);
    lists::append(ui, rows);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mac() -> Ui {
        let mut ui = crate::rune_ui::mac_fixture();
        #[cfg(enbate7_capture)]
        {
            ui.settings.capture.enabled = true;
        }
        ui.settings.paste_last_hotkey =
            Some(crate::app_settings::HotkeyBinding::paste_last_default());
        ui.settings.labs.annotate_shortcut_pastes = true;
        ui
    }

    fn catalogue(ui: &Ui) -> Vec<Entry> {
        let mut rows = Vec::new();
        append(ui, &mut rows);
        rows
    }

    fn actions_in(rows: &[Entry], group: &str) -> Vec<&'static str> {
        rows.iter()
            .filter(|entry| entry.group == group)
            .map(|entry| entry.action)
            .collect()
    }

    fn entry<'a>(rows: &'a [Entry], action: &str) -> &'a Entry {
        rows.iter()
            .find(|entry| entry.action == action)
            .unwrap_or_else(|| {
                panic!(
                    "missing action {action:?} in {:?}",
                    rows.iter().map(|entry| entry.action).collect::<Vec<_>>()
                )
            })
    }

    #[test]
    fn every_contextual_row_has_a_unique_prefixed_id_and_copy() {
        let ui = mac();
        let rows = catalogue(&ui);
        assert!(!rows.is_empty());
        let mut ids = std::collections::HashSet::new();
        for entry in &rows {
            assert!(entry.id.starts_with("shortcuts-"), "{}", entry.id);
            assert!(ids.insert(entry.id), "duplicate id {}", entry.id);
            assert!(!entry.group.is_empty());
            assert!(!entry.action.is_empty());
        }
    }

    #[test]
    fn preview_groups_keep_their_actions_and_order() {
        let ui = mac();
        let rows = catalogue(&ui);
        assert_eq!(
            actions_in(&rows, "Annotate"),
            vec![
                "Draw while moving the pointer",
                "Leave drawing mode",
                "Paste when the capsule shows Paste",
            ]
        );
        assert_eq!(
            actions_in(&rows, "Paste Last picker"),
            vec![
                "Select a dictation",
                "Paste selection",
                "Paste by position with search empty",
                "Switch search scope",
                "Remove a character",
                "Switch between processed and raw text",
                "Copy and close",
                "Clear search, then close",
            ]
        );
        assert_eq!(
            actions_in(&rows, "In Enbate7"),
            vec![
                "Find a setting",
                "Focus search",
                "Open a pane by position",
                "Open Settings",
                "Close the window",
                "Minimize",
                "Hide Enbate7",
                "Quit Enbate7",
            ]
        );
        let lists = actions_in(&rows, "Lists and dialogs");
        assert_eq!(
            lists[..5].to_vec(),
            vec![
                "Move selection",
                "Activate selection",
                "Move focus forward",
                "Move focus back",
                "Dismiss a dialog or menu",
            ]
        );
    }

    #[test]
    fn every_platform_uses_its_own_primary_key_and_hides_absent_window_keys() {
        let mut ui = mac();
        let rows = catalogue(&ui);
        assert_eq!(
            entry(&rows, "Find a setting").keys,
            keys::parts(&["⌘", "K"])
        );
        assert_eq!(entry(&rows, "Focus search").keys, keys::parts(&["⌘", "F"]));
        assert_eq!(
            entry(&rows, "Open a pane by position").keys,
            keys::parts(&["⌘", "1–9"])
        );
        assert_eq!(entry(&rows, "Open Settings").keys, keys::parts(&["⌘", ","]));
        assert_eq!(
            entry(&rows, "Close the window").keys,
            keys::parts(&["⌘", "W"])
        );
        assert_eq!(entry(&rows, "Minimize").keys, keys::parts(&["⌘", "M"]));
        assert_eq!(entry(&rows, "Hide Enbate7").keys, keys::parts(&["⌘", "H"]));
        assert_eq!(entry(&rows, "Quit Enbate7").keys, keys::parts(&["⌘", "Q"]));

        ui.platform.caps = crate::rune_ui::platform::Capabilities::LINUX;
        let rows = catalogue(&ui);
        assert_eq!(
            entry(&rows, "Find a setting").keys,
            keys::parts(&["Ctrl", "K"])
        );
        assert_eq!(
            entry(&rows, "Quit Enbate7").keys,
            keys::parts(&["Ctrl", "Q"])
        );
        for hidden in [
            "Open Settings",
            "Close the window",
            "Minimize",
            "Hide Enbate7",
        ] {
            assert!(
                rows.iter().all(|entry| entry.action != hidden),
                "{hidden} should be hidden on Linux"
            );
        }
        assert!(actions_in(&rows, "Paste Last picker").is_empty());

        ui.platform.caps = crate::rune_ui::platform::Capabilities::WINDOWS;
        let rows = catalogue(&ui);
        assert_eq!(
            entry(&rows, "Find a setting").keys,
            keys::parts(&["Ctrl", "K"])
        );
        for hidden in [
            "Open Settings",
            "Close the window",
            "Minimize",
            "Hide Enbate7",
            "Quit Enbate7",
        ] {
            assert!(
                rows.iter().all(|entry| entry.action != hidden),
                "{hidden} should be hidden on Windows"
            );
        }
        assert!(actions_in(&rows, "Paste Last picker").is_empty());
    }

    #[test]
    fn annotate_rows_follow_the_shortcut_and_enabled_state() {
        let mut ui = mac();
        #[cfg(enbate7_capture)]
        {
            use crate::app_settings::{HotkeyBinding, HotkeyKey, HotkeyModifiers};
            let custom = HotkeyBinding {
                modifiers: HotkeyModifiers::default(),
                key: Some(HotkeyKey::named("f9")),
            };
            ui.settings.capture.hotkey = custom;
        }
        let rows = catalogue(&ui);
        assert_eq!(
            entry(&rows, "Paste when the capsule shows Paste").keys,
            keys::parts(&["F9"])
        );

        assert_eq!(
            entry(&rows, "Draw while moving the pointer").keys,
            keys::parts(&[keys::shift(&ui)])
        );
        assert_eq!(
            entry(&rows, "Leave drawing mode").keys,
            keys::parts(&["Esc"])
        );
        assert_eq!(
            entry(&rows, "Paste when the capsule shows Paste").gesture,
            "Tap again"
        );

        // Linux has neither Shift drawing nor a shortcut that pastes.
        ui.platform.caps = crate::rune_ui::platform::Capabilities::LINUX;
        ui.platform.wayland = true;
        let rows = catalogue(&ui);
        assert!(
            rows.iter()
                .all(|entry| entry.action != "Draw while moving the pointer")
        );
        assert!(
            rows.iter()
                .all(|entry| entry.action != "Leave drawing mode")
        );
        assert!(
            rows.iter()
                .all(|entry| entry.action != "Paste when the capsule shows Paste")
        );

        // X11 receives Escape for drawing, Wayland does not.
        ui.platform.wayland = false;
        let rows = catalogue(&ui);
        assert!(
            rows.iter()
                .any(|entry| entry.action == "Leave drawing mode")
        );

        // Windows draws with Shift.
        ui.platform.caps = crate::rune_ui::platform::Capabilities::WINDOWS;
        let rows = catalogue(&ui);
        assert_eq!(
            entry(&rows, "Draw while moving the pointer").keys,
            keys::parts(&["Shift"])
        );
        // Windows' keyboard hook hands the finished capsule the shortcut too
        // (Labs › Shortcut pastes a capture).
        assert_eq!(
            entry(&rows, "Paste when the capsule shows Paste").gesture,
            "Tap again"
        );

        // Turning Annotate off removes them.
        #[cfg(enbate7_capture)]
        {
            ui.settings.capture.enabled = false;
            let rows = catalogue(&ui);
            assert!(actions_in(&rows, "Annotate").is_empty());
        }
    }

    #[test]
    fn paste_last_picker_only_shows_on_mac_with_a_binding() {
        let mut ui = mac();
        assert_eq!(
            entry(&catalogue(&ui), "Copy and close").keys,
            keys::parts(&["⌘", "C"])
        );
        ui.settings.paste_last_hotkey = None;
        assert!(actions_in(&catalogue(&ui), "Paste Last picker").is_empty());
    }

    #[test]
    fn page_groups_follow_the_catalogue_order_without_unknown_tails() {
        let mut ui = mac();
        ui.settings.labs.new_settings_window = true;
        ui.settings.labs.keyboard_shortcuts = true;
        let rows = super::super::entries(&ui);
        let mut groups: Vec<&str> = Vec::new();
        for entry in &rows {
            if groups.last() != Some(&entry.group) {
                groups.push(entry.group);
            }
        }
        assert_eq!(
            groups,
            vec![
                "Dictation",
                "Paste and recover text",
                "Annotate",
                "Paste Last picker",
                "In Enbate7",
                "Lists and dialogs",
                "Recording a shortcut",
            ]
        );
    }
}
