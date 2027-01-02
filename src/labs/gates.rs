//! The runtime gate of each Labs feature: whether this process has its
//! switch on, this build ships it, this OS has it, and no managed policy
//! locks it. All four checks are folded into the switch bank in `super`.

use super::*;

/// A paste on a Wayland desktop without data-control (GNOME) snapshots and
/// restores the clipboard through an already running XWayland (Linux; read
/// as each paste starts).
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn gnome_clipboard_restore() -> bool {
    feature_on(Feature::GnomeClipboardRestore)
}

/// On a Wayland desktop without layer-shell (GNOME), Annotate's capsule and
/// ink float on an already running XWayland (Linux; read as each overlay
/// shows).
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn gnome_annotate() -> bool {
    feature_on(Feature::GnomeAnnotate)
}
