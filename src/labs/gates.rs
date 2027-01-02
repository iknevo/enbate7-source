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

/// Labs › Keep cancelled words: a cancelled dictation's words still go to
/// History, labeled Cancelled, instead of being discarded (macOS; read as
/// each deliberate cancel decides, and when the confirm notice says what a
/// second press does).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn keep_cancelled_words() -> bool {
    feature_on(Feature::KeepCancelledWords)
}
