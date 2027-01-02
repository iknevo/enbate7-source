//! macOS installs: a `Enbate7.app` this user can replace updates itself. The
//! update ZIP is unpacked beside the installed bundle (same volume), its code
//! signature must come from Enbate7's own certificate, and on "Restart to
//! update" (or quit) the two bundles swap atomically (`renamex_np` with `RENAME_SWAP`). The old
//! bundle stays beside it until the new version launches and removes it; a
//! newer release staged while one waits removes the folder of the one it
//! replaces, so an Enbate7 that runs for days keeps one folder, not one per build.
//! A read-only, translocated, or root-owned location links to the site instead
//! of escalating. Administrators turn updates off with `DisableUpdates` in
//! the `io.github.iknevo.oolha` defaults domain.

use std::ffi::CString;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use color_eyre::eyre::{Result, WrapErr, bail, eyre};
use objc2_foundation::{NSString, NSUserDefaults};

use super::Method;
use super::staging::{self, PREFIX};

const BUNDLE_ID: &str = "io.github.iknevo.oolha";
/// Enbate7, signed with the certificate `scripts/enbate7-signing.sh` made on the
/// Mac that makes releases. macOS keeps its permissions for the same reason, and
/// `scripts/make-release.sh` checks the app against the same file.
const REQUIREMENT: &str = include_str!("../../app/enbate7-update-requirement.txt");

/// An unpacked, verified bundle and the installed bundle it replaces.
#[derive(Clone, Debug)]
pub struct Staged {
    update: PathBuf,
    installed: PathBuf,
}

#[cfg(test)]
impl Staged {
    pub fn dummy() -> Self {
        Self {
            update: PathBuf::new(),
            installed: PathBuf::new(),
        }
    }
}

/// The running `Enbate7.app`, when this executable is inside one.
fn installed_bundle() -> Option<PathBuf> {
    let executable = std::env::current_exe().ok()?.canonicalize().ok()?;
    let bundle = executable.parent()?.parent()?.parent()?;
    (bundle
        .extension()
        .is_some_and(|extension| extension == "app")
        && bundle.join("Contents/Info.plist").is_file())
    .then(|| bundle.to_path_buf())
}

pub fn method() -> Method {
    let Some(bundle) = installed_bundle() else {
        // A bare binary from a checkout.
        return Method::Source;
    };
    if replaceable(&bundle) {
        Method::Direct
    } else {
        Method::DownloadOnly
    }
}

/// Enbate7 replaces the bundle by renaming it inside its parent directory, so
/// both must be writable by this user, on a writable volume, and not a
/// Gatekeeper App Translocation copy.
fn replaceable(bundle: &Path) -> bool {
    let writable = |path: &Path| {
        CString::new(path.as_os_str().as_bytes())
            // access has no side effects; the string is NUL-terminated.
            .is_ok_and(|path| unsafe { libc::access(path.as_ptr(), libc::W_OK) } == 0)
    };
    !bundle
        .components()
        .any(|component| component.as_os_str() == "AppTranslocation")
        && bundle.parent().is_some_and(writable)
        && writable(bundle)
}

pub fn updates_disabled_by_policy() -> bool {
    NSUserDefaults::standardUserDefaults().boolForKey(&NSString::from_str("DisableUpdates"))
}

/// Removes what an earlier update left beside the bundle: the replaced
/// bundle once this (new) version runs, or an unpacked update never applied.
pub fn finish_on_launch() {
    let Some(bundle) = installed_bundle() else {
        return;
    };
    warn_unremoved(staging::remove_beside(&bundle, None));
}

/// One warning per folder that stays behind; the rest of the sweep still ran.
fn warn_unremoved(failures: Vec<staging::Failure>) {
    for failure in failures {
        tracing::warn!(
            error = %failure.error,
            path = %failure.path.display(),
            "could not remove an earlier Enbate7 update"
        );
    }
}

/// Removes the unpacked updates a newer staged release replaced: every
/// sibling with the staging prefix except the one `staged` unpacks into.
/// Called once `staged` is the update Enbate7 holds, so a newer build leaves one
/// folder, not one per build, however long Enbate7 runs.
pub fn remove_superseded(staged: &Staged) {
    let Some(folder) = staged.update.parent() else {
        return;
    };
    warn_unremoved(staging::remove_beside(&staged.installed, Some(folder)));
}

/// Removes an unpacked update Enbate7 will not use: a check that finished after a
/// quit had already installed the update it would have replaced.
pub fn discard(staged: &Staged) {
    let Some(folder) = staged.update.parent() else {
        return;
    };
    if let Err(error) = fs::remove_dir_all(folder) {
        tracing::warn!(
            error = %error,
            path = %folder.display(),
            "could not remove an unused Enbate7 update"
        );
    }
}

pub fn stage(archive: &Path, version: &str) -> Result<Staged> {
    let installed =
        installed_bundle().ok_or_else(|| eyre!("Enbate7 is not running from Enbate7.app"))?;
    let parent = installed
        .parent()
        .ok_or_else(|| eyre!("Enbate7.app has no parent folder"))?;
    let staging = parent.join(format!("{PREFIX}{version}"));
    unpack(archive, &staging)?;
    let update = staging.join("Enbate7.app");
    let result = verify_bundle(&update, version, REQUIREMENT);
    if let Err(error) = result {
        let _ = fs::remove_dir_all(&staging);
        return Err(error);
    }
    Ok(Staged { update, installed })
}

fn unpack(archive: &Path, staging: &Path) -> Result<()> {
    if staging.exists() {
        fs::remove_dir_all(staging)?;
    }
    fs::create_dir(staging)?;
    let status = Command::new("/usr/bin/ditto")
        .arg("-x")
        .arg("-k")
        .arg(archive)
        .arg(staging)
        .stdin(Stdio::null())
        .status()
        .wrap_err("could not run ditto")?;
    if !status.success() {
        let _ = fs::remove_dir_all(staging);
        bail!("could not unpack the update ({status})");
    }
    Ok(())
}

/// Checks the unpacked bundle's identity, version, and code signature
/// against `requirement` before anything runs from it.
fn verify_bundle(bundle: &Path, version: &str, requirement: &str) -> Result<()> {
    let plist = bundle.join("Contents/Info.plist");
    let value = |key: &str| -> Result<String> {
        let output = Command::new("/usr/libexec/PlistBuddy")
            .arg("-c")
            .arg(format!("Print :{key}"))
            .arg(&plist)
            .stdin(Stdio::null())
            .output()?;
        if !output.status.success() {
            bail!("the update's Info.plist has no {key}");
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    };
    if value("CFBundleIdentifier")? != BUNDLE_ID {
        bail!("the update is not {BUNDLE_ID}");
    }
    if value("CFBundleShortVersionString")? != version {
        bail!("the update is not version {version}");
    }
    let output = Command::new("/usr/bin/codesign")
        .args(["--verify", "--deep", "--strict"])
        .arg(format!("-R={}", requirement.trim()))
        .arg(bundle)
        .stdin(Stdio::null())
        .output()
        .wrap_err("could not run codesign")?;
    if !output.status.success() {
        bail!(
            "the update's code signature is not Enbate7's: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(())
}

/// Swaps the two bundles in one step: afterwards the installed path holds
/// the update and the staging folder the previous version.
fn swap(staged: &Staged) -> Result<()> {
    let from = CString::new(staged.update.as_os_str().as_bytes())?;
    let to = CString::new(staged.installed.as_os_str().as_bytes())?;
    // Both paths are NUL-terminated and outlive the call.
    if unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_SWAP) } != 0 {
        return Err(std::io::Error::last_os_error())
            .wrap_err("could not swap in the updated Enbate7.app");
    }
    Ok(())
}

/// Swaps in the update and opens it once this process has exited. A copy
/// running on its own data folder, as a test does, gets the same one again,
/// and never brings another copy forward instead.
pub fn restart_into(staged: &Staged) -> Result<()> {
    swap(staged)?;
    open_after_quit(&staged.installed, false)
}

fn open_after_quit(bundle: &Path, hidden: bool) -> Result<()> {
    Command::new("/bin/sh")
        .args([
            "-c",
            "while kill -0 \"$ENBATE7_PID\" 2>/dev/null; do sleep 0.2; done; exec /usr/bin/open ${ENBATE7_APPLICATION_SUPPORT_DIR:+-n --env \"ENBATE7_APPLICATION_SUPPORT_DIR=$ENBATE7_APPLICATION_SUPPORT_DIR\"} \"$ENBATE7_BUNDLE\" ${ENBATE7_HIDDEN:+--args app --hidden}",
        ])
        .env("ENBATE7_PID", std::process::id().to_string())
        .env("ENBATE7_BUNDLE", bundle)
        .envs(hidden.then_some(("ENBATE7_HIDDEN", "1")))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .wrap_err("could not schedule the updated Enbate7")?;
    Ok(())
}

/// Earlier versions were called Oolha. A copy updated from one still lies in
/// `Oolha.app`: renames that and opens it again once this process has exited,
/// which the caller must then do. Returns whether it did.
pub fn take_new_name(hidden: bool) -> bool {
    let Some(bundle) = installed_bundle().filter(|bundle| replaceable(bundle)) else {
        return false;
    };
    let named = match rename_former(&bundle) {
        Ok(Some(named)) => named,
        Ok(None) => return false,
        Err(error) => {
            tracing::warn!(%error, "could not rename Oolha.app");
            return false;
        }
    };
    if let Err(error) = open_after_quit(&named, hidden) {
        tracing::warn!(error = %format!("{error:#}"), "could not open Enbate7.app");
        let _ = fs::rename(&named, &bundle);
        return false;
    }
    true
}

/// Renames `bundle` if it still has the former name and no other Enbate7 is
/// beside it, and returns its new path.
fn rename_former(bundle: &Path) -> std::io::Result<Option<PathBuf>> {
    let named = bundle.with_file_name("Enbate7.app");
    if bundle.file_name().is_none_or(|name| name != "Oolha.app") || named.exists() {
        return Ok(None);
    }
    fs::rename(bundle, &named)?;
    Ok(Some(named))
}

/// Quitting with an update ready installs it for the next launch.
pub fn install_on_quit(staged: &Staged) {
    if let Err(error) = swap(staged) {
        tracing::warn!(error = %format!("{error:#}"), "could not install the update at quit");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "enbate7-macos-update-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        path.canonicalize().unwrap()
    }

    #[test]
    fn the_signature_requirement_compiles() {
        let status = Command::new("/usr/bin/csreq")
            .arg(format!("-r={}", REQUIREMENT.trim()))
            .arg("-t")
            .stdout(Stdio::null())
            .status()
            .unwrap();
        assert!(status.success());
    }

    /// A minimal ad-hoc signed `Enbate7.app` with `identifier` and `version`.
    fn bundle(root: &Path, identifier: &str, version: &str) -> PathBuf {
        let bundle = root.join("Enbate7.app");
        fs::create_dir_all(bundle.join("Contents/MacOS")).unwrap();
        fs::copy("/usr/bin/true", bundle.join("Contents/MacOS/enbate7")).unwrap();
        fs::write(
            bundle.join("Contents/Info.plist"),
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict>\
                 <key>CFBundleIdentifier</key><string>{identifier}</string>\
                 <key>CFBundleExecutable</key><string>enbate7</string>\
                 <key>CFBundleShortVersionString</key><string>{version}</string>\
                 </dict></plist>"
            ),
        )
        .unwrap();
        let status = Command::new("/usr/bin/codesign")
            .args(["--force", "--sign", "-", "--identifier", identifier])
            .arg(&bundle)
            .status()
            .unwrap();
        assert!(status.success());
        bundle
    }

    #[test]
    fn only_the_expected_signature_identity_and_version_pass() {
        let root = temporary("verify");
        let app = bundle(&root, BUNDLE_ID, "9.9.9");
        let named = format!("identifier \"{BUNDLE_ID}\"");
        // An ad-hoc signature satisfies a plain identifier requirement…
        verify_bundle(&app, "9.9.9", &named).unwrap();
        // …but never Enbate7's own certificate.
        let error = verify_bundle(&app, "9.9.9", REQUIREMENT).unwrap_err();
        assert!(error.to_string().contains("code signature"), "{error}");
        assert!(verify_bundle(&app, "9.9.8", &named).is_err());
        let other = bundle(&root.join("other"), "com.kitlangton.hex2", "9.9.9");
        assert!(verify_bundle(&other, "9.9.9", "identifier \"com.kitlangton.hex2\"").is_err());
        // A modified bundle no longer satisfies its signature.
        fs::write(app.join("Contents/MacOS/enbate7"), b"tampered").unwrap();
        assert!(verify_bundle(&app, "9.9.9", &named).is_err());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn the_swap_exchanges_bundles_and_launch_cleanup_removes_the_old_one() {
        let root = temporary("swap");
        let installed = root.join("Enbate7.app");
        fs::create_dir_all(installed.join("Contents")).unwrap();
        fs::write(installed.join("Contents/version"), "old").unwrap();
        let staging = root.join(format!("{PREFIX}9.9.9"));
        let update = staging.join("Enbate7.app");
        fs::create_dir_all(update.join("Contents")).unwrap();
        fs::write(update.join("Contents/version"), "new").unwrap();

        swap(&Staged {
            update: update.clone(),
            installed: installed.clone(),
        })
        .unwrap();
        assert_eq!(
            fs::read_to_string(installed.join("Contents/version")).unwrap(),
            "new"
        );
        assert_eq!(
            fs::read_to_string(update.join("Contents/version")).unwrap(),
            "old"
        );

        assert!(staging::remove_beside(&installed, None).is_empty());
        assert!(!staging.exists());
        assert!(installed.exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn only_a_bundle_with_the_former_name_is_renamed() {
        let root = temporary("rename");
        let (former, named) = (root.join("Oolha.app"), root.join("Enbate7.app"));
        fs::create_dir_all(former.join("Contents")).unwrap();
        assert_eq!(rename_former(&former).unwrap(), Some(named.clone()));
        assert!(named.join("Contents").exists() && !former.exists());
        assert_eq!(rename_former(&named).unwrap(), None);
        // Another Enbate7 is never replaced.
        fs::create_dir_all(&former).unwrap();
        assert_eq!(rename_former(&former).unwrap(), None);
        assert!(former.exists());
        let _ = fs::remove_dir_all(root);
    }

    /// A newer staged release replaces the earlier one, so only one folder
    /// survives however many builds a long-running Enbate7 stages.
    #[test]
    fn a_newer_staged_release_removes_the_folder_of_the_one_it_replaces() {
        let root = temporary("restage");
        let installed = root.join("Enbate7.app");
        fs::create_dir_all(installed.join("Contents")).unwrap();
        let replaced = root.join(format!("{PREFIX}0.0.0-dev-1014"));
        fs::create_dir_all(replaced.join("Enbate7.app/Contents")).unwrap();
        let staging = root.join(format!("{PREFIX}0.0.0-dev-1017"));
        let update = staging.join("Enbate7.app");
        fs::create_dir_all(update.join("Contents")).unwrap();

        remove_superseded(&Staged {
            update: update.clone(),
            installed: installed.clone(),
        });

        assert!(!replaced.exists(), "the update it replaces is removed");
        assert!(update.join("Contents").exists(), "the staged update stays");
        assert!(installed.exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_zip_unpacks_beside_the_bundle_and_replaces_older_staging() {
        let root = temporary("unpack");
        let app = bundle(&root.join("source"), BUNDLE_ID, "9.9.9");
        let archive = root.join("Enbate7.zip");
        let status = Command::new("/usr/bin/ditto")
            .args(["-c", "-k", "--keepParent"])
            .arg(&app)
            .arg(&archive)
            .status()
            .unwrap();
        assert!(status.success());
        let staging = root.join(format!("{PREFIX}9.9.9"));
        fs::create_dir_all(staging.join("stale")).unwrap();
        unpack(&archive, &staging).unwrap();
        assert!(!staging.join("stale").exists());
        verify_bundle(
            &staging.join("Enbate7.app"),
            "9.9.9",
            &format!("identifier \"{BUNDLE_ID}\""),
        )
        .unwrap();
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn translocated_and_read_only_locations_are_not_replaceable() {
        let root = temporary("replaceable");
        let app = root.join("Enbate7.app");
        fs::create_dir_all(&app).unwrap();
        assert!(replaceable(&app));
        assert!(!replaceable(&root.join("AppTranslocation/x/Enbate7.app")));
        assert!(!replaceable(Path::new("/System/Applications/Enbate7.app")));
        let _ = fs::remove_dir_all(root);
    }
}
