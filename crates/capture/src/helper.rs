//! `scrawl-helper`, the Swift executable shipped beside `enbate7` (see `helper/main.swift`).
//!
//! It owns the Apple frameworks that are Swift-only or absent from the objc2 bindings Enbate7
//! uses: SpeechAnalyzer transcription, CoreMediaIO/AVFoundation iPhone capture with a live
//! mirror window, and AVFoundation movie decoding.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;

use crate::model::{RgbaFrame, TranscriptData, TranscriptSegment, WordTiming};

pub fn path() -> Result<PathBuf> {
    if let Some(path) =
        std::env::var_os("ENBATE7_HELPER").or_else(|| std::env::var_os("SCRAWL_HELPER"))
    {
        return Ok(PathBuf::from(path));
    }
    let raw_exe = std::env::current_exe().context("Could not locate Enbate7")?;
    let exe = std::fs::canonicalize(&raw_exe).unwrap_or(raw_exe);
    helper_dirs(&exe)
        .map(|dir| dir.join("scrawl-helper"))
        .find(|path| path.is_file())
        .context("scrawl-helper is missing; rebuild Enbate7")
}

/// Where a helper can sit: beside the executable, one level up from `target/*/deps` for tests,
/// and the profile directory for cargo 1.100's `build/<package>/<hash>/out` test binaries.
fn helper_dirs(exe: &Path) -> impl Iterator<Item = &Path> {
    let profile = exe
        .ancestors()
        .find(|path| path.ends_with("build"))
        .and_then(Path::parent);
    exe.ancestors().skip(1).take(2).chain(profile)
}

/// Runs a helper command to completion and parses its JSON output.
fn run<T: for<'de> Deserialize<'de>>(args: &[&std::ffi::OsStr], timeout: Duration) -> Result<T> {
    run_program(&path()?, args, timeout)
}

fn run_program<T: for<'de> Deserialize<'de>>(
    program: &Path,
    args: &[&std::ffi::OsStr],
    timeout: Duration,
) -> Result<T> {
    run_program_with_stop(program, args, timeout, None)
}

fn run_program_with_stop<T: for<'de> Deserialize<'de>>(
    program: &Path,
    args: &[&std::ffi::OsStr],
    timeout: Duration,
    stop: Option<&AtomicBool>,
) -> Result<T> {
    if stop.is_some_and(|stop| stop.load(Ordering::Relaxed)) {
        bail!("scrawl-helper {:?} stopped", args.first());
    }
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("Could not start scrawl-helper")?;
    let mut stdout = child.stdout.take().context("No helper stdout")?;
    let mut stderr = child.stderr.take().context("No helper stderr")?;
    let caller = std::thread::current();
    let eof = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let reader_eof = std::sync::Arc::clone(&eof);
    let reader = std::thread::spawn(move || {
        let mut out = Vec::new();
        let _ = stdout.read_to_end(&mut out);
        reader_eof.store(true, std::sync::atomic::Ordering::Release);
        caller.unpark();
        out
    });
    let err_reader = std::thread::spawn(move || {
        let mut message = String::new();
        let _ = stderr.read_to_string(&mut message);
        message
    });
    let deadline = Instant::now() + timeout;
    let status = loop {
        if stop.is_some_and(|stop| stop.load(Ordering::Relaxed)) {
            let _ = child.kill();
            let _ = child.wait();
            bail!("scrawl-helper {:?} stopped", args.first());
        }
        if let Some(status) = child.try_wait()? {
            break status;
        }
        let now = Instant::now();
        if now >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            bail!("scrawl-helper {:?} timed out", args.first());
        }
        let wait = if stop.is_some() {
            Duration::from_millis(20).min(deadline - now)
        } else if eof.load(std::sync::atomic::Ordering::Acquire) {
            Duration::from_millis(10).min(deadline - now)
        } else {
            deadline - now
        };
        std::thread::park_timeout(wait);
    };
    let out = reader.join().unwrap_or_default();
    let message = err_reader.join().unwrap_or_default();
    if !status.success() {
        bail!("{}", message.trim());
    }
    serde_json::from_slice(&out).context("Invalid scrawl-helper output")
}

fn os(s: &str) -> &std::ffi::OsStr {
    std::ffi::OsStr::new(s)
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct PhoneDevice {
    pub id: String,
    pub name: String,
    pub model: String,
    pub width: u32,
    pub height: u32,
}

/// What macOS has granted Enbate7, from a fresh helper process (a long-running one can miss a
/// Screen Recording grant).
pub fn permissions()
-> Result<std::collections::BTreeMap<crate::permissions::Permission, crate::permissions::Status>> {
    run(&[os("permissions")], Duration::from_secs(5))
}

/// Cabled iPhones and iPads, from the USB registry (no camera permission needed). `id` is the
/// USB serial and the size is unknown until the mirror attaches.
pub fn devices() -> Result<Vec<PhoneDevice>> {
    run(&[os("devices")], Duration::from_secs(5))
}

#[derive(Deserialize)]
struct Transcript {
    #[serde(default)]
    engine: Option<String>,
    locale: String,
    text: String,
    segments: Vec<TranscriptSegment>,
    words: Vec<WordTiming>,
    /// No usable speech model: `downloading`, `unsupported` or `failed` (with `error`); on macOS
    /// 15 also `permission` (Speech Recognition is off) or `dictation` (no Dictation model).
    #[serde(default)]
    missing: Option<String>,
    #[serde(default)]
    error: Option<String>,
}

/// On-device transcription with measured word timings: SpeechAnalyzer on macOS 26,
/// SFSpeechRecognizer on macOS 15. Without a speech model the transcript is empty and `missing`
/// says why.
pub fn transcribe(audio: &Path) -> Result<TranscriptData> {
    let locale = crate::speech_model::locale_args();
    let mut args = vec![os("transcribe"), audio.as_os_str()];
    args.extend(locale.iter().map(|arg| arg.as_os_str()));
    let transcript: Transcript = run(&args, Duration::from_secs(180))?;
    let engine = transcript
        .engine
        .unwrap_or_else(|| "SpeechTranscriber".into());
    let missing = transcript.missing.map(|why| {
        crate::speech_model::missing(&why, &transcript.locale, transcript.error.as_deref())
    });
    Ok(TranscriptData {
        source: if missing.is_some() {
            "offline".into()
        } else if engine == "SFSpeechRecognizer" {
            "sf-speech-recognizer".into()
        } else {
            "speech-analyzer".into()
        },
        model: Some(format!("{engine} {}", transcript.locale)),
        text: transcript.text,
        segments: transcript.segments,
        words: transcript.words,
        estimated: false,
        missing,
    })
}

/// One line of `scrawl-helper speech-model [--install]`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct SpeechModelLine {
    pub status: String,
    #[serde(default)]
    pub engine: Option<String>,
    #[serde(default)]
    pub locale: Option<String>,
    #[serde(default)]
    pub locales: Option<Vec<String>>,
    #[serde(default)]
    pub progress: Option<f64>,
    #[serde(default)]
    pub error: Option<String>,
}

/// Runs `scrawl-helper speech-model --install` for the chosen language, handing each line to
/// `line` as it comes. The download can take minutes; the helper exits when it's done or has
/// failed, and is killed as soon as `stop` says a newer check superseded it.
pub fn install_speech_model(
    stop: &dyn Fn() -> bool,
    line: impl FnMut(SpeechModelLine),
) -> Result<()> {
    let mut command = Command::new(path()?);
    command.args(["speech-model", "--install"]);
    command.args(crate::speech_model::locale_args());
    install_with(command, stop, line)
}

fn install_with(
    mut command: Command,
    stop: &dyn Fn() -> bool,
    mut line: impl FnMut(SpeechModelLine),
) -> Result<()> {
    use std::io::BufRead;
    use std::sync::mpsc::RecvTimeoutError;

    if stop() {
        return Ok(());
    }
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("Could not start scrawl-helper")?;
    let stdout = child.stdout.take().context("No helper stdout")?;
    let mut stderr = child.stderr.take().context("No helper stderr")?;
    let errors = std::thread::spawn(move || {
        let mut message = String::new();
        let _ = stderr.read_to_string(&mut message);
        message
    });
    let (sender, lines) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for text in std::io::BufReader::new(stdout)
            .lines()
            .map_while(Result::ok)
        {
            if sender.send(text).is_err() {
                break;
            }
        }
    });
    loop {
        if stop() {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(());
        }
        match lines.recv_timeout(Duration::from_millis(250)) {
            Ok(text) => {
                if let Ok(parsed) = serde_json::from_str(&text) {
                    line(parsed);
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    let exit_deadline = Instant::now() + Duration::from_secs(5);
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if Instant::now() >= exit_deadline || stop() {
            let _ = child.kill();
            break child.wait()?;
        }
        std::thread::sleep(Duration::from_millis(15));
    };
    let message = errors.join().unwrap_or_default();
    if !status.success() {
        bail!("{}", message.trim());
    }
    Ok(())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Probe {
    pub duration_ms: u64,
    #[serde(default)]
    pub width: u32,
    #[serde(default)]
    pub height: u32,
    #[serde(default)]
    pub audio_tracks: u32,
    /// The video track's nominal frame rate (0 when unknown).
    #[serde(default)]
    pub fps: f64,
    /// Where the video track ends on the movie's timeline.
    #[serde(default)]
    pub video_ms: u64,
}

pub fn probe(movie: &Path) -> Result<Probe> {
    run(&[os("probe"), movie.as_os_str()], Duration::from_secs(30))
}

/// Mixes a movie's audio to 16 kHz mono WAV, aligned to the movie's start.
pub fn export_audio(movie: &Path, wav: &Path) -> Result<()> {
    let _: serde_json::Value = run(
        &[os("audio"), movie.as_os_str(), wav.as_os_str()],
        Duration::from_secs(120),
    )?;
    Ok(())
}

#[derive(Deserialize)]
struct FrameFile {
    t: u64,
    actual: u64,
    width: u32,
    height: u32,
    file: PathBuf,
}

pub enum FrameTimes<'a> {
    /// Nearest decodable frame every N ms, stamped with its actual time.
    Every(u64),
    /// Exactly these times.
    At(&'a [u64]),
}

/// Decodes movie frames into memory; `max_edge` 0 keeps native size.
pub fn frames(movie: &Path, times: FrameTimes, max_edge: u32) -> Result<Vec<RgbaFrame>> {
    let dir = std::env::temp_dir().join(format!(
        "scrawl-frames-{}",
        crate::pipeline::make_bundle_id()
    ));
    let (flag, value, sampled) = match times {
        FrameTimes::Every(ms) => ("--every", ms.max(1).to_string(), true),
        FrameTimes::At(times) => {
            if times.is_empty() {
                return Ok(Vec::new());
            }
            let list = times.iter().map(u64::to_string).collect::<Vec<_>>();
            ("--at", list.join(","), false)
        }
    };
    let edge = max_edge.to_string();
    let result: Result<Vec<FrameFile>> = run(
        &[
            os("frames"),
            movie.as_os_str(),
            os("--out-dir"),
            dir.as_os_str(),
            os(flag),
            os(&value),
            os("--max-edge"),
            os(&edge),
        ],
        Duration::from_secs(300),
    );
    let frames = result.and_then(|files| {
        if files.len() <= 1 {
            files
                .into_iter()
                .map(|file| {
                    let rgba = std::fs::read(&file.file)?;
                    ensure!(
                        rgba.len() == file.width as usize * file.height as usize * 4,
                        "Truncated helper frame"
                    );
                    let t = if sampled { file.actual } else { file.t };
                    Ok(RgbaFrame::new(t, file.width, file.height, rgba))
                })
                .collect()
        } else {
            let chunk_size = files.len().div_ceil(6).max(1);
            std::thread::scope(|scope| -> Result<Vec<RgbaFrame>> {
                let workers: Vec<_> = files
                    .chunks(chunk_size)
                    .map(|chunk| {
                        scope.spawn(move || -> Result<Vec<RgbaFrame>> {
                            chunk
                                .iter()
                                .map(|file| {
                                    let rgba = std::fs::read(&file.file)?;
                                    ensure!(
                                        rgba.len()
                                            == file.width as usize * file.height as usize * 4,
                                        "Truncated helper frame"
                                    );
                                    let t = if sampled { file.actual } else { file.t };
                                    Ok(RgbaFrame::new(t, file.width, file.height, rgba))
                                })
                                .collect()
                        })
                    })
                    .collect();
                let mut out = Vec::with_capacity(files.len());
                for worker in workers {
                    out.extend(
                        worker
                            .join()
                            .map_err(|_| anyhow::anyhow!("Frame read worker panicked"))??,
                    );
                }
                Ok(out)
            })
        }
    });
    std::thread::spawn(move || {
        let _ = std::fs::remove_dir_all(dir);
    });
    frames
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_superseded_install_stops_without_waiting_for_the_helper() {
        use std::sync::atomic::{AtomicBool, Ordering};

        let mut command = Command::new("/bin/sh");
        command.args([
            "-c",
            r#"echo '{"status":"downloading","progress":0.1}'; sleep 60"#,
        ]);
        let stop = AtomicBool::new(false);
        let started = Instant::now();
        let mut lines = Vec::new();
        install_with(command, &|| stop.load(Ordering::Relaxed), |l| {
            lines.push(l);
            stop.store(true, Ordering::Relaxed);
        })
        .unwrap();
        assert!(started.elapsed() < Duration::from_secs(5));
        assert_eq!(lines[0].status, "downloading");
    }

    #[test]
    fn run_program_drains_large_stderr_and_enforces_deadline_after_stdout_closes() {
        let dir = std::env::temp_dir().join(format!("enbate7-helper-err-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let script = dir.join("loud.sh");
        std::fs::write(
            &script,
            "#!/bin/sh\nhead -c 131072 /dev/zero | tr '\\0' 'w' >&2\necho '{\"ok\":true}'\n",
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let val: serde_json::Value = run_program(&script, &[], Duration::from_secs(5)).unwrap();
        assert_eq!(val["ok"], true);

        let hang = dir.join("hang.sh");
        std::fs::write(
            &hang,
            "#!/bin/sh\necho '{\"ok\":true}'\nexec >/dev/null\nsleep 30\n",
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&hang, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let started = Instant::now();
        let res: Result<serde_json::Value> = run_program(&hang, &[], Duration::from_millis(200));
        assert!(res.is_err());
        assert!(started.elapsed() < Duration::from_secs(3));
        let _ = std::fs::remove_dir_all(&dir);
    }

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "scrawl-{tag}-{}-{}",
                std::process::id(),
                crate::pipeline::make_bundle_id()
            ));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn join(&self, name: impl AsRef<Path>) -> PathBuf {
            self.0.join(name)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn process_dead(pid: i32) -> bool {
        Command::new("/bin/kill")
            .arg("-0")
            .arg(pid.to_string())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_or(true, |status| !status.success())
    }

    #[test]
    fn a_stopped_or_timed_out_helper_is_killed_and_reaped() {
        for stopping in [true, false] {
            let dir = TempDir::new(if stopping {
                "helper-stop"
            } else {
                "helper-timeout"
            });
            let pid_file = dir.join("pid");
            let script = format!("echo $$ > '{}'; exec sleep 5", pid_file.display());
            let args = [os("-c"), os(&script)];
            let stop = AtomicBool::new(false);
            let timeout = if stopping {
                Duration::from_secs(5)
            } else {
                Duration::from_millis(1_000)
            };
            let started = Instant::now();
            let result = if stopping {
                std::thread::scope(|scope| {
                    scope.spawn(|| {
                        for _ in 0..200 {
                            if pid_file.exists() {
                                break;
                            }
                            std::thread::sleep(Duration::from_millis(10));
                        }
                        std::thread::sleep(Duration::from_millis(30));
                        stop.store(true, Ordering::Relaxed);
                    });
                    run_program_with_stop::<serde_json::Value>(
                        Path::new("/bin/sh"),
                        &args,
                        timeout,
                        Some(&stop),
                    )
                })
            } else {
                run_program_with_stop::<serde_json::Value>(
                    Path::new("/bin/sh"),
                    &args,
                    timeout,
                    None,
                )
            };
            let elapsed = started.elapsed();
            assert!(result.is_err(), "{stopping}");
            assert!(elapsed < Duration::from_secs(3), "{stopping}: {elapsed:?}");
            let pid: i32 = std::fs::read_to_string(&pid_file)
                .unwrap()
                .trim()
                .parse()
                .unwrap();
            assert!(process_dead(pid), "helper pid {pid} survived ({stopping})");
        }
    }
}
