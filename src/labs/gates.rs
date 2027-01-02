//! The runtime gate of each Labs feature: whether this process has its
//! switch on, this build ships it, this OS has it, and no managed policy
//! locks it. All four checks are folded into the switch bank in `super`.

use super::*;

/// A kept dictation recording may be copied from History and the menu bar or
/// tray as a file on the clipboard (read as each Copy audio runs and each
/// menu or tray opens). It needs Labs › Keep recordings, which owns every
/// file; this lab stores none of its own.
pub fn copy_dictation_audio() -> bool {
    feature_on(Feature::CopyDictationAudio) && keep_recordings()
}

/// Whether `settings` enable Labs › Copy dictation audio (both it and Keep
/// recordings on, shipped, available on this OS, and unlocked by policy).
/// Used by UI views and actions that inspect an explicit `AppSettings`
/// snapshot rather than the process switch bank.
pub fn copy_dictation_audio_enabled(settings: &AppSettings) -> bool {
    copy_dictation_audio_enabled_under(settings, crate::policy::Policy::current())
}

pub(crate) fn copy_dictation_audio_enabled_under(
    settings: &AppSettings,
    policy: crate::policy::Policy,
) -> bool {
    Feature::CopyDictationAudio.enabled_under(settings, policy)
        && Feature::KeepRecordings.enabled_under(settings, policy)
}

/// Parakeet Ultra joins the catalog (read wherever a model is listed,
/// chosen, or run).
pub fn parakeet_ultra() -> bool {
    feature_on(Feature::ParakeetUltra)
}

/// Labs › Dictation stats: History's summary of retained dictations, the
/// daily rollup that outlives retention, and `enbate7 history stats` (read as
/// each entry is recorded, when the History pane reloads, and when the
/// command starts). Off, the rollup is never written or read.
pub fn history_stats() -> bool {
    feature_on(Feature::HistoryStats)
}

/// Labs › Stats on History: the Dictation stats dialog's six headline
/// numbers as one compact strip above History's list (read as the History
/// pane draws). It needs Labs › Dictation stats, which owns the numbers
/// and the rollup.
pub(crate) fn history_stats_strip_enabled(settings: &AppSettings) -> bool {
    history_stats_strip_enabled_under(settings, crate::policy::Policy::current())
}

pub(crate) fn history_stats_strip_enabled_under(
    settings: &AppSettings,
    policy: crate::policy::Policy,
) -> bool {
    Feature::HistoryStatsStrip.enabled_under(settings, policy)
        && Feature::HistoryStats.enabled_under(settings, policy)
}

/// Labs › Misheard as for every model: a whole-clip run of a model that
/// takes no vocabulary writes each term in place of its listed "sounds like"
/// spellings afterwards (every OS; read as each run finishes and by the
/// Vocabulary sheet's notes).
pub fn vocabulary_spellings() -> bool {
    feature_on(Feature::VocabularySpellings)
}

/// Labs › Sound-alike vocabulary: after a whole-clip run, a name or split
/// compound spelled another way that sounds the same takes its Vocabulary
/// spelling (every OS; read as each run finishes).
pub fn sound_alike_vocabulary() -> bool {
    feature_on(Feature::SoundAlikeVocabulary)
}

/// A whole-clip dictation transcription hears only the head and tail of
/// each long pause (Linux and Windows; read as each whole-clip run starts).
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn skip_pauses() -> bool {
    feature_on(Feature::SkipPauses)
}

/// A dictation saved to History keeps its 16 kHz audio, and History offers
/// Transcribe again for it (read as each capture is handed to the engine;
/// the History pane reads the saved setting).
pub fn keep_recordings() -> bool {
    feature_on(Feature::KeepRecordings)
}

/// How many dictations keep their audio while Labs › Keep recordings is on
/// (`labs.dictation_audio_max_count`; read at each History prune). `None`
/// leaves only the recordings' byte cap.
pub fn dictation_audio_max_count() -> Option<usize> {
    if !keep_recordings() {
        return None;
    }
    match DICTATION_AUDIO_MAX_COUNT.load(Ordering::Acquire) {
        0 => None,
        count => usize::try_from(count).ok(),
    }
}

/// A paste on a Wayland desktop without data-control (GNOME) snapshots and
/// restores the clipboard through an already running XWayland (Linux; read
/// as each paste starts).
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn gnome_clipboard_restore() -> bool {
    feature_on(Feature::GnomeClipboardRestore)
}

/// On a Wayland desktop without layer-shell (GNOME), Annotate's capsule and
/// ink float on an already running XWayland (Linux; read as each overlay
/// shows).
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn gnome_annotate() -> bool {
    feature_on(Feature::GnomeAnnotate)
}

/// History's detail card compares the cleaned text with the original
/// transcript and copies a mode's transformed version of an entry without
/// touching what History stored (read as the card draws).
pub fn history_actions() -> bool {
    feature_on(Feature::HistoryActions)
}

/// The languages Labs › Only my languages limits a dictation's Auto to,
/// as saved (empty: none chosen), or None while off (every OS; read as each
/// dictation's whole-clip run starts).
pub fn auto_languages() -> Option<Vec<String>> {
    ensure_loaded();
    AUTO_LANGUAGES
        .read()
        .unwrap_or_else(|error| error.into_inner())
        .clone()
}

/// A proxy that answers 407 with Negotiate or NTLM gets the signed-in
/// Windows user's sign-in (Windows; read as each proxy connection opens).
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn windows_proxy_sign_in() -> bool {
    feature_on(Feature::WindowsProxySignIn)
}

/// The local API's `POST /transcriptions` and `POST /streams/{id}/finish`
/// accept `process=global` (read where each request's route starts and by
/// the capabilities answer).
pub fn api_processing() -> bool {
    feature_on(Feature::ApiProcessing)
}

/// The local API's `POST /transcriptions` accepts `timestamps=segment|word`
/// and returns the model's own times (read where each request's route starts).
pub fn api_timestamps() -> bool {
    feature_on(Feature::ApiTimestamps)
}

/// Labs › Smaller model files: your own speech model imports may use Q6_K,
/// Q5_K, or Q4_K weights (read where an import's header is checked and where
/// a saved selection loads). On Linux and Windows only while Speech engine is
/// CPU ([`k_quants_run_on`]).
pub fn k_quant_models() -> bool {
    feature_on(Feature::KQuantModels) && k_quants_run_here()
}

/// Labs › Smaller model files is on, but these files can't run until Speech
/// engine is CPU (Linux and Windows), for the note that says so.
pub fn k_quants_need_cpu() -> bool {
    feature_on(Feature::KQuantModels) && !k_quants_run_here()
}

/// [`k_quants_run_on`] this process's Speech engine; macOS never reads it.
fn k_quants_run_here() -> bool {
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    {
        k_quants_run_on(crate::transcription::local_transcriber::chosen_device())
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        true
    }
}

/// Whether K-quant weights run with Speech engine set to `device`: Metal has
/// their kernels on macOS, while the Linux and Windows Vulkan builds embed
/// shaders only for the catalog's types, so there only the CPU runs them
/// (#3590).
pub fn k_quants_run_on(device: crate::app_settings::TranscriptionDevice) -> bool {
    cfg!(target_os = "macos") || device == crate::app_settings::TranscriptionDevice::Cpu
}

/// Labs › Keep cancelled words: a cancelled dictation's words still go to
/// History, labeled Cancelled, instead of being discarded (macOS; read as
/// each deliberate cancel decides, and when the confirm notice says what a
/// second press does).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn keep_cancelled_words() -> bool {
    feature_on(Feature::KeepCancelledWords)
}

/// How long the speech model may sit unused before the engine unloads it,
/// while Labs › Free memory when idle is on.
pub fn unload_idle() -> Option<std::time::Duration> {
    feature_on(Feature::UnloadIdle)
        .then(|| std::time::Duration::from_secs(UNLOAD_IDLE_MINUTES.load(Ordering::Acquire) * 60))
}
