//! The persisted `labs` switches (`crate::labs`).

use super::*;

/// The `labs` switches (`crate::labs`), each off by default; older Labs features keep their own keys, and retired switches (`labs.enabled`, `labs.playground`, `labs.collapsible_meeting_sections`, `labs.meeting_platform_icons`, `labs.transcribe_files`, `labs.restore_shortcut_default`, `labs.yearly_stats`, `labs.dictate_while_annotating`, `labs.cleanup_tagger`, `labs.cleanup_tagger_v2`, `labs.screen_vocabulary`, `labs.learn_from_corrections`, `labs.live_chapters`, `labs.meeting_import`, `labs.transcript_edits`, `labs.meeting_speaker_names`, `labs.failure_notices`, `labs.confirm_long_cancels`, `labs.meeting_indicator_display`, `labs.calendar_bulk_select`, `labs.paste_last_picker`, `labs.capture`, `labs.screenshots`, `labs.screen_recording`, `labs.screenshot_auto_close`, `labs.screenshot_copy_closes`, `labs.unified_capture`, `labs.copy_capture_zip`, `labs.annotate_replay`, `labs.recording_shift_ink`, and the Labs of the removed Meetings) are ignored.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct LabsSettings {
    /// A paste restores the clipboard through a running XWayland on Wayland desktops without data-control, such as GNOME (Linux, issue 1111).
    pub gnome_clipboard_restore: bool,
    /// Annotate's capsule and ink float on a running XWayland on Wayland desktops without layer-shell, such as GNOME (Linux).
    pub gnome_annotate: bool,
    /// Settings › Labs' groups opened or closed by hand, by `labs::Group`
    /// id; a group not here is open while it holds a lab that's on.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub groups: std::collections::BTreeMap<String, bool>,
}

impl Default for LabsSettings {
    fn default() -> Self {
        Self {
            gnome_clipboard_restore: false,
            gnome_annotate: false,
            groups: std::collections::BTreeMap::new(),
        }
    }
}
