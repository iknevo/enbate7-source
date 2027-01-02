//! The Annotate pane (macOS, Linux, and Windows): Scrawl's captures inside
//! The shortcut and recording permissions, what happens after an annotation,
//! optional agent setup, recording options, and a fold with the walkthrough.
//! Scrawl keeps its own shortcut until "Use Enbate7 for annotations" asks it to quit.

#[cfg(not(target_os = "macos"))]
pub(in crate::rune_ui) mod folder;
pub(in crate::rune_ui) mod setup;

use crate::rune_ui::lists::row_button;
use annotate_capture::retention::{Policy, Preset};
use rune::{El, row};

use super::controls::{
    ButtonKind, Choice, Paint, card, folder_label, icon_row, note, select, setting_row, step_row,
};
#[cfg(target_os = "macos")]
use super::controls::{icon_toggle_row, segmented};
#[cfg(target_os = "macos")]
use super::icons::WAVE;
use super::icons::{CLOCK, FOLDER};
#[cfg(target_os = "macos")]
use super::lists::permission_control;
use super::platform::{AnnotateRequest, AnnotateView, PlatformRequest};
use super::settings::cancel_capture;
use super::{Menu, ShortcutTarget, Ui};
use crate::app_settings::AppSettings;
#[cfg(target_os = "macos")]
use crate::app_settings::CaptureTranscriber;
use crate::desktop::i18n::{tr, tr_fill};
#[cfg(target_os = "macos")]
use crate::desktop::onboarding::{PermissionAction, PermissionKind};

/// The switch's second line: the whole gesture with the bound shortcut while
/// on and a shortcut is bound, else what Annotate does.
pub(in crate::rune_ui) fn description(ui: &Ui, enabled: bool) -> String {
    if enabled && ui.records_shortcuts() {
        let separator = if cfg!(target_os = "macos") { "" } else { "+" };
        tr_fill(
            "Tap {}, talk and draw. Tap again and it's copied.",
            &ui.settings.capture.hotkey.keycaps().join(separator),
        )
    } else {
        tr("Record your screen, draw on it, and talk over it").into()
    }
}

/// Turns Annotate on or off; turning it on fails while its shortcut
/// collides with another, and leaves the shortcuts as they are.
fn set_enabled(settings: &mut AppSettings, enabled: bool) -> Result<(), &'static str> {
    if enabled {
        // Judged as it will be, not as it is: a shortcut the capture
        // shortcuts only reserve while Annotate is on (the recording
        // shortcut among them) must still count.
        let mut candidate = settings.clone();
        candidate.capture.enabled = true;
        if super::settings::conflicts(
            &candidate,
            ShortcutTarget::Capture,
            &candidate.capture.hotkey,
        ) {
            return Err(tr(
                "This shortcut is already in use. Choose another to turn on Annotate.",
            ));
        }
    }
    settings.capture.enabled = enabled;
    Ok(())
}

pub(in crate::rune_ui) fn toggle(ui: &mut Ui) {
    if crate::policy::Policy::current().locks(crate::policy::Lock::Annotate) {
        return;
    }
    cancel_capture(ui);
    let enabled = !ui.settings.capture.enabled;
    let mut candidate = ui.drafted();
    let error = match set_enabled(&mut candidate, enabled) {
        Ok(()) if ui.commit(candidate) => None,
        Ok(()) => ui.error.clone(),
        Err(error) => Some(error.to_string()),
    };
    if let Some(view) = ui.platform.annotate.as_mut() {
        view.enable_error = error;
    }
}

#[cfg(target_os = "macos")]
fn transcriber_description(transcriber: CaptureTranscriber) -> &'static str {
    match transcriber {
        CaptureTranscriber::Parakeet => tr("Uses Enbate7's dictation model"),
        CaptureTranscriber::Apple => tr("Apple's speech recognizer"),
    }
}

/// What the Keep menu calls `policy`: one of Scrawl's presets, or the days
/// imported from Scrawl.
fn retention_label(policy: Policy) -> String {
    match Preset::ALL
        .into_iter()
        .find(|preset| preset.policy() == policy)
    {
        Some(Preset::Week) => tr("Video for 7 days").into(),
        Some(Preset::Month) => tr("Video for 30 days").into(),
        Some(Preset::Forever) => tr("Forever").into(),
        None => match policy.media_days {
            Some(days) => tr_fill("Video for {} days", &days.to_string()),
            None => tr("Forever").into(),
        },
    }
}

/// The non-obvious half of retention: the dropdown already names video days,
/// so the caption only notes how long the annotation itself lasts.
fn retention_description(policy: Policy) -> Option<String> {
    match (policy.media_days, policy.bundle_days) {
        (_, Some(days)) => Some(tr_fill("Annotations for {} days", &days.to_string())),
        (Some(_), None) => Some(tr("Annotations stay until you remove them").into()),
        (None, None) => None,
    }
}

/// The steps in order: one shortcut taps to start and stop and is held to
/// draw. The Shortcut row above them shows its keys. `brief` keeps each
/// step to what fits one line of the setup screen's narrow card.
pub(in crate::rune_ui) fn how_it_works_steps(p: Paint, brief: bool) -> Vec<El> {
    // Wayland tells Enbate7 nothing of Shift outside its own windows.
    let draw_how = if cfg!(not(target_os = "linux")) && !brief {
        tr(
            "While it records, hold the shortcut and move the pointer. No click needed. Shift draws too.",
        )
    } else {
        tr("While it records, hold the shortcut and move the pointer. No click needed.")
    };
    let copied = tr("Tap the shortcut again: the annotation is copied, ready to paste");
    let stop_how = if brief {
        format!("{copied}.")
    } else {
        // What stopping does, then what to do with it.
        format!("{copied}. {}.", "Paste it anywhere",)
    };
    vec![
        step_row(
            p,
            "how-start",
            1,
            tr("Start"),
            Some(tr("Tap the shortcut to start recording. Talk as you go.")),
            None,
        ),
        step_row(p, "how-draw", 2, tr("Draw"), Some(draw_how), None),
        step_row(p, "how-stop", 3, tr("Stop"), Some(&stop_how), None),
    ]
}

fn annotate_request(ui: &mut Ui, request: AnnotateRequest) {
    ui.ask(PlatformRequest::Annotate(request));
}

/// macOS's host opens the chooser and saves the pick; elsewhere the window
/// does.
fn choose_folder(ui: &mut Ui) {
    #[cfg(target_os = "macos")]
    annotate_request(ui, AnnotateRequest::ChooseFolder);
    #[cfg(not(target_os = "macos"))]
    folder::choose(ui);
}

/// While Scrawl's own app runs it keeps the shortcut; only this card's
/// button asks it to quit.
pub(in crate::rune_ui) fn scrawl_running(p: Paint, view: &AnnotateView) -> El {
    let description = if view.quitting_scrawl {
        tr("Waiting for Scrawl to quit…")
    } else {
        tr("Enbate7 leaves the Annotate shortcut to Scrawl until you switch")
    };
    card(
        p,
        "scrawl-running",
        vec![setting_row(
            p,
            "scrawl-running-row",
            tr("Scrawl is running"),
            Some(description),
            row_button(
                p,
                "use-enbate7-for-captures",
                tr("Use Enbate7 for annotations"),
                ButtonKind::Primary,
                |ui: &mut Ui, _| annotate_request(ui, AnnotateRequest::QuitScrawl),
            ),
        )],
    )
}

/// Screen Recording, only while Annotate is on and can't record the screen.
/// Linux asks through the desktop's screen-cast portal when a capture
/// starts, so it has none.
#[cfg(target_os = "macos")]
pub(in crate::rune_ui) fn screen_recording_row(
    ui: &Ui,
    p: Paint,
    view: &AnnotateView,
) -> Option<El> {
    if !ui.settings.capture.enabled || !cfg!(target_os = "macos") {
        return None;
    }
    if view.screen_needs_restart {
        // macOS lets a running app use the grant only after it relaunches.
        return Some(setting_row(
            p,
            "screen-recording",
            tr("Screen Recording"),
            Some(tr("Turns on when Enbate7 restarts")),
            row_button(
                p,
                "screen-recording-restart",
                tr("Restart Enbate7"),
                ButtonKind::Secondary,
                |ui: &mut Ui, _| ui.ask(PlatformRequest::Permission(PermissionAction::Restart)),
            ),
        ));
    }
    if view.screen_recording {
        return None;
    }
    let stale = ui.platform.stale(PermissionKind::ScreenRecording);
    Some(setting_row(
        p,
        "screen-recording",
        tr("Screen Recording"),
        Some(if stale {
            tr("An older Enbate7 entry can keep this off")
        } else {
            tr("Enbate7 can't see your screen yet")
        }),
        permission_control(
            p,
            "screen-recording-allow",
            ui.platform.control_for(PermissionKind::ScreenRecording),
            ButtonKind::Secondary,
            move |ui: &mut Ui| {
                let action = if stale {
                    PermissionAction::ResetAndPrompt(PermissionKind::ScreenRecording)
                } else {
                    PermissionAction::ShowGuide(PermissionKind::ScreenRecording)
                };
                ui.ask(PlatformRequest::Permission(action))
            },
        ),
    ))
}

/// Keep, then the folder.
pub(in crate::rune_ui) fn after_rows(
    ui: &Ui,
    p: Paint,
    view: &AnnotateView,
    layer: &mut Vec<El>,
) -> Vec<El> {
    let policy = ui.settings.capture.retention();
    let mut choices: Vec<Choice> = Preset::ALL
        .into_iter()
        .map(|preset| Choice {
            label: retention_label(preset.policy()),
            detail: None,
            selected: preset.policy() == policy,
            choose: Box::new(move |ui: &mut Ui| {
                ui.open = None;
                ui.update(|settings| settings.capture.set_retention(preset.policy()));
            }),
        })
        .collect();
    if !choices.iter().any(|choice| choice.selected) {
        choices.push(Choice {
            label: retention_label(policy),
            detail: None,
            selected: true,
            choose: Box::new(|ui: &mut Ui| ui.open = None),
        });
    }
    let kept = retention_description(policy);
    let folder = folder_label(&ui.settings.capture.captures_dir());
    let mut rows = vec![
        icon_row(
            p,
            "capture-retention",
            &CLOCK,
            tr("Keep"),
            kept.as_deref(),
            select(
                p,
                "capture-retention-menu",
                tr("Keep"),
                &retention_label(policy),
                ui.open == Some(Menu::CaptureRetention),
                choices,
                |ui: &mut Ui| {
                    ui.open =
                        (ui.open != Some(Menu::CaptureRetention)).then_some(Menu::CaptureRetention);
                },
                layer,
            ),
        ),
        icon_row(
            p,
            "capture-folder",
            &FOLDER,
            tr("Folder"),
            Some(folder.as_str()),
            row()
                .key("controls")
                .gap(8.0)
                .center_y()
                .child(super::list_detail::quiet_action(
                    p,
                    "reveal-capture-folder",
                    &rune_theme_opencode::icons::OUTLINE_ARROW_UP_RIGHT,
                    None,
                    tr("Reveal"),
                    None,
                    |ui: &mut Ui, _| annotate_request(ui, AnnotateRequest::RevealFolder),
                ))
                .child(row_button(
                    p,
                    "choose-capture-folder",
                    tr("Change"),
                    ButtonKind::Secondary,
                    |ui: &mut Ui, _| choose_folder(ui),
                )),
        ),
    ];
    if let Some(error) = &view.folder_error {
        rows.push(note("capture-folder-error", error, p.danger()));
    }
    rows
}

/// Lets screen recordings, captures included, show Enbate7's overlays.
#[cfg(target_os = "macos")]
pub(in crate::rune_ui) fn recordings_row(ui: &Ui, p: Paint) -> El {
    icon_toggle_row(
        p,
        "capture-show-in-recordings",
        &rune_kit::glyphs::EYE,
        tr("Show Enbate7 in screen recordings"),
        tr("Include the capsule, ink, and HUD"),
        ui.settings.capture.show_overlays_in_recordings,
        |ui: &mut Ui| {
            ui.update(|settings| {
                settings.capture.show_overlays_in_recordings =
                    !settings.capture.show_overlays_in_recordings;
            });
        },
    )
}

#[cfg(target_os = "macos")]
pub(in crate::rune_ui) fn transcriber_row(ui: &Ui, p: Paint) -> El {
    let transcriber = ui.settings.capture.transcriber;
    let selected = CaptureTranscriber::ALL
        .iter()
        .position(|choice| *choice == transcriber)
        .unwrap_or(0);
    icon_row(
        p,
        "capture-transcriber",
        &WAVE,
        tr("Transcriber"),
        Some(transcriber_description(transcriber)),
        segmented(
            p,
            "capture-transcriber-choice",
            tr("Transcriber"),
            // The first choice runs whichever speech model General selects,
            // so it is named for that, not for one model.
            &[tr("Dictation model"), "Apple"],
            selected,
            |ui: &mut Ui, index| {
                let transcriber = CaptureTranscriber::ALL[index];
                ui.update(|settings| settings.capture.transcriber = transcriber);
            },
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "macos")]
    #[test]
    fn captures_default_on_and_refuse_a_shortcut_in_use() {
        let settings = AppSettings::default();
        assert!(settings.capture.enabled);
        let mut taken = AppSettings::default();
        taken.capture.hotkey = taken.dictation_hotkey.clone();
        let before = serde_json::to_value(&taken).unwrap();
        assert!(
            set_enabled(&mut taken, true)
                .unwrap_err()
                .contains("already in use")
        );
        assert_eq!(serde_json::to_value(&taken).unwrap(), before);
        // Turning captures off always works.
        set_enabled(&mut taken, false).unwrap();
    }

    /// The Annotate pane drawn from `scene`, laid out headlessly.
    fn pane(scene: &str) -> rune::Runtime<Ui> {
        use crate::rune_ui::{SCENES, Service};
        let mut state = Ui::with(AppSettings::default(), Service::Fixture(Vec::new()));
        let (_, apply) = SCENES.iter().find(|(name, _)| *name == scene).unwrap();
        apply(&mut state);
        render(state, (980.0, 1200.0))
    }

    fn render(state: Ui, size: (f32, f32)) -> rune::Runtime<Ui> {
        let env = rune::Env {
            system_dark: true,
            scale: 1.0,
        };
        let text =
            rune::text::TextSystem::new(rune_theme_opencode::FONTS, rune_theme_opencode::FAMILIES);
        let mut rt =
            crate::rune_ui::offscreen::runtime(state, crate::rune_ui::view, size, env, text);
        rt.settle_all();
        rt.frame(0.0);
        rt
    }

    fn tap(rt: &mut rune::Runtime<Ui>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no element {key}"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        for _ in 0..60 {
            rt.frame(1.0 / 60.0);
        }
    }

    fn asked(rt: &rune::Runtime<Ui>) -> &[PlatformRequest] {
        match &rt.state.host {
            crate::rune_ui::platform::PlatformHost::Fixture(sent) => sent,
            _ => panic!("scenes record platform requests"),
        }
    }

    #[cfg(target_os = "macos")]
    const ALLOW: &str = "screen-recording-allow";

    #[cfg(target_os = "macos")]
    #[test]
    fn granted_screen_recording_hides_its_row() {
        let rt = pane("mac-annotate");
        assert!(rt.find("screen-recording").is_none());
        assert!(rt.find(ALLOW).is_none());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn screen_recording_allow_opens_the_permission_guide() {
        let mut rt = pane("mac-annotate-permission");
        tap(&mut rt, ALLOW);
        assert_eq!(
            asked(&rt),
            [PlatformRequest::Permission(PermissionAction::ShowGuide(
                PermissionKind::ScreenRecording
            ))]
        );
        assert!(
            rt.find(&format!("{ALLOW}-control/mark/dot")).is_some(),
            "waits with a dot"
        );
        // The fixture grants on the second ask.
        tap(&mut rt, ALLOW);
        assert!(
            rt.state
                .platform
                .annotate
                .as_ref()
                .unwrap()
                .screen_recording
        );
        rt.settle_all();
        rt.frame(0.0);
        assert!(rt.find(ALLOW).is_none(), "the row folds away once granted");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn rare_settings_always_show() {
        let annotate = pane("mac-annotate");
        assert!(annotate.find("capture-transcriber").is_some());
        assert!(annotate.find("capture-show-in-recordings").is_some());
    }

    #[test]
    fn how_it_works_is_available_after_setup() {
        let mut rt = pane("mac-annotate");
        assert!(rt.find("how-start").is_none());
        tap(&mut rt, "annotate-how-it-works");
        assert!(rt.find("how-start").is_some());
        assert!(rt.find("how-draw").is_some());
        assert!(rt.find("how-stop").is_some());
        assert!(rt.find("how-pen").is_none());
    }

    #[test]
    fn off_shows_the_setup_screen() {
        let mut rt = pane("mac-annotate-off");
        assert!(rt.find("annotate-setup").is_some());
        // The setup screen names itself: no header stands above it.
        assert!(rt.find("pane-header").is_none());
        assert!(rt.find("capture-enabled").is_none());
        assert!(rt.find("capture-shortcut").is_some());
        assert!(rt.find("how-start").is_some());
        assert!(rt.find("after").is_none());
        assert!(rt.find("advanced").is_none());
        tap(&mut rt, "capture-turn-on");
        assert!(rt.state.settings.capture.enabled);
        assert!(rt.find("annotate-setup").is_none());
        assert!(rt.find("capture-enabled").is_some());
        assert!(rt.find("pane-header").is_some());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_grant_this_enbate7_cant_use_yet_offers_a_restart() {
        let mut rt = pane("mac-annotate-restart");
        assert!(
            rt.find(ALLOW).is_none(),
            "no Allow over a switch already on"
        );
        tap(&mut rt, "screen-recording-restart");
        assert_eq!(
            asked(&rt),
            [PlatformRequest::Permission(PermissionAction::Restart)]
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn stale_screen_recording_offers_fix_it_and_resets_permission() {
        let mut rt = pane("mac-annotate-permission");
        rt.state
            .platform
            .note_stale(PermissionKind::ScreenRecording);
        rt.invalidate();
        rt.settle_all();
        rt.frame(0.0);
        assert!(
            rt.find(&format!("{ALLOW}-control/mark/dot")).is_some(),
            "stale keeps the waiting dot"
        );
        tap(&mut rt, ALLOW);
        assert_eq!(
            asked(&rt),
            [PlatformRequest::Permission(
                PermissionAction::ResetAndPrompt(PermissionKind::ScreenRecording)
            )]
        );
        assert!(!rt.state.platform.stale(PermissionKind::ScreenRecording));
    }

    #[test]
    fn opening_the_pane_reads_screen_recording_again() {
        let mut rt = pane("mac-annotate");
        tap(&mut rt, "nav-general");
        tap(&mut rt, "nav-labs");
        tap(&mut rt, "nav-annotate");
        assert_eq!(
            asked(&rt),
            [PlatformRequest::Annotate(AnnotateRequest::Refresh)]
        );
    }

    #[test]
    fn retention_names_presets_and_imported_days() {
        assert_eq!(retention_label(Preset::Week.policy()), "Video for 7 days");
        assert_eq!(retention_label(Preset::Forever.policy()), "Forever");
        assert_eq!(retention_description(Preset::Forever.policy()), None);
        let imported = Policy {
            media_days: Some(3),
            bundle_days: Some(30),
        };
        assert_eq!(retention_label(imported), "Video for 3 days");
        assert_eq!(
            retention_description(imported).as_deref(),
            Some("Annotations for 30 days")
        );
        let video_only = Policy {
            media_days: Some(3),
            bundle_days: None,
        };
        assert_eq!(
            retention_description(video_only).as_deref(),
            Some("Annotations stay until you remove them")
        );
    }

    #[test]
    fn the_pane_shows_annotate_settings_without_a_tab_switch() {
        let rt = pane("mac-annotate");
        assert!(rt.find("nav-annotate").is_some());
        assert!(rt.find("nav-captures").is_none());
        assert!(rt.find("annotate-view").is_none());
        assert!(rt.find("capture-view").is_none());
        assert!(rt.find("annotate-settings-scroll").is_some());
        assert!(rt.find("capture-settings-scroll").is_none());
        assert!(rt.find("capture-enabled").is_some());
        assert!(rt.find("capture-shortcut").is_some());
        assert!(rt.find("capture-retention").is_some());
        #[cfg(target_os = "macos")]
        assert!(rt.find("capture-show-in-recordings").is_some());

        // Off: Annotate's setup screen stands in for its settings.
        let mut off = pane("mac-annotate-off");
        assert!(off.find("capture-view").is_none());
        assert!(off.find("capture-turn-on").is_some());
        assert!(off.find("annotate-setup").is_some());
        assert!(off.find("annotate-settings-scroll").is_none());
        tap(&mut off, "capture-turn-on");
        assert!(off.state.settings.capture.enabled);
        assert!(off.find("annotate-setup").is_none());
        assert!(off.find("capture-enabled").is_some());
        assert!(off.find("annotate-settings-scroll").is_some());
    }
}
