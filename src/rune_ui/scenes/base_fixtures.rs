//! Scenes' base fixtures: the generic portal and macOS window states.

use super::*;

pub(in crate::rune_ui) fn mac_fixture() -> Ui {
    let mut ui = fixture(DesktopShortcuts::Registered);
    ui.platform = platform::PlatformState::preview(platform::Capabilities::MACOS);
    ui.host = platform::PlatformHost::Fixture(Vec::new());
    ui.settings.dictation_hotkey = AppSettings::default().dictation_hotkey;
    ui.settings.paste_with_shift = false;
    ui.microphones = Ok(crate::audio::InputDevices {
        names: vec![
            "Alex Pods".into(),
            "MacBook Pro Microphone".into(),
            "Studio Display Microphone".into(),
        ],
        system_default: Some("Alex Pods".into()),
        default_is_hex_microphone: false,
        ..Default::default()
    });
    ui
}

pub(super) fn enbate7_update(ui: &mut Ui) {
    *ui = mac_fixture();
    ui.pared_down = true;
    ui.build_preview = Some(BuildKind::Release);
    #[cfg(enbate7_capture)]
    {
        ui.platform.annotate = Some(platform::AnnotateView::preview());
    }
    if let Some(view) = &mut ui.view {
        view.update_status = DesktopUpdateStatus::ReadyToRestart;
        view.update_notes = Some(crate::desktop::host::UpdateNotes {
            items: vec![
                "English from Claude comes sooner on Mac and Linux: Claude Code now starts while you are still speaking".into(),
                "Undo a word fix in History: a link beside \"Saved\" puts the text and your saved words back".into(),
                "Saved Arabic words are now also found with a particle attached, such as wa, li or al".into(),
            ],
            url: crate::updater::release_page("4.5.0").unwrap_or_default(),
        });
    }
}

pub(in crate::rune_ui) fn portal_fixture() -> Ui {
    fixture(DesktopShortcuts::Portal(vec![
        DesktopGrantedShortcut {
            name: "Dictation".into(),
            trigger: Some("F12".into()),
            unconfirmed: false,
        },
        DesktopGrantedShortcut {
            name: "Paste last dictation".into(),
            trigger: Some("Ctrl+Alt+V".into()),
            unconfirmed: false,
        },
    ]))
}

/// Deterministic settings and service state matching a typical Wayland
/// desktop with the shortcuts portal.
pub(in crate::rune_ui) fn fixture(shortcuts: DesktopShortcuts) -> Ui {
    // English, unless a render names another language to check its copy in.
    let language = std::env::var("ENBATE7_RENDER_LANGUAGE").unwrap_or_else(|_| "en".into());
    crate::desktop::i18n::apply(Some(&language));
    let settings = AppSettings {
        dictation_hotkey: HotkeyBinding {
            modifiers: HotkeyModifiers::default(),
            key: Some(HotkeyKey::named("f12")),
        },
        transcription: crate::transcription::models::TranscriptionSelection {
            model: TranscriptionModelId::ParakeetUnifiedEnglish,
            language: "en".into(),
        },
        paste_with_shift: true,
        ..AppSettings::default()
    };
    let mut ui = Ui::with(settings, Service::Fixture(Vec::new()));
    ui.platform.wayland = true;
    ui.models = models::Models::fixture(Default::default());
    ui.picker.installed = Some(vec![TranscriptionModelId::ParakeetUnifiedEnglish]);
    ui.view = Some(ServiceView {
        listener: DesktopListenerSnapshot {
            running: true,
            warming: false,
            status: crate::desktop::host::ListenerStatus::Enabled,
            warning: None,
            notice: None,
            last_failure: None,
            shortcuts,
            shortcuts_configurable: false,
        },
        operation_error: None,
        transcription: DesktopTranscriptionSnapshot {
            downloaded_bytes: 0,
            error: None,
            preparation_stage: None,
            selection: ui.settings.transcription.clone(),
            preparing: None,
            backend: None,
        },
        update_status: DesktopUpdateStatus::Current,
        update_notes: None,
        editing: false,
    });
    ui
}
