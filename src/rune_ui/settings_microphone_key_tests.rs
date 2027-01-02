//! Issue 181: a macOS shortcut can't use the microphone (dictation) key, with
//! or without a modifier. macOS's recorder records the chord and `validate`
//! refuses it before saving, with "Unsupported key".
//!
//! Split from `settings.rs` to keep that file under the source cap.

use super::*;
use crate::app_settings::MICROPHONE_KEY_CODE;

fn microphone() -> HotkeyKey {
    HotkeyKey {
        code: MICROPHONE_KEY_CODE,
        label: "Mic".into(),
    }
}

#[test]
fn the_microphone_key_is_refused() {
    let alone = HotkeyBinding {
        modifiers: HotkeyModifiers::default(),
        key: Some(microphone()),
    };
    let with_control = HotkeyBinding {
        modifiers: HotkeyModifiers::control_option(),
        key: Some(microphone()),
    };
    let dictation_targets = [
        ShortcutTarget::Dictation,
        ShortcutTarget::Cancel,
        ShortcutTarget::PasteLast,
    ];
    let settings = AppSettings::default();
    for target in dictation_targets {
        for binding in [&alone, &with_control] {
            assert_eq!(
                validate(&settings, target, binding),
                Err(tr("Unsupported key")),
                "{target:?}"
            );
        }
    }
    assert_eq!(alone.keycaps(), ["Mic"]);
}
