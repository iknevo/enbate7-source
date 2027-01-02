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
    /// A choice whose values are whole numbers in settings.json.
    NumberChoice(&'static [&'static str]),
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
            Self::Choice(_) | Self::NumberChoice(_) => "choice",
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
        "typing_wpm",
        Kind::Integer { min: 10, max: 200 },
        "Words a minute you type, which Dictation stats compares against your dictations to show the time saved; 40 by default",
    ),
    key(
        "labs.vocabulary_files",
        Kind::Bool,
        "Labs: import vocabulary terms from a CSV file in the Vocabulary sheet, and export the list as one",
    ),
    key(
        "labs.vocabulary_spellings",
        Kind::Bool,
        "Labs: models that take no vocabulary (Cohere Transcribe 2, GigaAM, SenseVoice, \
         Apple Speech) write each vocabulary term in place of its \
         \"misheard as\" spellings after a whole-clip run; off, they ignore the vocabulary",
    ),
    key(
        "labs.sound_alike_vocabulary",
        Kind::Bool,
        "Labs: after a whole-clip run, names and split compounds a transcript spelled another way \
         that sounds the same take their Vocabulary spelling",
    ),
    key(
        "labs.only_my_languages",
        Kind::Bool,
        "Labs: with Language on Auto, a dictation is transcribed only in the languages \
         labs.auto_languages lists that the model knows",
    ),
    key(
        "labs.auto_languages",
        Kind::Json,
        "Labs: the languages Only my languages limits Auto to, as a JSON list or a comma list \
         of language codes (en,es); empty leaves Auto as it is",
    ),
    key(
        "labs.unload_idle",
        Kind::Bool,
        "Labs: unload the speech model when idle, freeing its memory",
    ),
    key(
        "labs.unload_idle_minutes",
        Kind::NumberChoice(&["1", "5", "15", "30", "60"]),
        "Minutes unused before Labs › Free memory when idle unloads the model",
    ),
    key(
        "labs.history_actions",
        Kind::Bool,
        "Labs: History's detail compares a dictation with its original transcript",
    ),
    key(
        "labs.picker_sort_filter",
        Kind::Bool,
        "Labs: sort the Local transcription picker by recommendation, size, or name, and show only models for the saved language",
    ),
    key(
        "labs.benchmark_details",
        Kind::Bool,
        "Labs: the Local transcription picker shows each model's raw error rate (WER or CER), benchmark, source, and conditions",
    ),
    key(
        "labs.parakeet_ultra",
        Kind::Bool,
        "Labs: Parakeet Ultra, Moondream's post-trained Parakeet v3, in the Local transcription picker; stays on while it is the dictation model",
    ),
    key(
        "labs.keep_recordings",
        Kind::Bool,
        "Labs: dictations saved to History keep their audio, so History can transcribe them again with another model; off stops saving, clearing History deletes it",
    ),
    optional(
        "labs.dictation_audio_max_count",
        Kind::Integer {
            min: 1,
            max: 10_000,
        },
        "Labs: while keep recordings is on, only the newest this many dictations keep their audio; older ones keep their text, and entries without audio take no slot. none (the default) keeps audio up to the recordings' size cap",
    ),
    key(
        "labs.copy_dictation_audio",
        Kind::Bool,
        "Labs: History entries with a kept recording offer Copy audio, and the menu bar or tray offers Copy last dictation audio; copies the kept WAV as a file and stores no audio itself, so it needs Labs: keep recordings",
    ),
    key(
        "labs.history_stats",
        Kind::Bool,
        "Labs: a summary of retained dictations at the top of History, with a year-long heatmap and all-time totals from a daily rollup in usage.json (counts only, no text or app names) kept beyond History's retention. While off, the rollup is never written or read; enbate7 history stats prints it too",
    ),
    key(
        "labs.history_stats_strip",
        Kind::Bool,
        "Labs: History draws the Dictation stats dialog's six headline numbers as one compact strip above its list; it needs Labs: history stats and changes nothing else, and off History is exactly as before",
    ),
    key(
        "labs.skip_pauses",
        Kind::Bool,
        "Labs: a dictation transcribed as a whole clip hears only the start and end of each long pause, so slow computers paste sooner (Linux and Windows)",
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
        "labs.output_fixes",
        Kind::Bool,
        "Labs: Output's Try card offers Vocabulary and Fix this, which copies an agent prompt naming the wrong result",
    ),
    key(
        "labs.model_in_place",
        Kind::Bool,
        "Labs: the speech model picker's Use model file where it is… adds a GGUF file without copying it, so several accounts can share one file",
    ),
    key(
        "labs.k_quant_models",
        Kind::Bool,
        "Labs: add your own speech model files that use Q6_K, Q5_K, or Q4_K weights (macOS); they are smaller than Q8_0 but Enbate7 hasn't verified them",
    ),
    key(
        "labs.picker_downloaded",
        Kind::Bool,
        "Labs: the speech model picker's All speech models view offers Only downloaded models, with the space they take",
    ),
    key(
        "labs.windows_proxy_sign_in",
        Kind::Bool,
        "Labs: when a proxy asks for a sign-in (Negotiate or NTLM), Enbate7 signs in to it with your Windows account, so model downloads get through; only the proxy sees the sign-in (Windows)",
    ),
    key(
        "labs.keep_cancelled_words",
        Kind::Bool,
        "Labs: a cancelled dictation keeps what was said in History, labeled Cancelled, instead of \
         discarding it (macOS)",
    ),
    key(
        "labs.api_processing",
        Kind::Bool,
        "Labs: apps using Enbate7's local API can ask for transcripts with your corrections \
         and rewrite applied (process=global)",
    ),
    key(
        "labs.api_timestamps",
        Kind::Bool,
        "Labs: apps using Enbate7's local API can ask for each segment's or word's start and end times \
         in a transcript, as the speech model heard them (timestamps=segment|word)",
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
