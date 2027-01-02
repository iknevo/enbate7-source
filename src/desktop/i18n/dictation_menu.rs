//! Labs › Dictate from menu bar's strings: the card that turns the lab on and
//! the menu bar row it adds. Kept beside the main table so it stays under the
//! source cap.
//!
//! Not yet reviewed by native speakers, like their neighbouring tables.

/// Columns: Polish, Chinese (Simplified), Japanese, German, Spanish, Ukrainian.
#[rustfmt::skip]
pub(super) const TRANSLATIONS: &[(&str, [&str; 6])] = &[
    ("Open {}", ["Otwórz {}", "打开 {}", "{} を開く", "{} öffnen", "Abrir {}", "Відкрити {}"]),
    ("Start dictation", ["Rozpocznij dyktowanie", "开始听写", "音声入力を開始", "Diktat starten", "Iniciar dictado", "Почати диктування"]),
    ("Stop dictation", ["Zatrzymaj dyktowanie", "停止听写", "音声入力を停止", "Diktat beenden", "Detener dictado", "Зупинити диктування"]),
];

pub(super) const FRENCH: &[(&str, &str)] = &[
    ("Open {}", "Ouvrir {}"),
    ("Start dictation", "Démarrer la dictée"),
    ("Stop dictation", "Arrêter la dictée"),
];

pub(super) const PORTUGUESE: &[(&str, &str)] = &[
    ("Open {}", "Abrir o {}"),
    ("Start dictation", "Iniciar ditado"),
    ("Stop dictation", "Parar ditado"),
];

pub(super) const RUSSIAN: &[(&str, &str)] = &[
    ("Open {}", "Открыть {}"),
    ("Start dictation", "Начать диктовку"),
    ("Stop dictation", "Остановить диктовку"),
];

pub(super) const HUNGARIAN: &[(&str, &str)] = &[
    ("Open {}", "Megnyitás: {}"),
    ("Start dictation", "Diktálás indítása"),
    ("Stop dictation", "Diktálás leállítása"),
];

pub(super) const TURKISH: &[(&str, &str)] = &[
    ("Open {}", "Aç: {}"),
    ("Start dictation", "Dikteyi başlat"),
    ("Stop dictation", "Dikteyi durdur"),
];
