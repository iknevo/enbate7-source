//! The one local model Linux and Windows hold: a GGUF model on transcribe.cpp,
//! or a TinyASR model. TinyASR runs on the CPU only, so it is told apart before
//! anything about a GPU: it starts no driver, leaves no GPU warning, and is
//! never timed against a GPU or reloaded because of one.

use std::sync::atomic::AtomicBool;

use color_eyre::eyre::Result;

use super::{GgufTranscriber, TimedSpan, check_canceled, device, gpu_health};
use crate::app_settings::TranscriptionDevice;
use crate::transcription::models::{
    ModelRuntime, TranscriptionModelId, TranscriptionSelection, definition, validate,
};
use crate::transcription::tiny_asr::TinyAsr;
use crate::transcription::transcript::{TimestampLevel, Transcript};
use crate::transcription::{Heard, SpeechBackend};

pub enum LocalTranscriber {
    Gguf(Box<GgufTranscriber>),
    TinyAsr {
        model: Box<TinyAsr>,
        /// The CPU, for Settings and `enbate7 status`.
        backend: SpeechBackend,
    },
}

/// The Speech engine setting `selection` loads for: the one in Settings, or
/// the CPU for a model that runs nowhere else, so changing the setting never
/// reloads that model.
pub(super) fn device_for(selection: &TranscriptionSelection) -> TranscriptionDevice {
    if uses_gpu(selection) {
        device()
    } else {
        TranscriptionDevice::Cpu
    }
}

/// Whether `selection`'s model can run on a GPU, so Settings has something to
/// say about one.
pub fn uses_gpu(selection: &TranscriptionSelection) -> bool {
    !definition(selection.model).runtime.cpu_only()
}

impl LocalTranscriber {
    /// Loads `selection`; a GGUF model is warmed where Settings › Speech
    /// engine says.
    pub fn load(selection: &TranscriptionSelection) -> Result<Self> {
        Self::load_cancellable(selection, &AtomicBool::new(false))
    }

    pub(crate) fn load_cancellable(
        selection: &TranscriptionSelection,
        canceled: &AtomicBool,
    ) -> Result<Self> {
        if !matches!(validate(selection)?.runtime, ModelRuntime::TinyAsr(_)) {
            return GgufTranscriber::load_cancellable(selection, canceled)
                .map(Box::new)
                .map(Self::Gguf);
        }
        check_canceled(canceled)?;
        let model = Box::new(TinyAsr::load(selection)?);
        check_canceled(canceled)?;
        // An earlier model's "Auto uses the CPU" note is not about this one.
        gpu_health::set_auto_on_cpu(false);
        Ok(Self::TinyAsr {
            model,
            backend: SpeechBackend {
                kind: "cpu".into(),
                device: "CPU".into(),
                crash_fallback: false,
            },
        })
    }

    /// The Speech engine setting it loaded for.
    pub(super) fn preference(&self) -> TranscriptionDevice {
        match self {
            Self::Gguf(model) => model.preference,
            Self::TinyAsr { .. } => TranscriptionDevice::Cpu,
        }
    }

    /// Whether it is on the CPU only because the GPU had no room.
    pub(super) fn gpu_full(&self) -> bool {
        match self {
            Self::Gguf(model) => model.gpu_full,
            Self::TinyAsr { .. } => false,
        }
    }

    /// The out-of-memory fallback this model took, for the dictation engine
    /// to publish in Settings (#1984). `None` on a GPU.
    pub(crate) fn out_of_memory(&self) -> Option<&gpu_health::Failure> {
        match self {
            Self::Gguf(model) => model.out_of_memory(),
            Self::TinyAsr { .. } => None,
        }
    }

    pub fn device_label(&self) -> &str {
        match self {
            Self::Gguf(model) => model.device_label(),
            Self::TinyAsr { backend, .. } => &backend.device,
        }
    }

    /// Where this model runs, for `enbate7 status` and Settings.
    pub(crate) fn backend(&self) -> &SpeechBackend {
        match self {
            Self::Gguf(model) => model.backend(),
            Self::TinyAsr { backend, .. } => backend,
        }
    }

    /// The model this transcriber was loaded for.
    pub(crate) fn model_id(&self) -> TranscriptionModelId {
        match self {
            Self::Gguf(model) => model.model_id(),
            Self::TinyAsr { model, .. } => model.model_id(),
        }
    }

    /// The selection this model was loaded for, so the transcription engine
    /// can say which model it holds.
    pub(crate) fn own_selection(&self) -> Option<&TranscriptionSelection> {
        match self {
            Self::Gguf(model) => model.own_selection(),
            Self::TinyAsr { model, .. } => Some(model.selection()),
        }
    }

    pub(crate) fn matches_selection(&self, selection: &TranscriptionSelection) -> bool {
        match self {
            Self::Gguf(model) => model.matches_selection(selection),
            Self::TinyAsr { model, .. } => model.matches_selection(selection),
        }
    }

    /// Brings an idle GGUF model's weights back before audio arrives.
    /// TinyASR's are small and in main memory.
    pub(crate) fn prewarm(&mut self) -> Result<()> {
        match self {
            Self::Gguf(model) => model.prewarm(),
            Self::TinyAsr { .. } => Ok(()),
        }
    }

    pub(crate) fn stream_options(&self) -> Option<&transcribe_cpp::StreamOptions> {
        match self {
            Self::Gguf(model) => model.stream_options(),
            Self::TinyAsr { .. } => None,
        }
    }

    /// Whether this model's family can stream on some device.
    pub(crate) fn supports_streaming(&self) -> bool {
        match self {
            Self::Gguf(model) => model.supports_streaming(),
            Self::TinyAsr { .. } => false,
        }
    }

    /// Silence a live stream of this model hears before it finalizes, the
    /// same trailing silence its whole-clip runs get.
    pub(crate) fn stream_trailing_silence(&self) -> usize {
        match self {
            Self::Gguf(model) => model.stream_trailing_silence(),
            Self::TinyAsr { .. } => 0,
        }
    }

    /// Whether a live stream of this model must end its text with closing
    /// sentence punctuation before it is trusted, as Unified English's does
    /// (issue 1933).
    pub(crate) fn stream_requires_closing_mark(&self) -> bool {
        match self {
            Self::Gguf(model) => model.stream_requires_closing_mark(),
            Self::TinyAsr { .. } => false,
        }
    }

    /// Whether this model streams with Parakeet's buffered chunk menus, whose
    /// first-word timestamp lags its audio.
    pub(crate) fn streams_buffered_parakeet(&mut self) -> bool {
        match self {
            Self::Gguf(model) => model.streams_buffered_parakeet(),
            Self::TinyAsr { .. } => false,
        }
    }

    pub(crate) fn with_stream<R>(
        &mut self,
        stream_options: &transcribe_cpp::StreamOptions,
        cancel: &transcribe_cpp::CancelToken,
        drive: impl FnOnce(&mut transcribe_cpp::Stream<'_>) -> R,
    ) -> transcribe_cpp::Result<R> {
        match self {
            Self::Gguf(model) => model.with_stream(stream_options, cancel, drive),
            Self::TinyAsr { .. } => Err(transcribe_cpp::Error::NotImplemented(
                "TinyASR cannot stream yet".into(),
            )),
        }
    }

    pub fn transcribe(&mut self, samples: &[f32]) -> Result<String> {
        self.transcribe_with_language(samples)
            .map(|heard| heard.text)
    }

    /// [`Self::transcribe`] with the language the model reported hearing.
    pub fn transcribe_with_language(&mut self, samples: &[f32]) -> Result<Heard> {
        match self {
            Self::Gguf(model) => model.transcribe_with_language(samples),
            Self::TinyAsr { model, .. } => model.transcribe_with_language(samples),
        }
    }

    /// Transcribes a complete 16 kHz clip, padded as a dictation's clip is.
    pub(crate) fn transcribe_clip(&mut self, samples: Vec<f32>) -> Result<String> {
        match self {
            Self::Gguf(model) => model.transcribe_clip(samples),
            Self::TinyAsr { .. } => self.transcribe(&samples),
        }
    }

    /// [`Self::transcribe_clip`] with the model's own segment and word times.
    pub(crate) fn transcribe_timed(&mut self, samples: Vec<f32>) -> Result<Transcript> {
        match self {
            Self::Gguf(model) => model.transcribe_timed(samples),
            Self::TinyAsr { model, .. } => model.transcribe(&samples),
        }
    }

    /// The finest native timings this model gives, as a timed request needs
    /// them. Never the level a caller asked for.
    pub(crate) fn timestamps(&self) -> TimestampLevel {
        match self {
            Self::Gguf(model) => model.timestamps(),
            Self::TinyAsr { model, .. } => model.timestamps(),
        }
    }

    /// Text and word times (ms from the clip's start) for a capture.
    pub fn transcribe_words(&mut self, samples: &[f32]) -> Result<(String, Vec<TimedSpan>)> {
        match self {
            Self::Gguf(model) => model.transcribe_words(samples),
            Self::TinyAsr { model, .. } => {
                let transcript = model.transcribe(samples)?;
                let words = transcript
                    .words
                    .into_iter()
                    .map(|word| (word.start_ms, word.end_ms, word.text))
                    .collect();
                Ok((transcript.text, words))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn selection(model: TranscriptionModelId, language: &str) -> TranscriptionSelection {
        TranscriptionSelection {
            model,
            language: language.into(),
        }
    }

    #[test]
    fn a_cpu_only_model_ignores_the_speech_engine_setting() {
        let tiny = selection(TranscriptionModelId::TinyAsrArabic, "ar");
        let gguf = selection(TranscriptionModelId::QwenCleoAsr17B, "ar");
        assert_eq!(device_for(&tiny), TranscriptionDevice::Cpu);
        assert_eq!(device_for(&gguf), device());
    }
}
