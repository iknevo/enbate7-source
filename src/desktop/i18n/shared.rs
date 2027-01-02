//! Words and notices that several pages share, kept beside
//! [`super::TRANSLATIONS`] so the main table stays under the source cap.

/// Columns: Polish, Chinese (Simplified), Japanese, German, Spanish, Ukrainian.
#[rustfmt::skip]
pub(super) const TRANSLATIONS: &[(&str, [&str; 6])] = &[
    ("Today", ["Dzisiaj", "今天", "今日", "Heute", "Hoy", "Сьогодні"]),
    ("Deselect all", ["Odznacz wszystkie", "取消全选", "すべて選択解除", "Alle abwählen", "Deseleccionar todo", "Зняти вибір з усіх"]),
    ("Yesterday", ["Wczoraj", "昨天", "昨日", "Gestern", "Ayer", "Учора"]),
    ("More", ["Więcej", "更多", "その他", "Mehr", "Más", "Більше"]),
    ("Still grey? Fix it", ["Nadal szare? Napraw", "还是灰色的？修复", "まだグレーのまま？修復", "Noch grau? Beheben", "¿Sigue gris? Reparar", "Ще сіре? Виправити"]),
    ("An older Enbate7 entry can keep this off", ["Starszy wpis Enbate7 może to blokować", "旧版 Enbate7 条目可能会导致此项无法开启", "古い Enbate7 の項目が妨げになっている場合があります", "Ein älterer Enbate7-Eintrag kann dies blockieren", "Una entrada anterior de Enbate7 puede impedirlo", "Старий запис Enbate7 може блокувати це"]),
    ("3 steps", ["3 kroki", "3 个步骤", "3 ステップ", "3 Schritte", "3 pasos", "3 кроки"]),
    ("Copy text", ["Kopiuj tekst", "复制文本", "テキストをコピー", "Text kopieren", "Copiar texto", "Копіювати текст"]),
];

#[rustfmt::skip]
pub(super) const FRENCH: &[(&str, &str)] = &[
    ("3 steps", "3 étapes"),
    ("Windows wants your OK in Startup Apps first.", "Windows veut d'abord votre accord dans Applications au démarrage."),
    ("Copy text", "Copier le texte"),
];

#[rustfmt::skip]
pub(super) const PORTUGUESE: &[(&str, &str)] = &[
    ("3 steps", "3 etapas"),
    ("Windows wants your OK in Startup Apps first.", "O Windows quer seu OK primeiro em Aplicativos de inicialização."),
    ("Copy text", "Copiar texto"),
];

#[rustfmt::skip]
pub(super) const RUSSIAN: &[(&str, &str)] = &[
    ("3 steps", "3 шага"),
    ("Windows wants your OK in Startup Apps first.", "Windows сначала хочет вашего согласия в Приложениях автозагрузки."),
    ("Copy text", "Скопировать текст"),
];

#[rustfmt::skip]
pub(super) const HUNGARIAN: &[(&str, &str)] = &[
    ("3 steps", "3 lépés"),
    ("Windows wants your OK in Startup Apps first.", "A Windows előbb az Ön jóváhagyását kéri az Indítópult alkalmazásoknál."),
    ("Copy text", "Szöveg másolása"),
];

#[rustfmt::skip]
pub(super) const TURKISH: &[(&str, &str)] = &[
    ("3 steps", "3 adım"),
    ("Windows wants your OK in Startup Apps first.", "Windows önce Başlangıç Uygulamaları'nda onayınızı istiyor."),
    ("Copy text", "Metni kopyala"),
];
