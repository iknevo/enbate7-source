//! Shared listener helpers extracted from `src/linux/dictation.rs` so the
//! listener loop stays small and self-contained.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Instant;

use color_eyre::Result;
use color_eyre::eyre::eyre;

use crate::app_settings::AppSettings;
use crate::audio::{CaptureInstant, RecoveringAudioInput};
use crate::control::PrintReply;
use crate::desktop::events::{DictationPhase, EventLog, VoiceEvent, VoiceState, now_ms};
use crate::desktop::host::DesktopShortcuts;
use crate::dictation::service::ServiceDictations;
use crate::dictation::{DictationCapture, POST_RELEASE_TAIL, ReleaseWait};
use crate::feedback::{self, Tone};
use crate::transcription::engine::TranscriptionEngine;

pub(super) struct OutputWorker {
    pub(super) stop: Arc<AtomicBool>,
    pub(super) worker: Option<thread::JoinHandle<()>>,
}

impl OutputWorker {
    pub(super) fn shutdown(&mut self) -> Result<()> {
        self.stop.store(true, Ordering::Release);
        if self
            .worker
            .take()
            .is_some_and(|worker| worker.join().is_err())
        {
            return Err(eyre!("Linux dictation worker panicked"));
        }
        Ok(())
    }
}

impl Drop for OutputWorker {
    fn drop(&mut self) {
        let _ = self.shutdown();
    }
}

/// The line a listener prints once its shortcuts are settled: what actually
/// starts dictation from here. `commands` is whether `hex` commands reach
/// this listener.
pub(super) fn readiness_message(
    device: &str,
    hotkey: &str,
    shortcuts: &DesktopShortcuts,
    commands: bool,
) -> String {
    let ready = format!("Enbate7 dictation is ready on {device}.");
    match shortcuts {
        DesktopShortcuts::Registered | DesktopShortcuts::Portal(_) => {
            format!("{ready} Hold {hotkey} to dictate; Ctrl-C stops.")
        }
        // A listener sets its status before it reports ready, so no running
        // listener prints this.
        DesktopShortcuts::Unregistered => format!("{ready} Ctrl-C stops."),
        DesktopShortcuts::Commands if commands => format!(
            "{ready} No shortcut is bound: bind `enbate7 dictation start` and `enbate7 dictation stop` \
             (or `enbate7 dictation toggle`) in your desktop's keybindings; Ctrl-C stops."
        ),
        DesktopShortcuts::Commands => format!(
            "{ready} No shortcut is bound and this foreground listener can't receive `hex` \
             commands: run `enbate7 start` and bind `enbate7 dictation toggle` in your desktop's \
             keybindings; Ctrl-C stops."
        ),
    }
}

/// Applies the saved sound settings and preloads the tones.
pub(crate) fn initialize_feedback(settings: &crate::app_settings::AppSettings) {
    feedback::set_enabled(settings.sound_effects);
    feedback::set_volume(settings.sound_effect_volume.clamp(0.0, 1.0));
    feedback::set_sound_set(settings.sound_theme);
    if let Err(error) = feedback::preload() {
        tracing::warn!(%error, "recording sounds are unavailable; continuing without feedback");
    }
}

/// Starts a client's dictation, which counts at once (no hold threshold),
/// and answers its start. A client that already gave up gets no recording.
pub(super) fn start_service_capture(
    capture: &mut DictationCapture,
    service: &mut ServiceDictations,
    suppressor: &crate::linux::audio_control::AudioSuppressor,
    started_at: CaptureInstant,
    sample_rate: u32,
) {
    capture.start_programmatic_at(started_at);
    if service.started(sample_rate) {
        suppressor.suppress();
    } else {
        capture.cancel();
    }
}

/// Streams once the hold counts, so short taps and chords never reach the
/// model; a Toggle press is deliberate and streams at once.
pub(super) fn stream_when_due(
    capture: &mut DictationCapture,
    engine: &TranscriptionEngine,
    toggle: bool,
) {
    if capture.is_recording() && (toggle || capture.is_intentional()) {
        capture.begin_stream(engine);
    }
}

pub(super) fn active_state(recording: bool, pending: usize) -> VoiceState {
    if recording {
        VoiceState::Dictating
    } else if pending > 0 {
        VoiceState::Transcribing
    } else {
        VoiceState::Listening
    }
}

/// Logs a failed dictation or paste with the sound set's error sound.
pub(super) fn fail(events: &EventLog, error: impl Into<String>) -> Result<()> {
    feedback::play(Tone::Error);
    let error = error.into();
    tracing::warn!(error = %error, "dictation failed");
    events.dictation(DictationPhase::Failed(error), "")?;
    Ok(())
}

pub(super) fn emit_state(events: &mut EventLog, state: VoiceState, device: &str) -> Result<()> {
    events.emit(&VoiceEvent::State {
        timestamp_ms: now_ms(),
        state,
        device: device.into(),
    })?;
    Ok(())
}

/// Opens `--device`, else the microphone `settings` select, else the system
/// default, or keeps it released while idle.
pub(super) fn microphone_input(
    settings: &AppSettings,
    device: Option<&str>,
) -> RecoveringAudioInput {
    let microphone = settings.microphone.as_deref();
    if settings.release_microphone_while_idle {
        RecoveringAudioInput::closed(device, 0, microphone)
    } else {
        RecoveringAudioInput::open(device, 0, microphone)
    }
}

pub(super) fn released_label(settings: &AppSettings, device: Option<&str>) -> String {
    device
        .or(settings.microphone.as_deref())
        .unwrap_or("System default")
        .to_string()
}

/// Closes a microphone released while idle, or opens one kept warm, once
/// nothing records.
pub(super) fn reconcile_idle_microphone(
    input: &mut RecoveringAudioInput,
    release_while_idle: bool,
    busy: bool,
    last_captured_through: &mut Option<CaptureInstant>,
    audio_ready: &mut bool,
) {
    if busy {
        return;
    }
    if release_while_idle {
        if input.is_active() {
            input.close();
            *last_captured_through = None;
            *audio_ready = false;
        }
    } else if !input.is_active() {
        input.request_open();
    }
}

/// A release whose capture is still collecting its post-release tail.
pub(super) struct Finishing {
    pub(super) release: ReleaseWait,
    pub(super) context: crate::linux::context::PendingContext,
    pub(super) ocr: crate::dictation::ocr_capture::OcrCapture,
    pub(super) print: Option<PrintReply>,
    pub(super) flavour: crate::dictation::DictationFlavour,
    /// A shortcut, not a `enbate7 dictation` command, started the capture.
    pub(super) by_shortcut: bool,
    pub(super) released: Instant,
    /// Labs › Stop phrase: the words that ended this capture, when they did.
    pub(super) stop_phrase: Option<String>,
}

/// Starts collecting a release's tail. A release that will be transcribed
/// is announced at once rather than after its tail; a short tap is discarded
/// on its release alone, needs no tail, and stays silent.
///
/// The release restores any muted output before playing the stop tone so it is
/// heard while the tail is still captured. The silence gate ignores the tail,
/// so the tone itself never makes a silent clip transcribe.
pub(super) fn begin_finishing(
    capture: &DictationCapture,
    ended_at: CaptureInstant,
    print: Option<PrintReply>,
    announce: impl FnOnce(),
) -> Finishing {
    let release = ReleaseWait::new(capture, ended_at);
    if release.waits() {
        announce();
    }
    Finishing {
        release,
        context: Default::default(),
        ocr: Default::default(),
        print,
        flavour: crate::dictation::DictationFlavour::Normal,
        by_shortcut: false,
        released: Instant::now(),
        stop_phrase: None,
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn enter_finishing(
    capture: &mut DictationCapture,
    settings: &AppSettings,
    suppressor: &crate::linux::audio_control::AudioSuppressor,
    released_at: CaptureInstant,
    flavour: crate::dictation::DictationFlavour,
    by_shortcut: bool,
    print: Option<PrintReply>,
    stop_phrase: Option<String>,
) -> Finishing {
    capture.limit_stream_to(released_at, POST_RELEASE_TAIL);
    Finishing {
        flavour,
        by_shortcut,
        context: if capture.would_transcribe(released_at) {
            crate::linux::context::begin_capture(
                !flavour.raw()
                    && (crate::dictation::modes::uses_page(&settings.dictation_processing)
                        || settings.labs.voice_prompt),
            )
        } else {
            Default::default()
        },
        ocr: Default::default(),
        stop_phrase,
        ..begin_finishing(capture, released_at, print, || {
            suppressor.restore_then(feedback::deferred_stop())
        })
    }
}
