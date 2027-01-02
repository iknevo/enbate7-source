//! Cross-platform wiring for the unified History, its clear label, and its
//! search field.

use rune::El;
use rune_kit::TextInput;

use crate::desktop::i18n::tr;
use crate::rune_ui::{Paint, Ui};

/// Whether History draws the unified pane.
pub(super) fn use_unified(ui: &Ui, p: Paint) -> bool {
    let _ = p;
    #[cfg(hex_capture)]
    {
        ui.history.unified.enabled
    }
    #[cfg(not(hex_capture))]
    {
        let _ = ui;
        false
    }
}

/// Whether the window should poll unified History.
pub(in crate::rune_ui) fn should_poll(ui: &Ui) -> bool {
    #[cfg(hex_capture)]
    {
        ui.history.unified.enabled
    }
    #[cfg(not(hex_capture))]
    {
        let _ = ui;
        false
    }
}

/// What Clear all is called: with the unified pane showing captures too, it
/// says it clears only dictations.
pub(super) fn clear_labels(ui: &Ui) -> (&'static str, &'static str) {
    let label = if should_poll(ui) {
        tr("Clear dictation history")
    } else {
        tr("Clear all history")
    };
    (label, label)
}

/// The History list's search field.
pub(super) fn search_field(ui: &Ui, p: Paint) -> El {
    TextInput::new(&ui.history.search)
        .placeholder(tr("Search history"))
        .width(None)
        .leading_icon(p.k.glyph.search)
        .on_edit(|ui: &mut Ui| &mut ui.history.search)
        .build(p.k)
        .key("history-search")
}
