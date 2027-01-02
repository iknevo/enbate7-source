//! The OS's rules for a shortcut, the ones Settings applies when recording
//! one; shared with `enbate7 settings set`. Kept out of `rune_ui.rs` so its
//! source stays under the file cap.

use super::host;
use super::host::ShortcutTarget;
use crate::app_settings::{HotkeyBinding, HotkeyKey, HotkeySlot};

/// The key `name` names on the active keyboard layout ("v", "space", "f5").
#[cfg(target_os = "macos")]
pub(crate) fn hotkey_key_named(name: &str) -> Result<HotkeyKey, &'static str> {
    super::hotkey_keys::hotkey_key_named(name)
}

/// The key `name` names: Linux and Windows bind keys by name, and the
/// shortcut's rule ([`shortcut_rule`]) checks it can register.
#[cfg(not(target_os = "macos"))]
pub(crate) fn hotkey_key_named(name: &str) -> Result<HotkeyKey, &'static str> {
    Ok(HotkeyKey::named(name))
}

/// The OS's shortcut rules for `enbate7 settings set`.
pub(crate) fn shortcut_rules() -> crate::control::settings::ShortcutRules {
    crate::control::settings::ShortcutRules {
        key_named: |name| hotkey_key_named(name).map_err(str::to_owned),
        rule: |slot, binding| shortcut_rule(slot, binding).map_err(str::to_owned),
    }
}

/// The one mapping from a window's `ShortcutTarget` to its `HotkeySlot`.
pub(super) fn slot_of(target: ShortcutTarget) -> HotkeySlot {
    match target {
        ShortcutTarget::Dictation => HotkeySlot::Dictation,
        ShortcutTarget::PasteLast => HotkeySlot::PasteLast,
        ShortcutTarget::RawDictation => HotkeySlot::RawDictation,
        ShortcutTarget::Cancel => HotkeySlot::Cancel,
        #[cfg(hex_capture)]
        ShortcutTarget::Capture => HotkeySlot::Capture,
    }
}

pub(crate) fn shortcut_rule(slot: HotkeySlot, binding: &HotkeyBinding) -> Result<(), &'static str> {
    let target = match slot {
        HotkeySlot::Dictation => ShortcutTarget::Dictation,
        HotkeySlot::PasteLast => ShortcutTarget::PasteLast,
        HotkeySlot::RawDictation => ShortcutTarget::RawDictation,
        HotkeySlot::Cancel => ShortcutTarget::Cancel,
        #[cfg(hex_capture)]
        HotkeySlot::Capture => ShortcutTarget::Capture,
    };
    host::validate_hotkey(target, binding)
}
