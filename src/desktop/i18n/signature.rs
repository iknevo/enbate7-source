//! Labs › Signature's strings, kept beside the main tables so those stay
//! under the source cap. Columns: Polish, Chinese (Simplified), Japanese,
//! German, Spanish, Ukrainian.

/// Columns: Polish, Chinese (Simplified), Japanese, German, Spanish,
/// Ukrainian.
#[rustfmt::skip]
pub(super) const TRANSLATIONS: &[(&str, [&str; 6])] = &[
    ("Use one line", ["Użyj jednego wiersza", "请使用一行", "1 行にしてください", "Verwende eine Zeile", "Usa una sola línea", "Використовуйте один рядок"]),
    (
        "Use 200 characters or fewer",
        [
            "Użyj maksymalnie 200 znaków",
            "请使用不超过 200 个字符",
            "200 文字以内にしてください",
            "Verwende höchstens 200 Zeichen",
            "Usa 200 caracteres o menos",
            "Використовуйте не більше 200 символів",
        ],
    ),
];

#[rustfmt::skip]
pub(super) const FRENCH: &[(&str, &str)] = &[
    ("Use one line", "Utilisez une seule ligne"),
    ("Use 200 characters or fewer", "Utilisez 200 caractères ou moins"),
];

#[rustfmt::skip]
pub(super) const PORTUGUESE: &[(&str, &str)] = &[
    ("Use one line", "Use uma linha só"),
    ("Use 200 characters or fewer", "Use no máximo 200 caracteres"),
];

#[rustfmt::skip]
pub(super) const RUSSIAN: &[(&str, &str)] = &[
    ("Use one line", "Используйте одну строку"),
    ("Use 200 characters or fewer", "Используйте не более 200 символов"),
];

/// Hungarian, for the strings above.
#[rustfmt::skip]
pub(super) const HUNGARIAN: &[(&str, &str)] = &[
    ("Use one line", "Használjon egy sort"),
    ("Use 200 characters or fewer", "Használjon legfeljebb 200 karaktert"),
];

#[rustfmt::skip]
pub(super) const TURKISH: &[(&str, &str)] = &[
    ("Use one line", "Tek satır kullanın"),
    ("Use 200 characters or fewer", "En fazla 200 karakter kullanın"),
];
