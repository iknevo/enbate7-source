//! Fixtures for snapshots and tests: the named starting states `--scene`
//! opens.

use super::*;

mod base_fixtures;
#[cfg(hex_live_knobs)]
mod knobs_preview;
mod lab_fixtures;
mod refined_nav;
use self::base_fixtures::enbate7_update;
pub(super) use self::base_fixtures::{fixture, mac_fixture, portal_fixture};
use find_popover::sidebar::scene as sidebar_search;
use lab_fixtures::{auto_languages, labs_with_some_on};
use lab_fixtures::{settings_current, settings_ready, settings_window};
use onboarding_kit::scenes::{FirstRun, first_run, mac_first_run, model_choice};

/// A named starting state for `--scene`.
pub(super) type Scene = (&'static str, fn(&mut Ui));

pub(super) const SCENES: &[Scene] = &[
    // The running service's real state, for headless snapshots and scripts
    // (`--snap`): waits for its first snapshot instead of drawing
    // "Connecting…" at virtual time zero.
    ("live", |ui| {
        // Reads the saved settings and the running Enbate7; writes neither.
        let settings = AppSettings::read().unwrap_or_default();
        crate::desktop::i18n::apply(settings.ui_language.as_deref());
        *ui = Ui::with(settings, Service::Fixture(Vec::new()));
        let mut backend = Backend::connect(Default::default(), Arc::new(|| {}));
        let deadline = Instant::now() + Duration::from_secs(5);
        while backend.state().is_none() && backend.error().is_none() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(25));
            backend.refresh();
        }
        ui.service = Service::Live(Box::new(backend));
        poll(ui, 0.0, &mut Tx::default());
    }),
    ("portal", |ui| *ui = portal_fixture()),
    ("portal-mouse", |ui| {
        *ui = portal_fixture();
        ui.settings.dictation_hotkey = HotkeyBinding {
            modifiers: Default::default(),
            key: crate::app_settings::HotkeyKey::mouse(3),
        };
        if let Some(view) = &mut ui.view {
            view.listener.shortcuts =
                DesktopShortcuts::Portal(vec![crate::desktop::host::DesktopGrantedShortcut {
                    name: "Dictation".into(),
                    trigger: None,
                    unconfirmed: false,
                }]);
        }
    }),
    ("commands", |ui| *ui = fixture(DesktopShortcuts::Commands)),
    ("disabled", |ui| {
        *ui = portal_fixture();
        if let Some(view) = &mut ui.view {
            view.listener.running = false;
            view.listener.status = crate::desktop::host::ListenerStatus::Disabled;
        }
    }),
    ("capturing", |ui| {
        *ui = portal_fixture();
        ui.capture = Capture::Listening {
            target: ShortcutTarget::Dictation,
            message: None,
            held: Default::default(),
        };
    }),
    ("chinese", |ui| {
        *ui = portal_fixture();
        ui.settings.ui_language = Some("zh".into());
        crate::desktop::i18n::apply(Some("zh"));
    }),
    ("chinese-dictation", |ui| {
        *ui = portal_fixture();
        ui.settings.transcription = crate::transcription::models::TranscriptionSelection {
            model: TranscriptionModelId::Qwen3Asr06B,
            language: "zh".into(),
        };
        ui.picker.installed = Some(vec![TranscriptionModelId::Qwen3Asr06B]);
    }),
    // TinyASR Arabic chosen: General has its Dialect row under Language.
    ("arabic-dialect", |ui| {
        *ui = portal_fixture();
        ui.settings.transcription = crate::transcription::models::TranscriptionSelection {
            model: TranscriptionModelId::TinyAsrArabic,
            language: "ar".into(),
        };
        ui.picker.installed = Some(vec![TranscriptionModelId::TinyAsrArabic]);
    }),
    // Labs › Only my languages: Whisper on Auto picks between English and
    // Spanish; the menu offers the rest of its languages.
    ("auto-languages", |ui| {
        auto_languages(ui, TranscriptionModelId::WhisperLargeV3Turbo)
    }),
    ("auto-languages-menu", |ui| {
        auto_languages(ui, TranscriptionModelId::WhisperLargeV3Turbo);
        ui.open = Some(Menu::Pick("auto-languages"));
    }),
    // Parakeet v3 takes no language, so the row says it blocks other alphabets.
    ("auto-languages-script", |ui| {
        auto_languages(ui, TranscriptionModelId::ParakeetV3)
    }),
    ("menus", |ui| {
        *ui = portal_fixture();
        ui.open = Some(Menu::Microphone);
        ui.microphones = Ok(crate::audio::InputDevices {
            names: vec!["Built-in Audio Analog Stereo".into(), "Shure MV7".into()],
            system_default: Some("Shure MV7".into()),
            default_is_hex_microphone: false,
            ..Default::default()
        });
    }),
    ("history", |ui| {
        *ui = portal_fixture();
        ui.history = history::HistoryPane::fixture();
        ui.pane = Pane::History;
    }),
    // Enbate7: words that can be fixed, the sheet that fixes one, and the
    // words saved so far.
    ("history-words", |ui| {
        *ui = portal_fixture();
        ui.history = history::HistoryPane::fixture();
        ui.pane = Pane::History;
        history::fix::fixture(ui);
    }),
    ("history-fix-word", |ui| {
        *ui = portal_fixture();
        ui.history = history::HistoryPane::fixture();
        ui.pane = Pane::History;
        history::fix::fixture(ui);
        history::fix::open(ui, 2, history::fix::Side::Written, 4);
    }),
    #[cfg(hex_capture)]
    ("history-annotation", |ui| {
        *ui = portal_fixture();
        ui.history = history::HistoryPane::fixture();
        ui.pane = Pane::History;
        history::fix::fixture(ui);
        history::unified::show_annotation(ui, 4);
    }),
    #[cfg(hex_capture)]
    ("history-saved-words", |ui| {
        *ui = portal_fixture();
        ui.history = history::HistoryPane::fixture();
        ui.pane = Pane::History;
        history::fix::fixture(ui);
        history::unified::show_words(ui);
        ui.history.word = ui.vocabulary.saved_words().next().map(|word| word.id);
    }),
    // Labs › Dictation stats: the Stats button with its dialog open, the
    // year heatmap, and the hourly strip.
    ("history-stats", |ui| {
        *ui = portal_fixture();
        ui.history = history::HistoryPane::fixture();
        ui.history.stats = Some(history::HistoryPane::fixture_stats());
        ui.history.usage = Some(history::HistoryPane::fixture_usage());
        ui.open_modal(Modal::HistoryStats);
        ui.settings.labs.history_stats = true;
        crate::labs::apply(&ui.settings.labs);
        ui.pane = Pane::History;
    }),
    // Labs › Stats on History: the dialog's six headline numbers as one
    // compact strip above History's list.
    ("history-stats-strip", |ui| {
        *ui = portal_fixture();
        ui.history = history::HistoryPane::fixture();
        ui.history.stats = Some(history::HistoryPane::fixture_stats());
        ui.history.usage = Some(history::HistoryPane::fixture_usage());
        ui.settings.labs.history_stats = true;
        ui.settings.labs.history_stats_strip = true;
        crate::labs::apply(&ui.settings.labs);
        ui.pane = Pane::History;
    }),
    // Two entries selected, with the card
    // that copies or deletes them.
    ("history-selection", |ui| {
        *ui = portal_fixture();
        ui.history = history::HistoryPane::fixture_selection();
        ui.pane = Pane::History;
    }),
    // Annotate's settings with an annotation in History.
    #[cfg(hex_capture)]
    ("mac-annotate", |ui| {
        *ui = mac_fixture();
        ui.settings.capture.enabled = true;
        ui.platform.scrawl = Some(platform::ScrawlView::preview());
        ui.captures = captures::CapturesPane::fixture();
        ui.pane = Pane::Annotate;
    }),
    ("history-empty", |ui| {
        *ui = portal_fixture();
        ui.history = history::HistoryPane::fixture_empty();
        ui.pane = Pane::History;
    }),
    // Dictations and annotations in one History.
    #[cfg(hex_capture)]
    ("mac-history", |ui| {
        unified_history(ui);
        // The words a deliberate cancel kept: History-only, never pasted.
        ui.history.entries[2].cancelled = true;
    }),
    #[cfg(hex_capture)]
    ("mac-history-filtered", |ui| {
        unified_history(ui);
        ui.history
            .unified
            .set_filter(history::unified::Filter::Annotations);
    }),
    #[cfg(hex_capture)]
    ("mac-history-capture", |ui| {
        unified_history(ui);
        ui.history.selected = None;
        ui.history.selection.clear();
        ui.history.unified.picked = Some(std::path::PathBuf::from(
            "/Users/alex/Library/Application Support/Scrawl/captures/1.scrawl",
        ));
    }),
    // The Paste Last picker a held Paste Last opens, centred over the
    // window as it is over the display: the newest row, a capture, selected
    // with its picture in the preview.
    #[cfg(all(target_os = "macos", hex_capture))]
    ("mac-paste-picker", |ui| {
        *ui = mac_fixture();
        ui.paste_preview = paste_picker::Preview::capture();
    }),
    // A cleaned-up dictation selected: its whole text in the inspector,
    // with what it took and its Cleaned and Raw versions.
    #[cfg(all(target_os = "macos", hex_capture))]
    ("mac-paste-picker-dictation", |ui| {
        *ui = mac_fixture();
        ui.paste_preview = paste_picker::Preview::dictation();
    }),
    // The same dictation on Raw: its transcript before processing.
    #[cfg(all(target_os = "macos", hex_capture))]
    ("mac-paste-picker-raw", |ui| {
        *ui = mac_fixture();
        ui.paste_preview = paste_picker::Preview::raw();
    }),
    // Words typed over the list: only the rows that hold them, counted.
    #[cfg(all(target_os = "macos", hex_capture))]
    ("mac-paste-picker-search", |ui| {
        *ui = mac_fixture();
        ui.paste_preview = paste_picker::Preview::search();
    }),
    // The Cancelled scope: words a cancel kept, and why they never pasted.
    #[cfg(all(target_os = "macos", hex_capture))]
    ("mac-paste-picker-cancelled", |ui| {
        *ui = mac_fixture();
        ui.paste_preview = paste_picker::Preview::cancelled();
    }),
    // Words typed that no row holds: the empty state, and Escape clears.
    #[cfg(all(target_os = "macos", hex_capture))]
    ("mac-paste-picker-empty", |ui| {
        *ui = mac_fixture();
        ui.paste_preview = paste_picker::Preview::empty();
    }),
    #[cfg(hex_capture)]
    ("mac-history-empty", |ui| {
        unified_history(ui);
        ui.history.entries.clear();
        ui.captures.entries.clear();
    }),
    // A search with matches, as the store and the captures' own words
    // answer it.
    #[cfg(hex_capture)]
    ("mac-history-search", |ui| {
        unified_history(ui);
        ui.history.search = rune::TextEdit::new("deploy".to_string());
        ui.history.entries.retain(|e| {
            e.final_text.to_lowercase().contains("deploy")
                || e.application.as_deref() == Some("Slack")
        });
        ui.captures.entries.clear();
    }),
    // A search with nothing to show: the list keeps its field and says so,
    // and no card stays open.
    #[cfg(hex_capture)]
    ("mac-history-search-empty", |ui| {
        unified_history(ui);
        ui.history.search = rune::TextEdit::new("quarterly budget".to_string());
        ui.history.selected = None;
        ui.history.selection.clear();
        ui.history.entries.clear();
        ui.captures.entries.clear();
    }),
    ("output", |ui| {
        *ui = portal_fixture();
        output::fixture(ui);
        ui.pane = Pane::Output;
    }),
    ("output-english", |ui| {
        *ui = portal_fixture();
        output::english::fixture(ui);
    }),
    ("output-spoken", |ui| {
        *ui = mac_fixture();
        output::english::fixture(ui);
        output::spoken::fixture(ui);
    }),
    ("output-english-models", |ui| {
        *ui = portal_fixture();
        output::english::fixture(ui);
        ui.models.open_picker();
    }),
    ("output-english-local", |ui| {
        *ui = portal_fixture();
        output::english::local_fixture(ui, crate::dictation::local_model::Status::Ready);
    }),
    ("output-english-download", |ui| {
        *ui = portal_fixture();
        let part = crate::dictation::local_model::Status::Downloading(0.42);
        output::english::local_fixture(ui, part);
    }),
    ("output-open", |ui| {
        *ui = portal_fixture();
        output::fixture(ui);
        ui.output.expanded = Some(0);
        ui.pane = Pane::Output;
    }),
    ("output-trust", |ui| {
        *ui = portal_fixture();
        output::trust_fixture(ui);
    }),
    ("output-empty", |ui| {
        *ui = portal_fixture();
        ui.pane = Pane::Output;
    }),
    // Labs › Dictation style on: its row sits above Every dictation.
    ("output-style", |ui| {
        *ui = portal_fixture();
        output::fixture(ui);
        ui.settings.labs.dictation_style = true;
        ui.settings.labs.dictation_style_choice = crate::app_settings::DictationStyle::Notes;
        ui.pane = Pane::Output;
    }),
    // Parakeet v3 on Auto doesn't say which language it heard:
    // Clean up what I say's switch shows off and disabled, and a note under
    // its card says why.
    ("output-cleanup-blocked", |ui| {
        *ui = portal_fixture();
        output::fixture(ui);
        ui.settings.transcription.model =
            crate::transcription::models::TranscriptionModelId::ParakeetV3;
        ui.settings.transcription.language = crate::transcription::models::AUTO_LANGUAGE.into();
        ui.pane = Pane::Output;
    }),
    ("modes", |ui| {
        *ui = portal_fixture();
        modes::fixture(ui);
        ui.pane = Pane::Modes;
    }),
    ("modes-global", |ui| {
        *ui = portal_fixture();
        modes::fixture(ui);
        ui.modes.select(modes::Selection::Default);
        ui.pane = Pane::Modes;
    }),
    ("modes-picker", |ui| {
        *ui = portal_fixture();
        modes::fixture(ui);
        ui.modes.application_picker_open = true;
        ui.pane = Pane::Modes;
    }),
    ("modes-transformation-menu", |ui| {
        *ui = portal_fixture();
        modes::fixture(ui);
        ui.open = Some(Menu::Transformations);
        ui.pane = Pane::Modes;
    }),
    ("picker", |ui| {
        *ui = portal_fixture();
        picker::fixture(ui, None);
    }),
    ("picker-downloading", |ui| {
        *ui = portal_fixture();
        picker::fixture(ui, Some(TranscriptionModelId::CohereTranscribe));
    }),
    // Labs › Parakeet Ultra: its card's details, credit, and published
    // benchmarks (lists Ultra only where the saved settings turn it on).
    ("picker-parakeet-ultra", |ui| {
        *ui = portal_fixture();
        picker::parakeet_ultra_fixture(ui);
    }),
    // Every model, with the full list's Add model file….
    ("picker-custom-models", |ui| {
        *ui = portal_fixture();
        picker::all_fixture(ui);
    }),
    // Found on this computer: Parakeet v3's exact file and an untested Whisper.
    ("picker-found", |ui| {
        *ui = portal_fixture();
        ui.found.models = found::fixture();
        picker::all_fixture(ui);
    }),
    // Japanese saved: Japanese models compared, Granite Speech downloading.
    ("picker-japanese", |ui| {
        *ui = portal_fixture();
        picker::japanese_fixture(ui, Some(TranscriptionModelId::GraniteSpeech5));
    }),
    // Every model: the English-only ones fold away and switch the language.
    ("picker-japanese-all", |ui| {
        *ui = portal_fixture();
        picker::japanese_fixture(ui, None);
        (ui.picker.view, ui.picker.others_open) = (picker::View::All, true);
    }),
    // Parakeet chosen over Japanese: Settings names the language change.
    ("language-fallback", |ui| {
        *ui = portal_fixture();
        ui.picker.fallback = Some(picker::LanguageFallback {
            model: TranscriptionModelId::ParakeetUnifiedEnglish,
            from: "ja".into(),
        });
    }),
    // Whisper's languages open below the model.
    ("language-menu", |ui| {
        *ui = portal_fixture();
        ui.settings.transcription.model = TranscriptionModelId::WhisperLargeV3Turbo;
        ui.picker.installed = Some(vec![TranscriptionModelId::WhisperLargeV3Turbo]);
        ui.open = Some(Menu::Pick("transcription-language"));
    }),
    ("shortcut-mode", shortcut_mode::scene_modifier),
    ("shortcut-mode-key", shortcut_mode::scene_key),
    ("shortcut-mode-chord", shortcut_mode::scene_chord),
    ("shortcut-mode-motion", shortcut_mode::scene_motion),
    // The Shortcut row with a modifier-only shortcut, Left Option, beside
    // its side picker (macOS), in each face of the recorder.
    ("shortcut-row", |ui| shortcut_row(ui, Capture::Idle)),
    ("shortcut-row-right", |ui| {
        shortcut_row(ui, Capture::Idle);
        ui.settings.dictation_hotkey.modifiers.option = Some(ModifierSide::Right);
    }),
    // Two sided modifiers have no side picker, so their keycaps name the side.
    ("shortcut-row-sided-chord", |ui| {
        shortcut_row(ui, Capture::Idle);
        ui.settings.dictation_hotkey.modifiers.command = Some(ModifierSide::Right);
    }),
    ("shortcut-row-recording", |ui| {
        shortcut_row(ui, listening(None, HotkeyModifiers::default()));
    }),
    ("shortcut-row-held", |ui| {
        shortcut_row(ui, listening(None, HotkeyModifiers::option_command()));
    }),
    ("shortcut-row-rejected", |ui| {
        let message = crate::desktop::i18n::tr("Add a modifier");
        shortcut_row(ui, listening(Some(message), HotkeyModifiers::default()));
    }),
    ("shortcut-row-saved", |ui| {
        shortcut_row(
            ui,
            Capture::Saved {
                target: ShortcutTarget::Dictation,
                until: None,
            },
        );
    }),
    // The first run on Linux (Windows is the same window): setting up Enbate7
    // with nothing found, the model step with models found here, the demo,
    // waiting for the model, the practice game, and Enbate7 is ready.
    ("onboarding", |ui| {
        first_run(ui, FirstRun::Fresh, Page::Download)
    }),
    ("onboarding-download-failed", |ui| {
        first_run(ui, FirstRun::Failed, Page::Download)
    }),
    // Continue without a model after it, then Settings with no model.
    ("onboarding-no-model", |ui| {
        first_run(ui, FirstRun::Failed, Page::Download);
        onboarding_kit::live::continue_without_model(ui);
    }),
    ("onboarding-model-found", found::listed),
    ("onboarding-model-found-downloading", found::loading),
    ("onboarding-model-found-recommended", found::present),
    ("onboarding-model-found-back", found::chosen),
    // Enbate7's own first run: which of its two models to download, with each
    // selected, and after the download stopped.
    ("onboarding-choice", |ui| model_choice(ui, 0, None)),
    ("onboarding-choice-small", |ui| model_choice(ui, 1, None)),
    ("onboarding-choice-failed", |ui| {
        model_choice(ui, 1, Some(FirstRun::Failed))
    }),
    ("onboarding-demo-speaking", |ui| {
        first_run(ui, FirstRun::Downloading, Page::Speaking)
    }),
    ("onboarding-demo", |ui| {
        first_run(ui, FirstRun::Downloading, Page::Demo)
    }),
    ("onboarding-waiting", |ui| {
        first_run(ui, FirstRun::Downloading, Page::Waiting)
    }),
    // "Watch another one": the first sketch, after its second reply.
    ("onboarding-sketch", |ui| {
        first_run(ui, FirstRun::Downloading, Page::Waiting);
        onboarding_kit::sketch_fixture(ui, 11.0);
    }),
    // GNOME and KDE on Wayland: why the desktop asks before the first paste.
    ("onboarding-paste", |ui| {
        first_run(ui, FirstRun::PasteAccess, Page::Permissions)
    }),
    ("onboarding-try", |ui| {
        first_run(ui, FirstRun::Ready, Page::Try)
    }),
    ("onboarding-ready", |ui| {
        first_run(ui, FirstRun::Ready, Page::Ready)
    }),
    // Windows with its microphone privacy switch off.
    ("windows-onboarding-microphone", |ui| {
        *ui = fixture(DesktopShortcuts::Registered);
        ui.platform = platform::PlatformState::preview(platform::Capabilities::WINDOWS);
        ui.host = platform::PlatformHost::Fixture(Vec::new());
        ui.platform.permissions.microphone =
            crate::desktop::onboarding::PermissionState::NeedsSettings;
        onboarding::fixture(ui, crate::desktop::onboarding::Step::Setup, true);
        onboarding_kit::live::fixture(ui, Page::Permissions);
    }),
    // macOS and Windows surfaces, from preview data (see `platform`).
    ("mac-settings", |ui| *ui = mac_fixture()),
    ("mac-settings-search", |ui| {
        *ui = mac_fixture();
        find_popover::fixture(ui, "microphone");
    }),
    // Labs › New settings window's sidebar search (`find_popover::sidebar::scene`).
    ("mac-sidebar-search-idle", |ui| sidebar_search(ui, "idle")),
    ("mac-sidebar-search", |ui| sidebar_search(ui, "results")),
    ("mac-sidebar-search-letter", |ui| {
        sidebar_search(ui, "letter")
    }),
    ("mac-sidebar-search-empty", |ui| sidebar_search(ui, "empty")),
    ("mac-sidebar-search-picked", |ui| {
        sidebar_search(ui, "picked")
    }),
    ("mac-sidebar-search-german", |ui| {
        sidebar_search(ui, "german")
    }),
    // Labs › New settings window: the same settings grouped by job.
    ("mac-settings-rows", settings_window),
    ("mac-shortcuts", |ui| lab_fixtures::shortcuts(ui, "")),
    ("mac-shortcuts-filtered", |ui| {
        lab_fixtures::shortcuts(ui, "Esc")
    }),
    ("mac-settings-rows-reset", |ui| {
        settings_window(ui);
        ui.settings.shortcut_mode = crate::dictation::ShortcutMode::Toggle;
        ui.settings.cancel_hotkey = HotkeyBinding::paste_last_default();
        ui.settings.paste_last_hotkey = None;
    }),
    // Local Knobs preview: `mac-settings-rows` with Annotate available
    // in the sidebar.
    #[cfg(hex_live_knobs)]
    ("mac-settings-rows-knobs", knobs_preview::scene),
    ("mac-settings-rows-no-icons", |ui| {
        *ui = mac_fixture();
        ui.settings.labs.new_settings_window = true;
        ui.settings.labs.new_settings_window_icons = crate::app_settings::SettingsRowsIcons::None;
        crate::labs::apply(&ui.settings.labs);
    }),
    ("mac-settings-rows-limited-icons", |ui| {
        *ui = mac_fixture();
        ui.settings.labs.new_settings_window = true;
        ui.settings.labs.new_settings_window_icons =
            crate::app_settings::SettingsRowsIcons::Limited;
        crate::labs::apply(&ui.settings.labs);
    }),
    // Paste last dictation changed from its default, then off: Reset brings
    // the default back.
    ("mac-settings-reset", |ui| {
        *ui = mac_fixture();
        let mut changed = HotkeyBinding::paste_last_default();
        changed.modifiers.shift = None;
        changed.modifiers.command = Some(ModifierSide::Either);
        ui.settings.paste_last_hotkey = Some(changed);
    }),
    ("mac-settings-reset-off", |ui| {
        *ui = mac_fixture();
        ui.settings.paste_last_hotkey = None;
    }),
    // Recording Paste last dictation, which ⌫ turns off.
    ("mac-settings-recording-optional", |ui| {
        *ui = mac_fixture();
        ui.capture = Capture::Listening {
            target: ShortcutTarget::PasteLast,
            message: None,
            held: HotkeyModifiers::default(),
        };
    }),
    // The microphone row following a recorded voice (`--video`), and with
    // the microphone released while idle, when no audio arrives.
    ("mac-settings-mic-level", |ui| {
        *ui = mac_fixture();
        // From the checkout's folder: a full path would end up in the program.
        ui.mic_level = general::MicLevel::playing(std::path::Path::new(
            "tests/fixtures/vocabulary/audio/term-opencode-2.wav",
        ));
    }),
    ("mac-settings-mic-released", |ui| {
        *ui = mac_fixture();
        ui.settings.release_microphone_while_idle = true;
        ui.mic_level = general::MicLevel::closed();
    }),
    ("mac-settings-ducking", |ui| {
        *ui = mac_fixture();
        ui.settings.recording_audio_behavior = crate::app_settings::RecordingAudioBehavior::Duck;
    }),
    ("mac-input-source-models", |ui| {
        use crate::app_settings::KeyboardModelChoice;
        *ui = mac_fixture();
        ui.settings.keyboard_model_switching.enabled = true;
        ui.settings.keyboard_model_switching.mappings = [
            (
                "com.apple.keylayout.ABC",
                TranscriptionModelId::ParakeetUnifiedEnglish,
                "en",
            ),
            (
                "com.apple.keylayout.RussianWin",
                TranscriptionModelId::ParakeetV3,
                "ru",
            ),
        ]
        .into_iter()
        .map(|(id, model, language)| {
            (
                id.into(),
                KeyboardModelChoice {
                    model,
                    language: language.into(),
                },
            )
        })
        .collect();
        ui.platform.input_sources = [
            ("com.apple.keylayout.ABC", "ABC", "en"),
            ("com.apple.keylayout.RussianWin", "Russian - PC", "ru"),
            ("com.apple.keylayout.Spanish", "Spanish", "es"),
        ]
        .into_iter()
        .map(
            |(id, name, language)| crate::transcription::keyboard_model_switching::InputSource {
                id: id.into(),
                name: name.into(),
                languages: vec![language.into()],
            },
        )
        .collect();
        ui.picker.installed = Some(vec![
            TranscriptionModelId::ParakeetUnifiedEnglish,
            TranscriptionModelId::ParakeetV3,
        ]);
    }),
    // The sound sets sheet at rest, then Wood's dictation playing with the
    // sounds off.
    ("sound-sets", |ui| {
        *ui = mac_fixture();
        sound_sets::fixture(ui, None);
    }),
    ("sound-sets-playing", |ui| {
        *ui = mac_fixture();
        ui.settings.sound_effects = false;
        sound_sets::fixture(ui, Some(crate::feedback::SoundSet::Wood));
    }),
    ("mac-microphone-missing", |ui| {
        *ui = mac_fixture();
        ui.settings.microphone = Some("Shure MV7".into());
        ui.open = Some(Menu::Microphone);
    }),
    ("mac-microphone-lid-closed", |ui| {
        *ui = mac_fixture();
        if let Ok(devices) = &mut ui.microphones {
            devices.system_default = Some("Studio Display Microphone".into());
            devices.off_with_lid_closed = Some("MacBook Pro Microphone".into());
            devices.default_is_off_with_lid_closed = true;
        }
        ui.open = Some(Menu::Microphone);
    }),
    // System default passes over the Bluetooth default for the built-in mic.
    ("mac-microphone-bluetooth", |ui| {
        *ui = mac_fixture();
        if let Ok(devices) = &mut ui.microphones {
            devices.system_default = Some("MacBook Pro Microphone".into());
            devices.bluetooth_default_passed_over = Some("Alex Pods".into());
        }
    }),
    ("mac-settings-vocabulary", |ui| {
        *ui = mac_fixture();
        vocabulary::fixture(ui, true);
    }),
    ("mac-settings-vocabulary-empty", |ui| {
        *ui = mac_fixture();
        vocabulary::fixture(ui, false);
    }),
    // Cohere ignores the list: the row and the sheet say so.
    ("vocabulary-unused", |ui| {
        *ui = portal_fixture();
        ui.settings.transcription.model = TranscriptionModelId::CohereTranscribe;
        ui.picker.installed = Some(vec![TranscriptionModelId::CohereTranscribe]);
        vocabulary::fixture(ui, true);
    }),
    // Whisper reads only the terms that fit its prompt: the sheet says how many.
    ("vocabulary-budget", |ui| {
        *ui = portal_fixture();
        ui.settings.transcription.model = TranscriptionModelId::WhisperLargeV3Turbo;
        ui.picker.installed = Some(vec![TranscriptionModelId::WhisperLargeV3Turbo]);
        vocabulary::fixture(ui, true);
        let entries: Vec<_> = (1..=52)
            .map(|n| crate::dictation::vocabulary::VocabularyEntry {
                term: format!("Project codename {n}"),
                sounds_like: Vec::new(),
                note: String::new(),
            })
            .collect();
        ui.settings.vocabulary = entries;
        ui.vocabulary.reload(&ui.settings.vocabulary);
    }),
    ("mac-settings-recording", |ui| {
        *ui = mac_fixture();
        let held = crate::app_settings::HotkeyModifiers {
            option: Some(crate::app_settings::ModifierSide::Either),
            command: Some(crate::app_settings::ModifierSide::Either),
            ..Default::default()
        };
        ui.capture = Capture::Listening {
            target: ShortcutTarget::Dictation,
            message: None,
            held,
        };
    }),
    ("mac-settings-permissions", |ui| {
        platform_settings::mac_permissions_fixture(ui, false)
    }),
    ("mac-settings-permissions-stale", |ui| {
        platform_settings::mac_permissions_fixture(ui, true)
    }),
    ("mac-settings-pause-browser", |ui| {
        *ui = mac_fixture();
        ui.settings.recording_audio_behavior =
            crate::app_settings::RecordingAudioBehavior::PauseMedia;
        ui.settings.pause_browser_media = true;
        ui.platform.system_audio = false;
    }),
    ("mac-settings-advanced", |ui| {
        *ui = mac_fixture();
    }),
    // Pin both parts of an actual local build, independent of the render host.
    ("mac-local-build", |ui| {
        *ui = mac_fixture();
        ui.build_preview = Some(BuildKind::Local {
            version: "3.4.0",
            commit: Some("fc837db2a56858eeef61411c97737d2435e60a88"),
        });
        if let Some(view) = &mut ui.view {
            view.update_status = DesktopUpdateStatus::SourceBuild;
        }
    }),
    ("mac-test-build", |ui| {
        *ui = mac_fixture();
        ui.build_preview = Some(BuildKind::Test);
    }),
    ("mac-update-ready", |ui| {
        *ui = staged_update();
    }),
    // A released Enbate7 with an update ready and what it changes.
    ("enbate7-update-notes", enbate7_update),
    ("mac-update-checking", |ui| {
        *ui = mac_fixture();
        if let Some(view) = &mut ui.view {
            view.update_status = DesktopUpdateStatus::Checking;
        }
    }),
    // A check the person asked for, while it runs and once it answers.
    ("mac-update-asked", |ui| {
        *ui = mac_fixture();
        ui.update_asked = true;
        if let Some(view) = &mut ui.view {
            view.update_status = DesktopUpdateStatus::Checking;
        }
    }),
    ("mac-update-current", |ui| {
        *ui = mac_fixture();
        ui.update_asked = true;
    }),
    // Labs › New settings window's sidebar footer: idle, after a check the
    // person asked for, and with an update staged.
    ("mac-settings-rows-update-idle", settings_window),
    ("mac-settings-rows-update-current", settings_current),
    ("mac-settings-rows-update-ready", settings_ready),
    ("mac-update-downloading", |ui| {
        *ui = mac_fixture();
        if let Some(view) = &mut ui.view {
            view.update_status = DesktopUpdateStatus::Downloading;
        }
    }),
    ("windows-settings", |ui| {
        *ui = fixture(DesktopShortcuts::Registered);
        ui.platform = platform::PlatformState::preview(platform::Capabilities::WINDOWS);
        ui.host = platform::PlatformHost::Fixture(Vec::new());
        ui.settings.paste_with_shift = false;
    }),
    #[cfg(hex_capture)]
    ("mac-scrawl-off", |ui| scrawl_fixture(ui, false, |_| {})),
    #[cfg(hex_capture)]
    ("mac-scrawl", |ui| scrawl_fixture(ui, true, |_| {})),
    #[cfg(hex_capture)]
    ("mac-scrawl-open", |ui| {
        scrawl_fixture(ui, true, |_| {});
        ui.capture_folds.how_it_works = true;
    }),
    #[cfg(hex_capture)]
    ("mac-scrawl-running", |ui| {
        scrawl_fixture(ui, true, |view| view.scrawl_running = true)
    }),
    #[cfg(hex_capture)]
    ("mac-scrawl-permission", |ui| {
        scrawl_fixture(ui, true, |view| view.screen_recording = false)
    }),
    #[cfg(hex_capture)]
    ("mac-scrawl-restart", |ui| {
        scrawl_fixture(ui, true, |view| {
            view.screen_recording = false;
            view.screen_needs_restart = true;
        })
    }),
    ("mac-labs", labs_with_some_on),
    ("mac-labs-refined", refined_nav::labs),
    ("mac-labs-refined-enabled", refined_nav::labs_enabled),
    // Where hex://labs/live-text lands: its group's chip.
    ("mac-labs-link", |ui| {
        *ui = mac_fixture();
        ui.labs_open = true;
        ui.lab_store.group = Some(crate::labs::Feature::LiveText.group());
    }),
    ("mac-labs-on", |ui| {
        labs_with_some_on(ui);
        ui.lab_store.tab = labs::Tab::On;
    }),
    ("mac-labs-category", |ui| {
        labs_with_some_on(ui);
        ui.lab_store.group = Some(crate::labs::Group::Shortcuts);
    }),
    ("mac-labs-search", |ui| {
        labs_with_some_on(ui);
        ui.lab_store.search = rune::TextEdit::new("paste".to_string());
    }),
    // A lab's own settings on its card while it's on.
    ("mac-labs-settings", |ui| {
        labs_with_some_on(ui);
        ui.settings.labs.unload_idle = true;
        ui.lab_store.group = Some(crate::labs::Feature::UnloadIdle.group());
    }),
    ("mac-translate-missing", |ui| {
        *ui = mac_fixture();
        ui.translation_preview = Some(crate::translate::ResultView {
            source: "English".into(),
            target: "Japanese".into(),
            original: "Where is the train station?".into(),
            message: "Download both languages in System Settings → General → Language & Region → Translation Languages.".into(),
            ..Default::default()
        });
    }),
    ("mac-translate-result", |ui| {
        *ui = mac_fixture();
        ui.translation_preview = Some(crate::translate::ResultView {
            source: "English".into(),
            target: "Spanish".into(),
            original: "Where is the train station?".into(),
            translation: "¿Dónde está la estación de tren?".into(),
            ..Default::default()
        });
    }),
    // Labs › Translate's card while on: its shortcut, target language, and
    // spoken translation.
    ("mac-labs-translate", |ui| {
        labs_with_some_on(ui);
        ui.settings.labs.translate = true;
        ui.lab_store.search = rune::TextEdit::new("Translate".to_owned());
    }),
    // Labs › YOLO mode's card while on, limited to two apps.
    ("mac-labs-yolo-mode", |ui| {
        labs_with_some_on(ui);
        ui.settings.labs.yolo_mode = true;
        ui.settings.labs.yolo_mode_apps = vec!["Messages".into(), "Slack".into()];
        crate::labs::apply(&ui.settings.labs);
        ui.lab_store.search = rune::TextEdit::new("YOLO".to_owned());
    }),
    // The same card with its Only in picker open over the cards below.
    ("mac-labs-yolo-mode-picker", |ui| {
        labs_with_some_on(ui);
        ui.settings.labs.yolo_mode = true;
        ui.settings.labs.yolo_mode_apps = vec!["Slack".into()];
        crate::labs::apply(&ui.settings.labs);
        ui.lab_store.group = Some(crate::labs::Feature::YoloMode.group());
        modes::fixture_catalog(ui);
        ui.modes.picker_target = modes::PickerTarget::YoloMode;
        ui.modes.application_picker_open = true;
    }),
    // Labs › Transcribe dropped audio: a file Enbate7 reads held over the window,
    // and one file at 42% with two behind it.
    ("drop-hover", |ui| {
        *ui = portal_fixture();
        ui.settings.labs.drop_transcribe = true;
        crate::labs::apply(&ui.settings.labs);
        ui.drop =
            drop_transcribe::DropTranscribe::fixture_dragging(drop_transcribe::Drag::Accepted);
    }),
    ("drop-running", |ui| {
        *ui = portal_fixture();
        ui.settings.labs.drop_transcribe = true;
        crate::labs::apply(&ui.settings.labs);
        ui.drop = drop_transcribe::DropTranscribe::fixture_running();
    }),
    // Its own card while on: the button that opens the file dialog, for the
    // desktops that report no file drags.
    ("mac-labs-drop-transcribe", |ui| {
        labs_with_some_on(ui);
        ui.settings.labs.drop_transcribe = true;
        ui.lab_store.group = Some(crate::labs::Feature::DropTranscribe.group());
    }),
    // Labs on Windows and Linux: only their OS's labs, groups holding a
    // lab that's on open.
    ("windows-labs", |ui| {
        *ui = fixture(DesktopShortcuts::Registered);
        ui.platform = platform::PlatformState::preview(platform::Capabilities::WINDOWS);
        ui.host = platform::PlatformHost::Fixture(Vec::new());
        ui.settings.paste_with_shift = true;
        ui.labs_open = true;
    }),
    ("linux-labs", |ui| {
        *ui = portal_fixture();
        ui.platform.caps = platform::Capabilities::LINUX;
        ui.settings.labs.skip_pauses = true;
        ui.settings.labs.typed_text = true;
        ui.labs_open = true;
    }),
    ("mac-production", |ui| {
        *ui = mac_fixture();
    }),
    // Toggle's cancel shortcut under the shortcut mode, on its default
    // (Escape), and on Wayland, where the desktop binds it.
    ("toggle-cancel", |ui| {
        *ui = mac_fixture();
        ui.settings.shortcut_mode = crate::dictation::ShortcutMode::Toggle;
    }),
    ("portal-toggle-cancel", |ui| {
        *ui = portal_fixture();
        ui.settings.shortcut_mode = crate::dictation::ShortcutMode::Toggle;
    }),
    // Labs › Cancel in any mode: Hold shows the cancel row too, on the key
    // the person saved (issue 3399).
    ("hold-cancel", |ui| {
        *ui = mac_fixture();
        ui.settings.cancel_hotkey = HotkeyBinding {
            modifiers: HotkeyModifiers::default(),
            key: Some(HotkeyKey {
                code: 105,
                label: "F13".into(),
            }),
        };
        ui.settings.labs.cancel_any_mode = true;
    }),
    ("mac-settings-sides", |ui| {
        *ui = mac_fixture();
        ui.settings.dictation_hotkey = HotkeyBinding {
            modifiers: HotkeyModifiers {
                option: Some(crate::app_settings::ModifierSide::Left),
                ..HotkeyModifiers::default()
            },
            key: None,
        };
    }),
    // The first run on macOS: setting up Enbate7, each permission state, the
    // practice game, and Enbate7 is ready.
    ("mac-onboarding", |ui| {
        mac_first_run(ui, onboarding::MacStep::Setup, Page::Download)
    }),
    ("mac-onboarding-permissions", |ui| {
        mac_first_run(ui, onboarding::MacStep::Setup, Page::Permissions)
    }),
    ("mac-onboarding-denied", |ui| {
        mac_first_run(ui, onboarding::MacStep::SetupDenied, Page::Permissions)
    }),
    ("mac-onboarding-stale", |ui| {
        mac_first_run(ui, onboarding::MacStep::SetupStale, Page::Permissions)
    }),
    ("mac-onboarding-restart", |ui| {
        mac_first_run(ui, onboarding::MacStep::SetupRestart, Page::Permissions)
    }),
    ("mac-onboarding-waiting", |ui| {
        mac_first_run(ui, onboarding::MacStep::SetupWaiting, Page::Waiting)
    }),
    ("mac-onboarding-sketch", |ui| {
        mac_first_run(ui, onboarding::MacStep::SetupWaiting, Page::Waiting);
        onboarding_kit::sketch_fixture(ui, 11.0);
    }),
    ("mac-onboarding-try", |ui| {
        mac_first_run(ui, onboarding::MacStep::TryIt, Page::Try)
    }),
    ("mac-onboarding-reopen", |ui| {
        mac_first_run(ui, onboarding::MacStep::TryItReopen, Page::Try)
    }),
    ("mac-onboarding-ready", |ui| {
        mac_first_run(ui, onboarding::MacStep::Done, Page::Ready)
    }),
    // After the practice's "Use tap to start".
    ("mac-onboarding-ready-tap", |ui| {
        *ui = mac_fixture();
        ui.settings.shortcut_mode = crate::dictation::ShortcutMode::Toggle;
        onboarding::mac_fixture(ui, onboarding::MacStep::Done);
        onboarding_kit::live::fixture(ui, Page::Ready);
    }),
];

/// The Annotate pane with captures `enabled`, a 3-day video retention, and
/// `adjust` applied to what the host shows.
#[cfg(hex_capture)]
fn scrawl_fixture(ui: &mut Ui, enabled: bool, adjust: fn(&mut platform::ScrawlView)) {
    *ui = mac_fixture();
    ui.settings.capture.enabled = enabled;
    ui.settings.capture.media_days = Some(3);
    let mut view = platform::ScrawlView::preview();
    adjust(&mut view);
    ui.platform.scrawl = Some(view);
    ui.pane = Pane::Annotate;
}

/// The mixed History over fixture dictations and an annotation, as the pane draws it.
#[cfg(hex_capture)]
fn unified_history(ui: &mut Ui) {
    *ui = mac_fixture();
    ui.settings.capture.enabled = true;
    ui.history = history::HistoryPane::fixture();
    ui.history.unified.enabled = true;
    ui.history.reload(ui.settings.labs.history_stats);
    ui.captures = captures::CapturesPane::fixture();
    ui.pane = Pane::History;
}

pub(super) fn staged_update() -> Ui {
    let mut ui = mac_fixture();
    if let Some(view) = &mut ui.view {
        view.update_status = DesktopUpdateStatus::ReadyToRestart;
    }
    ui
}

fn shortcut_row(ui: &mut Ui, capture: Capture) {
    *ui = mac_fixture();
    ui.settings.dictation_hotkey = HotkeyBinding {
        modifiers: HotkeyModifiers {
            option: Some(ModifierSide::Left),
            ..HotkeyModifiers::default()
        },
        key: None,
    };
    ui.capture = capture;
}

fn listening(message: Option<&'static str>, held: HotkeyModifiers) -> Capture {
    Capture::Listening {
        target: ShortcutTarget::Dictation,
        message,
        held,
    }
}
