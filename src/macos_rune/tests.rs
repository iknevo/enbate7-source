//! Runtime request/scheduling regressions; no native model loading or settings writes.

use super::runtime::Runtime;
use super::*;
// `Request` moved beside `ShortcutTarget` into `macos_rune/request.rs`, so the
// runtime's own imports no longer name the model IDs and selections these
// tests build.
use crate::transcription::models::{TranscriptionModelId, TranscriptionSelection};
use crate::transcription::preparation::TranscriptionPreparation;

const WAIT: Duration = Duration::from_secs(3);

/// The pump ticks every frame only while the HUD animates; otherwise it
/// idles and senders wake it (#1378).
#[test]
fn the_pump_idles_unless_the_hud_animates() {
    assert!(pump_interval(true) < 0.02);
    assert!(pump_interval(false) >= 0.2);
    assert!(pump_pace_interval(PumpPace::Fast) < 0.02);
    assert!(pump_pace_interval(PumpPace::Active) >= 0.2);
    assert!(pump_pace_interval(PumpPace::Idle) >= 1.0);
}

#[test]
fn runtime_backs_off_tick_interval_when_idle() {
    let mut fixture = Fixture::new(AppSettings::default());
    // Closed window, no preparation, no pending switch, no dictation -> idle backoff.
    assert!(fixture.runtime.tick_interval(false) >= Duration::from_secs(1));
    // Open window -> active cadence.
    assert_eq!(fixture.runtime.tick_interval(true), RUNTIME_TICK);
    // Active dictation -> active cadence even with window closed.
    fixture.runtime.activity.state = Some(crate::desktop::events::VoiceState::Dictating);
    assert_eq!(fixture.runtime.tick_interval(false), RUNTIME_TICK);
    fixture.runtime.activity.state = Some(crate::desktop::events::VoiceState::Listening);
    assert!(fixture.runtime.tick_interval(false) >= Duration::from_secs(1));
    // Idle tick reports no change so the runtime skips rebuilding Published.
    assert!(!fixture.runtime.tick());
    // Active model preparation -> active cadence.
    fixture.start_manual();
    assert_eq!(fixture.runtime.tick_interval(false), RUNTIME_TICK);
    fixture.complete_manual();
    assert!(fixture.runtime.tick_interval(false) >= Duration::from_secs(1));
}

/// ⌘Tab back to Enbate7 opens its closed window (#1298), but never for a
/// menu-bar-only Enbate7, an overlay that took the keyboard, or an open window.
#[test]
fn switching_to_hex_opens_its_closed_window() {
    assert!(reopen_on_activation(true, false, false));
    assert!(!reopen_on_activation(false, false, false));
    assert!(!reopen_on_activation(true, true, false));
    assert!(!reopen_on_activation(true, false, true));
}

/// ⌘Q and the Dock's Quit close an open window, but quit when there is none
/// to close or no menu bar icon to open it from again.
#[test]
fn quitting_by_hand_keeps_a_menu_bar_enbate7() {
    assert!(quit::stays_in_menu_bar(true, true));
    assert!(!quit::stays_in_menu_bar(false, true));
    assert!(!quit::stays_in_menu_bar(true, false));
}

/// Setup or a missing menu-bar item always opens the window; otherwise a
/// shown Dock icon opens it unless macOS started Enbate7 at login (#1321), and a
/// hidden one never does. `enbate7 app --hidden` opens it only without the
/// menu-bar item.
#[test]
fn login_item_launch_starts_without_the_window() {
    for setup_ready in [false, true] {
        for onboarding_completed in [false, true] {
            for status_item_available in [false, true] {
                for show_dock_icon in [false, true] {
                    let ready = setup_ready && onboarding_completed && status_item_available;
                    let launch = LaunchWindow::decide(
                        false,
                        false,
                        show_dock_icon,
                        setup_ready,
                        onboarding_completed,
                        status_item_available,
                    );
                    assert_eq!(launch.opens(true), !ready, "{launch:?} at login");
                    assert_eq!(
                        launch.opens(false),
                        !ready || show_dock_icon,
                        "{launch:?} opened by hand"
                    );
                    let hidden = LaunchWindow::decide(
                        true,
                        false,
                        show_dock_icon,
                        setup_ready,
                        onboarding_completed,
                        status_item_available,
                    );
                    assert_eq!(
                        hidden.opens(false),
                        !status_item_available,
                        "{hidden:?} hidden"
                    );
                }
            }
        }
    }
}

/// Labs > Start in the menu bar keeps a set-up launch windowless even with
/// the Dock icon shown, and still opens the window before setup and the
/// first-run tour, where there is nothing else to open Enbate7 from.
#[test]
fn start_in_menu_bar_keeps_a_set_up_launch_windowless() {
    for show_dock_icon in [false, true] {
        let quiet = LaunchWindow::decide(false, true, show_dock_icon, true, true, true);
        assert_eq!(quiet, LaunchWindow::Quiet);
        assert!(!quiet.opens(true));
        assert!(!quiet.opens(false));
        assert_eq!(
            LaunchWindow::decide(false, true, show_dock_icon, false, true, true),
            LaunchWindow::Open
        );
        assert_eq!(
            LaunchWindow::decide(false, true, show_dock_icon, true, false, true),
            LaunchWindow::Open
        );
        assert_eq!(
            LaunchWindow::decide(false, true, show_dock_icon, true, true, false),
            LaunchWindow::Open
        );
    }
}

/// Hold each preparation until released, observing its exact request.
struct Fixture {
    runtime: Runtime,
    started: Receiver<(TranscriptionSelection, bool)>,
    release: Sender<()>,
}

impl Fixture {
    fn new(settings: AppSettings) -> Self {
        let (start, started) = mpsc::channel();
        let (release, releases) = mpsc::channel();
        let releases = Mutex::new(releases);
        let preparation = TranscriptionPreparation::with_prepare(Arc::new(
            move |selection, installed_only, _, _, _| {
                start.send((selection.clone(), installed_only)).unwrap();
                releases
                    .lock()
                    .unwrap()
                    .recv_timeout(WAIT)
                    .map_err(|error| error.to_string())?;
                Ok(())
            },
        ));
        Self {
            runtime: Runtime {
                settings,
                preparation,
                recognition_start: None,
                listener_failure: Default::default(),
                event_reader: crate::desktop::events::EventReader::open(""),
                activity: crate::desktop::activity::DesktopActivity::default(),
                last_completed_at: None,
                started_at: 0,
                model_menu_cache: Default::default(),
            },
            started,
            release,
        }
    }

    fn started(&self) -> (TranscriptionSelection, bool) {
        self.started
            .recv_timeout(WAIT)
            .expect("preparation did not start")
    }

    fn release(&self) {
        self.release.send(()).unwrap();
    }

    fn start_manual(&mut self) {
        self.runtime.handle(Request::ChooseModel {
            model: TranscriptionModelId::WhisperLargeV3Turbo,
            language: "en".into(),
        });
        let (selection, installed_only) = self.started();
        assert_eq!(selection.model, TranscriptionModelId::WhisperLargeV3Turbo);
        assert!(!installed_only);
    }

    fn assert_manual_pending(&self) {
        assert_eq!(
            self.runtime.preparation.status().model,
            Some(TranscriptionModelId::WhisperLargeV3Turbo)
        );
    }

    fn complete_manual(&mut self) {
        self.release();
        let deadline = Instant::now() + WAIT;
        loop {
            if let Some(result) = self.runtime.preparation.poll() {
                assert_eq!(
                    result.unwrap().model,
                    TranscriptionModelId::WhisperLargeV3Turbo
                );
                break;
            }
            assert!(
                Instant::now() < deadline,
                "manual preparation was cancelled"
            );
            thread::sleep(Duration::from_millis(1));
        }
    }
}

#[test]
fn hex_model_use_with_the_current_model_and_language_loads_nothing_when_its_file_is_missing() {
    let mut fixture = Fixture::new(AppSettings::default());
    let same = fixture.runtime.settings.transcription.clone();
    fixture.runtime.handle(Request::UseInstalledSelection(same));
    // Only an installed file has a check to run; an absent one has nothing
    // to load, as before.
    assert_eq!(fixture.runtime.preparation.status().model, None);
}

#[test]
fn choosing_the_current_model_keeps_manual_preparation() {
    let settings = AppSettings::default();
    let mut fixture = Fixture::new(settings);
    fixture.start_manual();
    fixture.runtime.handle(Request::UseInstalledSelection(
        fixture.runtime.settings.transcription.clone(),
    ));
    fixture.assert_manual_pending();
    fixture.complete_manual();
}

#[test]
fn runtime_model_menu_cache_reuses_entries_until_state_or_ttl_changes() {
    use std::cell::Cell;
    let cache = super::runtime::ModelMenuCache::default();
    let mut settings = AppSettings::default();
    let start = Instant::now();
    let probes = Cell::new(0_usize);
    let installed = |model: &crate::transcription::models::ModelDefinition| {
        probes.set(probes.get() + 1);
        model.id == TranscriptionModelId::ParakeetUnifiedEnglish
    };

    let first = cache.get_with(&settings, false, start, installed);
    let initial_probes = probes.get();
    assert!(initial_probes > 0);
    assert_eq!(first.len(), 1);

    // Repeated runtime ticks inside TTL with unchanged settings do zero probes.
    let second = cache.get_with(&settings, false, start + Duration::from_secs(1), installed);
    assert_eq!(second, first);
    assert_eq!(probes.get(), initial_probes);

    // Entering preparation recomputes immediately so enabled states flip.
    let preparing = cache.get_with(&settings, true, start + Duration::from_secs(1), installed);
    assert!(probes.get() > initial_probes);
    assert!(preparing.iter().all(|entry| !entry.enabled));

    // Advancing past TTL refreshes installed state.
    let before_ttl = probes.get();
    settings.source.revision += 0;
    let _ = cache.get_with(&settings, true, start + Duration::from_secs(7), installed);
    assert!(probes.get() > before_ttl);
}
