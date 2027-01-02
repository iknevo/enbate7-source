//! Launch at login on Linux: the XDG autostart entry
//! `~/.config/autostart/io.github.iknevo.oolha.desktop`, named for Enbate7's app id, the
//! same managed file the installer writes. Enbate7 only replaces or removes an entry that carries its
//! `X-Oolha-Managed=true` mark; the file on disk is the only state.

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use color_eyre::eyre::{Result, WrapErr, bail, eyre};

const MANAGED_MARK: &str = "X-Oolha-Managed=true";

fn autostart_dir() -> Result<PathBuf> {
    let config = dirs::config_dir().ok_or_else(|| eyre!("the config directory is unavailable"))?;
    Ok(config.join("autostart"))
}

fn entry_path() -> Result<PathBuf> {
    Ok(autostart_dir()?.join(format!("{}.desktop", crate::linux::portal::APP_ID)))
}

/// Keeps the managed autostart entry current: its icon (#652), and its command when
/// the program it starts is gone, as after a downloaded binary moved or a
/// package replaced it (#736). A symlink is the user's, whatever it points to.
pub fn tidy() -> Result<()> {
    let directory = autostart_dir()?;
    refresh_in(&directory, &launcher()?)
}

fn refresh_in(directory: &Path, launcher: &Path) -> Result<()> {
    let entry = directory.join(format!("{}.desktop", crate::linux::portal::APP_ID));
    match fs::symlink_metadata(&entry) {
        Ok(metadata) if metadata.is_file() => {}
        Ok(_) => return Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            return Err(error).wrap_err_with(|| format!("could not read {}", entry.display()));
        }
    }
    let current = fs::read_to_string(&entry)
        .wrap_err_with(|| format!("could not read {}", entry.display()))?;
    if !current.lines().any(|line| line.trim() == MANAGED_MARK) {
        return Ok(());
    }
    let refreshed = if starts(&current)
        && program(&current).is_none_or(|program| superseded(&program, launcher))
        && launcher.is_file()
    {
        tracing::info!(entry = %entry.display(), "pointed Launch at login at this Enbate7");
        self::entry(launcher)
    } else {
        crate::linux::portal::with_name(&crate::linux::portal::with_icon(&current))
    };
    if refreshed == current {
        return Ok(());
    }
    write_atomically(&entry, &refreshed)
}

/// The program a managed entry's `Exec=` starts: its first argument, quoted
/// as [`exec_argument`] writes it.
pub(crate) fn program(entry: &str) -> Option<PathBuf> {
    let exec = entry
        .lines()
        .find_map(|line| line.trim().strip_prefix("Exec="))?;
    // The key file's string escapes first, then the Exec quoting.
    let mut unescaped = String::new();
    let mut escapes = exec.chars();
    while let Some(character) = escapes.next() {
        if character != '\\' {
            unescaped.push(character);
            continue;
        }
        match escapes.next() {
            Some('s') => unescaped.push(' '),
            Some('n') => unescaped.push('\n'),
            Some('t') => unescaped.push('\t'),
            Some('r') => unescaped.push('\r'),
            Some('\\') => unescaped.push('\\'),
            Some(other) => {
                unescaped.push('\\');
                unescaped.push(other);
            }
            None => unescaped.push('\\'),
        }
    }
    let mut characters = unescaped.strip_prefix('"')?.chars();
    let mut program = String::new();
    loop {
        match characters.next()? {
            '"' => return Some(PathBuf::from(program)),
            '\\' => program.push(characters.next()?),
            '%' => {
                characters.next()?;
                program.push('%');
            }
            character => program.push(character),
        }
    }
}

/// Whether the desktop starts Enbate7 at login: its autostart entry, or a user
/// target that wants `oolha.service`, as the Home Manager module's `autostart`
/// or `systemctl --user enable oolha.service` sets up (#1164).
pub fn is_enabled() -> Result<bool> {
    if service_enabled() {
        return Ok(true);
    }
    let path = entry_path()?;
    match fs::read_to_string(&path) {
        Ok(entry) => Ok(starts(&entry)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error).wrap_err_with(|| format!("could not read {}", path.display())),
    }
}

/// Writes or removes Enbate7's autostart entry: through the desktop's Background
/// portal where it has one (#812), else Enbate7's own managed file.
pub fn set_enabled(enabled: bool) -> Result<()> {
    let mut changed = CHANGES
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *changed = true;
    // systemd starts Enbate7 at login; that unit is the user's (or Home
    // Manager's) to enable, and an autostart entry beside it would only
    // start Enbate7 twice.
    if service_enabled() {
        if enabled {
            return Ok(());
        }
        bail!(
            "Enbate7 starts at login through its systemd user service (oolha.service); \
             turn it off where it was enabled, such as programs.enbate7.autostart in \
             Home Manager or `systemctl --user disable oolha.service`"
        );
    }
    let path = entry_path()?;
    let existing = read(&path)?;
    if let Some(entry) = &existing
        && !ours(entry)
    {
        bail!(
            "{} is not Enbate7's; edit or remove it yourself",
            path.display()
        );
    }
    let executable = launcher()?;
    match crate::linux::background::request(enabled, &executable) {
        Ok(Some(autostart)) if autostart == enabled => return Ok(()),
        Ok(_) => {}
        Err(error) => {
            tracing::warn!(error = format!("{error:#}"), "the Background portal failed")
        }
    }
    let existing = read(&path)?;
    if enabled {
        write_atomically(&path, &entry(&executable))
    } else if existing.is_some() {
        fs::remove_file(&path).wrap_err_with(|| format!("could not remove {}", path.display()))
    } else {
        Ok(())
    }
}

/// Tells the desktop's Background portal, once at startup, that Enbate7 runs in
/// the background, keeping Launch at login as it is. Asked only while the
/// autostart entry is absent or Enbate7's: any request rewrites or removes it.
pub fn announce_background() {
    let changed = CHANGES
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    // A Launch at login change already told the portal.
    if *changed {
        return;
    }
    let ask = || -> Result<()> {
        let path = entry_path()?;
        let existing = read(&path)?;
        if existing.as_deref().is_some_and(|entry| !ours(entry)) {
            return Ok(());
        }
        let enabled = existing.as_deref().is_some_and(starts);
        crate::linux::background::request(enabled, &launcher()?)?;
        Ok(())
    };
    if let Err(error) = ask() {
        tracing::warn!(error = format!("{error:#}"), "the Background portal failed");
    }
}

/// Whether a user target in `~/.config/systemd/user` wants `oolha.service`:
/// the link `systemctl --user enable` and Home Manager's `WantedBy` leave.
fn service_enabled() -> bool {
    dirs::config_dir()
        .is_some_and(|config| service_enabled_in(&config.join("systemd").join("user")))
}

fn service_enabled_in(units: &Path) -> bool {
    let Ok(entries) = fs::read_dir(units) else {
        return false;
    };
    entries.filter_map(|entry| entry.ok()).any(|entry| {
        entry
            .file_name()
            .to_str()
            .is_some_and(|name| name.ends_with(".wants"))
            && fs::symlink_metadata(entry.path().join("oolha.service")).is_ok()
    })
}

/// Launch at login changes and the startup announcement, one at a time:
/// whether a change has run.
static CHANGES: std::sync::Mutex<bool> = std::sync::Mutex::new(false);

/// The autostart entry's contents; a symlink or anything but a regular file
/// reads as empty, which is never Enbate7's, so Enbate7 leaves it alone.
fn read(path: &Path) -> Result<Option<String>> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if !metadata.file_type().is_file() => return Ok(Some(String::new())),
        Ok(_) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(error).wrap_err_with(|| format!("could not read {}", path.display()));
        }
    }
    match fs::read_to_string(path) {
        Ok(entry) => Ok(Some(entry)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).wrap_err_with(|| format!("could not read {}", path.display())),
    }
}

/// Enbate7's own entry: its managed mark, or the Background portal's, which
/// writes the entry under Enbate7's app id when Enbate7 asks (#812).
fn ours(entry: &str) -> bool {
    entry.lines().map(str::trim).any(|line| {
        line == MANAGED_MARK || line == format!("X-XDP-Autostart={}", crate::linux::portal::APP_ID)
    })
}

/// The executable the entry starts: a Nix package's wrapper, a version manager's
/// shim, or else this one.
pub(crate) fn launcher() -> Result<PathBuf> {
    let executable = std::env::current_exe().wrap_err("could not locate the Enbate7 executable")?;
    // Linux names a running binary that was removed or replaced "… (deleted)".
    let executable = match executable
        .to_str()
        .and_then(|path| path.strip_suffix(" (deleted)"))
    {
        Some(path) if !executable.is_file() => PathBuf::from(path),
        _ => executable,
    };
    Ok(nix_wrapper(&executable, &nix_profiles())
        .or_else(|| shim(&executable))
        .unwrap_or(executable))
}

/// Where Nix links the programs a person or the system installed.
fn nix_profiles() -> Vec<PathBuf> {
    let mut profiles = Vec::new();
    if let Some(home) = dirs::home_dir() {
        profiles.push(home.join(".nix-profile"));
    }
    if let Some(state) = dirs::state_dir() {
        profiles.push(state.join("nix/profile"));
        // The profile `site/install.sh` gives Enbate7.
        profiles.push(state.join("enbate7/profile"));
    }
    if let Some(user) = std::env::var_os("USER") {
        profiles.push(Path::new("/etc/profiles/per-user").join(user));
    }
    profiles.push("/run/current-system/sw".into());
    profiles.push("/nix/var/nix/profiles/default".into());
    profiles
}

/// The `bin/enbate7` of the Nix package (`flake.nix`) that keeps `executable`
/// in `libexec`: only that wrapper gives Enbate7 its libraries and paste
/// tools. A profile's link to it comes first, as it outlives the version.
fn nix_wrapper(executable: &Path, profiles: &[PathBuf]) -> Option<PathBuf> {
    const WRAPPER: &str = "bin/enbate7";
    let package = executable.ancestors().nth(3)?;
    if executable != package.join("libexec/enbate7/enbate7") {
        return None;
    }
    let wrapper = package.join(WRAPPER);
    let target = fs::canonicalize(&wrapper).ok()?;
    profiles
        .iter()
        .map(|profile| profile.join(WRAPPER))
        .find(|link| fs::canonicalize(link).is_ok_and(|path| path == target))
        .or(Some(wrapper))
}

/// A version manager's shim for `executable` (mise, asdf: `<root>/shims/enbate7`
/// beside `<root>/installs/…/enbate7`), which outlives the version it runs: only
/// one inside the home directory, the user's own and writable by no one else,
/// that runs Enbate7 from the home directory (a shim whose tool has no version set
/// there fails).
fn shim(executable: &Path) -> Option<PathBuf> {
    let home = dirs::home_dir()?;
    // `/home` is a link to `/var/home` on image-based desktops (GNOME OS,
    // Silverblue), and the executable's path is the resolved one.
    let home = fs::canonicalize(&home).unwrap_or(home);
    let shim = shim_path(executable, &home)?;
    static CHECKED: std::sync::Mutex<Option<(PathBuf, bool)>> = std::sync::Mutex::new(None);
    let mut checked = CHECKED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some((path, runs)) = checked.as_ref()
        && *path == shim
    {
        return runs.then_some(shim);
    }
    let runs = trusted(&shim) && runs_enbate7(&shim, &home);
    *checked = Some((shim.clone(), runs));
    runs.then_some(shim)
}

/// Where a version manager keeps `executable`'s shim, inside `home`.
fn shim_path(executable: &Path, home: &Path) -> Option<PathBuf> {
    let name = executable.file_name()?;
    let installs = executable
        .ancestors()
        .take_while(|ancestor| *ancestor != home)
        .find(|ancestor| ancestor.file_name().is_some_and(|name| name == "installs"))?;
    installs.starts_with(home).then_some(())?;
    let shim = installs.parent()?.join("shims").join(name);
    shim.is_file().then_some(shim)
}

/// The shim and its directory are the user's and writable by no one else;
/// the shim may link to a version manager the system installed (root's).
fn trusted(shim: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    // SAFETY: geteuid has no preconditions.
    let user = unsafe { libc::geteuid() };
    let private = |metadata: &fs::Metadata| metadata.mode() & 0o022 == 0;
    let Some(directory) = shim.parent() else {
        return false;
    };
    fs::symlink_metadata(directory)
        .is_ok_and(|metadata| metadata.is_dir() && metadata.uid() == user && private(&metadata))
        && fs::symlink_metadata(shim).is_ok_and(|metadata| metadata.uid() == user)
        && fs::metadata(shim).is_ok_and(|metadata| {
            (metadata.uid() == user || metadata.uid() == 0)
                && private(&metadata)
                && metadata.mode() & 0o111 != 0
        })
}

/// Whether `shim --help`, run from `home`, says it's Enbate7 (other tools are
/// called `enbate7` too).
fn runs_enbate7(shim: &Path, home: &Path) -> bool {
    use std::process::{Command, Stdio};
    let Ok(mut child) = Command::new(shim)
        .arg("--help")
        .current_dir(home)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(_)) | Err(_) => return false,
            Ok(None) if std::time::Instant::now() > deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(20)),
        }
    }
    let mut output = String::new();
    child
        .stdout
        .take()
        .is_some_and(|mut stdout| std::io::Read::read_to_string(&mut stdout, &mut output).is_ok())
        && output.contains("Local, observable voice")
}

/// Whether an entry that starts `program` should start `launcher` instead:
/// `program` is gone, or `launcher` is the version manager's shim that runs
/// it (#810), so an upgrade's prune can't strand the entry.
pub(crate) fn superseded(program: &Path, launcher: &Path) -> bool {
    program != launcher
        && launcher.is_file()
        && (!program.is_file() || shim(program).as_deref() == Some(launcher))
}

/// Whether an autostart entry starts its program: the spec's `Hidden` and
/// GNOME's enabled key can both turn it off.
fn starts(entry: &str) -> bool {
    !entry.lines().map(str::trim).any(|line| {
        line.eq_ignore_ascii_case("Hidden=true")
            || line.eq_ignore_ascii_case("X-GNOME-Autostart-enabled=false")
    })
}

fn entry(executable: &Path) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Enbate7\n\
         Comment=Local voice dictation\n\
         Exec={} start\n\
         Icon={}\n\
         Terminal=false\n\
         X-GNOME-Autostart-enabled=true\n\
         {MANAGED_MARK}\n",
        crate::linux::portal::exec_argument(&executable.to_string_lossy()),
        crate::linux::portal::APP_ID,
    )
}

/// `value` quoted as one Exec argument (Desktop Entry Specification).
fn write_atomically(path: &Path, contents: &str) -> Result<()> {
    let directory = path
        .parent()
        .ok_or_else(|| eyre!("{} has no parent directory", path.display()))?;
    fs::create_dir_all(directory)
        .wrap_err_with(|| format!("could not create {}", directory.display()))?;
    let staged = directory.join(format!(".{}.desktop.next", crate::linux::portal::APP_ID));
    let mut file = fs::File::create(&staged)
        .wrap_err_with(|| format!("could not write {}", staged.display()))?;
    file.write_all(contents.as_bytes())?;
    file.sync_all()?;
    fs::rename(&staged, path).wrap_err_with(|| format!("could not write {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_entry_starts_enbate7_with_a_quoted_path() {
        let entry = entry(Path::new("/home/a b/100%/enbate7$"));
        assert!(entry.contains("Exec=\"/home/a b/100%%/enbate7\\\\$\" start\n"));
        assert!(entry.contains("X-Oolha-Managed=true\n"));
        assert!(starts(&entry));
    }

    #[test]
    fn a_version_managers_shim_outlives_the_version() {
        let root = std::env::temp_dir().join(format!("enbate7-login-shim-{}", std::process::id()));
        let executable = root.join("mise/installs/enbate7/3.1.1/enbate7");
        fs::create_dir_all(executable.parent().unwrap()).unwrap();
        fs::write(&executable, "").unwrap();
        assert_eq!(shim_path(&executable, &root), None);
        fs::create_dir_all(root.join("mise/shims")).unwrap();
        fs::write(root.join("mise/shims/enbate7"), "").unwrap();
        assert_eq!(
            shim_path(&executable, &root),
            Some(root.join("mise/shims/enbate7"))
        );
        assert_eq!(shim_path(Path::new("/usr/bin/enbate7"), &root), None);
        // Outside the home directory a shim is nobody's to trust.
        assert_eq!(shim_path(&executable, Path::new("/home/nobody")), None);
        // The entry's program reads back through both levels of escaping.
        let odd = Path::new("/tmp/my $dir/100%/a\"b\\c/enbate7");
        assert_eq!(program(&entry(odd)).as_deref(), Some(odd));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_nix_package_starts_through_its_wrapper() {
        let root = std::env::temp_dir().join(format!("enbate7-login-nix-{}", std::process::id()));
        let package = |version: &str| {
            let package = root.join("store").join(version);
            for file in ["bin/enbate7", "libexec/enbate7/enbate7"] {
                let file = package.join(file);
                fs::create_dir_all(file.parent().unwrap()).unwrap();
                fs::write(file, "").unwrap();
            }
            package
        };
        let (old, new) = (package("old"), package("new"));
        let program = |package: &Path| package.join("libexec/enbate7/enbate7");
        let profile = root.join("profile");
        let profiles = [root.join("missing"), profile.clone()];
        // `nix run`: no profile has it.
        assert_eq!(
            nix_wrapper(&program(&new), &profiles),
            Some(new.join("bin/enbate7"))
        );
        std::os::unix::fs::symlink(&new, &profile).unwrap();
        assert_eq!(
            nix_wrapper(&program(&new), &profiles),
            Some(profile.join("bin/enbate7"))
        );
        // The profile's is another version.
        assert_eq!(
            nix_wrapper(&program(&old), &profiles),
            Some(old.join("bin/enbate7"))
        );
        // Not laid out as the package.
        assert_eq!(nix_wrapper(&new.join("bin/enbate7"), &profiles), None);
        assert_eq!(nix_wrapper(Path::new("/usr/bin/enbate7"), &profiles), None);
        fs::remove_file(new.join("bin/enbate7")).unwrap();
        assert_eq!(nix_wrapper(&program(&new), &profiles), None);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_installers_nix_profile_is_known() {
        let state = dirs::state_dir().unwrap();
        assert!(nix_profiles().contains(&state.join("enbate7/profile")));
    }

    #[test]
    fn a_symlinked_entry_is_never_enbate7s() {
        let root = std::env::temp_dir().join(format!("enbate7-login-link-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let target = root.join("target.desktop");
        fs::write(
            &target,
            "[Desktop Entry]\nX-XDP-Autostart=io.github.iknevo.oolha\n",
        )
        .unwrap();
        assert!(ours(&read(&target).unwrap().unwrap()));
        let link = root.join("io.github.iknevo.oolha.desktop");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        assert!(!ours(&read(&link).unwrap().unwrap()));
        assert_eq!(read(&root.join("missing.desktop")).unwrap(), None);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_managed_entry_names_its_icon() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!("enbate7-autostart-{unique}"));
        fs::create_dir_all(&directory).unwrap();
        let entry = directory.join("io.github.iknevo.oolha.desktop");
        fs::write(
            &entry,
            "[Desktop Entry]\nIcon=audio-input-microphone\nX-Oolha-Managed=true\nName=Oolha\n",
        )
        .unwrap();
        refresh_in(&directory, Path::new("/bin/sh")).unwrap();
        let refreshed = fs::read_to_string(&entry).unwrap();
        assert!(refreshed.contains("\nIcon=io.github.iknevo.oolha\n"));
        assert!(refreshed.contains("\nName=Enbate7\n"));
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn an_entry_whose_program_is_gone_starts_this_enbate7() {
        assert_eq!(
            program(&entry(Path::new("/home/a b/100%/enbate7$"))),
            Some(PathBuf::from("/home/a b/100%/enbate7$"))
        );
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!("enbate7-autostart-refresh-{unique}"));
        fs::create_dir_all(&directory).unwrap();
        let launcher = directory.join("enbate7");
        fs::write(&launcher, "").unwrap();
        let path = directory.join("io.github.iknevo.oolha.desktop");
        // A downloaded binary that has since moved.
        fs::write(&path, entry(&directory.join("Downloads/enbate7"))).unwrap();
        refresh_in(&directory, &launcher).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), entry(&launcher));
        // Turned off in the desktop's settings: left off.
        let off = format!("{}Hidden=true\n", entry(&directory.join("gone")));
        fs::write(&path, &off).unwrap();
        refresh_in(&directory, &launcher).unwrap();
        assert!(fs::read_to_string(&path).unwrap().contains("gone"));
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn an_enabled_systemd_unit_starts_enbate7_at_login() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let units = std::env::temp_dir().join(format!("enbate7-login-units-{unique}"));
        assert!(!service_enabled_in(&units));
        fs::create_dir_all(&units).unwrap();
        fs::write(units.join("oolha.service"), "[Unit]\n").unwrap();
        assert!(!service_enabled_in(&units));
        let wants = units.join("graphical-session.target.wants");
        fs::create_dir_all(&wants).unwrap();
        assert!(!service_enabled_in(&units));
        std::os::unix::fs::symlink(units.join("oolha.service"), wants.join("oolha.service"))
            .unwrap();
        assert!(service_enabled_in(&units));
        fs::remove_dir_all(units).unwrap();
    }

    #[test]
    fn hidden_or_disabled_entries_do_not_start() {
        assert!(!starts("[Desktop Entry]\nHidden=true\n"));
        assert!(!starts(
            "[Desktop Entry]\nX-GNOME-Autostart-enabled=false\n"
        ));
    }
}
