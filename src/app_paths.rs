use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use color_eyre::eyre::{Result, eyre};
use tracing_subscriber::fmt::writer::MakeWriterExt;

/// Whether this is a local build (`HEX_LOCAL_BUILD=1`): made from a checkout
/// for its owner's own machine, so it never checks for or offers updates.
pub fn is_local_build() -> bool {
    option_env!("HEX_LOCAL_BUILD") == Some("1")
}

/// Whether Enbate7's own defaults apply: in every build but the unit tests, many
/// of which still describe the app it was forked from.
pub const fn is_enbate7() -> bool {
    !cfg!(test)
}

/// The name menus show, so a test build running beside Enbate7 reads as itself.
#[cfg(target_os = "macos")]
pub fn app_name() -> &'static str {
    "Enbate7"
}

pub fn support_dir() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("HEX_APPLICATION_SUPPORT_DIR") {
        return Ok(path.into());
    }
    let data =
        dirs::data_dir().ok_or_else(|| eyre!("application data directory is unavailable"))?;
    Ok(data.join(data_folder_name()))
}

/// This build's folder in the system's application data folders. Enbate7 was
/// first called Oolha, and keeps that folder so nobody loses settings, history
/// or models.
pub fn data_folder_name() -> &'static str {
    if is_enbate7() { "oolha" } else { "hex" }
}

pub fn logs_dir() -> Result<PathBuf> {
    static LOGS: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    machine_local(&LOGS, "logs")
}

/// Where the speech models live (`transcription::models::models_dir`).
pub fn models_dir() -> Result<PathBuf> {
    static MODELS: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    machine_local(&MODELS, "models")
}

/// Where Enbate7 Annotate writes new `.hexannotation` packages by default:
/// `Enbate7/annotations` in the system's application data folder (`enbate7` on
/// Linux; `%LOCALAPPDATA%` on Windows, which keeps large screen recordings out
/// of Roaming Profiles). With `HEX_APPLICATION_SUPPORT_DIR` it is
/// `<support>/annotations`.
pub fn annotations_dir() -> Result<PathBuf> {
    if !is_enbate7() || std::env::var_os("HEX_APPLICATION_SUPPORT_DIR").is_some() {
        return support_annotations_dir();
    }
    let data = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .or_else(dirs::data_local_dir)
    } else {
        dirs::data_dir()
    }
    .ok_or_else(|| eyre!("application data directory is unavailable"))?;
    Ok(named_annotations_dir(&data))
}

fn named_annotations_dir(data: &Path) -> PathBuf {
    let name = if cfg!(target_os = "linux") {
        "enbate7"
    } else {
        "Enbate7"
    };
    data.join(name).join("annotations")
}

/// Where annotations went by default in earlier versions, when that isn't
/// [`annotations_dir`]. They are read and expire there and never move: each
/// one's receipt and the paths already copied from it name that folder.
pub fn former_annotations_dir() -> Option<PathBuf> {
    let former = support_annotations_dir().ok()?;
    (annotations_dir().ok()? != former).then_some(former)
}

fn support_annotations_dir() -> Result<PathBuf> {
    let roaming = support_dir()?.join("annotations");
    Ok(match local_support_dir() {
        Some(local) => move_once(&roaming, &local.join("annotations")),
        None => roaming,
    })
}

/// `name` in the support folder, except on Windows, where logs and models
/// belong to this computer: `%LOCALAPPDATA%\hex`, not the Roaming
/// `%APPDATA%\hex`, which managed networks copy to a server at every sign-in.
/// An older Enbate7's Roaming copy moves over once. While it can't (a running Enbate7
/// holds its files), the Roaming copy keeps being used, so nothing downloads
/// again.
fn machine_local(cell: &std::sync::OnceLock<PathBuf>, name: &str) -> Result<PathBuf> {
    if let Some(path) = cell.get() {
        return Ok(path.clone());
    }
    let roaming = support_dir()?.join(name);
    let path = match local_support_dir() {
        Some(local) => move_once(&roaming, &local.join(name)),
        None => roaming,
    };
    Ok(cell.get_or_init(|| path).clone())
}

/// `%LOCALAPPDATA%\hex` on Windows, unless a data folder is chosen for this
/// run (`HEX_APPLICATION_SUPPORT_DIR`); elsewhere none.
fn local_support_dir() -> Option<PathBuf> {
    if !cfg!(windows) || std::env::var_os("HEX_APPLICATION_SUPPORT_DIR").is_some() {
        return None;
    }
    std::env::var_os("LOCALAPPDATA")
        .filter(|value| !value.is_empty())
        .map(|local| PathBuf::from(local).join(data_folder_name()))
}

/// `local`, after moving `roaming` there if only `roaming` exists. A move that
/// fails leaves `roaming` in place and in use.
fn move_once(roaming: &Path, local: &Path) -> PathBuf {
    if local.exists() || !roaming.exists() {
        return local.to_path_buf();
    }
    let moved = local
        .parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| fs::rename(roaming, local));
    match moved {
        Ok(()) => local.to_path_buf(),
        Err(_) => roaming.to_path_buf(),
    }
}

/// Creates `directory` readable only by this user, and tightens it if an
/// older Enbate7 left it open. Tightening is best-effort: a folder Enbate7 can't
/// chmod (another owner, a mount that refuses it) is logged, never fatal.
/// Windows folders already inherit the per-user `%APPDATA%` permissions.
pub fn create_private_dir(directory: &Path) -> std::io::Result<()> {
    fs::create_dir_all(directory)?;
    #[cfg(unix)]
    tighten(directory, 0o700);
    Ok(())
}

/// Opens `path` to append, readable only by this user, tightening a file an
/// older Enbate7 created open (best-effort, as `create_private_dir`).
pub fn open_private_append(path: &Path) -> std::io::Result<fs::File> {
    let mut options = OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let file = options.open(path)?;
    #[cfg(unix)]
    tighten(path, 0o600);
    Ok(file)
}

#[cfg(unix)]
fn tighten(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    if let Err(error) = fs::set_permissions(path, fs::Permissions::from_mode(mode)) {
        tracing::warn!(path = %path.display(), %error, "could not make this private");
    }
}

/// Creates the logs directory, appends process diagnostics to `process.log`
/// alongside stderr, installs the global tracing subscriber, keeps the logs
/// bounded (`desktop::log_trim`), and routes Ctrl-C to `shutdown`. Returns the
/// logs directory.
pub fn init_process_logging(shutdown: &'static AtomicBool) -> Result<PathBuf> {
    let log_dir = logs_dir()?;
    create_private_dir(&log_dir)?;
    let process_log = open_private_append(&log_dir.join("process.log"))?;
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("enbate7=info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr.and(Mutex::new(process_log)))
        .init();
    log_panics();
    crate::desktop::log_trim::start(&log_dir);
    ctrlc::set_handler(|| shutdown.store(true, Ordering::Relaxed))?;
    Ok(log_dir)
}

/// Records every panic in `process.log` before the installed report runs.
/// Desktop apps have no console, so the default stderr report is otherwise
/// lost and a crashed worker thread leaves no trace. A panic inside TinyASR,
/// whose message could quote what somebody said, leaves only where it was.
fn log_panics() {
    let report = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Some(line) = crate::transcription::tiny_asr::guard::log_line(info) {
            tracing::error!("{line}");
            return;
        }
        tracing::error!(
            thread = std::thread::current().name().unwrap_or("unnamed"),
            backtrace = %std::backtrace::Backtrace::force_capture(),
            "panic: {info}"
        );
        report(info);
    }));
}

pub fn opencode_workspace() -> Result<PathBuf> {
    Ok(support_dir()?.join("opencode"))
}

pub fn local_api_discovery_file() -> Result<PathBuf> {
    Ok(support_dir()?.join("local-api.json"))
}

pub fn personal_commands_status_file() -> Result<PathBuf> {
    Ok(support_dir()?.join("personal-commands.json"))
}

/// The config hash the person allowed to use `fetch` and run programs. It
/// lives here, not in the config folder, so a config cannot allow itself.
pub fn transform_trust_file() -> Result<PathBuf> {
    Ok(support_dir()?.join("transform-trust.json"))
}

/// Bounded local confusion-pair counts for Labs › Learn from corrections,
/// stored owner-only beside settings rather than inside `settings.json`.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn correction_pairs_file() -> Result<PathBuf> {
    Ok(support_dir()?.join("correction-pairs.json"))
}

pub fn personal_commands_workspace() -> Result<PathBuf> {
    user_config_dir()
}

/// The per-user config folder holding `hex.config.ts` on every OS: `~/.config/hex`, or `~/.config/oolha` for Enbate7.
fn user_config_dir() -> Result<PathBuf> {
    let home = home_dir().ok_or_else(|| eyre!("home directory is unavailable"))?;
    Ok(user_config_dir_in(&home, is_enbate7()))
}

/// The home folder. On Windows `USERPROFILE` names it, as `HOME` does
/// elsewhere, so a copy of Enbate7 launched with another profile folder (an
/// isolated benchmark) reads that folder's config; `dirs::home_dir` asks the
/// shell for the signed-in user's own folder instead. Every path Enbate7 derives
/// from the user's folders goes through these, as Annotate's engine does
/// (`scrawl_router::user_dirs`).
pub fn home_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    if let Some(profile) = std::env::var_os("USERPROFILE").filter(|profile| !profile.is_empty()) {
        return Some(profile.into());
    }
    dirs::home_dir()
}

/// The roaming data folder: `APPDATA` on Windows, else `dirs::data_dir`.
pub fn data_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    if let Some(roaming) = std::env::var_os("APPDATA").filter(|value| !value.is_empty()) {
        return Some(roaming.into());
    }
    dirs::data_dir()
}

/// The Pictures folder: `dirs::picture_dir`, else `Pictures` in the home
/// folder, and in a redirected Windows profile `Pictures` in that profile.
pub fn pictures_dir() -> PathBuf {
    #[cfg(windows)]
    if let Some(profile) = redirected_profile() {
        return profile.join("Pictures");
    }
    dirs::picture_dir()
        .or_else(|| home_dir().map(|home| home.join("Pictures")))
        .unwrap_or_else(|| PathBuf::from("Pictures"))
}

/// Where Labs › Screenshots saves by default: `<Pictures>/Enbate7`
/// (`~/Pictures/Enbate7` on macOS).
pub fn screenshots_dir() -> PathBuf {
    pictures_dir().join("Enbate7")
}

/// The Windows profile `USERPROFILE` names, when it is not the signed-in
/// user's own: a copy of Enbate7 launched with another profile folder (an
/// isolated benchmark) keeps that profile's folders in use.
#[cfg(windows)]
fn redirected_profile() -> Option<PathBuf> {
    let profile = home_dir()?;
    let own = dirs::home_dir()?;
    let name = |path: &Path| {
        path.to_string_lossy()
            .trim_end_matches(['\\', '/'])
            .to_string()
    };
    (!name(&profile).eq_ignore_ascii_case(&name(&own))).then_some(profile)
}

/// The Documents folder: `dirs::document_dir`, or `Documents` in a Windows
/// profile `USERPROFILE` points to that is not the signed-in user's own.
pub fn document_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    if let Some(profile) = redirected_profile() {
        return Some(profile.join("Documents"));
    }
    dirs::document_dir()
}

/// The Downloads folder (Labs › Transcribe dropped audio saves there when a
/// dropped file's own folder can't take its transcript): `dirs::download_dir`,
/// else `Downloads` in the home folder, and in a redirected Windows profile
/// `Downloads` in that profile.
pub fn downloads_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    if let Some(profile) = redirected_profile() {
        return Some(profile.join("Downloads"));
    }
    dirs::download_dir().or_else(|| home_dir().map(|home| home.join("Downloads")))
}

/// The Audio folder (the file dialog for Labs › Transcribe dropped audio
/// starts there): `dirs::audio_dir`, or `Music` in a redirected Windows
/// profile.
pub fn audio_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    if let Some(profile) = redirected_profile() {
        return Some(profile.join("Music"));
    }
    dirs::audio_dir()
}

fn user_config_dir_in(home: &std::path::Path, test_build: bool) -> PathBuf {
    home.join(".config")
        .join(if test_build { "oolha" } else { "hex" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_older_roaming_folder_moves_to_the_local_one_once() {
        let root = std::env::temp_dir().join(format!("hex-local-move-{}", std::process::id()));
        let roaming = root.join("Roaming").join("hex").join("models");
        let local = root.join("Local").join("hex").join("models");
        fs::create_dir_all(&roaming).unwrap();
        fs::write(roaming.join("model.gguf"), b"weights").unwrap();

        assert_eq!(move_once(&roaming, &local), local);
        assert_eq!(fs::read(local.join("model.gguf")).unwrap(), b"weights");
        assert!(!roaming.exists());

        // Later runs, and fresh installs, use the local folder as it is.
        assert_eq!(move_once(&roaming, &local), local);
        let fresh = root.join("Fresh").join("models");
        assert_eq!(move_once(&root.join("none"), &fresh), fresh);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_move_that_fails_keeps_the_roaming_folder_in_use() {
        let root = std::env::temp_dir().join(format!("hex-local-stay-{}", std::process::id()));
        let roaming = root.join("Roaming").join("models");
        fs::create_dir_all(&roaming).unwrap();
        // A file where the local parent folder should be makes the move fail.
        fs::write(root.join("Local"), b"").unwrap();

        assert_eq!(
            move_once(&roaming, &root.join("Local").join("models")),
            roaming
        );
        assert!(roaming.exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn the_logs_folder_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join(format!("hex-private-dir-{}", std::process::id()));
        let logs = root.join("logs");
        fs::create_dir_all(&logs).unwrap();
        fs::set_permissions(&logs, fs::Permissions::from_mode(0o755)).unwrap();

        create_private_dir(&logs).unwrap();
        create_private_dir(&root.join("fresh")).unwrap();

        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&logs), 0o700);
        assert_eq!(mode(&root.join("fresh")), 0o700);
        fs::remove_dir_all(root).unwrap();
    }

    /// A panic about a piece of text can quote the text. One inside TinyASR, on
    /// the thread that called it or on one of its own, must not reach the log.
    #[test]
    fn a_panic_inside_tinyasr_is_logged_by_its_place_alone() {
        use crate::transcription::tiny_asr::guard::guarded;
        use std::sync::Arc;

        #[derive(Clone, Default)]
        struct Log(Arc<Mutex<Vec<u8>>>);
        impl std::io::Write for Log {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(bytes);
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        impl Log {
            fn take(&self) -> String {
                String::from_utf8(std::mem::take(&mut self.0.lock().unwrap())).unwrap()
            }
        }
        /// Fails with a message that quotes what it was given.
        fn cut(text: &str) {
            panic!("could not cut {text}");
        }
        const SAID: &str = "كلام-سري marker";

        let log = Log::default();
        let writer = log.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_writer(move || writer.clone())
            .with_ansi(false)
            .finish();
        let dispatch = tracing::Dispatch::new(subscriber);
        tracing::dispatcher::with_default(&dispatch, || {
            log_panics();
            assert!(guarded(|| cut(SAID)).is_err());
            let here = log.take();

            let worker = dispatch.clone();
            let ended = std::thread::Builder::new()
                .name("tinyasr".into())
                .spawn(move || tracing::dispatcher::with_default(&worker, || cut(SAID)))
                .unwrap()
                .join();
            assert!(ended.is_err());
            let on_its_thread = log.take();
            for line in [here, on_its_thread] {
                assert!(line.contains("TinyASR panicked at src"), "{line}");
                assert!(line.contains("app_paths.rs:"), "{line}");
                assert!(!line.contains("marker"), "{line}");
                assert!(!line.contains("سري"), "{line}");
                assert_eq!(line.lines().count(), 1, "{line}");
            }

            // Any other panic is logged whole, also after one of those.
            let other = std::panic::catch_unwind(|| cut(SAID));
            assert!(other.is_err());
            let line = log.take();
            assert!(line.contains("panic: "), "{line}");
            assert!(line.contains("marker"), "{line}");
            assert!(line.contains("backtrace="), "{line}");
        });
        drop(std::panic::take_hook());
    }

    #[test]
    fn each_build_has_its_own_config_folder() {
        let home = std::path::Path::new("/Users/alex");
        assert_eq!(
            user_config_dir_in(home, false),
            home.join(".config").join("hex")
        );
        assert_eq!(
            user_config_dir_in(home, true),
            home.join(".config").join("oolha")
        );
    }

    #[test]
    fn annotations_go_to_a_folder_named_enbate7() {
        let dir = named_annotations_dir(Path::new("data"));
        let name = dir.parent().and_then(Path::file_name).unwrap();
        assert!(name.eq_ignore_ascii_case("enbate7"), "{}", dir.display());
        assert!(dir.ends_with("annotations"));
        // Unit tests keep the support folder, so there is no former one.
        assert_eq!(former_annotations_dir(), None);
    }

    #[test]
    fn default_screenshots_folder_lives_under_pictures_hex() {
        let dir = screenshots_dir();
        assert_eq!(dir, pictures_dir().join("Enbate7"));
        assert_eq!(dir.file_name().and_then(|n| n.to_str()), Some("Enbate7"));
        assert_ne!(
            dir.file_name().and_then(|n| n.to_str()),
            Some("Desktop"),
            "{}",
            dir.display()
        );
    }
}
