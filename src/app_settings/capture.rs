//! Annotate's capture settings and their live values (`cfg(enbate7_capture)`).

use super::*;

/// Annotate: Scrawl's captures inside Enbate7, on macOS, Linux, and Windows
/// (`capture_host`). On by default; off means no capture work at all.
#[cfg(enbate7_capture)]
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct CaptureSettings {
    pub enabled: bool,
    /// Annotate's one key: tap to start and stop, hold while recording to
    /// draw.
    pub hotkey: HotkeyBinding,
    pub transcriber: CaptureTranscriber,
    /// Where new captures go; `None` is Enbate7's own annotations folder.
    pub folder: Option<PathBuf>,
    /// Days a capture keeps its video, audio, and full-size frames; `None`
    /// keeps them.
    pub media_days: Option<u32>,
    /// Days a capture is kept at all; `None` keeps it.
    pub bundle_days: Option<u32>,
    /// Lets screen recordings, Enbate7's own captures included, show Enbate7's
    /// overlays: the capture capsule, picker, and ink, and the dictation
    /// HUD. Off keeps them out (`capture_host`).
    pub show_overlays_in_recordings: bool,
}

#[cfg(enbate7_capture)]
impl Default for CaptureSettings {
    fn default() -> Self {
        let week = annotate_capture::retention::Preset::Week.policy();
        Self {
            enabled: true,
            hotkey: HotkeyBinding::capture_default(),
            transcriber: CaptureTranscriber::default(),
            folder: None,
            media_days: week.media_days,
            bundle_days: week.bundle_days,
            show_overlays_in_recordings: false,
        }
    }
}

#[cfg(enbate7_capture)]
impl CaptureSettings {
    /// The folder new captures go to.
    pub fn captures_dir(&self) -> PathBuf {
        self.folder
            .clone()
            .unwrap_or_else(|| crate::app_paths::annotations_dir().unwrap_or_default())
    }

    /// The folders Enbate7 itself wrote captures to: where new ones go, and
    /// with no chosen folder the default of earlier versions.
    pub fn annotation_roots(&self) -> Vec<PathBuf> {
        let former = self
            .folder
            .is_none()
            .then(crate::app_paths::former_annotations_dir)
            .flatten();
        std::iter::once(self.captures_dir()).chain(former).collect()
    }

    pub fn retention(&self) -> annotate_capture::retention::Policy {
        annotate_capture::retention::Policy {
            media_days: self.media_days,
            bundle_days: self.bundle_days,
        }
    }

    pub fn set_retention(&mut self, policy: annotate_capture::retention::Policy) {
        self.media_days = policy.media_days;
        self.bundle_days = policy.bundle_days;
    }
}

/// What turns a capture's narration into words.
#[cfg(enbate7_capture)]
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureTranscriber {
    /// The dictation model Enbate7 already has loaded, with word times.
    #[default]
    Parakeet,
    /// Apple's speech recognizer, as Scrawl uses by default.
    Apple,
}

#[cfg(enbate7_capture)]
impl CaptureTranscriber {
    pub const ALL: [Self; 2] = [Self::Parakeet, Self::Apple];
}

/// The saved capture settings (`cfg(enbate7_capture)` builds).
#[cfg(enbate7_capture)]
pub fn capture_settings() -> CaptureSettings {
    CAPTURE_SETTINGS
        .get_or_init(Default::default)
        .read()
        .unwrap_or_else(|error| error.into_inner())
        .clone()
}

/// The capture shortcut's keycaps (`capture.hotkey`), without cloning the
/// capture settings.
#[cfg(enbate7_capture)]
pub fn capture_hotkey_keycaps() -> Vec<String> {
    CAPTURE_SETTINGS
        .get_or_init(Default::default)
        .read()
        .unwrap_or_else(|error| error.into_inner())
        .hotkey
        .keycaps()
}

/// Annotate is on (`capture.enabled`).
#[cfg(enbate7_capture)]
pub fn capture_on() -> bool {
    CAPTURE_ON.load(Ordering::Acquire)
}

#[cfg(all(test, enbate7_capture))]
pub(crate) fn set_capture_on(on: bool) {
    CAPTURE_ON.store(on, Ordering::Release);
}

/// Scrawl's own app is running, so it owns the capture shortcut and Enbate7
/// doesn't match it.
#[cfg(enbate7_capture)]
pub fn scrawl_app_running() -> bool {
    SCRAWL_APP_RUNNING.load(Ordering::Acquire)
}

#[cfg(enbate7_capture)]
pub fn set_scrawl_app_running(running: bool) {
    SCRAWL_APP_RUNNING.store(running, Ordering::Release);
}

#[cfg(all(test, enbate7_capture))]
#[test]
fn enbate7_annotation_location_respects_the_enbate7_data_root_and_an_explicit_folder() {
    let mut settings = CaptureSettings::default();
    let owned = crate::app_paths::annotations_dir().unwrap();
    assert_eq!(settings.captures_dir(), owned);
    assert_eq!(settings.annotation_roots(), [owned]);
    let chosen = std::env::temp_dir().join("chosen");
    settings.folder = Some(chosen.clone());
    assert_eq!(settings.captures_dir(), chosen);
    assert_eq!(settings.annotation_roots(), [chosen]);
}

#[cfg(all(test, enbate7_capture))]
#[test]
fn a_retired_capsule_flow_still_loads() {
    // The prototype flows were retired; an old settings file naming one
    // must load, with every other field kept.
    let settings: CaptureSettings =
        serde_json::from_str(r#"{"enabled":false,"capsule_flow":"notch"}"#).unwrap();
    assert!(!settings.enabled);
    assert_eq!(settings.hotkey, CaptureSettings::default().hotkey);
}
