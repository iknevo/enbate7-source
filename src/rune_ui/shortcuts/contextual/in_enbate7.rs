//! Shortcuts that work while the Enbate7 window is active.

use super::super::{Entry, Ui};
use super::keys;

const GROUP: &str = "In Enbate7";

pub(super) fn append(ui: &Ui, rows: &mut Vec<Entry>) {
    rows.push(Entry::new(
        "shortcuts-enbate7-find-setting",
        GROUP,
        "Find a setting",
        "",
        keys::primary(ui, "K"),
        "search settings command palette find labs ctrl k",
    ));
    rows.push(Entry::new(
        "shortcuts-enbate7-focus-search",
        GROUP,
        "Focus search",
        "",
        keys::primary(ui, "F"),
        "search labs find from general sidebar search command f ctrl f",
    ));
    rows.push(Entry::new(
        "shortcuts-enbate7-open-pane",
        GROUP,
        "Open a pane by position",
        "",
        keys::primary(ui, "1–9"),
        "switch pane sidebar visible number position 1 2 3 4 5 6 7 8 9",
    ));
    if keys::is_mac(ui) {
        rows.push(Entry::new(
            "shortcuts-enbate7-open-settings",
            GROUP,
            "Open Settings",
            "",
            keys::parts(&["⌘", ","]),
            "preferences settings command comma",
        ));
        rows.push(Entry::new(
            "shortcuts-enbate7-close-window",
            GROUP,
            "Close the window",
            "",
            keys::parts(&["⌘", "W"]),
            "close window keep running command w",
        ));
        rows.push(Entry::new(
            "shortcuts-enbate7-minimize",
            GROUP,
            "Minimize",
            "",
            keys::parts(&["⌘", "M"]),
            "minimize window command m",
        ));
        rows.push(Entry::new(
            "shortcuts-enbate7-hide",
            GROUP,
            "Hide Enbate7",
            "",
            keys::parts(&["⌘", "H"]),
            "hide enbate7 window command h",
        ));
        rows.push(Entry::new(
            "shortcuts-enbate7-quit",
            GROUP,
            "Quit Enbate7",
            "",
            keys::parts(&["⌘", "Q"]),
            "quit exit enbate7 command q",
        ));
    } else if keys::is_linux(ui) {
        rows.push(Entry::new(
            "shortcuts-enbate7-quit",
            GROUP,
            "Quit Enbate7",
            "",
            keys::parts(&["Ctrl", "Q"]),
            "quit exit enbate7 ctrl q",
        ));
    }
}
