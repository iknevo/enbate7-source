//! macOS `capture_core` recording setup, plan sizing, and finishing wait.

use std::path::PathBuf;

use screencapturekit::shareable_content::SCShareableContent;

use crate::log::annotate_log;
use crate::model::{CaptureMode, TargetInfo};

const RECORDING_FPS: u32 = 60;

/// A stopped screen recording whose movie the core is still finishing.
pub(crate) struct FinishingMovie {
    pub(super) finishing: capture_core::Finishing,
    /// The frames' clock's zero on the host clock.
    pub(super) started_host: capture_core::HostTime,
    pub(super) hint_ms: u64,
}

impl FinishingMovie {
    /// When the recording started on the frames' clock: the movie starts at its first frame,
    /// a little later.
    pub(crate) fn offset_hint_ms(&self) -> u64 {
        self.hint_ms
    }

    /// Blocks until the movie is finished (the core bounds this). Returns when its first frame
    /// was shown on the frames' clock, or `None` when finishing the video source failed or was
    /// lost. Non-fatal ancillary errors (`system.m4a` or `capture.json`) are logged while keeping
    /// the valid `recording.mp4`.
    pub(crate) fn wait(self) -> Option<u64> {
        let finished = match self.finishing.wait() {
            Ok(finished) => finished,
            Err(error) => {
                annotate_log(format!("The screen recording was lost: {error}"));
                return None;
            }
        };
        for error in &finished.errors {
            annotate_log(format!(
                "The screen recording had an ancillary error: {error}"
            ));
        }
        let source = finished.manifest.sources.first()?;
        if let Some(error) = &source.error {
            annotate_log(format!(
                "The screen recording finished with an error: {error}"
            ));
            return None;
        }
        Some(offset_ms(self.started_host, source.start_ns))
    }
}

/// Milliseconds from `started` to `at_ns` on the host clock, rounded: where a host time falls on
/// the frames' clock. Zero for a time before it.
pub(super) fn offset_ms(started: capture_core::HostTime, at_ns: u64) -> u64 {
    at_ns
        .saturating_sub(started.as_nanos())
        .saturating_add(500_000)
        / 1_000_000
}

/// What a capture of `target` records: its window, else its display (or the first one), as the
/// area for a region.
fn recording_source(
    content: &SCShareableContent,
    target: &TargetInfo,
    region_rect: [f64; 4],
) -> Result<capture_core::Source, String> {
    let windows: Vec<u32> = content.windows().iter().map(|w| w.window_id()).collect();
    let displays: Vec<u32> = content.displays().iter().map(|d| d.display_id()).collect();
    source_among(target, region_rect, &windows, &displays)
}

/// [`recording_source`] among the `windows` and `displays` there are to record. A window that
/// has closed since it was picked is an error: recording the display behind it instead would
/// film everything else on the screen.
pub(super) fn source_among(
    target: &TargetInfo,
    region_rect: [f64; 4],
    windows: &[u32],
    displays: &[u32],
) -> Result<capture_core::Source, String> {
    if let Some(window_id) = target.window_id {
        if windows.contains(&window_id) {
            return Ok(capture_core::Source::Window(window_id));
        }
        return Err(
            "The window closed before the recording started, so nothing was recorded".to_owned(),
        );
    }
    let display = displays
        .iter()
        .find(|id| **id == target.display_id)
        .or_else(|| displays.first())
        .copied()
        .ok_or_else(|| "the selected display is no longer available".to_owned())?;
    if target.mode != CaptureMode::Region {
        return Ok(capture_core::Source::Display(display));
    }
    let [x, y, width, height] = region_rect;
    Ok(capture_core::Source::Region {
        display,
        rect: capture_core::Rect {
            x,
            y,
            width,
            height,
        },
    })
}

/// Full-screen captures get auto-cropped to a window or region afterwards (`scrawl autocrop`),
/// so they need enough pixels for a crop to a quarter of the screen to stay sharp.
pub(super) fn recording_long_edge(mode: CaptureMode) -> u32 {
    if mode == CaptureMode::Display {
        2560
    } else {
        1280
    }
}

/// Starts recording `target` into `path` (`recording.mp4` in its bundle).
pub(super) fn start_recording(
    content: &SCShareableContent,
    target: &TargetInfo,
    region_rect: [f64; 4],
    path: PathBuf,
    exclude: capture_core::Exclusions,
) -> Result<(capture_core::Recording, PathBuf), String> {
    let source = recording_source(content, target, region_rect).inspect_err(|error| {
        annotate_log(format!("Could not start the screen recording: {error}"));
    })?;
    let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
        return Err("invalid recording output path".to_owned());
    };
    let plan = capture_core::Plan {
        sources: vec![capture_core::SourcePlan {
            source,
            long_edge: Some(recording_long_edge(target.mode)),
        }],
        cursor: capture_core::CursorDrawing::Baked,
        exclude,
        fps: RECORDING_FPS,
        dir: dir.to_path_buf(),
        names: capture_core::Names {
            videos: vec![name.to_string_lossy().into_owned()],
            ..capture_core::Names::default()
        },
    };
    match capture_core::Recorder::start(plan) {
        Ok(recording) => Ok((recording, path)),
        Err(error) => {
            let message = format!("Could not start the screen recording: {error}");
            annotate_log(&message);
            Err(message)
        }
    }
}
