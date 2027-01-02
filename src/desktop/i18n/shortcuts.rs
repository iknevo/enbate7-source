//! Labs › Keyboard shortcuts and the Shortcuts pane: the Labs card, filter
//! labels, empty states, group titles, actions, gestures, and spoken key
//! names.
//!
//! Not yet reviewed by native speakers, like their neighbouring tables.

/// Columns: Polish, Chinese (Simplified), Japanese, German, Spanish, Ukrainian.
#[rustfmt::skip]
pub(super) const TRANSLATIONS: &[(&str, [&str; 6])] = &[
    ("Minimize", ["Minimalizuj", "最小化", "最小化", "Minimieren", "Minimizar", "Згорнути"]),
    ("Command", ["Command", "Command", "Command", "Befehl", "Comando", "Command"]),
    ("Option", ["Option", "Option", "Option", "Option", "Option", "Option"]),
    ("Shift", ["Shift", "Shift", "Shift", "Umschalt", "Mayús", "Shift"]),
    ("Control", ["Control", "Control", "Control", "Control", "Control", "Control"]),
    ("Up", ["Góra", "上", "上", "Nach oben", "Arriba", "Вгору"]),
    ("Down", ["Dół", "下", "下", "Nach unten", "Abajo", "Вниз"]),
    ("Return", ["Enter", "回车键", "Return", "Eingabetaste", "Intro", "Enter"]),
    ("Escape", ["Escape", "Escape 键", "Escape キー", "Escape-Taste", "Tecla Escape", "Клавіша Escape"]),
    ("Tab", ["Tab", "Tab", "Tab", "Tabulator", "Tab", "Tab"]),
    ("Backspace", ["Backspace", "退格键", "Backspace", "Rücktaste", "Retroceso", "Backspace"]),
    ("Caps Lock", ["Caps Lock", "Caps Lock", "Caps Lock", "Feststelltaste", "Bloq Mayús", "Caps Lock"]),
    ("Esc", ["Esc", "Esc", "Esc", "Esc", "Esc", "Esc"]),
    ("Ctrl", ["Ctrl", "Ctrl", "Ctrl", "Strg", "Ctrl", "Ctrl"]),
    ("Space", ["Spacja", "空格键", "スペース", "Leertaste", "Espacio", "Пробіл"]),
    ("Home", ["Home", "Home", "Home", "Pos1", "Inicio", "Home"]),
    ("End", ["End", "End", "End", "Ende", "Fin", "End"]),
];

#[rustfmt::skip]
pub(super) const FRENCH: &[(&str, &str)] = &[
    ("Minimize", "Réduire"),
    ("Command", "Commande"),
    ("Option", "Option"),
    ("Shift", "Majuscule"),
    ("Control", "Control"),
    ("Up", "Haut"),
    ("Down", "Bas"),
    ("Return", "Entrée"),
    ("Escape", "Touche Échap"),
    ("Tab", "Tabulation"),
    ("Backspace", "Retour arrière"),
    ("Caps Lock", "Verr. maj."),
    ("Esc", "Échap"),
    ("Ctrl", "Ctrl"),
    ("Space", "Espace"),
    ("Home", "Origine"),
    ("End", "Fin"),
];

#[rustfmt::skip]
pub(super) const PORTUGUESE: &[(&str, &str)] = &[
    ("Minimize", "Minimizar"),
    ("Command", "Command"),
    ("Option", "Option"),
    ("Shift", "Shift"),
    ("Control", "Control"),
    ("Up", "Cima"),
    ("Down", "Baixo"),
    ("Return", "Enter"),
    ("Escape", "Tecla Esc"),
    ("Tab", "Tab"),
    ("Backspace", "Backspace"),
    ("Caps Lock", "Caps Lock"),
    ("Esc", "Esc"),
    ("Ctrl", "Ctrl"),
    ("Space", "Espaço"),
    ("Home", "Home"),
    ("End", "End"),
];

#[rustfmt::skip]
pub(super) const RUSSIAN: &[(&str, &str)] = &[
    ("Minimize", "Свернуть"),
    ("Command", "Command"),
    ("Option", "Option"),
    ("Shift", "Shift"),
    ("Control", "Control"),
    ("Up", "Вверх"),
    ("Down", "Вниз"),
    ("Return", "Enter"),
    ("Escape", "Клавиша Escape"),
    ("Tab", "Tab"),
    ("Backspace", "Backspace"),
    ("Caps Lock", "Caps Lock"),
    ("Esc", "Esc"),
    ("Ctrl", "Ctrl"),
    ("Space", "Пробел"),
    ("Home", "Home"),
    ("End", "End"),
];

#[rustfmt::skip]
pub(super) const HUNGARIAN: &[(&str, &str)] = &[
    ("Minimize", "Kis méret"),
    ("Command", "Command"),
    ("Option", "Option"),
    ("Shift", "Shift"),
    ("Control", "Control"),
    ("Up", "Fel"),
    ("Down", "Le"),
    ("Return", "Enter"),
    ("Escape", "Esc billentyű"),
    ("Tab", "Tab"),
    ("Backspace", "Backspace"),
    ("Caps Lock", "Caps Lock"),
    ("Esc", "Esc"),
    ("Ctrl", "Ctrl"),
    ("Space", "Szóköz"),
    ("Home", "Home"),
    ("End", "End"),
];

#[rustfmt::skip]
pub(super) const TURKISH: &[(&str, &str)] = &[
    ("Minimize", "Küçült"),
    ("Command", "Command"),
    ("Option", "Option"),
    ("Shift", "Shift"),
    ("Control", "Control"),
    ("Up", "Yukarı"),
    ("Down", "Aşağı"),
    ("Return", "Return"),
    ("Escape", "Esc tuşu"),
    ("Tab", "Tab"),
    ("Backspace", "Backspace"),
    ("Caps Lock", "Caps Lock"),
    ("Esc", "Esc"),
    ("Ctrl", "Ctrl"),
    ("Space", "Boşluk"),
    ("Home", "Home"),
    ("End", "End"),
];
