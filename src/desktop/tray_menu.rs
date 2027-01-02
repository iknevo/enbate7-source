//! What the tray menu offers: the downloaded models the macOS menu bar and
//! the Linux and Windows trays list, and the tray menu those two share
//! (status, Show Enbate7, Paste last dictation, the model picker, updates, Enable / Disable Enbate7, Quit Enbate7). Each tray maps a picked [`TrayCommand`]
//! onto its own runtime.

use crate::app_settings::AppSettings;
use crate::transcription::models::{
    ModelDefinition, TranscriptionModelId, all_models, language_name,
};

/// One downloaded model in a menu's model picker.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ModelMenuEntry {
    pub(crate) model: TranscriptionModelId,
    pub(crate) title: String,
    pub(crate) selected: bool,
    pub(crate) enabled: bool,
}

/// The available models `installed` reports downloaded, each with its
/// remembered language. None can be picked while one is `preparing`.
pub(crate) fn model_menu_entries(
    settings: &AppSettings,
    preparing: bool,
    installed: impl Fn(&ModelDefinition) -> bool,
) -> Vec<ModelMenuEntry> {
    all_models()
        .into_iter()
        .filter(|model| model.available())
        .filter_map(|model| {
            let selection = settings.transcription_for_model(model.id);
            installed(&model).then(|| {
                let selected = model.id == settings.transcription.model;
                let enabled = !preparing && !selected;
                ModelMenuEntry {
                    model: model.id,
                    title: format!("{} · {}", model.name, language_name(&selection.language)),
                    selected,
                    enabled,
                }
            })
        })
        .collect()
}

#[cfg(not(target_os = "macos"))]
pub(crate) use tray::*;

#[cfg(not(target_os = "macos"))]
mod tray {
    use super::ModelMenuEntry;
    use crate::desktop::events::VoiceState;
    use crate::desktop::host::DesktopUpdateStatus;
    use crate::desktop::i18n::tr;
    use crate::transcription::models::TranscriptionModelId;

    /// What a tray menu item asks for.
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub(crate) enum TrayCommand {
        Show,
        PasteLast,
        UseModel(TranscriptionModelId),
        /// The update item: restart into it, download it, or switch channel.
        Update,
        CheckForUpdates,
        ToggleListening,
        Quit,
    }

    impl TrayCommand {
        /// The command behind a menu item's id.
        pub(crate) fn from_id(id: &str) -> Option<Self> {
            Some(match id {
                "show" => Self::Show,
                "paste-last" => Self::PasteLast,
                "update" => Self::Update,
                "check-for-updates" => Self::CheckForUpdates,
                "toggle" => Self::ToggleListening,
                "quit" => Self::Quit,
                _ => Self::UseModel(id.strip_prefix("model:")?.parse().ok()?),
            })
        }
    }

    /// Everything the tray shows.
    #[derive(Clone, Debug, Default, Eq, PartialEq)]
    pub(crate) struct TrayView {
        pub(crate) listening: bool,
        pub(crate) state: Option<VoiceState>,
        pub(crate) update: Option<crate::updater::UpdateOffer>,
        /// How the last check for an update went, and whether one is running.
        pub(crate) update_check: Option<(&'static str, bool)>,
        pub(crate) models: Vec<ModelMenuEntry>,
    }

    impl TrayView {
        pub(crate) fn new(
            listening: bool,
            state: Option<VoiceState>,
            update: &DesktopUpdateStatus,
            models: Vec<ModelMenuEntry>,
        ) -> Self {
            Self {
                listening,
                state: state.filter(|_| listening),
                update: crate::updater::offer(update),
                update_check: crate::updater::check_line(update),
                models,
            }
        }

        fn recording(&self) -> bool {
            self.state == Some(VoiceState::Dictating)
        }

        fn transcribing(&self) -> bool {
            self.state == Some(VoiceState::Transcribing)
        }

        pub(crate) fn tooltip(&self) -> &'static str {
            if self.recording() {
                tr("Enbate7 Dictation: recording")
            } else if self.transcribing() {
                tr("Enbate7 Dictation: transcribing")
            } else if self.update.is_some() {
                tr("Enbate7 Dictation: update available")
            } else {
                tr("Enbate7 Dictation")
            }
        }

        pub(crate) fn menu(&self) -> Vec<rune::TrayItem> {
            use rune::TrayItem;
            let mut menu = Vec::new();
            let status = if self.recording() {
                Some(tr("Recording"))
            } else if self.transcribing() {
                Some(tr("Transcribing…"))
            } else {
                None
            };
            if let Some(status) = status {
                menu.push(TrayItem::action("status", status).enabled(false));
                menu.push(TrayItem::Separator);
            }
            menu.push(TrayItem::action("show", tr("Show Enbate7")));
            menu.push(
                TrayItem::action("paste-last", tr("Paste last dictation")).enabled(self.listening),
            );
            if !self.models.is_empty() {
                menu.push(TrayItem::Separator);
                let items: Vec<TrayItem> = self
                    .models
                    .iter()
                    .map(|entry| {
                        TrayItem::check(
                            format!("model:{}", entry.model.as_str()),
                            entry.title.clone(),
                            entry.selected,
                        )
                        .enabled(entry.enabled)
                    })
                    .collect();
                menu.push(TrayItem::submenu(tr("Speech model"), items));
            }
            menu.push(TrayItem::Separator);
            menu.extend(
                self.update
                    .as_ref()
                    .map(|offer| TrayItem::action("update", offer.label.clone())),
            );
            if let Some((line, checking)) = self.update_check {
                menu.push(TrayItem::action("update-status", line).enabled(false));
                if !checking {
                    menu.push(TrayItem::action(
                        "check-for-updates",
                        tr("Check for updates"),
                    ));
                }
                menu.push(TrayItem::Separator);
            }
            menu.push(TrayItem::action("toggle", tr("Enable / Disable Enbate7")));
            menu.push(TrayItem::action("quit", tr("Quit Enbate7")));
            menu
        }
    }

    /// What the update item does for `status`, if it shows.
    pub(crate) fn update_action(
        status: &DesktopUpdateStatus,
    ) -> Option<crate::desktop::host::DesktopAction> {
        crate::updater::offer(status).map(|offer| offer.action)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transcription::models::TranscriptionSelection;

    #[test]
    fn model_menu_only_lists_downloaded_models_with_their_remembered_language() {
        let mut settings = AppSettings::default();
        settings.remember_transcription(TranscriptionSelection {
            model: TranscriptionModelId::WhisperLargeV3Turbo,
            language: "fr".into(),
        });
        settings.remember_transcription(TranscriptionSelection::default());
        let installed = |model: &ModelDefinition| {
            matches!(
                model.id,
                TranscriptionModelId::ParakeetUnifiedEnglish
                    | TranscriptionModelId::WhisperLargeV3Turbo
            )
        };
        let entries = model_menu_entries(&settings, false, installed);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].title, "Parakeet Unified English · English");
        assert!(entries[0].selected);
        assert!(!entries[0].enabled);
        assert_eq!(entries[1].title, "Whisper large-v3-turbo · French");
        assert!(!entries[1].selected);
        assert!(entries[1].enabled);
        let preparing = model_menu_entries(&settings, true, installed);
        assert!(preparing.iter().all(|entry| !entry.enabled));
        assert!(
            preparing[0].selected,
            "preparing must not mark the candidate selected"
        );
        assert!(model_menu_entries(&settings, false, |_| false).is_empty());
    }

    #[test]
    fn the_model_in_use_is_checked_and_not_clickable() {
        let mut settings = AppSettings::default();
        settings.remember_transcription(TranscriptionSelection::default());
        let installed = |model: &ModelDefinition| {
            matches!(
                model.id,
                TranscriptionModelId::ParakeetUnifiedEnglish
                    | TranscriptionModelId::WhisperLargeV3Turbo
            )
        };
        let local = model_menu_entries(&settings, false, installed);
        let saved = local
            .iter()
            .find(|entry| entry.model == settings.transcription.model)
            .expect("the saved local model is installed");
        assert!(saved.selected, "Local checks the saved local model");
        assert!(!saved.enabled, "the saved local model is already in use");
        assert!(
            model_menu_entries(&settings, true, installed)
                .iter()
                .all(|entry| !entry.enabled),
            "a preparation still disables every local row"
        );
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn tray_menu_ids_round_trip_and_show_the_state() {
        use crate::desktop::events::VoiceState;
        use crate::desktop::host::DesktopUpdateStatus;
        let settings = AppSettings::default();
        let models = model_menu_entries(&settings, false, |model| {
            model.id == settings.transcription.model
        });
        let view = TrayView::new(
            true,
            Some(VoiceState::Dictating),
            &DesktopUpdateStatus::ReadyToRestart,
            models,
        );
        fn collect_ids<'a>(items: &'a [rune::TrayItem], out: &mut Vec<&'a str>) {
            for item in items {
                match item {
                    rune::TrayItem::Action { id, .. } | rune::TrayItem::Check { id, .. } => {
                        out.push(id.as_str());
                    }
                    rune::TrayItem::Submenu { items, .. } => collect_ids(items, out),
                    _ => {}
                }
            }
        }
        let menu = view.menu();
        let mut ids = Vec::new();
        collect_ids(&menu, &mut ids);
        let model_id = format!("model:{}", settings.transcription.model.as_str());
        assert_eq!(
            ids,
            [
                "status",
                "show",
                "paste-last",
                model_id.as_str(),
                "update",
                "toggle",
                "quit"
            ]
        );
        let submenu = menu
            .iter()
            .find_map(|item| match item {
                rune::TrayItem::Submenu {
                    label,
                    enabled,
                    items,
                } if label == "Speech model" => Some((*enabled, items.as_slice())),
                _ => None,
            })
            .expect("Speech model submenu");
        assert!(submenu.0);
        assert!(matches!(
            submenu.1,
            [rune::TrayItem::Check {
                id,
                label,
                enabled: false,
                checked: true,
            }] if id == &model_id && !label.starts_with('✓')
        ));
        assert_eq!(
            TrayCommand::from_id(&model_id),
            Some(TrayCommand::UseModel(settings.transcription.model))
        );
        assert_eq!(
            TrayCommand::from_id("paste-last"),
            Some(TrayCommand::PasteLast)
        );
        assert_eq!(TrayCommand::from_id("status"), None);
        assert_eq!(view.tooltip(), "Enbate7 Dictation: recording");
        let stopped = TrayView::new(
            false,
            Some(VoiceState::Dictating),
            &DesktopUpdateStatus::Current,
            Vec::new(),
        );
        assert_eq!(stopped.tooltip(), "Enbate7 Dictation");
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn the_tray_checks_for_updates_and_says_how_it_went() {
        use crate::desktop::host::DesktopUpdateStatus;
        let shown = |status: DesktopUpdateStatus| -> Vec<(String, String, bool)> {
            TrayView::new(true, None, &status, Vec::new())
                .menu()
                .into_iter()
                .filter_map(|item| match item {
                    rune::TrayItem::Action {
                        id, label, enabled, ..
                    } if id.contains("update") => Some((id, label, enabled)),
                    _ => None,
                })
                .collect()
        };
        let line = |label: &str| ("update-status".to_owned(), label.to_owned(), false);
        let check = (
            "check-for-updates".to_owned(),
            "Check for updates".to_owned(),
            true,
        );
        assert_eq!(
            shown(DesktopUpdateStatus::Current),
            [line("Enbate7 is up to date"), check.clone()]
        );
        assert_eq!(
            shown(DesktopUpdateStatus::Failed),
            [line("Couldn't check for updates"), check]
        );
        // One already running can't be asked for again.
        assert_eq!(
            shown(DesktopUpdateStatus::Checking),
            [line("Checking for updates…")]
        );
        assert_eq!(shown(DesktopUpdateStatus::Available).len(), 1);
        assert!(shown(DesktopUpdateStatus::Unavailable).is_empty());
        assert_eq!(
            TrayCommand::from_id("check-for-updates"),
            Some(TrayCommand::CheckForUpdates)
        );
    }
}
