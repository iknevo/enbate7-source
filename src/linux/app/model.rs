//! The Linux host's model preparation and readiness: Enable checks a model
//! file another app downloaded before its listener starts, as Windows does.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};

use color_eyre::Result;

use crate::desktop::host::ListenerStatus;

use super::{LinuxDesktopHost, PreparationResult, PreparedTranscription};

pub(super) struct TranscriptionPreparation {
    pub(super) canceled: Arc<AtomicBool>,
    pub(super) selection: crate::transcription::models::TranscriptionSelection,
    pub(super) progress: Arc<AtomicU64>,
    pub(super) stage: Arc<AtomicU8>,
    pub(super) worker: std::thread::JoinHandle<PreparationResult>,
}

/// A preparation waiting for the worker it superseded to exit, so only one
/// model ever loads at a time.
pub(super) struct PendingPreparation {
    pub(super) selection: crate::transcription::models::TranscriptionSelection,
    pub(super) installed_only: bool,
}

impl LinuxDesktopHost {
    /// Downloads (a choice) or verifies (Enable) and loads a model off the host
    /// thread.
    pub(super) fn prepare_transcription(
        &mut self,
        selection: crate::transcription::models::TranscriptionSelection,
        installed_only: bool,
    ) -> Result<()> {
        self.request_transcription(PendingPreparation {
            selection,
            installed_only,
        })
    }

    /// Whether listening can start: the saved model is ready (or checked,
    /// below).
    pub(super) fn transcription_ready(&self) -> bool {
        crate::desktop::onboarding::model_ready(&self.settings.transcription)
    }

    /// Starts a preparation, or queues it behind the worker it supersedes so
    /// two models never load at once. A newer choice cancels a running
    /// preparation and starts only once that load exits.
    pub(super) fn request_transcription(&mut self, request: PendingPreparation) -> Result<()> {
        let definition = match crate::transcription::models::validate(&request.selection) {
            Ok(definition) => definition,
            // The row and the page say why instead of waiting on a download
            // that never starts.
            Err(error) => {
                let error = format!("{error:#}");
                self.transcription_error = Some(error.clone());
                return Err(color_eyre::eyre::eyre!(error));
            }
        };
        if self.shortcut_edit.is_some() {
            let error = "Finish the shortcut change before changing the model".to_string();
            self.transcription_error = Some(error.clone());
            return Err(color_eyre::eyre::eyre!(error));
        }
        if self.transcription_preparation.is_some() {
            // A newer choice supersedes the running preparation: its load is
            // canceled and it can never commit a model. The new request waits
            // for that worker to exit before it starts, so two models never
            // load at once.
            if let Some(preparation) = &self.transcription_preparation {
                preparation.canceled.store(true, Ordering::Relaxed);
            }
            self.pending_preparation = Some(request);
            return Ok(());
        }
        // This choice replaces a queued one.
        self.pending_preparation = None;
        self.start_transcription(request, definition);
        Ok(())
    }

    /// Starts the worker for a validated request. Only one preparation runs
    /// at a time; start_pending_preparation starts the next.
    fn start_transcription(
        &mut self,
        request: PendingPreparation,
        definition: crate::transcription::models::ModelRef,
    ) {
        let PendingPreparation {
            selection,
            installed_only,
        } = request;
        // A running listener keeps the current model until the new one is ready.
        let canceled = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(AtomicU64::new(0));
        let stage = Arc::new(AtomicU8::new(if installed_only {
            crate::transcription::models::ModelPreparationStage::Verifying as u8
        } else {
            crate::transcription::models::ModelPreparationStage::Downloading as u8
        }));
        let worker_canceled = canceled.clone();
        let worker_progress = progress.clone();
        let worker_stage = stage.clone();
        let tracked = selection.clone();
        let worker = std::thread::spawn(move || {
            (|| {
                if installed_only {
                    crate::transcription::models::ModelPreparationStage::Verifying
                        .store(&worker_stage);
                    crate::transcription::models::verify_installed(&definition, &worker_canceled)?;
                } else {
                    crate::transcription::models::download_with_stage_progress(
                        &definition,
                        &worker_canceled,
                        &worker_progress,
                        &worker_stage,
                    )?;
                }
                if worker_canceled.load(Ordering::Relaxed) {
                    return Err(color_eyre::eyre::eyre!("model activation canceled"));
                }
                crate::transcription::models::ModelPreparationStage::Loading.store(&worker_stage);
                let transcriber =
                    crate::transcription::local_transcriber::LocalTranscriber::load(&selection)?;
                if worker_canceled.load(Ordering::Relaxed) {
                    return Err(color_eyre::eyre::eyre!("model activation canceled"));
                }
                Ok(PreparedTranscription {
                    selection,
                    transcriber,
                })
            })()
            .map_err(|error| format!("{error:#}"))
        });
        // Only an installed-only preparation is Enable's check: a download is
        // not.
        self.checking = installed_only;
        self.transcription_preparation = Some(TranscriptionPreparation {
            canceled,
            selection: tracked,
            progress,
            stage,
            worker,
        });
        self.transcription_error = None;
    }

    /// Starts the preparation a newer choice queued once the canceled worker
    /// has exited, so its model load never overlaps the old one.
    pub(super) fn start_pending_preparation(&mut self) {
        if self.transcription_preparation.is_some() || self.shortcut_edit.is_some() {
            return;
        }
        let Some(pending) = self.pending_preparation.take() else {
            return;
        };
        match crate::transcription::models::validate(&pending.selection) {
            Ok(definition) => self.start_transcription(pending, definition),
            Err(error) => self.transcription_error = Some(format!("{error:#}")),
        }
    }

    /// Verifies and loads the selected model when its file is here but not
    /// ready yet (another app's catalog download), using the installed-only
    /// preparation. No file means no check: Enable says Model required.
    pub(super) fn check_selected_model(&mut self) -> bool {
        let selection = crate::transcription::custom_models::runnable(&self.settings.transcription);
        let Ok(model) = crate::transcription::models::validate(&selection) else {
            return false;
        };
        if !crate::transcription::models::needs_check(&model) {
            return false;
        }
        if self.prepare_transcription(selection, true).is_err() {
            return false;
        }
        self.status = ListenerStatus::Enabling;
        true
    }

    /// A listener that stopped to check a model failed to reach listening;
    /// say so instead of Enabling… forever.
    pub(super) fn note_model_check_failure(&mut self) {
        if self.listen_when_ready && !self.is_running() && self.status == ListenerStatus::Enabling {
            self.status = ListenerStatus::CouldNotEnable;
        }
    }

    /// Reconciles the listener after `adopt_settings` updates `self.settings`.
    pub(super) fn reconcile_adopted_listener(&mut self, was_valid: bool) {
        if let Some(listener) = &self.listener {
            listener.update(super::ListenerUpdate::Settings(Box::new(
                self.settings.clone(),
            )));
        } else if self.listen_when_ready && !was_valid {
            self.start();
        }
    }

    /// Finalizes a finished listener worker; if `listen_when_ready` is still
    /// set after a clean stop,
    /// re-enters `start()` to check the local model or mark `ModelRequired`.
    pub(super) fn finish_stopped_listener(&mut self, listener: super::Listener) {
        let recheck = self.status == ListenerStatus::Disabling && self.listen_when_ready;
        match listener.finish() {
            Ok(()) => {
                self.status = ListenerStatus::Disabled;
                if recheck {
                    self.start();
                }
            }
            Err(error) => {
                self.status = ListenerStatus::CouldNotEnable;
                self.error = Some(error);
            }
        }
    }
}
