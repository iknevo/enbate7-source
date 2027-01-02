//! Labs › Dictate from menu bar's strings: the card that turns the lab on and
//! the menu bar row it adds. Kept beside the main table so it stays under the
//! source cap.
//!
//! Not yet reviewed by native speakers, like their neighbouring tables.

/// Columns: Polish, Chinese (Simplified), Japanese, German, Spanish, Ukrainian.
#[rustfmt::skip]
pub(super) const TRANSLATIONS: &[(&str, [&str; 6])] = &[
    ("Open {}", ["Otwórz {}", "打开 {}", "{} を開く", "{} öffnen", "Abrir {}", "Відкрити {}"]),
];

pub(super) const FRENCH: &[(&str, &str)] = &[("Open {}", "Ouvrir {}")];

pub(super) const PORTUGUESE: &[(&str, &str)] = &[("Open {}", "Abrir o {}")];

pub(super) const RUSSIAN: &[(&str, &str)] = &[("Open {}", "Открыть {}")];

pub(super) const HUNGARIAN: &[(&str, &str)] = &[("Open {}", "Megnyitás: {}")];

pub(super) const TURKISH: &[(&str, &str)] = &[("Open {}", "Aç: {}")];
