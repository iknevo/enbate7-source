//! Screen recording for macOS on `ScreenCaptureKit`.
//!
//! A host describes a recording with a [`Plan`] and starts it with [`Recorder::start`]. Each
//! display, window or region source records to its own H.264 MP4 through an `SCRecordingOutput`.
//! [`Recording::stop`] returns at once; the files are finished on the recording's own thread and
//! come back from [`Finishing::wait`] along with a versioned [`Manifest`] that places every file
//! on one clock: Mach host time in nanoseconds.
//!
//! The crate holds no global state and starts nothing that outlives a recording.
#![cfg(target_os = "macos")]

use hound as _;
use objc2_avf_audio as _;

#[cfg(test)]
mod av_writer;
mod error;
mod final_frame_hold;
mod manifest;
mod native;
mod plan;
mod probe;
mod session;
#[cfg(test)]
mod test_dir;
mod time;

pub use error::Error;
pub use final_frame_hold::{FinalFrameHold, FinalFrameHoldError, hold_final_video_frame};
pub use manifest::{
    AudioGap, Clock, FileEntry, FileKind, MANIFEST_VERSION, Manifest, Marker, Permission,
    SourceEntry, TrackKind,
};
pub use native::Recorder;
pub use plan::{CursorDrawing, Exclusions, MANIFEST_NAME, Names, Plan, Rect, Source, SourcePlan};
pub use session::{Finished, Finishing, Recording};
pub use time::{HostTime, MediaTime, Timebase};
