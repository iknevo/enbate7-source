//! Labs › Only my languages: its Labs card, and General › Language's row
//! of the languages Auto picks among.
//!
//! Not yet reviewed by native speakers, like their neighbouring tables.

/// Columns: Polish, Chinese (Simplified), Japanese, German, Spanish, Ukrainian.
#[rustfmt::skip]
pub(super) const TRANSLATIONS: &[(&str, [&str; 6])] = &[
    ("Your languages", ["Twoje języki", "你的语言", "あなたの言語", "Deine Sprachen", "Tus idiomas", "Ваші мови"]),
    ("Auto only picks from these", ["Auto wybiera tylko spośród nich", "“自动”只从这些中选择", "自動はこの中からだけ選びます", "Automatisch wählt nur aus diesen", "Automático solo elige entre estos", "«Авто» обирає лише з-поміж них"]),
    ("Blocks alphabets these languages don't use", ["Blokuje alfabety, których te języki nie używają", "屏蔽这些语言不使用的文字", "これらの言語が使わない文字をブロックします", "Blockiert Alphabete, die diese Sprachen nicht nutzen", "Bloquea los alfabetos que estos idiomas no usan", "Блокує абетки, яких ці мови не використовують"]),
    ("Any language", ["Dowolny język", "任意语言", "すべての言語", "Jede Sprache", "Cualquier idioma", "Будь-яка мова"]),
];

#[rustfmt::skip]
pub(super) const FRENCH: &[(&str, &str)] = &[
    ("Your languages", "Vos langues"),
    ("Auto only picks from these", "Auto ne choisit que parmi celles-ci"),
    ("Blocks alphabets these languages don't use", "Bloque les alphabets que ces langues n'utilisent pas"),
    ("Any language", "N'importe quelle langue"),
];

#[rustfmt::skip]
pub(super) const PORTUGUESE: &[(&str, &str)] = &[
    ("Your languages", "Seus idiomas"),
    ("Auto only picks from these", "O Automático só escolhe entre estes"),
    ("Blocks alphabets these languages don't use", "Bloqueia os alfabetos que esses idiomas não usam"),
    ("Any language", "Qualquer idioma"),
];

#[rustfmt::skip]
pub(super) const RUSSIAN: &[(&str, &str)] = &[
    ("Your languages", "Ваши языки"),
    ("Auto only picks from these", "«Авто» выбирает только из них"),
    ("Blocks alphabets these languages don't use", "Блокирует алфавиты, которые эти языки не используют"),
    ("Any language", "Любой язык"),
];

#[rustfmt::skip]
pub(super) const HUNGARIAN: &[(&str, &str)] = &[
    ("Your languages", "Az Ön nyelvei"),
    ("Auto only picks from these", "Az automatikus mód csak ezek közül választ"),
    ("Blocks alphabets these languages don't use", "Letiltja azokat az ábécéket, amelyeket ezek a nyelvek nem használnak"),
    ("Any language", "Bármely nyelv"),
];

#[rustfmt::skip]
pub(super) const TURKISH: &[(&str, &str)] = &[
    ("Your languages", "Dilleriniz"),
    ("Auto only picks from these", "Otomatik yalnızca bunlar arasından seçer"),
    ("Blocks alphabets these languages don't use", "Bu dillerin kullanmadığı alfabeleri engeller"),
    ("Any language", "Herhangi bir dil"),
];
