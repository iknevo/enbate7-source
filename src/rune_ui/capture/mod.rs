//! The Annotate pane.

mod annotate;
mod shortcuts;

use rune::{Cursor, El, row, text};
use rune_theme_opencode::icons::{CHEVRON_DOWN, CHEVRON_RIGHT};

use super::Ui;
#[cfg(not(target_os = "macos"))]
use super::annotate;
use super::controls::{self, CardRow, METRICS, Paint};
use crate::policy::{Lock, Policy};

/// Disclosure state for the collapsible sections inside the Annotate pane.
#[derive(Default)]
pub(in crate::rune_ui) struct Folds {
    pub(in crate::rune_ui) how_it_works: bool,
}

/// Whether the Annotate pane shows its setup screen instead of settings.
pub(in crate::rune_ui) fn annotate_setup_shown(ui: &Ui) -> bool {
    !ui.settings.capture.enabled && !Policy::current().locks(Lock::Annotate)
}

/// The Annotate pane: its switch, shortcut, retention, folder, transcriber,
/// and optional agent setup.
pub(in crate::rune_ui) fn annotate_pane(ui: &Ui, p: Paint, layer: &mut Vec<El>) -> El {
    annotate::pane(ui, p, layer)
}

/// Polls copied annotations, and the portable folder chooser off macOS.
pub(in crate::rune_ui) fn poll(ui: &mut Ui) -> bool {
    #[cfg(not(target_os = "macos"))]
    let chosen = annotate::folder::poll(ui);
    #[cfg(target_os = "macos")]
    let chosen = false;
    ui.captures.poll() | chosen
}

/// Expands the fold containing `key` when navigating from settings search.
pub(in crate::rune_ui) fn open_fold_for_key(ui: &mut Ui, key: &str) {
    if matches!(
        key,
        "how-start" | "how-draw" | "how-stop" | "annotate-how-it-works"
    ) {
        ui.capture_folds.how_it_works = true;
    }
}

/// A headingless settings card of rows, keyed by the caller.
pub(super) fn options(p: Paint, rows: Vec<impl Into<CardRow>>) -> El {
    controls::card(p, "options", rows)
}

/// Full-width clickable disclosure row placed at the bottom of a card.
pub(super) fn fold_row(
    p: Paint,
    key: &str,
    title: &str,
    summary: Option<&str>,
    open: bool,
    flip: impl Fn(&mut Ui) + 'static,
) -> El {
    let c = &p.k.c;
    let chevron = if open { &CHEVRON_DOWN } else { &CHEVRON_RIGHT };
    let radius = p.k.radius.lg;
    let corners = if open {
        [0.0; 4]
    } else {
        [0.0, 0.0, radius, radius]
    };
    let mut button = row()
        .key(key)
        .role("button")
        .label(title)
        .expanded(open)
        .focusable(true)
        .focus_ring(2.0, 0.0, c.border_focus)
        .w_full()
        .min_h(if p.rows_v2 { 0.0 } else { METRICS.row_h })
        .px(controls::row_px(p))
        .py(if p.rows_v2 { 16.0 } else { 8.0 })
        .gap(8.0)
        .center_y()
        .corners(corners)
        .cursor(Cursor::Pointer)
        .hover(c.hover)
        .press(c.pressed)
        .on_press(flip)
        .child(
            text(title)
                .key("title")
                .font(controls::row_title(p))
                .color(p.muted())
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .truncate()
                .a11y_hidden(),
        );
    if let Some(summary) = summary {
        button = button.a11y_value(summary).child(
            text(summary)
                .key("summary")
                .font(p.tabular(p.description()))
                .color(p.faint())
                .shrink()
                .min_w(0.0)
                .truncate()
                .a11y_hidden(),
        );
    }
    button.child(
        rune::icon(chevron, METRICS.icon)
            .key("chevron")
            .color(c.icon_muted)
            .a11y_hidden(),
    )
}
