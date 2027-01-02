//! Selects processing for one inferred clip at the stage boundary.

use std::sync::atomic::AtomicBool;

use super::ProcessorJob;

/// Select processing when the worker reaches the job; the stage precedes processing.
pub(super) fn process_job_text(
    job: &ProcessorJob,
    profiles: impl FnOnce() -> crate::dictation::processor::Profiles,
    processing: impl FnOnce(),
) -> crate::dictation::processor::Processed {
    let profiles = profiles();
    if profiles.rewrites() {
        processing();
    }
    profiles.process_cancellable(
        &job.text,
        &job.language,
        &job.context,
        &AtomicBool::new(false),
    )
}
