//! The freedesktop.org Trash, which has no command every desktop ships.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use color_eyre::eyre::{Result, eyre};

/// Moves `path` to the home Trash as the freedesktop.org Trash
/// specification lays it out, so file managers can restore it.
pub(crate) fn move_to_trash(path: &Path) -> Result<()> {
    let data =
        crate::app_paths::data_dir().ok_or_else(|| eyre!("no data directory for the Trash"))?;
    move_to_trash_in(&data.join("Trash"), path, SystemTime::now())
}

fn move_to_trash_in(trash: &Path, path: &Path, now: SystemTime) -> Result<()> {
    let path = std::path::absolute(path)?;
    let files = trash.join("files");
    let info = trash.join("info");
    std::fs::create_dir_all(&files)?;
    std::fs::create_dir_all(&info)?;
    let name = path
        .file_name()
        .ok_or_else(|| eyre!("{} has no name", path.display()))?
        .to_string_lossy()
        .into_owned();
    let deleted_ms = now
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    let deleted = deletion_date(deleted_ms);
    for attempt in 0.. {
        let candidate = if attempt == 0 {
            name.clone()
        } else {
            format!("{name}.{attempt}")
        };
        let info_path = info.join(format!("{candidate}.trashinfo"));
        let claimed = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&info_path);
        let mut file = match claimed {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error.into()),
        };
        // An entry left in `files/` without its `.trashinfo` still owns the
        // name: renaming onto it would overwrite a file or fail on a folder.
        if files.join(&candidate).symlink_metadata().is_ok() {
            drop(file);
            let _ = std::fs::remove_file(&info_path);
            continue;
        }
        std::io::Write::write_all(
            &mut file,
            format!(
                "[Trash Info]\nPath={}\nDeletionDate={deleted}\n",
                percent_encode(&path.to_string_lossy())
            )
            .as_bytes(),
        )?;
        file.sync_all()?;
        if let Err(error) = std::fs::rename(&path, files.join(&candidate)) {
            let _ = std::fs::remove_file(&info_path);
            if error.kind() == std::io::ErrorKind::CrossesDevices {
                let local_trash = volume_trash(&path)?;
                if local_trash != trash {
                    return move_to_trash_in(&local_trash, &path, now);
                }
            }
            return Err(eyre!(
                "could not move {} to the Trash: {error}",
                path.display()
            ));
        }
        return Ok(());
    }
    unreachable!("the loop returns")
}

/// Use the source volume's private Trash rather than copying a folder
/// across filesystems and risking a partially deleted original.
fn volume_trash(path: &Path) -> Result<PathBuf> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let mut top = path
        .parent()
        .ok_or_else(|| eyre!("no parent for Trash"))?
        .canonicalize()?;
    let device = std::fs::metadata(&top)?.dev();
    while let Some(parent) = top.parent() {
        if std::fs::metadata(parent)?.dev() != device {
            break;
        }
        top = parent.to_path_buf();
    }
    // SAFETY: geteuid reads the current process's effective uid.
    let uid = unsafe { libc::geteuid() };
    let trash = top.join(format!(".Trash-{uid}"));
    match std::fs::create_dir(&trash) {
        Ok(()) => std::fs::set_permissions(&trash, std::fs::Permissions::from_mode(0o700))?,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            let meta = std::fs::symlink_metadata(&trash)?;
            if !meta.is_dir() || meta.uid() != uid || meta.mode() & 0o077 != 0 {
                return Err(eyre!("the volume Trash is not an owner-only directory"));
            }
        }
        Err(error) => return Err(error.into()),
    }
    Ok(trash)
}

/// Local time to the minute, `2026-10-30T14:05:00`.
fn deletion_date(milliseconds: u64) -> String {
    let tm = crate::local_time::local_tm(milliseconds);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:00",
        tm.tm_year + 1_900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min
    )
}

/// Percent-encodes a path for a `.trashinfo` file, keeping `/`.
fn percent_encode(path: &str) -> String {
    let mut encoded = String::with_capacity(path.len());
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"/-_.~".contains(&byte) {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trashing_writes_restorable_info_and_never_overwrites() {
        let root = std::env::temp_dir().join(format!("enbate7-trash-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let trash = root.join("Trash");
        let folder = root.join("my folder");
        for _ in 0..2 {
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("manifest.json"), "{}").unwrap();
            move_to_trash_in(&trash, &folder, SystemTime::UNIX_EPOCH).unwrap();
        }
        assert!(!folder.exists());
        assert!(trash.join("files/my folder/manifest.json").exists());
        assert!(trash.join("files/my folder.1/manifest.json").exists());
        let info = std::fs::read_to_string(trash.join("info/my folder.trashinfo")).unwrap();
        assert!(info.contains("/my%20folder\n"), "{info}");
        assert!(info.contains("DeletionDate="), "{info}");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn trashing_skips_a_name_left_in_files_without_its_info() {
        let root =
            std::env::temp_dir().join(format!("enbate7-trash-orphan-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let trash = root.join("Trash");
        std::fs::create_dir_all(trash.join("files")).unwrap();
        std::fs::write(trash.join("files/system.wav"), "orphan").unwrap();
        let track = root.join("system.wav");
        std::fs::write(&track, "track").unwrap();
        move_to_trash_in(&trash, &track, SystemTime::UNIX_EPOCH).unwrap();
        assert_eq!(
            std::fs::read_to_string(trash.join("files/system.wav")).unwrap(),
            "orphan"
        );
        assert!(!trash.join("info/system.wav.trashinfo").exists());
        assert_eq!(
            std::fs::read_to_string(trash.join("files/system.wav.1")).unwrap(),
            "track"
        );
        assert!(trash.join("info/system.wav.1.trashinfo").exists());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
