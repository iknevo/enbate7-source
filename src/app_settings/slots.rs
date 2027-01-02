//! The single descriptor table for Enbate7's shortcut slots (`HotkeySlot`) and
//! the shared platform acceptance rules every surface (the Settings
//! recorder, `enbate7 settings set`, and load-time repair) enforces.

use super::hotkeys::hotkey_conflicts;
use super::{AppSettings, HotkeyBinding, RuntimeHotkeys};

/// A shortcut Settings and `enbate7 settings` record.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HotkeySlot {
    Dictation,
    PasteLast,
    RawDictation,
    #[cfg(hex_capture)]
    Capture,
    /// Toggle mode's cancel shortcut.
    Cancel,
}

/// Metadata and field accessors for one `HotkeySlot`.
pub struct SlotDescriptor {
    pub slot: HotkeySlot,
    /// The `enbate7 settings` key for this slot.
    #[cfg_attr(not(test), allow(dead_code))]
    pub key: &'static str,
    pub get: fn(&AppSettings) -> Option<&HotkeyBinding>,
    pub set: fn(&mut AppSettings, HotkeyBinding),
    /// Resets the slot to its default (or unbinds an optional slot with none).
    pub reset: fn(&mut AppSettings),
    /// Unbinds the slot on plain ⌫ while recording in Settings, when allowed.
    pub clear: Option<fn(&mut AppSettings)>,
    /// Whether this slot's binding counts as in use against `candidate_slot`.
    pub reserved_against: fn(&AppSettings, HotkeySlot) -> bool,
}

impl HotkeySlot {
    /// Every shortcut slot.
    pub const NAMED: &'static [SlotDescriptor] = &[
        SlotDescriptor {
            slot: Self::Dictation,
            key: "dictation_hotkey",
            get: |s| Some(&s.dictation_hotkey),
            set: |s, b| s.dictation_hotkey = b,
            reset: |s| s.dictation_hotkey = HotkeyBinding::default(),
            clear: None,
            reserved_against: |_, _| true,
        },
        SlotDescriptor {
            slot: Self::PasteLast,
            key: "paste_last_hotkey",
            get: |s| s.paste_last_hotkey.as_ref(),
            set: |s, b| s.paste_last_hotkey = Some(b),
            reset: |s| s.paste_last_hotkey = Some(HotkeyBinding::paste_last_default()),
            clear: Some(|s| s.paste_last_hotkey = None),
            reserved_against: |_, _| true,
        },
        SlotDescriptor {
            slot: Self::Cancel,
            key: "cancel_hotkey",
            get: |s| Some(&s.cancel_hotkey),
            set: |s, b| s.cancel_hotkey = b,
            reset: |s| s.cancel_hotkey = HotkeyBinding::cancel_default(),
            clear: None,
            reserved_against: |_, _| true,
        },
        SlotDescriptor {
            slot: Self::RawDictation,
            key: "raw_dictation_hotkey",
            get: |s| s.raw_dictation_hotkey.as_ref(),
            set: |s, b| s.raw_dictation_hotkey = Some(b),
            reset: |s| s.raw_dictation_hotkey = None,
            clear: Some(|s| s.raw_dictation_hotkey = None),
            reserved_against: |_, _| true,
        },
        #[cfg(hex_capture)]
        SlotDescriptor {
            slot: Self::Capture,
            key: "capture.hotkey",
            get: |s| Some(&s.capture.hotkey),
            set: |s, b| s.capture.hotkey = b,
            reset: |s| s.capture.hotkey = HotkeyBinding::capture_default(),
            clear: None,
            reserved_against: |s, _| s.capture_on(),
        },
    ];

    fn descriptor(self) -> &'static SlotDescriptor {
        Self::NAMED
            .iter()
            .find(|desc| desc.slot == self)
            .expect("every slot has a descriptor")
    }

    /// The current binding saved in this slot, if bound.
    pub fn get(self, settings: &AppSettings) -> Option<&HotkeyBinding> {
        (self.descriptor().get)(settings)
    }

    /// Writes `binding` into this slot.
    pub fn set(self, settings: &mut AppSettings, binding: HotkeyBinding) {
        (self.descriptor().set)(settings, binding);
    }

    /// Resets this slot to its default binding (or unbinds it when optional
    /// without a default).
    pub fn reset(self, settings: &mut AppSettings) {
        (self.descriptor().reset)(settings);
    }

    /// Whether plain ⌫ while recording in Settings turns this shortcut off.
    pub fn can_turn_off(self) -> bool {
        self.descriptor().clear.is_some()
    }

    /// Turns off a shortcut `can_turn_off` allows; others keep their binding.
    pub fn turn_off(self, settings: &mut AppSettings) {
        if let Some(clear) = self.descriptor().clear {
            clear(settings);
        }
    }

    /// Whether `self` counts as an active/reserved shortcut when checking
    /// conflicts for `candidate_slot`.
    fn reserved_against(self, settings: &AppSettings, candidate_slot: Self) -> bool {
        (self.descriptor().reserved_against)(settings, candidate_slot)
    }
}

impl AppSettings {
    pub fn runtime_hotkeys(&self) -> RuntimeHotkeys {
        RuntimeHotkeys {
            dictation: self.dictation_hotkey.runtime(),
            paste_last: self.paste_last_hotkey.as_ref().map(HotkeyBinding::runtime),
            #[cfg(hex_capture)]
            capture: self.capture_on().then(|| self.capture.hotkey.runtime()),
            #[cfg(not(hex_capture))]
            capture: None,
            raw_dictation: self
                .raw_dictation_hotkey
                .as_ref()
                .map(HotkeyBinding::runtime),
            cancel: self.active_cancel_hotkey().map(HotkeyBinding::runtime),
        }
    }

    /// Whether `binding` overlaps a shortcut `slot` must not share: every
    /// other slot reserved against `slot`.
    pub fn hotkey_in_use(&self, slot: HotkeySlot, binding: &HotkeyBinding) -> bool {
        let others = HotkeySlot::NAMED
            .iter()
            .map(|desc| desc.slot)
            .filter(|&other| other != slot && other.reserved_against(self, slot))
            .filter_map(|other| other.get(self).cloned());
        hotkey_conflicts(binding, others)
    }

    /// Puts back every shortcut `matches`: required slots to their defaults,
    /// optional ones unbound. Returns whether any changed.
    pub(super) fn reset_shortcuts(&mut self, matches: impl Fn(&HotkeyBinding) -> bool) -> bool {
        let mut reset = false;
        for slot in HotkeySlot::NAMED.iter().map(|desc| desc.slot) {
            if slot.get(self).is_some_and(&matches) {
                slot.reset(self);
                reset = true;
            }
        }
        reset
    }

    /// A shortcut saved as a bare left click swallowed every click, so its
    /// owner couldn't change it in Settings. Such a shortcut goes back to its
    /// default (or is cleared) when settings load.
    pub(super) fn repair_bare_primary_clicks(&mut self) {
        for slot in HotkeySlot::NAMED.iter().map(|desc| desc.slot) {
            if slot
                .get(self)
                .is_some_and(HotkeyBinding::is_bare_primary_click)
            {
                tracing::warn!(?slot, "reset a bare left-click shortcut");
                slot.reset(self);
            }
        }
    }
}

/// Why a candidate shortcut binding is refused by the shared platform
/// acceptance rules, independent of the OS registrability check.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ShortcutRefusal {
    BarePrimaryClick,
    BareErase,
    /// A key no shortcut may use here, with or without a modifier.
    UnsupportedKey {
        key_name: String,
    },
    /// Menu, Pause, or Scroll Lock on Linux, which takes them in no shortcut.
    SpecialKey {
        key_name: String,
        alone: bool,
    },
    NeedsModifierForKey {
        key_name: String,
    },
    InUse,
}

/// Failure from [`validate_shortcut`]: either a shared policy/conflict refusal
/// or an OS-level registrability refusal from the host rule.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ShortcutValidationError<E> {
    Policy(ShortcutRefusal),
    Host(E),
}

/// Checks every platform acceptance rule for saving `binding`
/// in `slot`, before the OS-specific registrability check.
pub fn check_shortcut_policy(
    slot: HotkeySlot,
    binding: &HotkeyBinding,
) -> Result<(), ShortcutRefusal> {
    // A bare left click would swallow every click, this window's included.
    if binding.is_bare_primary_click() {
        return Err(ShortcutRefusal::BarePrimaryClick);
    }
    // Plain ⌫ turns an optional shortcut off rather than binding (`record`).
    // Windows' cancel key may be any key alone, as it always could.
    if binding.is_bare_erase() && !(cfg!(target_os = "windows") && slot == HotkeySlot::Cancel) {
        return Err(ShortcutRefusal::BareErase);
    }
    let Some(key) = binding.key.as_ref() else {
        return Ok(());
    };
    let key_name = || key.label.to_lowercase().replace(' ', "");
    // macOS takes no mouse button, nor the microphone key, which is the
    // system's own.
    if cfg!(target_os = "macos") && (key.is_mouse() || key.is_microphone()) {
        return Err(ShortcutRefusal::UnsupportedKey {
            key_name: key_name(),
        });
    }
    // The ISO section key types a character, so alone it needs a modifier
    // (Linux, macOS).
    if cfg!(any(target_os = "linux", target_os = "macos")) && binding.is_lone_section_key() {
        return Err(ShortcutRefusal::NeedsModifierForKey {
            key_name: key_name(),
        });
    }
    // Windows: a navigation key alone needs a modifier.
    if cfg!(target_os = "windows") && binding.is_lone_navigation_key() {
        return Err(ShortcutRefusal::NeedsModifierForKey {
            key_name: key_name(),
        });
    }
    // Menu, Pause, and Scroll Lock: Linux takes them in no shortcut, Windows
    // takes them alone, and macOS wants a modifier.
    if key.is_special() {
        if cfg!(target_os = "linux") {
            return Err(ShortcutRefusal::SpecialKey {
                key_name: key_name(),
                alone: binding.modifiers.is_empty(),
            });
        }
        if cfg!(target_os = "macos") && binding.modifiers.is_empty() {
            return Err(ShortcutRefusal::NeedsModifierForKey {
                key_name: key_name(),
            });
        }
    }
    Ok(())
}

/// Validates `binding` for `slot` against the shared policy rules, the host's
/// OS registrability rule, and active-shortcut conflicts.
pub fn validate_shortcut<E>(
    conflict_settings: &AppSettings,
    slot: HotkeySlot,
    binding: &HotkeyBinding,
    host_rule: impl FnOnce(HotkeySlot, &HotkeyBinding) -> Result<(), E>,
) -> Result<(), ShortcutValidationError<E>> {
    check_shortcut_policy(slot, binding).map_err(ShortcutValidationError::Policy)?;
    host_rule(slot, binding).map_err(ShortcutValidationError::Host)?;
    if conflict_settings.hotkey_in_use(slot, binding) {
        return Err(ShortcutValidationError::Policy(ShortcutRefusal::InUse));
    }
    Ok(())
}
