//! The name of the application a `.desktop` entry starts ("code", "firefox"),
//! as Linux sees the frontmost process.

use std::fs;
use std::path::{Path, PathBuf};

/// The name of the application whose desktop entry is `app_id`; Wayland
/// compositors report a window's app ID as its desktop file name.
pub(super) fn desktop_application_name(app_id: &str) -> Option<String> {
    let lowercase = app_id.to_lowercase();
    [app_id, lowercase.as_str()]
        .into_iter()
        .flat_map(|id| {
            data_directories()
                .into_iter()
                .map(move |directory| directory.join(format!("applications/{id}.desktop")))
        })
        .find_map(|path| {
            let entry = parse_desktop_entry(&fs::read_to_string(path).ok()?);
            entry
                .application
                .then_some(entry.exec)
                .flatten()
                .as_deref()
                .and_then(executable_name)
        })
}

/// `$XDG_DATA_HOME` then `$XDG_DATA_DIRS`, with the specification's
/// defaults.
fn data_directories() -> Vec<PathBuf> {
    let home = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")));
    let system = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    home.into_iter()
        .chain(
            system
                .split(':')
                .filter(|path| !path.is_empty())
                .map(PathBuf::from),
        )
        .collect()
}

#[derive(Default)]
struct DesktopEntry {
    exec: Option<String>,
    application: bool,
}

/// The `[Desktop Entry]` group's keys this catalog reads.
fn parse_desktop_entry(text: &str) -> DesktopEntry {
    let mut entry = DesktopEntry::default();
    let mut in_entry = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        let Some((key, value)) = line.split_once('=').filter(|_| in_entry) else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "Type" => entry.application = value == "Application",
            "Exec" => entry.exec = Some(value.into()),
            _ => {}
        }
    }
    entry
}

/// The process name an `Exec` line starts: the program's file name, past
/// `env` and its assignments. Flatpak apps run as their app ID's last
/// segment (`org.mozilla.firefox` runs `firefox`).
fn executable_name(exec: &str) -> Option<String> {
    let mut words = exec
        .split_whitespace()
        .map(|word| word.trim_matches(|c| c == '"' || c == '\''))
        .skip_while(|word| *word == "env" || (word.contains('=') && !word.starts_with('/')));
    let program = words.next()?;
    let name = Path::new(program).file_name()?.to_str()?;
    if name == "flatpak" {
        let id = words.find(|word| !word.starts_with('-') && *word != "run")?;
        return id.rsplit('.').next().map(str::to_lowercase);
    }
    Some(name.to_lowercase()).filter(|name| !name.is_empty() && !name.starts_with('%'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exec_lines_reduce_to_the_process_name() {
        assert_eq!(
            executable_name("/usr/bin/code --new-window %F").as_deref(),
            Some("code")
        );
        assert_eq!(
            executable_name("env GDK_BACKEND=x11 firefox %u").as_deref(),
            Some("firefox")
        );
        assert_eq!(
            executable_name("\"/opt/Slack/slack\" -s %U").as_deref(),
            Some("slack")
        );
        assert_eq!(
            executable_name(
                "/usr/bin/flatpak run --branch=stable --arch=x86_64 org.mozilla.firefox @@u %u @@"
            )
            .as_deref(),
            Some("firefox")
        );
    }

    #[test]
    fn entries_read_their_type_and_program() {
        let entry = parse_desktop_entry(
            "[Desktop Entry]\nType=Application\nExec=code\nIcon=vscode\n\n[Desktop Action new]\nExec=other\n",
        );
        assert!(entry.application);
        assert_eq!(entry.exec.as_deref(), Some("code"));
        assert!(!parse_desktop_entry("[Desktop Entry]\nType=Link").application);
    }
}
