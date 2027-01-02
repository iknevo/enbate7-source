//! The persisted `labs` switches (`crate::labs`).

use super::*;

/// The `labs` switches (`crate::labs`), each off by default; older Labs features keep their own keys, and retired switches (`labs.enabled`, `labs.playground`, `labs.collapsible_meeting_sections`, `labs.meeting_platform_icons`, `labs.transcribe_files`, `labs.restore_shortcut_default`, `labs.yearly_stats`, `labs.dictate_while_annotating`, `labs.cleanup_tagger`, `labs.cleanup_tagger_v2`, `labs.screen_vocabulary`, `labs.learn_from_corrections`, `labs.live_chapters`, `labs.meeting_import`, `labs.transcript_edits`, `labs.meeting_speaker_names`, `labs.failure_notices`, `labs.confirm_long_cancels`, `labs.meeting_indicator_display`, `labs.calendar_bulk_select`, `labs.paste_last_picker`, `labs.capture`, `labs.screenshots`, `labs.screen_recording`, `labs.screenshot_auto_close`, `labs.screenshot_copy_closes`, `labs.unified_capture`, `labs.copy_capture_zip`, `labs.annotate_replay`, `labs.recording_shift_ink`, and the Labs of the removed Meetings) are ignored.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct LabsSettings {
    pub history_stats: bool,
    /// History draws the Dictation stats dialog's headline numbers as one
    /// compact strip above its list; it needs `history_stats` too.
    pub history_stats_strip: bool,
    /// History's detail card compares a dictation's cleaned text with its
    /// original transcript (Labs › History actions).
    pub history_actions: bool,
    /// Dictations saved to History keep their audio, for Transcribe again (issue 1032).
    pub keep_recordings: bool,
    /// While Keep recordings is on, only the newest this many dictations
    /// keep their audio; older ones keep their text. `None` (the default)
    /// leaves only the recordings' byte cap (issue 4271).
    pub dictation_audio_max_count: Option<u32>,
    /// A kept recording may be copied from History and the menu bar or tray
    /// as a file on the clipboard; it stores no audio itself.
    pub copy_dictation_audio: bool,
    /// A paste restores the clipboard through a running XWayland on Wayland desktops without data-control, such as GNOME (Linux, issue 1111).
    pub gnome_clipboard_restore: bool,
    /// Annotate's capsule and ink float on a running XWayland on Wayland desktops without layer-shell, such as GNOME (Linux).
    pub gnome_annotate: bool,
    /// A cancelled dictation keeps what was said in History, labeled
    /// Cancelled, instead of discarding it (macOS; Labs › Keep cancelled
    /// words).
    pub keep_cancelled_words: bool,
    /// The Vocabulary sheet imports terms from a CSV file and exports the
    /// list as one (Labs › Vocabulary files).
    pub vocabulary_files: bool,
    /// A model that takes no vocabulary (Cohere Transcribe 2, GigaAM,
    /// SenseVoice, CTC heads) writes each vocabulary term in
    /// place of its listed "sounds like" spellings after a whole-clip run, as
    /// Whisper and Qwen3-ASR runs do (issue 3676; Labs › Misheard as for
    /// every model). Also read from the key this lab first shipped under.
    #[serde(alias = "cohere_spellings")]
    pub vocabulary_spellings: bool,
    /// After a whole-clip run, names and split compounds a transcript spelled
    /// another way take their Vocabulary spelling (Labs › Sound-alike
    /// vocabulary).
    pub sound_alike_vocabulary: bool,
    /// Settings › Labs' groups opened or closed by hand, by `labs::Group`
    /// id; a group not here is open while it holds a lab that's on.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub groups: std::collections::BTreeMap<String, bool>,
    /// Retired: `labs.yearly_stats`, read into `history_stats` once by the
    /// `yearly-stats-merge` migration, since the daily rollup and the year
    /// heatmap are part of Dictation stats now. Never written.
    #[serde(skip_serializing)]
    pub yearly_stats: Option<bool>,
}

/// The retired Yearly stats lab merged into Dictation stats: its daily
/// rollup and year heatmap are part of the one lab now.
pub(super) const YEARLY_STATS_MERGE_MIGRATION: &str = "yearly-stats-merge";

impl AppSettings {
    /// A saved `labs.yearly_stats` reads into `labs.history_stats` once, so
    /// someone who had Yearly stats on keeps their heatmap and all-time
    /// totals without a second switch. A later choice sticks.
    pub(super) fn migrate_yearly_stats_lab(&mut self) {
        if !self.has_migration(YEARLY_STATS_MERGE_MIGRATION) {
            self.labs.history_stats |= self.labs.yearly_stats == Some(true);
            self.migrations.push(YEARLY_STATS_MERGE_MIGRATION.into());
        }
        self.labs.yearly_stats = None;
    }
}

impl Default for LabsSettings {
    fn default() -> Self {
        Self {
            history_stats: false,
            history_stats_strip: false,
            history_actions: false,
            keep_recordings: false,
            dictation_audio_max_count: None,
            copy_dictation_audio: false,
            gnome_clipboard_restore: false,
            keep_cancelled_words: false,
            vocabulary_files: false,
            vocabulary_spellings: false,
            sound_alike_vocabulary: false,
            gnome_annotate: false,
            groups: std::collections::BTreeMap::new(),
            yearly_stats: None,
        }
    }
}
