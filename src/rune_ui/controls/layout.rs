//! The spacing, type and panel every settings view shares.
use rune::{El, TextStyle, col, row, text};

use super::{METRICS, Paint};

/// A settings row's title.
pub(in crate::rune_ui) fn row_title(p: Paint) -> TextStyle {
    p.row_title()
}

/// A settings row's description line.
pub(in crate::rune_ui) fn row_description(p: Paint) -> TextStyle {
    p.k.ty.text_xsmall
}

/// A settings row's horizontal padding.
pub(in crate::rune_ui) fn row_px(p: Paint) -> f32 {
    tune!(p, row_px, METRICS.row_px)
}

/// A row's description line. The row reads it to assistive technology as
/// its description ([`described`]), so the line itself stays out of the
/// tree.
pub(super) fn described_copy(p: Paint, copy: impl Into<String>, color: rune::Color) -> El {
    let ink = if color == p.muted() {
        tune!(p, desc_ink, heading_color, color)
    } else {
        color
    };
    pickable!(Description, text(copy.into()))
        .key("description")
        .font(tune!(p, desc_font, description_type, row_description(p)))
        .color(ink)
        .wrap()
        .a11y_hidden()
}

/// A section heading's type.
pub(super) fn heading_font(p: Paint) -> TextStyle {
    p.title().lh(p.row_title().line_px())
}

impl Paint {
    /// Records the window's current zoomed viewport for responsive layouts.
    pub(in crate::rune_ui) fn viewport(self, viewport: (f32, f32)) -> Self {
        Self { viewport, ..self }
    }

    pub(super) fn heading_inset(self) -> f32 {
        tune!(self, heading_pad, METRICS.row_px)
    }

    /// A section label: above its card, on the page's text edge. Screen
    /// readers move between sections by it.
    pub(in crate::rune_ui) fn section_label(self, title: &str) -> El {
        let label = text(title);
        #[cfg(hex_live_knobs)]
        let label = label.data(super::super::knobs::Part::Heading);
        label
            .key("header")
            .role("heading")
            .level(2)
            .font(tune!(self, heading_font, heading_type, heading_font(self)))
            .color(tune!(self, heading_ink, heading_color, self.muted()))
    }
    /// Let the taller of the label and its actions set the height. The gap to the
    /// card belongs below both, including when a translated title wraps.
    pub(in crate::rune_ui) fn section_header(self, title: &str, accessory: El) -> El {
        row()
            .key("header-row")
            .mx(self.heading_inset())
            .gap(8.0)
            .center_y()
            .child(self.section_label(title).grow(1.0).shrink().wrap())
            .child(accessory)
    }
}

/// The content panel: bordered, on the theme's large corner.
pub(in crate::rune_ui) fn panel_surface(p: Paint, panel: El) -> El {
    panel
        .radius(tune!(p, panel_radius, corner, p.k.radius.lg))
        .border(p.hair, p.k.c.border_weak)
        // Children sit inside the border, so their fills never paint over it.
        .padding(p.hair + tune!(p, panel_inset, 0.0))
}

/// A page of cards. Section labels and their controls sit `row_px` in.
pub(in crate::rune_ui) fn page(p: Paint, key: &str) -> El {
    let page = col().key(key).px(page_edge(p)).gap(section_gap(p));
    #[cfg(hex_live_knobs)]
    let page = page.data(super::super::knobs::Part::Page {
        inset: page_edge(p),
        gap: section_gap(p),
    });
    page
}

/// The space between a page's sections.
fn section_gap(p: Paint) -> f32 {
    tune!(p, section_gap, METRICS.section_gap)
}

/// Where a pane's title and its groups start.
pub(in crate::rune_ui) fn page_edge(p: Paint) -> f32 {
    tune!(p, edge, METRICS.edge())
}

/// A section header and its card, including the original agent card which
/// keeps its own gap even when painted with the new theme.
pub(in crate::rune_ui) fn section_stack(key: &str, gap: f32) -> El {
    let section = col().key(key).gap(gap);
    #[cfg(hex_live_knobs)]
    let section = section.data(super::super::knobs::Part::Section { gap });
    section
}

/// Between a section's heading and its card.
pub(in crate::rune_ui) fn label_gap(p: Paint) -> f32 {
    tune!(p, label_gap, METRICS.label_gap)
}
