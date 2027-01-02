//! Labs: features we're unsure about, each behind its own switch, off by
//! default.
//!
//! Gate a feature where its work starts (the worker, thread, or capture
//! that does it), not only where its UI shows.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex, RwLock};

use crate::app_settings::{
    AppSettings, DictationStyle, HUD_BOTTOM_GAP_DEFAULT, HUD_BOTTOM_GAP_MAX, LabsSettings,
};

mod feature;
mod gates;

pub use self::feature::Feature;
pub use self::gates::*;

/// An OS Enbate7 runs on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Os {
    Macos,
    Windows,
    Linux,
}

impl Os {
    /// The OS this build runs on.
    pub const CURRENT: Self = if cfg!(target_os = "macos") {
        Self::Macos
    } else if cfg!(target_os = "windows") {
        Self::Windows
    } else {
        Self::Linux
    };
}

impl Feature {
    /// The managed lock that holds this feature off, if any.
    pub fn managed(self) -> Option<crate::policy::Lock> {
        crate::policy::Policy::current().labs_lock(self)
    }

    /// Whether saved `settings` turn this on in this build, without applying
    /// them to this process's switches ([`apply`]).
    pub fn saved_on(self, settings: &AppSettings) -> bool {
        self.enabled_under(settings, crate::policy::Policy::current())
    }

    /// Whether `settings` turn this feature on on this OS under
    /// `policy`, without reading the process's runtime switch bank.
    pub(crate) fn enabled_under(
        self,
        settings: &AppSettings,
        policy: crate::policy::Policy,
    ) -> bool {
        self.on(settings) && self.on_this_os() && policy.labs_lock(self).is_none()
    }
}

/// Number of 64-bit words needed to hold one bit per [`Feature`].
const BANK_WORDS: usize = Feature::ALL.len().div_ceil(64);

/// Encoded runtime switches: one bit per [`Feature`], indexed by
/// `feature as usize`, with OS availability, and managed
/// policy already applied.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct SwitchBank([u64; BANK_WORDS]);

impl SwitchBank {
    const fn bit(feature: Feature) -> (usize, u64) {
        let index = feature as usize;
        (index / 64, 1u64 << (index % 64))
    }

    fn set(&mut self, feature: Feature) {
        let (word, mask) = Self::bit(feature);
        self.0[word] |= mask;
    }
}

/// This process's runtime switch bank: one bit per [`Feature`], written by
/// [`apply`] or lazy-loaded from disk on first read.
static BANK: [AtomicU64; BANK_WORDS] = [const { AtomicU64::new(0) }; BANK_WORDS];

/// True once [`BANK`] and its companion payloads hold loaded or applied
/// settings.
static LOADED: AtomicBool = AtomicBool::new(false);

/// Serializes [`apply`] and the one-time lazy disk load so payloads and bank
/// words are published in order without racing each other. Hot-path reads
/// never take this lock.
static WRITE_LOCK: Mutex<()> = Mutex::new(());

/// Clamped minutes for Labs › Free memory when idle, paired with
/// `Feature::UnloadIdle` in [`BANK`].
static UNLOAD_IDLE_MINUTES: AtomicU64 = AtomicU64::new(15);

/// How many dictations keep their audio under Labs › Keep recordings,
/// paired with `Feature::KeepRecordings` in [`BANK`]: 0 has no count limit.
static DICTATION_AUDIO_MAX_COUNT: AtomicU64 = AtomicU64::new(0);

/// Labs › HUD height's gap in points above the Dock, paired with
/// `Feature::HudHeight` in [`BANK`].
static HUD_BOTTOM_GAP: AtomicU64 = AtomicU64::new(HUD_BOTTOM_GAP_DEFAULT as u64);

/// None while YOLO mode is off; an empty app list sends everywhere.
static YOLO_MODE_APPS: RwLock<Option<Vec<String>>> = RwLock::new(None);

/// None while Labs › Only my languages is off; otherwise the saved list.
static AUTO_LANGUAGES: RwLock<Option<Vec<String>>> = RwLock::new(None);

/// The words that start a voice prompt. An invalid saved phrase reads as the
/// default.
static VOICE_PROMPT_PHRASE: LazyLock<RwLock<String>> =
    LazyLock::new(|| RwLock::new(crate::dictation::voice_prompt::DEFAULT_PHRASE.to_owned()));

/// The words that finish a hands-free dictation. An invalid saved phrase reads
/// as the default.
static STOP_PHRASE_TEXT: LazyLock<RwLock<String>> =
    LazyLock::new(|| RwLock::new(crate::dictation::stop_phrase::DEFAULT_PHRASE.to_owned()));

/// The signature appended to each normal dictation. Empty appends nothing; an
/// invalid saved text reads as the default.
static SIGNATURE_TEXT: LazyLock<RwLock<String>> =
    LazyLock::new(|| RwLock::new(crate::dictation::signature::DEFAULT_TEXT.to_owned()));

/// Whether the signature ends the dictation's line ("see you soon x") instead
/// of taking a line of its own.
static SIGNATURE_SAME_LINE: AtomicBool = AtomicBool::new(false);

/// The words Labs › Clipboard phrase replaces with the clipboard. An invalid
/// saved phrase reads as the default.
static CLIPBOARD_PHRASE_TEXT: LazyLock<RwLock<String>> =
    LazyLock::new(|| RwLock::new(crate::dictation::clipboard_phrase::DEFAULT_PHRASE.to_owned()));

/// The style each normal dictation is written as, read only while
/// `Feature::DictationStyle` is on.
static DICTATION_STYLE_CHOICE: LazyLock<RwLock<DictationStyle>> =
    LazyLock::new(|| RwLock::new(DictationStyle::Polished));

pub(super) fn ensure_loaded() {
    if LOADED.load(Ordering::Acquire) {
        return;
    }
    load_from_disk();
}

#[cold]
fn load_from_disk() {
    let _guard = WRITE_LOCK.lock().unwrap_or_else(|error| error.into_inner());
    if LOADED.load(Ordering::Acquire) {
        return;
    }
    // A test starts from the defaults: this machine's saved switches must
    // not decide what a test draws or measures.
    let saved = if cfg!(test) {
        LabsSettings::default()
    } else {
        AppSettings::saved_labs()
    };
    store_all(&saved);
    LOADED.store(true, Ordering::Release);
}

pub(super) fn feature_on(feature: Feature) -> bool {
    ensure_loaded();
    let (word, mask) = SwitchBank::bit(feature);
    BANK[word].load(Ordering::Acquire) & mask != 0
}

/// The idle-unload minutes a saved setting names, clamped to 1..=1440.
fn unload_idle_minutes(settings: &LabsSettings) -> u64 {
    u64::from(settings.unload_idle_minutes.clamp(1, 24 * 60))
}

/// The HUD bottom gap a saved setting names, clamped to the offered range.
fn hud_gap_points(settings: &LabsSettings) -> u64 {
    u64::from(settings.hud_bottom_gap.min(HUD_BOTTOM_GAP_MAX))
}

/// Records the trigger phrase matching reads; an invalid value never turns
/// matching off.
fn store_voice_prompt_phrase(phrase: &str) {
    *VOICE_PROMPT_PHRASE
        .write()
        .unwrap_or_else(|error| error.into_inner()) =
        crate::dictation::voice_prompt::accepted_phrase(phrase);
}

/// Records the phrase that finishes a hands-free dictation; an invalid value
/// never turns matching off.
fn store_stop_phrase_text(phrase: &str) {
    *STOP_PHRASE_TEXT
        .write()
        .unwrap_or_else(|error| error.into_inner()) =
        crate::dictation::voice_prompt::accepted_phrase_or(
            phrase,
            crate::dictation::stop_phrase::DEFAULT_PHRASE,
        );
}

/// Records the signature each normal dictation gets; invalid text reads as
/// the default, and empty stays empty so it appends nothing.
fn store_signature_text(signature: &str) {
    let signature = signature.trim();
    let accepted = if crate::dictation::signature::text_problem(signature).is_none() {
        signature
    } else {
        crate::dictation::signature::DEFAULT_TEXT
    };
    *SIGNATURE_TEXT
        .write()
        .unwrap_or_else(|error| error.into_inner()) = accepted.to_owned();
}

/// Records the words replaced with the clipboard; an invalid value never
/// turns matching off.
fn store_clipboard_phrase_text(phrase: &str) {
    *CLIPBOARD_PHRASE_TEXT
        .write()
        .unwrap_or_else(|error| error.into_inner()) =
        crate::dictation::voice_prompt::accepted_phrase_or(
            phrase,
            crate::dictation::clipboard_phrase::DEFAULT_PHRASE,
        );
}

/// Records the style each normal dictation is written as. An unknown value
/// never reaches here (serde rejects it on load).
fn store_dictation_style_choice(style: DictationStyle) {
    *DICTATION_STYLE_CHOICE
        .write()
        .unwrap_or_else(|error| error.into_inner()) = style;
}

fn store_all(settings: &LabsSettings) {
    let policy = crate::policy::Policy::current();
    let reaches = |feature: Feature| feature.on_this_os() && policy.labs_lock(feature).is_none();
    let bank = encode_where(settings, reaches);
    // Publish payloads before bank bits so any reader observing a bit enabled
    // sees the matching companion value.
    UNLOAD_IDLE_MINUTES.store(unload_idle_minutes(settings), Ordering::Release);
    HUD_BOTTOM_GAP.store(hud_gap_points(settings), Ordering::Release);
    DICTATION_AUDIO_MAX_COUNT.store(
        settings.dictation_audio_max_count.map_or(0, u64::from),
        Ordering::Release,
    );
    *YOLO_MODE_APPS
        .write()
        .unwrap_or_else(|error| error.into_inner()) =
        (settings.yolo_mode && reaches(Feature::YoloMode)).then(|| settings.yolo_mode_apps.clone());
    *AUTO_LANGUAGES
        .write()
        .unwrap_or_else(|error| error.into_inner()) = (settings.only_my_languages
        && reaches(Feature::OnlyMyLanguages))
    .then(|| settings.auto_languages.clone());
    store_voice_prompt_phrase(&settings.voice_prompt_phrase);
    store_stop_phrase_text(&settings.stop_phrase_text);
    store_signature_text(&settings.signature_text);
    SIGNATURE_SAME_LINE.store(settings.signature_same_line, Ordering::Release);
    store_clipboard_phrase_text(&settings.clipboard_phrase_text);
    store_dictation_style_choice(settings.dictation_style_choice);
    for (slot, word) in BANK.iter().zip(bank.0) {
        slot.store(word, Ordering::Release);
    }
}

/// Records the switches the loaded or saved settings hold.
pub(crate) fn apply(settings: &LabsSettings) {
    {
        let _guard = WRITE_LOCK.lock().unwrap_or_else(|error| error.into_inner());
        store_all(settings);
        LOADED.store(true, Ordering::Release);
    }
    // Labs › Pause from menu bar: turning it off resumes at once, without
    // waiting for the menu to refresh; the menu row hides itself there.
    crate::shortcut_pause::reconcile(pause_menu());
}

/// The switches `settings` hold for the features `reaches` admits; the
/// rest read off while their saved setting stays as it is.
fn encode_where(settings: &LabsSettings, reaches: impl Fn(Feature) -> bool) -> SwitchBank {
    let mut bank = SwitchBank::default();
    for feature in Feature::ALL {
        if feature.on_labs(settings) && reaches(feature) {
            bank.set(feature);
        }
    }
    bank
}

/// Logs the switches to process.log; call once logging is up in a long-lived Enbate7.
pub fn log_launch() {
    tracing::info!(
        live_text = live_text(),
        clean_up_what_i_say = crate::app_settings::clean_up_what_i_say(),
        screen_vocabulary = crate::app_settings::screen_vocabulary(),
        learn_from_corrections = crate::app_settings::learn_from_corrections(),
        cursor_context = cursor_context(),
        copy_dictation_audio = copy_dictation_audio(),
        hold_through_keys = hold_through_keys(),
        "labs"
    );
}
