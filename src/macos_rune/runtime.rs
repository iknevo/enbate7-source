//! The runtime thread: it applies the window's and the menu bar's requests,
//! prepares and commits the transcription model, and publishes what the window and the menu bar show.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::app_settings::AppSettings;
use crate::desktop::activity::{DesktopActivity, last_completed_at};
use crate::desktop::events::{EventReader, VoiceState};
use crate::desktop::host::{
    DesktopListenerSnapshot, DesktopShortcuts, DesktopTranscriptionSnapshot, DesktopUpdateStatus,
    ListenerStatus,
};
use crate::transcription::models::TranscriptionSelection;
use crate::transcription::preparation::TranscriptionPreparation;

use super::{Published, RUNTIME_TICK, Request, Shared, UPDATER, lock, update_status};

/// Idle poll interval when the Settings window and status menu are closed and
/// no dictation or preparation is active. Matches the
/// 2 s external `settings.json` refresh cadence; requests still wake immediately.
const RUNTIME_IDLE_TICK: Duration = Duration::from_secs(2);

#[allow(clippy::too_many_arguments)]
pub(super) fn run_runtime(
    settings: AppSettings,
    requests: Receiver<Request>,
    shared: &Shared,
    shutdown: &AtomicBool,
    recognition_start: Option<SyncSender<()>>,
    listener_failure: Arc<Mutex<Option<String>>>,
) {
    let mut event_reader = EventReader::open(shared.event_path().to_path_buf());
    let mut activity = DesktopActivity::default();
    activity.refresh(&mut event_reader);
    let last_completed_at = last_completed_at(event_reader.events().iter());
    let mut runtime = Runtime {
        settings,
        preparation: TranscriptionPreparation::default(),
        recognition_start,
        listener_failure,
        event_reader,
        activity,
        last_completed_at,
        started_at: shared.started_at,
        model_menu_cache: ModelMenuCache::default(),
    };
    let mut applied_history_retention = runtime.settings.history_retention;
    let initial = Arc::new(runtime.publish());
    let mut last_running = initial.listener.running;
    let mut last_update_status = initial.update_status.clone();
    let mut last_update_notes = initial.update_notes.clone();
    *lock(&shared.published) = Some(initial);
    for wake in lock(&shared.wakers).iter() {
        wake();
    }
    let mut settings_checked = Instant::now();
    loop {
        let ui_open = super::window_visible() || super::status_item::is_menu_open();
        let wait = runtime.tick_interval(ui_open);
        let mut next = match requests.recv_timeout(wait) {
            Ok(request) => Some(request),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        let mut handled_request = false;
        while let Some(request) = next {
            handled_request = true;
            runtime.handle(request);
            next = requests.try_recv().ok();
        }
        if shutdown.load(Ordering::Relaxed) {
            break;
        }
        let now = Instant::now();
        let mut dirty = handled_request;
        if now.duration_since(settings_checked) >= RUNTIME_IDLE_TICK {
            settings_checked = now;
            dirty |= runtime.reload_settings();
        }
        dirty |= runtime.tick();
        dirty |= runtime.refresh_activity();
        let preparation_active = runtime.preparation.is_active();
        let running =
            runtime.recognition_start.is_none() && lock(&runtime.listener_failure).is_none();
        let update = update_status();
        let ui_open = super::window_visible() || super::status_item::is_menu_open();
        let check_notes = update != last_update_status
            || matches!(update, DesktopUpdateStatus::ReadyToRestart)
            || (ui_open && last_update_notes.is_some());
        let notes = check_notes.then(|| UPDATER.get().and_then(crate::updater::Updater::notes));
        let notes_changed = notes
            .as_ref()
            .is_some_and(|next| next != &last_update_notes);
        let model_menu_stale = ui_open
            && runtime
                .model_menu_cache
                .needs_refresh(&runtime.settings, preparation_active, now);
        if !dirty
            && !preparation_active
            && running == last_running
            && update == last_update_status
            && !notes_changed
            && !model_menu_stale
        {
            continue;
        }
        let published = Arc::new(runtime.publish_with(
            now,
            update,
            notes.unwrap_or_else(|| last_update_notes.clone()),
        ));
        last_running = published.listener.running;
        last_update_status = published.update_status.clone();
        last_update_notes = published.update_notes.clone();
        let new_retention = (published.settings.history_retention != applied_history_retention)
            .then_some(published.settings.history_retention);
        let changed = {
            let mut current = lock(&shared.published);
            let changed = current.as_deref() != Some(&published)
                || current.as_ref().is_some_and(|old| {
                    old.settings.source.revision != published.settings.source.revision
                });
            if changed {
                *current = Some(published);
            }
            changed
        };
        if changed {
            if let Some(retention) = new_retention
                && let Some(history) = super::runtime().and_then(|runtime| runtime.history())
            {
                if let Err(error) = history.set_retention(retention) {
                    tracing::warn!(%error, "could not apply history retention");
                } else {
                    applied_history_retention = retention;
                }
            }
            for wake in lock(&shared.wakers).iter() {
                wake();
            }
        }
    }
    runtime.preparation.cancel();
}

/// Two selections that load the same thing.
pub(super) fn same_model_and_language(
    left: &TranscriptionSelection,
    right: &TranscriptionSelection,
) -> bool {
    left.model == right.model && left.language == right.language
}

/// Whether setup can carry on without the user: the microphone, Accessibility,
/// and the model file. The launch window and the listener both decide with
/// this.
pub(super) fn launch_ready(settings: &AppSettings) -> bool {
    crate::desktop::onboarding::launch_ready(&settings.transcription)
}

pub(super) struct Runtime {
    pub(super) settings: AppSettings,
    pub(super) preparation: TranscriptionPreparation,
    /// Starts the listener once setup is ready; `None` once started.
    pub(super) recognition_start: Option<SyncSender<()>>,
    /// Why the listener stopped, once it has.
    pub(super) listener_failure: Arc<Mutex<Option<String>>>,
    /// The listener's event log, read on this thread so the window can show a
    /// failed dictation without another polling thread.
    pub(super) event_reader: EventReader,
    pub(super) activity: DesktopActivity,
    /// When the current session's newest dictation completed.
    pub(super) last_completed_at: Option<u64>,
    /// When this runtime started, in the event log's wall-clock ms. Failures
    /// older than this belong to the previous session.
    pub(super) started_at: u64,
    pub(super) model_menu_cache: ModelMenuCache,
}

const MODEL_MENU_CACHE_TTL: std::time::Duration = std::time::Duration::from_secs(5);

#[derive(Default)]
pub(super) struct ModelMenuCache {
    state: std::cell::RefCell<Option<CachedModelMenu>>,
}

struct CachedModelMenu {
    entries: Vec<crate::desktop::tray_menu::ModelMenuEntry>,
    refreshed_at: Instant,
    revision: u64,
    selection: TranscriptionSelection,
    preparing: bool,
}

impl ModelMenuCache {
    pub(super) fn needs_refresh(
        &self,
        settings: &AppSettings,
        preparing: bool,
        now: Instant,
    ) -> bool {
        self.state.borrow().as_ref().is_none_or(|cached| {
            cached.revision != settings.source.revision
                || cached.selection != settings.transcription
                || cached.preparing != preparing
                || now.duration_since(cached.refreshed_at) >= MODEL_MENU_CACHE_TTL
        })
    }

    pub(super) fn get_with(
        &self,
        settings: &AppSettings,
        preparing: bool,
        now: Instant,
        installed: impl Fn(&crate::transcription::models::ModelDefinition) -> bool,
    ) -> Vec<crate::desktop::tray_menu::ModelMenuEntry> {
        if let Some(cached) = self.state.borrow().as_ref()
            && cached.revision == settings.source.revision
            && cached.selection == settings.transcription
            && cached.preparing == preparing
            && now.duration_since(cached.refreshed_at) < MODEL_MENU_CACHE_TTL
        {
            return cached.entries.clone();
        }
        let entries = crate::desktop::tray_menu::model_menu_entries(settings, preparing, installed);
        *self.state.borrow_mut() = Some(CachedModelMenu {
            entries: entries.clone(),
            refreshed_at: now,
            revision: settings.source.revision,
            selection: settings.transcription.clone(),
            preparing,
        });
        entries
    }
}

impl Runtime {
    pub(super) fn handle(&mut self, request: Request) {
        match request {
            Request::ChooseModel { model, language } => {
                let selection = TranscriptionSelection { model, language };
                self.preparation.start(selection, false);
            }
            Request::SelectInstalledModel(model) => {
                self.reload_settings();
                self.preparation
                    .start(self.settings.transcription_for_model(model), true);
            }
            Request::UseInstalledSelection(selection) => {
                // A saved file still needs its check even when the choice
                // names it again; one with no file has nothing to load.
                let same = same_model_and_language(&selection, &self.settings.transcription);
                let check = crate::transcription::models::validate(&selection)
                    .is_ok_and(|model| crate::transcription::models::needs_check(&model));
                if !same || check {
                    self.preparation.start(selection, true);
                }
            }
            Request::CancelModel => {
                self.preparation.cancel();
            }
            Request::ReloadSettings => {
                self.reload_settings();
            }
            Request::Desktop(_)
            | Request::CaptureShortcutFor(_)
            | Request::CancelShortcut
            | Request::SetShortcut { .. } => {}
        }
    }

    pub(super) fn tick_interval(&self, ui_open: bool) -> Duration {
        let active = ui_open
            || self.preparation.is_active()
            || self.recognition_start.is_some()
            || matches!(
                self.activity.state,
                Some(VoiceState::Dictating | VoiceState::Transcribing | VoiceState::Stopping)
            );
        if active {
            RUNTIME_TICK
        } else {
            RUNTIME_IDLE_TICK
        }
    }

    fn reload_settings(&mut self) -> bool {
        match self.settings.refreshed() {
            Ok(Some(settings)) => {
                self.settings = settings;
                true
            }
            Ok(None) => false,
            Err(error) => {
                tracing::warn!(%error, "could not reload settings");
                false
            }
        }
    }

    /// Reads the listener's newest events, bounded by `EventReader`'s
    /// retention, so the window's warning follows failed dictations.
    fn refresh_activity(&mut self) -> bool {
        if !self.activity.refresh_changed(&mut self.event_reader) {
            return false;
        }
        self.last_completed_at = last_completed_at(self.event_reader.events().iter());
        true
    }

    pub(super) fn tick(&mut self) -> bool {
        let mut changed = false;
        if let Some(result) = self.preparation.poll() {
            changed = true;
            let result = result.and_then(|selection| {
                crate::transcription::models::validate(&selection).map_err(|e| e.to_string())?;
                // Only a preparation that changes what Enbate7 runs replaces the
                // saved choice: a check of that same model, or of a lost
                // import's fallback, leaves the saved selection alone.
                let effective =
                    crate::transcription::custom_models::runnable(&self.settings.transcription);
                if same_model_and_language(&selection, &effective) {
                    return Ok(());
                }
                let mut settings = AppSettings::load().map_err(|e| format!("{e:#}"))?;
                let mut candidate = settings.clone();
                candidate.remember_transcription(selection);
                settings = settings.update(&candidate).map_err(|e| format!("{e:#}"))?;
                self.settings = settings;
                Ok(())
            });
            match result {
                Ok(()) => {
                    self.preparation.set_error(None);
                }
                Err(error) => {
                    tracing::warn!(%error, "could not select transcription model");
                    self.preparation.set_error(Some(error));
                }
            }
        }
        if self.recognition_start.is_some()
            && launch_ready(&self.settings)
            && let Some(start) = self.recognition_start.take()
        {
            let _ = start.try_send(());
            changed = true;
        }
        changed
    }

    fn publish(&self) -> Published {
        self.publish_with(
            Instant::now(),
            update_status(),
            UPDATER.get().and_then(crate::updater::Updater::notes),
        )
    }

    fn publish_with(
        &self,
        now: Instant,
        update_status: DesktopUpdateStatus,
        update_notes: Option<crate::desktop::host::UpdateNotes>,
    ) -> Published {
        let preparation = self.preparation.status();
        let failure = lock(&self.listener_failure).clone();
        let running = self.recognition_start.is_none() && failure.is_none();
        Published {
            listener: DesktopListenerSnapshot {
                running,
                warming: false,
                status: if failure.is_some() {
                    ListenerStatus::Stopped
                } else if running {
                    ListenerStatus::Enabled
                } else {
                    ListenerStatus::WaitingForSetup
                },
                warning: failure,
                notice: None,
                last_failure: self
                    .activity
                    .visible_failure_since(self.started_at, self.last_completed_at),
                shortcuts: DesktopShortcuts::Registered,
                shortcuts_configurable: false,
            },
            transcription: DesktopTranscriptionSnapshot {
                downloaded_bytes: preparation.downloaded_bytes,
                error: preparation.error.clone(),
                preparation_stage: preparation.stage,
                selection: self.settings.transcription.clone(),
                preparing: preparation.model,
                backend: None,
            },
            update_status,
            update_notes,
            settings: self.settings.clone(),
            model_menu: self.model_menu_cache.get_with(
                &self.settings,
                preparation.model.is_some(),
                now,
                crate::transcription::models::is_installed,
            ),
            preparation,
            dictating: crate::labs::dictation_menu()
                && matches!(self.activity.state, Some(VoiceState::Dictating)),
        }
    }
}
