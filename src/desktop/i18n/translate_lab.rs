//! Labs › Translate: its Labs card, target language picker, spoken
//! translation controls, status messages, and language names.
//!
//! Not yet reviewed by native speakers, like their neighbouring tables.

/// Columns: Polish, Chinese (Simplified), Japanese, German, Spanish, Ukrainian.
#[rustfmt::skip]
pub(super) const TRANSLATIONS: &[(&str, [&str; 6])] = &[
    ("Spoken language", ["Język mówiony", "所说的语言", "話す言語", "Gesprochene Sprache", "Idioma hablado", "Мова мовлення"]),
    ("Japanese", ["Japoński", "日语", "日本語", "Japanisch", "Japonés", "Японська"]),
    ("Spanish", ["Hiszpański", "西班牙语", "スペイン語", "Spanisch", "Español", "Іспанська"]),
    ("French", ["Francuski", "法语", "フランス語", "Französisch", "Francés", "Французька"]),
    ("German", ["Niemiecki", "德语", "ドイツ語", "Deutsch", "Alemán", "Німецька"]),
    ("Italian", ["Włoski", "意大利语", "イタリア語", "Italienisch", "Italiano", "Італійська"]),
    ("Portuguese", ["Portugalski", "葡萄牙语", "ポルトガル語", "Portugiesisch", "Portugués", "Португальська"]),
    ("Polish", ["Polski", "波兰语", "ポーランド語", "Polnisch", "Polaco", "Польська"]),
    ("Korean", ["Koreański", "韩语", "韓国語", "Koreanisch", "Coreano", "Корейська"]),
];

#[rustfmt::skip]
pub(super) const FRENCH: &[(&str, &str)] = &[
    ("Spoken language", "Langue parlée"),
    ("Japanese", "Japonais"),
    ("Spanish", "Espagnol"),
    ("French", "Français"),
    ("German", "Allemand"),
    ("Italian", "Italien"),
    ("Portuguese", "Portugais"),
    ("Polish", "Polonais"),
    ("Korean", "Coréen"),
];

#[rustfmt::skip]
pub(super) const PORTUGUESE: &[(&str, &str)] = &[
    ("Spoken language", "Idioma falado"),
    ("Japanese", "Japonês"),
    ("Spanish", "Espanhol"),
    ("French", "Francês"),
    ("German", "Alemão"),
    ("Italian", "Italiano"),
    ("Portuguese", "Português"),
    ("Polish", "Polonês"),
    ("Korean", "Coreano"),
];

#[rustfmt::skip]
pub(super) const RUSSIAN: &[(&str, &str)] = &[
    ("Spoken language", "Язык речи"),
    ("Japanese", "Японский"),
    ("Spanish", "Испанский"),
    ("French", "Французский"),
    ("German", "Немецкий"),
    ("Italian", "Итальянский"),
    ("Portuguese", "Португальский"),
    ("Polish", "Польский"),
    ("Korean", "Корейский"),
];

#[rustfmt::skip]
pub(super) const HUNGARIAN: &[(&str, &str)] = &[
    ("Spoken language", "Beszélt nyelv"),
    ("Japanese", "Japán"),
    ("Spanish", "Spanyol"),
    ("French", "Francia"),
    ("German", "Német"),
    ("Italian", "Olasz"),
    ("Portuguese", "Portugál"),
    ("Polish", "Lengyel"),
    ("Korean", "Koreai"),
];

#[rustfmt::skip]
pub(super) const TURKISH: &[(&str, &str)] = &[
    ("Spoken language", "Konuşulan dil"),
    ("Japanese", "Japonca"),
    ("Spanish", "İspanyolca"),
    ("French", "Fransızca"),
    ("German", "Almanca"),
    ("Italian", "İtalyanca"),
    ("Portuguese", "Portekizce"),
    ("Polish", "Lehçe"),
    ("Korean", "Korece"),
];
