//! Capture settings, present only in builds with the `capture` build option.

use super::Key;
#[cfg(enbate7_capture)]
use super::{Kind, key, optional};
#[cfg(enbate7_capture)]
use crate::app_settings::HotkeySlot;

/// Captures exist only in builds with the `capture` build option.
#[cfg(enbate7_capture)]
pub const CAPTURE_KEYS: &[Key] = &[
    key(
        "capture.enabled",
        Kind::Bool,
        "Annotate: record the screen while you draw and talk (on by default)",
    ),
    key(
        "capture.hotkey",
        Kind::Shortcut(HotkeySlot::Capture),
        "The Annotate shortcut: press to start recording and again to finish",
    ),
    key(
        "capture.transcriber",
        Kind::Choice(&["parakeet", "apple"]),
        "What transcribes a capture's narration: Enbate7's loaded model or Apple's",
    ),
    optional(
        "capture.folder",
        Kind::Path,
        "Folder for new captures; none uses the annotations folder in Enbate7's application data",
    ),
    optional(
        "capture.media_days",
        RETENTION_DAYS,
        "Days a capture keeps its video and audio; none keeps them",
    ),
    optional(
        "capture.bundle_days",
        RETENTION_DAYS,
        "Days a capture is kept; none keeps it",
    ),
    key(
        "capture.show_overlays_in_recordings",
        Kind::Bool,
        "Let screen recordings, captures included, show Enbate7's capsules, ink, and HUD (for demos)",
    ),
];
#[cfg(not(enbate7_capture))]
pub const CAPTURE_KEYS: &[Key] = &[];
#[cfg(enbate7_capture)]
const RETENTION_DAYS: Kind = Kind::Integer { min: 1, max: 3650 };
