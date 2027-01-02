//! Settings search: the sidebar field (Labs › New settings window) and its
//! results. Not yet reviewed by native speakers, like
//! their neighbouring tables.

/// Columns: Polish, Chinese (Simplified), Japanese, German, Spanish, Ukrainian.
#[rustfmt::skip]
pub(super) const TRANSLATIONS: &[(&str, [&str; 6])] = &[
    ("Annotate is off", ["Adnotacje są wyłączone", "Annotate 已关闭", "Annotate はオフです", "Annotate ist aus", "Annotate está desactivado", "Annotate вимкнено"]),
    ("Enbate7 is still saving what you typed. Try again in a moment.", ["Enbate7 wciąż zapisuje to, co wpisano. Spróbuj ponownie za chwilę.", "Enbate7 仍在保存你输入的内容。请稍后再试。", "Enbate7 はまだ入力内容を保存しています。しばらくしてからもう一度お試しください。", "Enbate7 speichert deine Eingabe noch. Versuche es gleich noch einmal.", "Enbate7 aún está guardando lo que escribiste. Inténtalo de nuevo en un momento.", "Enbate7 ще зберігає введене. Спробуйте ще раз за мить."]),
];

pub(super) const FRENCH: &[(&str, &str)] = &[
    ("Annotate is off", "Annotate est désactivé"),
    (
        "Enbate7 is still saving what you typed. Try again in a moment.",
        "Enbate7 enregistre encore ce que vous avez saisi. Réessayez dans un instant.",
    ),
];

pub(super) const PORTUGUESE: &[(&str, &str)] = &[
    ("Annotate is off", "O Annotate está desativado"),
    (
        "Enbate7 is still saving what you typed. Try again in a moment.",
        "O Enbate7 ainda está salvando o que você digitou. Tente de novo em instantes.",
    ),
];

pub(super) const RUSSIAN: &[(&str, &str)] = &[
    ("Annotate is off", "Annotate выключен"),
    (
        "Enbate7 is still saving what you typed. Try again in a moment.",
        "Enbate7 всё ещё сохраняет введённое. Повторите попытку через мгновение.",
    ),
];

pub(super) const HUNGARIAN: &[(&str, &str)] = &[
    ("Annotate is off", "Az Annotálás ki van kapcsolva"),
    (
        "Enbate7 is still saving what you typed. Try again in a moment.",
        "Az Enbate7 még menti a beírt szöveget. Próbálja újra egy pillanat múlva.",
    ),
];

pub(super) const TURKISH: &[(&str, &str)] = &[
    ("Annotate is off", "Annotate kapalı"),
    (
        "Enbate7 is still saving what you typed. Try again in a moment.",
        "Enbate7 yazdıklarınızı hâlâ kaydediyor. Birazdan tekrar deneyin.",
    ),
];
