//! Finishing a Windows capture: a shortcut's clip becomes the job its output
//! stage reads, and a client's `/dictations` clip goes to the engine.

use std::sync::mpsc::{self, SyncSender, TrySendError};

use super::*;
use crate::dictation::Finish;

/// Logs a failed dictation or paste with the sound set's error sound.
pub(super) fn fail(events: &EventLog, error: impl Into<String>) -> Result<()> {
    crate::feedback::play(crate::feedback::Tone::Error);
    let error = error.into();
    tracing::warn!(error = %error, "dictation failed");
    events.dictation(DictationPhase::Failed(error), "")?;
    Ok(())
}

/// Starts a client's dictation, which counts at once (no hold threshold),
/// and answers its start. A client that already gave up gets no recording.
/// The capture's marker when it records.
pub(super) fn start_service_capture(
    capture: &mut DictationCapture,
    service: &mut ServiceDictations,
    suppressor: &crate::windows::audio_control::AudioSuppressor,
    indicator: Option<&crate::rune_hud::HudSender>,
    started_at: CaptureInstant,
    sample_rate: u32,
) -> Option<crate::audio::capture_marker::CaptureMarker> {
    capture.start_programmatic_at(started_at);
    if !service.started(sample_rate) {
        capture.cancel();
        return None;
    }
    suppressor.suppress();
    if let Some(indicator) = indicator {
        indicator.send(crate::rune_hud::HudEvent::Started);
    }
    Some(crate::audio::capture_marker::CaptureMarker::new())
}

/// Drops what is left of a client's ended dictation (its finish already took
/// the clip) and clears the HUD it showed.
pub(super) fn end_service_capture(
    capture: &mut DictationCapture,
    suppressor: &crate::windows::audio_control::AudioSuppressor,
    indicator: Option<&crate::rune_hud::HudSender>,
    recording: &mut Option<crate::audio::capture_marker::CaptureMarker>,
) {
    capture.cancel();
    suppressor.restore();
    if recording.take().is_some()
        && let Some(indicator) = indicator
    {
        indicator.send(crate::rune_hud::HudEvent::Cancelled);
    }
}

/// Finishes a client's `/dictations` capture: its exact end, with no release
/// tail. Its text answers through the listener's service reply channel from a
/// detached thread, so no wait holds the loop. A refused clip answers at once.
pub(super) fn finish_service(
    capture: &mut DictationCapture,
    id: u64,
    ended_at: CaptureInstant,
    engine: &TranscriptionEngine,
    service: &mut ServiceDictations,
    results: &mpsc::Sender<(u64, Result<String, String>)>,
) {
    match capture.finish_with_tail(ended_at, Duration::ZERO) {
        Finish::Discard => service.complete(id, Err("capture-discarded".into())),
        Finish::Transcribe(mut clip) => {
            service.transcribing(id, clip.duration_ms());
            let transcript = match engine.finish(
                clip.take_stream(),
                clip.take_pause_chunks(),
                clip.into_transcription_samples(),
            ) {
                Ok(transcript) => transcript,
                Err(error) => {
                    service.complete(id, Err(format!("{error:#}")));
                    return;
                }
            };
            let results = results.clone();
            thread::spawn(move || {
                let result = transcript.wait().map(|transcribed| transcribed.text);
                let _ = results.send((id, result));
            });
        }
    }
}

/// What a finished capture became.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Submitted {
    /// The clip went to the dictation worker.
    pub job: bool,
    /// The clip was discarded and every sample was exactly zero: the stream
    /// runs but delivers digital silence (#3228).
    pub digital_silence: bool,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn submit_capture(
    capture: &mut DictationCapture,
    ended_at: CaptureInstant,
    tail: Duration,
    engine: &TranscriptionEngine,
    jobs: &SyncSender<OutputJob>,
    events: &mut EventLog,
    pending: &mut usize,
    print: Option<PrintReply>,
    flavour: crate::dictation::DictationFlavour,
    by_shortcut: bool,
    context: crate::windows::context::PendingContext,
    stop_phrase: Option<String>,
    return_to: Option<crate::windows::paste::CaptureWindow>,
) -> Result<Submitted> {
    let mut submitted = Submitted::default();
    let no_speech = |print: Option<PrintReply>| {
        if let Some(print) = print {
            print.send(PrintedTranscript::NoSpeech);
        }
    };
    match capture.finish_with_tail(ended_at, tail) {
        Finish::Discard => {
            no_speech(print);
            events.dictation(DictationPhase::Discarded, "")?
        }
        Finish::Transcribe(clip) if clip.is_near_silent() => {
            submitted.digital_silence = clip.is_digital_silence();
            no_speech(print);
            events.dictation(DictationPhase::Discarded, "")?
        }
        Finish::Transcribe(clip) => {
            let job = ClipJob {
                print,
                flavour,
                by_shortcut,
                context,
                stop_phrase,
                return_to,
                salvaged: false,
            };
            match queue_clip(clip, job, engine, jobs, pending)? {
                Queued::Job => {
                    submitted.job = true;
                    events.dictation(DictationPhase::Transcribing, "")?
                }
                Queued::Full => fail(events, "dictation queue is full")?,
            }
        }
    }
    Ok(submitted)
}

/// What a recording whose microphone stopped mid-dictation became.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Salvaged {
    /// The audio before the loss went to the dictation worker.
    Job,
    /// Nothing worth transcribing: too short or near-silent.
    Nothing,
    /// The clip was worth keeping but the queue was full; already reported.
    Rejected,
}

/// A shortcut dictation whose microphone stopped delivering keeps the audio
/// it heard before the loss (#3629), as on macOS: it is transcribed like any
/// dictation, kept in History, and copied instead of pasted, because whatever
/// disrupted the microphone may have taken focus.
#[allow(clippy::too_many_arguments)]
pub(super) fn salvage_capture(
    capture: &mut DictationCapture,
    through: CaptureInstant,
    engine: &TranscriptionEngine,
    jobs: &SyncSender<OutputJob>,
    events: &mut EventLog,
    pending: &mut usize,
    flavour: crate::dictation::DictationFlavour,
    by_shortcut: bool,
    reads_page: bool,
    return_to: Option<crate::windows::paste::CaptureWindow>,
) -> Result<Salvaged> {
    let clip = match capture.finish_with_tail(through, Duration::ZERO) {
        Finish::Transcribe(clip) if !clip.is_near_silent() => clip,
        _ => return Ok(Salvaged::Nothing),
    };
    let job = ClipJob {
        print: None,
        flavour,
        by_shortcut,
        context: crate::windows::context::begin_capture(!flavour.raw() && reads_page),
        stop_phrase: None,
        return_to,
        salvaged: true,
    };
    match queue_clip(clip, job, engine, jobs, pending)? {
        Queued::Job => {
            events.salvaged_dictation()?;
            Ok(Salvaged::Job)
        }
        Queued::Full => {
            fail(events, "dictation queue is full")?;
            Ok(Salvaged::Rejected)
        }
    }
}

/// A finished clip's job fields besides its audio.
struct ClipJob {
    print: Option<PrintReply>,
    flavour: crate::dictation::DictationFlavour,
    by_shortcut: bool,
    context: crate::windows::context::PendingContext,
    stop_phrase: Option<String>,
    return_to: Option<crate::windows::paste::CaptureWindow>,
    salvaged: bool,
}

enum Queued {
    Job,
    Full,
}

fn queue_clip(
    mut clip: crate::dictation::DictationClip,
    job: ClipJob,
    engine: &TranscriptionEngine,
    jobs: &SyncSender<OutputJob>,
    pending: &mut usize,
) -> Result<Queued> {
    let audio_ms = clip.duration_ms();
    let mut stream = clip.take_stream();
    let pause_chunks = clip.take_pause_chunks();
    let samples = clip.into_transcription_samples();
    let language = engine
        .held_selection()
        .unwrap_or_else(|| crate::app_settings::transcription_selection().1)
        .language;
    if let Some(stream) = &mut stream {
        stream.set_punctuates_downstream(crate::dictation::cleanup::will_punctuate(
            !job.flavour.raw(),
            &language,
        ));
    }
    let recording = crate::history::Recording::keep(&samples);
    let transcript = engine.finish(stream, pause_chunks, samples)?;
    let job = OutputJob::Dictation(Box::new(Job {
        context: job.context,
        transcript,
        audio_ms,
        language,
        recording,
        print: job.print,
        flavour: job.flavour,
        by_shortcut: job.by_shortcut,
        stop_phrase: job.stop_phrase,
        return_to: job.return_to,
        salvaged: job.salvaged,
    }));
    match jobs.try_send(job) {
        Ok(()) => {
            *pending += 1;
            Ok(Queued::Job)
        }
        Err(TrySendError::Full(_)) => Ok(Queued::Full),
        Err(TrySendError::Disconnected(_)) => Err(eyre!("Windows dictation worker is unavailable")),
    }
}
