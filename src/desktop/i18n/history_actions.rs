//! Labs › History actions: the Labs card, the detail card's Compare view,
//! and its Transform and copy row.
//!
//! Not yet reviewed by native speakers, like their neighbouring tables.

/// Columns: Polish, Chinese (Simplified), Japanese, German, Spanish, Ukrainian.
#[rustfmt::skip]
pub(super) const TRANSLATIONS: &[(&str, [&str; 6])] = &[
    ("Compare", ["Porównaj", "对比", "比べる", "Vergleichen", "Comparar", "Порівняти"]),
    ("Hide compare", ["Ukryj porównanie", "隐藏对比", "比較を隠す", "Vergleich ausblenden", "Ocultar comparación", "Сховати порівняння"]),
];

pub(super) const FRENCH: &[(&str, &str)] = &[
    ("Compare", "Comparer"),
    ("Hide compare", "Masquer la comparaison"),
];

pub(super) const PORTUGUESE: &[(&str, &str)] = &[
    ("Compare", "Comparar"),
    ("Hide compare", "Ocultar comparação"),
];

pub(super) const RUSSIAN: &[(&str, &str)] = &[
    ("Compare", "Сравнить"),
    ("Hide compare", "Скрыть сравнение"),
];

pub(super) const HUNGARIAN: &[(&str, &str)] = &[
    ("Compare", "Összehasonlítás"),
    ("Hide compare", "Összehasonlítás elrejtése"),
];

pub(super) const TURKISH: &[(&str, &str)] = &[
    ("Compare", "Karşılaştır"),
    ("Hide compare", "Karşılaştırmayı gizle"),
];
