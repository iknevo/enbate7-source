//! Labs › History actions: the detail card's Compare view, split from the pane to keep that file under the source cap.

use rune::{El, col, row, text};

use super::HistoryEntry;
use crate::desktop::i18n::tr;
use crate::rune_ui::controls::Paint;
use crate::rune_ui::lists::section_label;

/// The entry's cleaned text beside the original transcript it started from.
pub(super) fn compare(p: Paint, entry: &HistoryEntry) -> El {
    let column = |key: &str, label: &str, body: String, color| {
        col()
            .key(key)
            .grow(1.0)
            .gap(6.0)
            .child(section_label(p, "label", label))
            .child(
                text(body)
                    .key("value")
                    .font(p.k.ty.body)
                    .color(color)
                    .wrap(),
            )
    };
    row()
        .key("compare")
        .gap(16.0)
        .child(column(
            "compare-original",
            tr("Original"),
            entry.raw_text.clone(),
            p.muted(),
        ))
        .child(column(
            "compare-cleaned",
            tr("Cleaned"),
            entry.final_text.clone(),
            p.text(),
        ))
}
