//! Labs › Rise and fall sounds strings: the Labs card title and summary, and
//! the set's name and character in the sound picker.
//!
//! Not yet reviewed by native speakers, like their neighbouring tables.

/// Columns: Polish, Chinese (Simplified), Japanese, German, Spanish, Ukrainian.
#[rustfmt::skip]
pub(super) const TRANSLATIONS: &[(&str, [&str; 6])] = &[
    ("Rise and fall", ["Wznoszenie i opadanie", "升降", "上昇と下降", "Steigen und Fallen", "Subida y bajada", "Підйом і спад"]),
    ("A rising start and a lower, falling stop", ["Wznoszący się początek i niższe, opadające zakończenie", "上扬的开始音，更低的下行结束音", "上がっていく開始音と、低く下がる停止音", "Ein steigender Start und ein tieferer, fallender Stopp", "Un inicio ascendente y un final más grave y descendente", "Висхідний початок і нижча, низхідна зупинка"]),
];

pub(super) const FRENCH: &[(&str, &str)] = &[
    ("Rise and fall", "Montée et descente"),
    (
        "A rising start and a lower, falling stop",
        "Un début montant et un arrêt plus grave et descendant",
    ),
];

pub(super) const PORTUGUESE: &[(&str, &str)] = &[
    ("Rise and fall", "Subida e descida"),
    (
        "A rising start and a lower, falling stop",
        "Um início ascendente e um fim mais grave e descendente",
    ),
];

pub(super) const RUSSIAN: &[(&str, &str)] = &[
    ("Rise and fall", "Подъём и спад"),
    (
        "A rising start and a lower, falling stop",
        "Восходящий старт и более низкая нисходящая остановка",
    ),
];

pub(super) const HUNGARIAN: &[(&str, &str)] = &[
    ("Rise and fall", "Emelkedés és ereszkedés"),
    (
        "A rising start and a lower, falling stop",
        "Emelkedő kezdés és mélyebb, ereszkedő leállás",
    ),
];

pub(super) const TURKISH: &[(&str, &str)] = &[
    ("Rise and fall", "Yükseliş ve alçalış"),
    (
        "A rising start and a lower, falling stop",
        "Yükselen bir başlangıç ve daha pes, alçalan bir bitiş",
    ),
];
