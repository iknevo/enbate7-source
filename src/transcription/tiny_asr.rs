//! TinyASR: a small speech model that runs on the CPU, through the vendored
//! `tinyasr` library (`vendor/tinyasr`).
//!
//! It transcribes whole clips. The library cuts a clip into sentences with its
//! own speech detector, so silence gives no text, and a clip of any length
//! needs no cutting or padding here.

use std::io::Read;
#[cfg(any(target_os = "linux", test))]
use std::path::Path;
use std::time::Instant;

use color_eyre::eyre::{Result, WrapErr, bail, eyre};
use tinyasr::Word;

use super::gguf_session::job_cancel;
use super::models::{
    ModelRuntime, TranscriptionModelId, TranscriptionSelection, has_a_file, read_checked, validate,
};
use super::transcript::{Heard, Transcript, TranscriptSegment};
use crate::app_settings::arabic_dialect;
use crate::dictation::vocabulary;

/// The most threads a run uses, so a machine with many cores keeps some for
/// everything else.
const MAX_THREADS: usize = 8;

/// The most the pack and the voice detector may unpack to. They unpack to 48 MB
/// and 2 MB, so there is room for a newer version several times as large, while
/// a wrong file can't fill the memory: gzip can pack a thousand times as much.
const MAX_PACK: u64 = 256 * 1024 * 1024;
const MAX_VAD: u64 = 16 * 1024 * 1024;

pub(crate) mod guard;

pub struct TinyAsr {
    models: tinyasr::Models,
    threads: usize,
    selection: TranscriptionSelection,
}

impl TinyAsr {
    pub fn load(selection: &TranscriptionSelection) -> Result<Self> {
        let definition = validate(selection)?;
        if !matches!(definition.runtime, ModelRuntime::TinyAsr(_)) {
            bail!("{} is not a TinyASR model", definition.name);
        }
        if !has_a_file(&definition) {
            bail!("{} is not installed", definition.name);
        }
        let started = Instant::now();
        // Hashed at every load, not only when downloaded: 33 MB takes about 20 ms
        // of the quarter of a second a load takes on an M2.
        let files = read_checked(&definition)?;
        let [pack, vad] = files.as_slice() else {
            bail!("{} is not made of two files", definition.name);
        };
        let threads = performance_cores().min(MAX_THREADS);
        let model = Self::open(pack, vad, selection, threads)
            .wrap_err_with(|| format!("could not load {}", definition.name))?;
        tracing::info!(
            threads,
            load_ms = started.elapsed().as_millis(),
            "loaded TinyASR transcription model"
        );
        Ok(model)
    }

    /// Loads the contents of the two `.gz` files.
    fn open(
        pack: &[u8],
        vad: &[u8],
        selection: &TranscriptionSelection,
        threads: usize,
    ) -> Result<Self> {
        let (asr, vad) = (unpacked(pack, MAX_PACK)?, unpacked(vad, MAX_VAD)?);
        let files = tinyasr::Files {
            asr: &asr,
            vad: &vad,
        };
        let mut models =
            guard::guarded(|| tinyasr::Models::load(files))?.map_err(|error| eyre!(error))?;
        models.set_threads(threads);
        Ok(Self {
            models,
            threads,
            selection: selection.clone(),
        })
    }

    pub(crate) fn matches_selection(&self, selection: &TranscriptionSelection) -> bool {
        &self.selection == selection
    }

    pub(crate) fn selection(&self) -> &TranscriptionSelection {
        &self.selection
    }

    pub(crate) fn model_id(&self) -> TranscriptionModelId {
        self.selection.model
    }

    /// The text of 16 kHz audio. The language is the one it was told, so it
    /// reports none.
    pub(crate) fn transcribe_with_language(&mut self, samples: &[f32]) -> Result<Heard> {
        self.transcribe(samples)
            .map(|transcript| transcript.text.into())
    }

    /// The text of 16 kHz audio with each sentence's and word's times, in the
    /// dialect chosen now and with the vocabulary saved now, so a change to
    /// either needs no reload.
    /// Cancelling the engine's job stops it after the sentence it is on.
    ///
    /// A panic in the library fails this run only. The weights are never
    /// written after loading and a run keeps its own state, so the model is
    /// kept. Its threads are replaced: the panic poisons the lock that hands
    /// them work, and the library then does everything on one thread for good.
    pub(crate) fn transcribe(&mut self, samples: &[f32]) -> Result<Transcript> {
        let phrases = vocabulary::context_phrases();
        let run = guard::guarded(|| {
            transcribe_as(&self.models, arabic_dialect().code(), phrases, samples)
        });
        let mut transcript = match run {
            Ok(transcript) => transcript?,
            Err(stopped) => {
                self.models.set_threads(self.threads);
                return Err(stopped.into());
            }
        };
        vocabulary::correct_sounds_like_in(&mut transcript);
        Ok(transcript)
    }
}

/// Recognizes `samples` in `dialect`, one of the codes the pack names, leaning
/// toward `phrases` by their score.
fn transcribe_as(
    models: &tinyasr::Models,
    dialect: &str,
    phrases: Option<(Vec<String>, f32)>,
    samples: &[f32],
) -> Result<Transcript> {
    let mut run = tinyasr::Transcription::new(models, dialect, tinyasr::DEFAULT_BEAM)
        .map_err(|error| eyre!("transcription failed: {error}"))?;
    if let Some((phrases, score)) = phrases {
        let phrases: Vec<&str> = phrases.iter().map(String::as_str).collect();
        run.set_context_phrases(&phrases, score);
    }
    run.push(samples);
    run.finish();
    let cancel = job_cancel();
    let cancelled = || cancel.as_ref().is_some_and(|cancel| cancel.is_cancelled());
    let mut pieces = Vec::new();
    loop {
        if cancelled() {
            bail!("transcription was cancelled");
        }
        let Some(piece) = run.next() else { break };
        pieces.push(piece);
    }
    Ok(transcript(&pieces))
}

/// The pieces as one text, each piece a segment.
fn transcript(pieces: &[Vec<Word>]) -> Transcript {
    let mut transcript = Transcript::default();
    for piece in pieces {
        append(&mut transcript.text, piece);
        let mut text = String::new();
        append(&mut text, piece);
        let (Some(first), Some(last)) = (piece.first(), piece.last()) else {
            continue;
        };
        transcript
            .segments
            .push(span(first.start, last.end, text.clone()));
        transcript.words.extend(
            piece
                .iter()
                .map(|word| span(word.start, word.end, word.text.clone())),
        );
    }
    transcript
}

/// Adds `words` to `text`, a space before each unless it joins the one before.
fn append(text: &mut String, words: &[Word]) {
    for word in words {
        if !text.is_empty() && !word.join {
            text.push(' ');
        }
        text.push_str(&word.text);
    }
}

fn span(start: f32, end: f32, text: String) -> TranscriptSegment {
    let ms = |seconds: f32| (f64::from(seconds.max(0.0)) * 1_000.0).round() as i64;
    TranscriptSegment {
        start_ms: ms(start),
        end_ms: ms(end.max(start)),
        text,
    }
}

/// What a `.gz` file's contents unpack to, at most `limit` bytes. Its own
/// checksum is checked on the way.
fn unpacked(packed: &[u8], limit: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    flate2::read::GzDecoder::new(packed)
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .wrap_err("could not unpack a model file")?;
    if bytes.len() as u64 > limit {
        bail!("a model file unpacks to more than {limit} bytes");
    }
    Ok(bytes)
}

/// How many cores the machine has for demanding work: on a chip with two
/// kinds, the fast ones only, since a run waits for its slowest thread.
fn performance_cores() -> usize {
    fast_cores()
        .or_else(|| {
            // Two threads per core is the usual count on a PC.
            std::thread::available_parallelism()
                .ok()
                .map(|threads| threads.get().div_ceil(2))
        })
        .unwrap_or(1)
        .max(1)
}

#[cfg(target_os = "macos")]
fn fast_cores() -> Option<usize> {
    // `perflevel0` is the fastest kind; an Intel Mac has only `physicalcpu`.
    [c"hw.perflevel0.physicalcpu", c"hw.physicalcpu"]
        .into_iter()
        .find_map(|name| {
            let mut count: libc::c_int = 0;
            let mut size = std::mem::size_of_val(&count);
            // SAFETY: `name` ends in NUL, and `count` is as large as `size`
            // says for these integer values.
            let status = unsafe {
                libc::sysctlbyname(
                    name.as_ptr(),
                    (&raw mut count).cast(),
                    &raw mut size,
                    std::ptr::null_mut(),
                    0,
                )
            };
            (status == 0).then_some(count)
        })
        .and_then(|count| usize::try_from(count).ok())
        .filter(|count| *count > 0)
}

/// The physical cores that reach the machine's highest clock, or nearly.
#[cfg(target_os = "linux")]
fn fast_cores() -> Option<usize> {
    let cpus = Path::new("/sys/devices/system/cpu");
    let cores: Vec<(String, u64)> = std::fs::read_dir(cpus)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let cpu = entry.path();
            let clock = std::fs::read_to_string(cpu.join("cpufreq/cpuinfo_max_freq")).ok()?;
            let siblings =
                std::fs::read_to_string(cpu.join("topology/thread_siblings_list")).ok()?;
            Some((siblings.trim().to_owned(), clock.trim().parse().ok()?))
        })
        .collect();
    fastest(cores)
}

/// The physical cores in Windows' highest efficiency class.
#[cfg(target_os = "windows")]
fn fast_cores() -> Option<usize> {
    use windows_sys::Win32::System::SystemInformation::{
        GetLogicalProcessorInformationEx, RelationProcessorCore,
        SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX,
    };
    let mut size = 0_u32;
    // SAFETY: a null buffer of size 0 only asks for the size.
    unsafe {
        GetLogicalProcessorInformationEx(RelationProcessorCore, std::ptr::null_mut(), &raw mut size)
    };
    // `u64`s, so the records are aligned.
    let mut buffer = vec![0_u64; (size as usize).div_ceil(8)];
    if buffer.is_empty() {
        return None;
    }
    // SAFETY: `buffer` holds at least `size` bytes.
    let filled = unsafe {
        GetLogicalProcessorInformationEx(
            RelationProcessorCore,
            buffer.as_mut_ptr().cast(),
            &raw mut size,
        )
    };
    if filled == 0 {
        return None;
    }
    let mut classes = Vec::new();
    let mut offset = 0_usize;
    while offset < size as usize {
        // SAFETY: `offset` is inside the `size` bytes Windows filled.
        let record = unsafe { buffer.as_ptr().cast::<u8>().add(offset) }
            .cast::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX>();
        // Read field by field: a record can be shorter than its type, so there
        // may be no whole one to refer to.
        // SAFETY: each record starts where the one before says it ends, aligned
        // for its type, and a `RelationProcessorCore` one has both fields.
        let (class, length) = unsafe {
            (
                (*record).Anonymous.Processor.EfficiencyClass,
                (*record).Size,
            )
        };
        classes.push(class);
        if length == 0 {
            break;
        }
        offset += length as usize;
    }
    let highest = classes.iter().max()?;
    Some(classes.iter().filter(|class| *class == highest).count())
}

/// How many of `cores` are of the fastest kind. Each is named by the threads
/// it runs, so its second thread isn't counted, and has its highest clock.
/// Cores of one kind can differ by a few percent.
#[cfg(any(target_os = "linux", test))]
fn fastest(mut cores: Vec<(String, u64)>) -> Option<usize> {
    cores.sort();
    cores.dedup_by(|a, b| a.0 == b.0);
    let highest = cores.iter().map(|(_, clock)| *clock).max()?;
    Some(
        cores
            .iter()
            .filter(|(_, clock)| clock.saturating_mul(10) >= highest.saturating_mul(9))
            .count(),
    )
}

#[cfg(test)]
#[path = "tiny_asr_tests.rs"]
mod tests;
