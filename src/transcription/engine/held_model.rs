//! The engine's model as the transcriber that local API hosts and background
//! work run on, without loading or switching it.

use color_eyre::eyre::Result;

use super::Model;

/// A model the engine can hold: any transcriber on macOS, the one
/// local model on Linux and Windows.
#[cfg(target_os = "macos")]
pub(crate) type HeldModel = crate::transcription::Transcriber;
#[cfg(not(target_os = "macos"))]
pub(crate) type HeldModel = crate::transcription::local_transcriber::LocalTranscriber;

/// The engine's model when it is `selection`, never loading or switching one.
pub(crate) fn held<'a>(
    model: &'a mut Model,
    selection: &crate::transcription::models::TranscriptionSelection,
) -> Option<&'a mut HeldModel> {
    #[cfg(target_os = "macos")]
    let model = model.active()?;
    model.matches_selection(selection).then_some(model)
}

/// Transcribes a complete 16 kHz clip with a held model, padded as a
/// dictation's clip is.
pub(crate) fn transcribe_clip(model: &mut HeldModel, samples: Vec<f32>) -> Result<String> {
    #[cfg(target_os = "macos")]
    return model.transcribe(samples);
    #[cfg(not(target_os = "macos"))]
    model.transcribe_clip(samples)
}
