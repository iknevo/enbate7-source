//! Where a screen capture's ScreenCast portal restore token lives (Linux
//! Wayland).

use std::path::PathBuf;

/// Where a screen capture's ScreenCast portal restore token lives.
#[derive(Clone, Debug, Default)]
pub enum PortalToken {
    /// Keep no token.
    #[default]
    None,
    /// One file for whichever screen the desktop picked.
    File(PathBuf),
}
