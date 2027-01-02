//! The `enbate7 settings` key registry: every key, its kind, the retired names,
//! and the capability each key needs.

use crate::app_settings::HotkeySlot;

mod capture;
mod compat;

pub(super) use capture::CAPTURE_KEYS;
#[cfg(test)]
pub(super) use compat::NEEDS;
pub(super) use compat::{RETIRED, needs};

#[derive(Clone, Copy, Debug)]
pub(super) enum Kind {
    Bool,
    Number {
        min: f64,
        max: f64,
    },
    #[cfg_attr(not(hex_capture), allow(dead_code))]
    Integer {
        min: u64,
        max: u64,
    },
    Choice(&'static [&'static str]),
    Text,
    Shortcut(HotkeySlot),
    Path,
    Json,
}

impl Kind {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Bool => "bool",
            Self::Number { .. } => "number",
            Self::Integer { .. } => "integer",
            Self::Choice(_) => "choice",
            Self::Text => "text",
            Self::Shortcut(_) => "shortcut",
            Self::Path => "path",
            Self::Json => "json",
        }
    }
}

pub(super) struct Key {
    pub(super) key: &'static str,
    pub(super) kind: Kind,
    /// `none` clears it.
    pub(super) optional: bool,
    /// Why it can't be set here, if it can't.
    pub(super) read_only: Option<&'static str>,
    /// Takes effect only in dev builds: stable keeps the value but reports
    /// it unavailable and refuses writes.
    pub(super) dev_build: bool,
    pub(super) about: &'static str,
}

const fn key(key: &'static str, kind: Kind, about: &'static str) -> Key {
    Key {
        key,
        kind,
        optional: false,
        read_only: None,
        dev_build: false,
        about,
    }
}

const fn optional(name: &'static str, kind: Kind, about: &'static str) -> Key {
    Key {
        optional: true,
        ..key(name, kind, about)
    }
}

const fn read_only(name: &'static str, kind: Kind, about: &'static str, why: &'static str) -> Key {
    Key {
        read_only: Some(why),
        ..key(name, kind, about)
    }
}

const UNIT: Kind = Kind::Number { min: 0.0, max: 1.0 };
const MODEL_CHANGE: &str = "change the transcription model with `enbate7 model use`";

pub(super) const KEYS: &[Key] = &[
    key(
        "release_microphone_while_idle",
        Kind::Bool,
        "Release the microphone between dictations",
    ),
    key(
        "sound_effects",
        Kind::Bool,
        "Play recording and error tones",
    ),
    key(
        "sound_effect_volume",
        UNIT,
        "Tone volume from 0 to 1; 0 turns tones off",
    ),
    key(
        "sound_theme",
        Kind::Choice(&[
            "classic",
            "signature",
            "click",
            "soft",
            "wood",
            "analog",
            "thock",
        ]),
        "Which sounds play; classic (Classic keys) is the default, signature selects Kalimba",
    ),
    optional(
        "microphone",
        Kind::Text,
        "Microphone by name; system-default (or none) follows the system's default input",
    ),
    key(
        "avoid_bluetooth_microphone",
        Kind::Bool,
        "System default records from the built-in or another wired microphone, not a Bluetooth headset's",
    ),
    key(
        "recording_audio_behavior",
        Kind::Choice(&["mute", "pause_media", "do_nothing", "duck"]),
        "What other audio does while you dictate",
    ),
    key(
        "recording_duck_volume",
        UNIT,
        "Fraction of original output volume while lowering audio, from 0 to 1",
    ),
    key(
        "double_tap_lock",
        Kind::Bool,
        "Double-tap the dictation shortcut to keep recording hands-free",
    ),
    key(
        "double_tap_only",
        Kind::Bool,
        "Only a double tap starts dictation (needs double_tap_lock and a key chord)",
    ),
    key(
        "shortcut_mode",
        Kind::Choice(&["hold", "toggle"]),
        "Hold the shortcut while speaking, or press once to start and again to finish",
    ),
    key(
        "dictation_hotkey",
        Kind::Shortcut(HotkeySlot::Dictation),
        "The dictation shortcut",
    ),
    optional(
        "paste_last_hotkey",
        Kind::Shortcut(HotkeySlot::PasteLast),
        "The paste-last-dictation shortcut; none turns it off",
    ),
    key(
        "cancel_hotkey",
        Kind::Shortcut(HotkeySlot::Cancel),
        "Toggle mode's cancel shortcut, Escape by default: discards the recording, \
         nothing pasted or saved. Enbate7 takes the key only while a toggled recording runs",
    ),
    optional(
        "raw_dictation_hotkey",
        Kind::Shortcut(HotkeySlot::RawDictation),
        "Dictate without processing: dictates and pastes the words as heard, skipping \
         the Output steps; none (the default) turns it off",
    ),
    key(
        "show_dock_icon",
        Kind::Bool,
        "Keep Enbate7 in the Dock when Settings is closed (macOS)",
    ),
    read_only(
        "transcription.model",
        Kind::Text,
        "The dictation model",
        MODEL_CHANGE,
    ),
    read_only(
        "transcription.language",
        Kind::Text,
        "The dictation language",
        MODEL_CHANGE,
    ),
    key(
        "chinese_script",
        Kind::Choice(&["simplified", "traditional_tw", "traditional_hk"]),
        "How Chinese dictation writes characters: simplified (the default), \
         traditional_tw (Taiwan), or traditional_hk (Hong Kong)",
    ),
    key(
        "cjk_spacing",
        Kind::Bool,
        "Put a space between Chinese characters and English words or numbers; on by default",
    ),
    key(
        "arabic_dialect",
        Kind::Choice(&[
            "ar-EG",
            "ar",
            "ar-Levantine",
            "ar-Gulf",
            "ar-IQ",
            "ar-MA",
            "ar-DZ",
            "ar-TN",
            "ar-LY",
            "ar-SD",
            "ar-YE",
            "ar-MR",
        ]),
        "The Arabic dialect TinyASR Arabic listens for: ar-EG (Egyptian, the default), \
         ar (Standard), ar-Levantine, ar-Gulf, ar-IQ (Iraqi), ar-MA (Moroccan), ar-DZ (Algerian), \
         ar-TN (Tunisian), ar-LY (Libyan), ar-SD (Sudanese), ar-YE (Yemeni), or ar-MR (Mauritanian)",
    ),
    key(
        "clean_up_what_i_say",
        Kind::Bool,
        "Clean up English dictations on this computer: removes ums, repeats, and spoken self-corrections and writes spoken numbers, emails, and links as text; on by default",
    ),
    key(
        "screen_vocabulary",
        Kind::Bool,
        "Use names and terms visible in the focused window as temporary vocabulary for each dictation; on by default (macOS)",
    ),
    key(
        "learn_from_corrections",
        Kind::Bool,
        "Add names corrected in text Enbate7 just pasted to Vocabulary, watching only that field for up to 5 minutes; on by default, nothing leaves this Mac (macOS)",
    ),
    read_only(
        "transcription_recents",
        Kind::Json,
        "Recently used models, each with its language",
        "Enbate7 records these as you switch models",
    ),
    key(
        "vocabulary_boost",
        Kind::Choice(&["off", "light", "normal", "strong"]),
        "How readily transcription swaps heard words for a vocabulary term",
    ),
    key(
        "dictation_processing.default_mode",
        Kind::Json,
        "What happens to every dictation: replacements, vocabulary, and rewriting",
    ),
    key(
        "history_retention",
        Kind::Choice(&["off", "day", "week", "month", "forever"]),
        "How long dictation history is kept",
    ),
    key(
        "labs.gnome_clipboard_restore",
        Kind::Bool,
        "Labs: on Wayland desktops without data-control, such as GNOME, a paste restores the previous clipboard through XWayland while it is already running (Linux)",
    ),
    key(
        "labs.gnome_annotate",
        Kind::Bool,
        "Labs: on Wayland desktops without layer-shell, such as GNOME, Annotate's capsule and ink float over the screen through XWayland while it is already running; Esc can't stop drawing there, so use the capsule's pen button or let go of a held Annotate key (Linux)",
    ),
    key(
        "enable_on_launch",
        Kind::Bool,
        "Start listening when Enbate7 opens (Windows and Linux)",
    ),
    key(
        "paste_with_shift",
        Kind::Bool,
        "Paste with Ctrl-Shift-V for terminals (Linux)",
    ),
    key(
        "gnome_keyboard_shortcuts",
        Kind::Bool,
        "Enbate7's own GNOME custom keyboard shortcuts, for GNOME without a shortcuts portal (Linux)",
    ),
    optional(
        "ui_language",
        Kind::Choice(&[
            "en", "pl", "zh", "zh-Hant", "ja", "de", "es", "uk", "pt", "fr", "ru", "hu", "tr",
            "it", "nl",
        ]),
        "Interface language; none follows the system",
    ),
    key(
        "transcription_device",
        Kind::Choice(&["auto", "gpu", "cpu"]),
        "Where the speech model runs: auto (a GPU unless it failed before), gpu, or cpu (Linux and Windows)",
    ),
    key(
        "indicator_position",
        Kind::Choice(&["top", "bottom", "hidden"]),
        "Where the dictation HUD appears",
    ),
];
