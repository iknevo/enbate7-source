//! Output › Without processing: Enbate7's switch for a second shortcut that
//! pastes the words as spoken. Enbate7 shows only the shortcut's recorder, whose
//! "Off" reads as a switch that does nothing.
//!
//! A desktop without a shortcuts portal runs commands instead. There the
//! switch shows only while Enbate7 writes GNOME's own shortcuts, which carry
//! its keys; otherwise the section gives the command to bind.

use rune::El;

use super::super::controls::{CardRow, Paint, icon_row, icon_toggle_row, keycaps, note};
use super::super::general;
use super::super::icons::{KEYBOARD, MIC};
use super::super::settings as s;
use super::super::shortcut_rule::hotkey_key_named;
use super::super::{Ui, scenes};
use super::{ShortcutTarget, section};
use crate::app_settings::{AppSettings, HotkeyBinding, HotkeyModifiers, ModifierSide};
use crate::desktop::host::DesktopShortcuts;
use crate::desktop::i18n::tr;

const TARGET: ShortcutTarget = ShortcutTarget::RawDictation;

pub(super) fn spoken(ui: &Ui, p: Paint) -> El {
    section(
        p,
        "without-processing",
        tr("Without processing"),
        if switch_shown(ui) {
            switch_rows(ui, p)
        } else {
            command_rows(ui, p)
        },
    )
}

/// Whether the switch can do anything here: its keys are recorded in this
/// window, or GNOME runs them and there are some it can run.
fn switch_shown(ui: &Ui) -> bool {
    ui.records_shortcuts() || keys(ui).is_some() || next_keys(ui).is_some()
}

/// The keys that dictate without processing here, if it is on.
pub(in crate::rune_ui) fn keys(ui: &Ui) -> Option<&HotkeyBinding> {
    s::binding(&ui.settings, TARGET).filter(|keys| runs(ui, keys))
}

/// Recorded keys always run. Without a portal only GNOME runs any, and not
/// modifiers alone or a mouse button.
fn runs(ui: &Ui, keys: &HotkeyBinding) -> bool {
    ui.records_shortcuts()
        || (ui.platform.gnome
            && ui.settings.gnome_keyboard_shortcuts
            && keys.key.as_ref().is_some_and(|key| !key.is_mouse()))
}

fn switch_rows(ui: &Ui, p: Paint) -> Vec<CardRow> {
    let keys = keys(ui);
    let mut rows: Vec<CardRow> = vec![
        icon_toggle_row(
            p,
            "raw-dictation",
            &MIC,
            tr("Dictate without processing"),
            "A second shortcut that pastes your words as you said them, not in English",
            keys.is_some(),
            flip,
        )
        .into(),
    ];
    if !ui.records_shortcuts() {
        // GNOME keeps the keys it has, so recording others here would do
        // nothing.
        rows.extend(keys.map(|keys| {
            CardRow::from(icon_row(
                p,
                "raw-dictation-shortcut",
                &KEYBOARD,
                "Shortcut",
                Some(
                    "The keys Enbate7 gave GNOME: press to start, and again to stop. Change them in GNOME Settings › Keyboard › Custom Shortcuts; a change there isn't shown here",
                ),
                keycaps(p, "raw-dictation-keys", &s::shortcut_caps(keys, false)),
            ))
        }));
        return rows;
    }
    // The recorder also shows while it waits for keys with none saved yet.
    if keys.is_some() || listening(ui) {
        rows.extend(general::shortcut_rows(
            ui,
            p,
            "raw-dictation-shortcut",
            &KEYBOARD,
            "Shortcut",
            TARGET,
            Some("Use it like your dictation shortcut. Press the keys to change them"),
        ));
    }
    rows
}

/// The command to bind where no switch can work.
fn command_rows(ui: &Ui, p: Paint) -> Vec<CardRow> {
    let copy = if ui.platform.gnome && !ui.settings.gnome_keyboard_shortcuts {
        "Your desktop has no shortcuts portal. The easier way is General › Add GNOME keyboard shortcuts, which puts a switch here. Or bind this command in GNOME Settings."
    } else {
        tr("Your desktop has no shortcuts portal. Bind this command in its keyboard settings.")
    };
    vec![
        note("no-portal", copy, p.muted()).into(),
        s::command_row(
            p,
            "raw-dictation",
            tr("Dictate without processing"),
            tr("Paste your words as Enbate7 heard them, skipping every step"),
            &["enbate7 dictation toggle --raw"],
        )
        .into(),
    ]
}

fn listening(ui: &Ui) -> bool {
    matches!(ui.capture, s::Capture::Listening { target, .. } if target == TARGET)
}

/// Off keeps the keys for this window, so on brings the same ones back.
fn flip(ui: &mut Ui) {
    if let Some(keys) = keys(ui).cloned() {
        ui.output.spoken_keys = Some(keys);
        s::cancel_capture(ui);
        ui.update(|settings| s::turn_off(settings, TARGET));
        return;
    }
    match next_keys(ui) {
        Some(keys) => {
            ui.output.spoken_keys = None;
            s::cancel_capture(ui);
            ui.update(|settings| s::set_binding(settings, TARGET, keys.clone()));
        }
        // Every suggestion is taken: ask for keys instead, where this window
        // can record them. Elsewhere the switch isn't shown then.
        None if ui.records_shortcuts() => s::begin_capture(ui, TARGET),
        None => {}
    }
}

/// The keys turning it on saves: the ones it had, or else the first
/// suggestion no other shortcut uses.
fn next_keys(ui: &Ui) -> Option<HotkeyBinding> {
    ui.output
        .spoken_keys
        .iter()
        .cloned()
        .chain(suggestions(&ui.settings))
        .find(|keys| runs(ui, keys) && s::validate(&ui.settings, TARGET, keys).is_ok())
}

/// The dictation shortcut with Shift, or else ⌥⇧D or ⌃⌥D.
fn suggestions(settings: &AppSettings) -> impl Iterator<Item = HotkeyBinding> {
    let either = Some(ModifierSide::Either);
    let dictation = &settings.dictation_hotkey;
    let with_shift = (dictation.key.is_some() && dictation.modifiers.shift.is_none()).then(|| {
        let mut keys = dictation.clone();
        keys.modifiers.shift = either;
        keys
    });
    let letter = |modifiers: HotkeyModifiers| {
        let key = hotkey_key_named("d").ok()?;
        Some(HotkeyBinding {
            modifiers,
            key: Some(key),
        })
    };
    let option_shift = HotkeyModifiers {
        option: either,
        shift: either,
        ..Default::default()
    };
    let control_option = HotkeyModifiers {
        control: either,
        option: either,
        ..Default::default()
    };
    [with_shift, letter(option_shift), letter(control_option)]
        .into_iter()
        .flatten()
}

/// The switch on, over a dictation shortcut that has a key.
pub(in crate::rune_ui) fn fixture(ui: &mut Ui) {
    ui.settings.dictation_hotkey = HotkeyBinding::paste_last_default();
    ui.settings.dictation_hotkey.modifiers.shift = None;
    ui.settings.raw_dictation_hotkey = next_keys(ui);
    ui.pared_down = true;
}

/// A desktop without a shortcuts portal: the command to bind there.
pub(in crate::rune_ui) fn command_fixture(ui: &mut Ui) {
    *ui = scenes::fixture(DesktopShortcuts::Commands);
    super::english::fixture(ui);
    ui.pared_down = true;
}

/// GNOME without a portal, with Enbate7's own GNOME shortcuts on.
pub(in crate::rune_ui) fn gnome_fixture(ui: &mut Ui) {
    command_fixture(ui);
    ui.platform.gnome = true;
    ui.settings.gnome_keyboard_shortcuts = true;
    ui.settings.raw_dictation_hotkey = next_keys(ui);
}
