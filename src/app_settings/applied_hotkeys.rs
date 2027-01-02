//! The shortcuts in force, which the input layers read.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock, RwLock};

use super::*;

pub(super) static HOTKEYS: OnceLock<RwLock<AppliedHotkeys>> = OnceLock::new();
static HOTKEY_CAPTURE_ACTIVE: AtomicBool = AtomicBool::new(false);

/// The shortcuts the input layers match, and the settings they came from,
/// so a keyboard layout change can resolve their letter keys again.
#[derive(Default)]
pub(super) struct AppliedHotkeys {
    pub(super) runtime: RuntimeHotkeys,
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub(super) settings: Option<Arc<AppSettings>>,
}

impl AppliedHotkeys {
    /// Resolves the shortcuts again from the settings they came from, on the
    /// layout published now, unless newer settings were applied meanwhile.
    #[cfg(target_os = "macos")]
    pub(super) fn resolve_again(
        applied: &RwLock<Self>,
        resolve: impl FnOnce(Option<&AppSettings>) -> RuntimeHotkeys,
    ) {
        let settings = applied
            .read()
            .unwrap_or_else(|error| error.into_inner())
            .settings
            .clone();
        let runtime = resolve(settings.as_deref());
        let mut applied = applied.write().unwrap_or_else(|error| error.into_inner());
        // Settings applied while this resolved carry the new layout already.
        let same = match (&applied.settings, &settings) {
            (Some(current), Some(resolved)) => Arc::ptr_eq(current, resolved),
            (None, None) => true,
            _ => false,
        };
        if same {
            applied.runtime = runtime;
        }
    }
}

/// Resolves the shortcuts' letter keys again after the main thread published
/// a new keyboard layout, from the settings last applied, as a settings
/// reload does. The listener rebinds each shortcut once it is idle.
#[cfg(target_os = "macos")]
pub fn refresh_layout_hotkeys() {
    AppliedHotkeys::resolve_again(HOTKEYS.get_or_init(Default::default), |settings| {
        settings.map_or_else(RuntimeHotkeys::default, AppSettings::runtime_hotkeys)
    });
}

pub fn runtime_hotkeys() -> RuntimeHotkeys {
    #[cfg_attr(not(enbate7_capture), allow(unused_mut))]
    let mut hotkeys = HOTKEYS
        .get_or_init(Default::default)
        .read()
        .unwrap_or_else(|error| error.into_inner())
        .runtime;
    #[cfg(enbate7_capture)]
    if scrawl_app_running() {
        hotkeys.capture = None;
    }
    hotkeys
}

/// Paste Last's keycaps, from the settings last applied; none while it is
/// unbound.
#[cfg(all(target_os = "macos", enbate7_capture))]
pub fn paste_last_keycaps() -> Vec<String> {
    HOTKEYS
        .get_or_init(Default::default)
        .read()
        .unwrap_or_else(|error| error.into_inner())
        .settings
        .as_ref()
        .and_then(|settings| settings.paste_last_hotkey.as_ref())
        .map(HotkeyBinding::keycaps)
        .unwrap_or_default()
}

/// Tests install the shortcuts the listener matches, without a settings file.
#[cfg(test)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn install_test_hotkeys(hotkeys: RuntimeHotkeys) {
    *HOTKEYS
        .get_or_init(Default::default)
        .write()
        .unwrap_or_else(|error| error.into_inner()) = AppliedHotkeys {
        runtime: hotkeys,
        settings: None,
    };
}

pub fn dictation_hotkey() -> RuntimeHotkey {
    runtime_hotkeys().dictation
}

pub fn hotkey_capture_active() -> bool {
    HOTKEY_CAPTURE_ACTIVE.load(Ordering::Acquire)
}

pub fn set_hotkey_capture_active(active: bool) {
    HOTKEY_CAPTURE_ACTIVE.store(active, Ordering::Release);
}

/// Whether shortcut matching is suspended: a new shortcut binding is being
/// recorded, or Labs › Pause from menu bar paused Enbate7. Every capture
/// shortcut reads this instead of `hotkey_capture_active` alone.
pub fn shortcuts_suspended() -> bool {
    hotkey_capture_active() || crate::shortcut_pause::suspended()
}
