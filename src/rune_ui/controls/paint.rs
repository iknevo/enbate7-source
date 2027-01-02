//! Shared paint context: themed `rune-kit` tokens, hairline pixel width,
//! landing-row highlight state, and zoomed viewport size.

use std::sync::LazyLock;

use rune::{Color, El, TextStyle};
use rune_kit::Kit;

use super::{DESCRIPTION, DISPLAY, METRICS};

/// Everything a control needs to paint itself.
#[derive(Clone, Copy)]
pub(crate) struct Paint {
    #[cfg(hex_live_knobs)]
    pub(in crate::rune_ui) tuning: Option<crate::rune_ui::knobs::Values>,
    pub(in crate::rune_ui) k: &'static Kit,
    pub(in crate::rune_ui) hair: f32,
    /// The row settings search just opened, shaded while it lands.
    pub(in crate::rune_ui) landing: Option<&'static str>,
    /// The zoomed window viewport in view points, or `(0.0, 0.0)` off-window.
    pub(in crate::rune_ui) viewport: (f32, f32),
}

fn window_kit(dark: bool) -> Kit {
    let mut kit = crate::rune_ui::theme::kit(dark).clone();
    kit.metrics.segmented = Some(rune_kit::SegmentedMetrics {
        inset: kit.radius.md - kit.radius.sm,
        gap: 2.0,
        ..rune_kit::SegmentedMetrics::kit(&kit)
    });
    kit
}

impl Paint {
    pub(in crate::rune_ui) fn new(dark: bool, scale: f32) -> Self {
        Self {
            k: crate::rune_ui::theme::kit(dark),
            hair: 1.0 / scale,
            #[cfg(hex_live_knobs)]
            tuning: None,
            landing: None,
            viewport: (0.0, 0.0),
        }
    }

    /// The window gives each segment a groove, so a 6 pt track encloses a
    /// 4 pt indicator.
    pub(in crate::rune_ui) fn window(dark: bool, scale: f32) -> Self {
        static DARK: LazyLock<Kit> = LazyLock::new(|| window_kit(true));
        static LIGHT: LazyLock<Kit> = LazyLock::new(|| window_kit(false));
        Self {
            k: if dark { &DARK } else { &LIGHT },
            hair: 1.0 / scale,
            #[cfg(hex_live_knobs)]
            tuning: None,
            landing: None,
            viewport: (0.0, 0.0),
        }
    }

    /// Shades the row keyed `key` while settings search lands on it.
    pub(in crate::rune_ui) fn landing(self, key: Option<&'static str>) -> Self {
        Self {
            landing: key,
            ..self
        }
    }

    /// The icon sits on the title's first line even when the explanation wraps.
    pub(in crate::rune_ui) fn row_icon(self, glyph: &'static rune::Icon) -> El {
        let size = tune!(self, row_icon, METRICS.icon);
        rune::icon(glyph, size)
            .key("icon")
            .mt((self.row_title().line_px() - size) / 2.0)
            .color(self.k.c.icon_muted)
            .a11y_hidden()
    }

    /// Section and kind detail titles.
    pub(in crate::rune_ui) fn title(self) -> TextStyle {
        self.k.ty.body_medium
    }
    /// Pane, setup and sheet titles, and headline stat numbers.
    #[allow(dead_code)]
    pub(in crate::rune_ui) fn display(self) -> TextStyle {
        DISPLAY
    }
    /// A row’s value (value button, borderless select).
    pub(in crate::rune_ui) fn label(self) -> TextStyle {
        self.k.ty.ui_medium.lh(16.0)
    }
    /// Row title and sidebar item.
    #[allow(dead_code)]
    pub(in crate::rune_ui) fn row_title(self) -> TextStyle {
        self.k.ty.ui
    }
    /// List item title, capsule title, capsule primary row, and button label.
    #[allow(dead_code)]
    pub(in crate::rune_ui) fn strong(self) -> TextStyle {
        self.k.ty.ui_medium
    }
    /// Selection brings the current name forward; secondary lines stay put.
    pub(in crate::rune_ui) fn item_title(self, selected: bool) -> TextStyle {
        if selected {
            self.strong()
        } else {
            self.row_title()
        }
    }
    /// Note, detail meta, capsule detail/summary, and empty-state hints.
    #[allow(dead_code)]
    pub(in crate::rune_ui) fn description(self) -> TextStyle {
        DESCRIPTION
    }
    /// List item meta, sidebar footer, and compact hints.
    #[allow(dead_code)]
    pub(in crate::rune_ui) fn meta(self) -> TextStyle {
        self.k.ty.small
    }
    /// Timer, elapsed time, and countdown (`ui_medium` with tabular numerals).
    #[allow(dead_code)]
    pub(in crate::rune_ui) fn clock(self) -> TextStyle {
        self.tabular(self.k.ty.ui_medium)
    }
    /// Applies tabular numerals (`'tnum' 1`) so digits changing in place or
    /// stacked in a column stay aligned.
    #[allow(dead_code)]
    pub(in crate::rune_ui) fn tabular(self, style: TextStyle) -> TextStyle {
        style.features("'tnum' 1")
    }
    pub(in crate::rune_ui) fn text(self) -> Color {
        self.k.c.text_base
    }
    pub(in crate::rune_ui) fn muted(self) -> Color {
        self.k.c.text_muted
    }
    pub(in crate::rune_ui) fn faint(self) -> Color {
        self.k.c.text_faint
    }
    /// A persistent selection is one step past hover. Use the kit's
    /// translucent pressed tone so that step holds on the sidebar, panel
    /// and popovers alike, including in the light theme.
    pub(in crate::rune_ui) fn selection(self) -> Color {
        self.k.c.pressed
    }
    pub(in crate::rune_ui) fn danger(self) -> Color {
        self.k.c.danger.fg
    }
    pub(in crate::rune_ui) fn success(self) -> Color {
        self.k.c.success.fg
    }
    pub(in crate::rune_ui) fn warning(self) -> Color {
        self.k.c.warning.fg
    }
    pub(in crate::rune_ui) fn accent(self) -> Color {
        self.k.c.text_accent
    }
}
