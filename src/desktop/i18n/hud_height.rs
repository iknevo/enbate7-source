//! Labs › HUD height's, Labs › Indicator follows mouse's, and Labs › Liquid
//! Glass HUD's strings in the languages whose tables live beside the main one:
//! where the dictation HUD sits and how it renders.
//!
//! Not yet reviewed by native speakers, like their neighbouring tables.

pub(super) const FRENCH: &[(&str, &str)] = &[
    ("Height", "Hauteur"),
    (
        "Lock dictation hands-free",
        "Verrouiller la dictée mains libres",
    ),
    (
        "Finish and transcribe dictation",
        "Terminer et transcrire la dictée",
    ),
];

pub(super) const PORTUGUESE: &[(&str, &str)] = &[
    ("Height", "Altura"),
    ("Lock dictation hands-free", "Travar ditado sem as mãos"),
    (
        "Finish and transcribe dictation",
        "Concluir e transcrever ditado",
    ),
];

pub(super) const RUSSIAN: &[(&str, &str)] = &[
    ("Height", "Высота"),
    (
        "Lock dictation hands-free",
        "Зафиксировать диктовку без рук",
    ),
    (
        "Finish and transcribe dictation",
        "Завершить и транскрибировать диктовку",
    ),
];

/// Hungarian, for the strings above.
pub(super) const HUNGARIAN: &[(&str, &str)] = &[
    ("Height", "Magasság"),
    ("Lock dictation hands-free", "Kéz nélküli diktálás zárolása"),
    (
        "Finish and transcribe dictation",
        "Diktálás befejezése és leiratozása",
    ),
];

pub(super) const TURKISH: &[(&str, &str)] = &[
    ("Height", "Yükseklik"),
    ("Lock dictation hands-free", "Eller serbest dikteyi kilitle"),
    (
        "Finish and transcribe dictation",
        "Dikteyi bitir ve metne dök",
    ),
];
