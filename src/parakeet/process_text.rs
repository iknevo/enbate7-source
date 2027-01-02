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
    // A voice prompt can run a request even when the rewrite is off, so the HUD shows its stage too.
    if profiles.rewrites() || profiles.voice_prompts(&job.text, &job.language) {
        processing();
    }
    profiles.process_cancellable(
        &job.text,
        &job.language,
        &job.context,
        &AtomicBool::new(false),
    )
}
