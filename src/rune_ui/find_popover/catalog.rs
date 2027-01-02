//! The window's navigation registry. Entries contain public UI copy and a
//! stable row key, never a field's current value, action, or user text.
//! `scripts/check find_popover` fails when a settings row the window draws
//! has no entry here, or when its entry's title or section drifts.
use super::*;
use crate::app_settings::RecordingAudioBehavior;
use crate::labs::Feature;

/// A feature that is off: its rows still show up, say so, and lead to its
/// setup screen, onto the row there when the setup screen has one.
#[derive(Clone, Copy)]
struct Off {
    note: &'static str,
    turn_on: &'static str,
    setup_row: fn(&str) -> Option<&'static str>,
}

#[derive(Default)]
struct Catalog {
    all: Vec<Entry>,
    off: Option<Off>,
}

impl Catalog {
    fn add(
        &mut self,
        pane: Pane,
        key: &'static str,
        section: Option<&'static str>,
        title: Words,
    ) -> &mut Entry {
        let (key, off) = match self.off {
            Some(off) => ((off.setup_row)(key).unwrap_or(off.turn_on), Some(off.note)),
            None => (key, None),
        };
        self.all.push(Entry {
            link: Link::Setting(pane, key),
            title: title.shown,
            english: title.english,
            keywords: "",
            about: Cow::Borrowed(""),
            section,
            off,
        });
        self.all.last_mut().expect("an entry was just added")
    }

    fn pane(&mut self, pane: Pane, keywords: &'static str) {
        self.all.push(Entry {
            link: Link::Pane(pane),
            title: pane.title(),
            english: pane.english(),
            keywords,
            about: Cow::Borrowed(""),
            section: None,
            off: None,
        });
    }
}

/// A title that is already translated, with no English source to add.
fn shown(title: &'static str) -> Words {
    Words {
        shown: title,
        english: "",
    }
}

pub(super) fn entries(ui: &Ui) -> Vec<Entry> {
    let mut c = Catalog::default();
    general(ui, &mut c);
    output(ui, &mut c);
    modes(ui, &mut c);
    #[cfg(hex_capture)]
    annotate(ui, &mut c);
    for pane in labs::main_panes(ui) {
        c.pane(
            pane,
            match pane {
                Pane::General => "settings preferences",
                Pane::Output => "processing cleanup rewrite format",
                Pane::History => "dictations transcripts past previous",
                Pane::Modes => "apps prompts",
                #[cfg(hex_capture)]
                Pane::Annotate => "annotate scrawl draw narrate screen",
                _ => "",
            },
        );
    }
    // Labs › New settings window: General's rows by the lab's names and
    // groups, so a result reads as the row it lands on. The old title stays
    // as the English words it's found by.
    if general::rows_v2(ui) {
        for entry in &mut c.all {
            let Link::Setting(Pane::General, key) = entry.link else {
                continue;
            };
            if entry.off.is_some() {
                continue;
            }
            if let Some((key, title, about)) = general::search_copy(ui, key, entry.title) {
                entry.link = Link::Setting(Pane::General, key);
                entry.title = title.unwrap_or(entry.title);
                if let Some(about) = about {
                    entry.about = about.into();
                }
            }
            if let Link::Setting(_, key) = entry.link {
                entry.section = Some(general::search_group(key));
            }
        }
    }
    if !ui.pared_down {
        c.all.extend(labs::search_entries(ui).map(Entry::from));
    }
    c.all
}

/// Match the live keycaps only in sidebar search. Keep bindings out of the
/// popover's cached index and preserve the pane's task order.
pub(super) fn shortcut_hits(ui: &Ui, query: &str) -> Vec<Entry> {
    if query.trim().is_empty() {
        return Vec::new();
    }
    let mut c = Catalog::default();
    for entry in shortcuts::entries(ui) {
        if shortcuts::matches(&entry, query) {
            c.add(
                Pane::Shortcuts,
                entry.id,
                Some(tr(entry.group)),
                tr_both(entry.action),
            );
        }
    }
    c.all
}

fn general(ui: &Ui, c: &mut Catalog) {
    let caps = ui.platform.caps;
    let g = Pane::General;
    if let Some(warnings) = platform_settings::permission_rows(ui) {
        for (key, name) in warnings {
            c.add(g, key, Some(tr("Permissions needed")), shown(name))
                .keywords("permission access allow privacy grant");
        }
    }
    if !ui.records_shortcuts() {
        let commands = Some(tr("Desktop shortcuts"));
        c.add(g, "hold", commands, tr_both("Hold to dictate"))
            .keywords("shortcut hotkey keybind command start stop");
        c.add(g, "toggle", commands, tr_both("Toggle dictation"))
            .keywords("shortcut hotkey keybind command");
        c.add(g, "paste-last", commands, tr_both("Paste last dictation"))
            .keywords("shortcut hotkey keybind command repaste again");
        c.add(
            g,
            "raw-dictation",
            commands,
            tr_both("Dictate without processing"),
        )
        .keywords("shortcut hotkey keybind command raw plain");
        if Feature::ModelSwitchShortcut.on(&ui.settings) {
            c.add(
                g,
                "model-switch-command",
                commands,
                tr_both("Model switch shortcut"),
            )
            .keywords("shortcut hotkey keybind command speech model swap");
            c.add(g, "model-switch-other", None, tr_both("Other model"))
                .about(tr("The model and language the shortcut switches to"))
                .keywords("other model language switch swap");
        }
        #[cfg(hex_capture)]
        if ui.platform.scrawl.is_some() && ui.settings.capture.enabled {
            c.add(g, "annotate", commands, tr_both("Annotate"))
                .keywords("annotate shortcut hotkey keybind command capture screen");
        }
    }
    if ui.records_shortcuts() {
        c.add(g, "dictation-shortcut", None, tr_both("Dictation shortcut"))
            .about(tr("The keys you press to dictate"))
            .keywords("hotkey keybind keys record trigger");
        if platform_settings::picked_side(ui, ShortcutTarget::Dictation).is_some() {
            c.add(g, "dictation-side", None, tr_both("Shortcut side"))
                .keywords("left right modifier hotkey");
        }
        c.add(g, "shortcut-mode", None, tr_both("Shortcut mode"))
            .about(tr("How the dictation shortcut starts and stops recording"))
            .keywords("hold toggle double tap push to talk hotkey");
        if ui.settings.shortcut_mode == crate::dictation::ShortcutMode::Toggle
            || ui.settings.cancel_in_any_mode()
        {
            c.add(g, "cancel-shortcut", None, tr_both("Cancel"))
                .about(tr("Discards the recording"))
                .keywords("escape abort discard stop shortcut hotkey");
        }
        if Feature::SecondDictationShortcut.on(&ui.settings) {
            c.add(
                g,
                "second-dictation-shortcut",
                None,
                tr_both("Second dictation shortcut"),
            )
            .about(tr("Dictates like the shortcut above"))
            .keywords("hotkey keybind another extra");
        }
        if Feature::ModelSwitchShortcut.on(&ui.settings) {
            c.add(
                g,
                "model-switch-shortcut",
                None,
                tr_both("Model switch shortcut"),
            )
            .about(tr("Swaps dictation to the other model, and back"))
            .keywords("hotkey keybind speech model swap");
            c.add(g, "model-switch-other", None, tr_both("Other model"))
                .about(tr("The model and language the shortcut switches to"))
                .keywords("other model language switch swap");
        }
        #[cfg(any(target_os = "windows", target_os = "linux"))]
        if Feature::TerminalPasteShortcut.on(&ui.settings) {
            c.add(
                g,
                "terminal-paste-shortcut",
                None,
                tr_both("Terminal paste shortcut"),
            )
            .keywords("hotkey keybind ctrl shift v console");
        }
        // Linux lists Annotate's shortcut beside dictation's.
        #[cfg(all(target_os = "linux", hex_capture))]
        if ui.platform.scrawl.is_some() && ui.settings.capture.enabled {
            c.add(g, "annotate-shortcut", None, tr_both("Annotate"))
                .keywords("annotate shortcut hotkey keybind capture screen f9");
        }
        let pasting = Some(tr("Pasting"));
        c.add(g, "paste-last", pasting, tr_both("Paste last dictation"))
            .about(tr("Shortcut to paste your last dictation again"))
            .keywords("repaste again previous hotkey keybind");
        c.add(
            Pane::Output,
            "raw-dictation",
            Some(tr("Without processing")),
            tr_both("Dictate without processing"),
        )
        .about(tr("Pastes your words as Enbate7 heard them"))
        .keywords("raw plain verbatim hotkey keybind skip");
    }
    c.add(g, "transcription-language", None, tr_both("Language"))
        .keywords("spoken dictation transcription locale auto detect");
    if general::chinese::shown(ui) {
        c.add(g, "chinese-script", None, tr_both("Chinese script"))
            .about(tr(
                "Simplified or Traditional characters for Chinese dictation",
            ))
            .keywords("mandarin simplified traditional characters hanzi");
    }
    if general::dialect::shown(ui) {
        c.add(g, "arabic-dialect", None, tr_both("Dialect"))
            .about(tr("The Arabic dialect TinyASR Arabic listens for"))
            .keywords("arabic egyptian levantine gulf accent tinyasr");
    }
    if general::my_languages::shown(ui) {
        c.add(g, "auto-languages", None, tr_both("Your languages"))
            .about(tr("Auto only picks from these"))
            .keywords("auto detect spoken languages limit");
    }
    c.add(g, "transcription", None, tr_both("Speech model"))
        .keywords("model whisper parakeet transcription engine download");
    let audio = Some(tr("Audio"));
    c.add(g, "microphone", audio, tr_both("Microphone"))
        .keywords("mic input device audio source headset");
    c.add(
        g,
        "microphone-mode",
        audio,
        tr_both("Turn off the mic when not dictating"),
    )
    .keywords("mic release idle privacy orange dot keep open");
    c.add(
        g,
        "avoid-bluetooth-microphone",
        audio,
        if caps.os == platform::Os::Macos {
            tr_both("Use the Mac's microphone instead of Bluetooth")
        } else {
            tr_both("Use another microphone instead of Bluetooth")
        },
    )
    .about(tr(
        "Keeps AirPods and other headsets out of call-quality audio",
    ))
    .keywords("mic airpods headset bluetooth quality");
    c.add(g, "while-dictating", audio, tr_both("While dictating"))
        .keywords("pause media music mute duck lower volume audio playback");
    if ui.settings.recording_audio_behavior == RecordingAudioBehavior::Duck {
        c.add(g, "recording-duck-volume", audio, tr_both("Lower to"))
            .about(tr("Percent of the current output volume"))
            .keywords("duck volume quieter music");
    }
    if caps.os == platform::Os::Macos && ui.settings.pause_browser_media {
        c.add(
            g,
            "pause-browser-audio",
            audio,
            tr_both("Screen & System Audio Recording"),
        )
        .about(tr("Lets Enbate7 hear whether a tab is playing"))
        .keywords("permission browser tab pause media system audio");
    }
    let dictation = Some(tr("Dictation"));
    if ui.history.words {
        c.add(
            Pane::History,
            "history-tab-words",
            None,
            english_only("Saved words"),
        )
        .about("Words you fixed in your dictations")
        .keywords("vocabulary names spelling dictionary fix note misheard");
    } else {
        c.add(g, "vocabulary", dictation, tr_both("Vocabulary"))
            .keywords("words names spelling dictionary custom terms replacements");
    }
    if caps.keyboard_model_switching && ui.settings.keyboard_model_switching.enabled {
        c.add(
            g,
            "input-sources",
            dictation,
            tr_both("Switch model with keyboard language"),
        )
        .keywords("input source keyboard layout language model");
    }
    if caps.screen_vocabulary {
        c.add(
            g,
            "screen-vocabulary",
            dictation,
            tr_both("Words on screen"),
        )
        .about(tr(
            "Names in the window you're dictating into help Enbate7 spell them. Never saved",
        ))
        .keywords("context names spelling window screen vocabulary");
    }
    if caps.learn_from_corrections {
        c.add(g, "learn-from-corrections", dictation, tr_both("Learn from corrections"))
            .about(tr("When you fix a name in text Enbate7 just pasted, Enbate7 adds the corrected spelling to Vocabulary"))
            .keywords("fix spelling vocabulary auto learn");
    }
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    if caps.os != platform::Os::Macos {
        c.add(g, "speech-engine", dictation, tr_both("Speech engine"))
            .keywords("gpu cpu vulkan cuda acceleration backend");
    }
    c.add(g, "indicator", dictation, tr_both("Recording indicator"))
        .about(tr("Dictation HUD"))
        .keywords("hud overlay pill waveform position bottom top");
    if caps.terminal_paste {
        c.add(
            g,
            "terminal-paste",
            Some(tr("Pasting")),
            tr_both("Terminal paste"),
        )
        .about(tr("Paste with Ctrl+Shift+V so terminals accept it"))
        .keywords("terminal console ctrl shift v");
    }
    let history = Some(tr("History"));
    c.add(g, "history-retention-row", history, tr_both("Retention"))
        .keywords("history retention keep delete days forever how long dictations");
    if general::shows_keep_audio(ui) {
        c.add(g, "history-keep-audio", history, tr_both("Keep recordings"))
            .about(tr("Lets you transcribe a dictation again"))
            .keywords("keep audio recordings save retranscribe");
    }
    c.add(
        g,
        "history-clear-row",
        history,
        shown(history::clear_labels(ui).0),
    )
    .keywords("clear delete erase remove history dictations wipe");
    let application = Some(tr("Application"));
    if caps.listener_control {
        c.add(
            g,
            "enable-on-launch",
            application,
            tr_both("Start listening when Enbate7 opens"),
        )
        .about(tr("Enable on launch"))
        .keywords("startup launch listen enable");
    }
    if caps.launch_at_login {
        c.add(
            g,
            "launch-at-login",
            application,
            tr_both("Launch at login"),
        )
        .keywords("startup boot open automatically login item");
    }
    if caps.dock_icon {
        c.add(g, "dock-icon", application, tr_both("Show Dock icon"))
            .keywords("dock menu bar app icon hide");
    }
    c.add(g, "sound-set", application, tr_both("Sounds"))
        .about(tr("Preview the tones Enbate7 plays when you dictate."))
        .keywords("sound volume tones beeps audio feedback chime");
    c.add(
        g,
        "interface-language",
        application,
        tr_both("Interface language"),
    )
    .keywords("ui language translation locale display");
}

fn output(ui: &Ui, c: &mut Catalog) {
    let o = Pane::Output;
    if super::super::output::english::shown(ui) {
        c.add(
            o,
            "write-in-english",
            Some("English"),
            english_only("Write in English"),
        )
        .about("Turns what you say into English")
        .keywords("translate translation arabic ai rewrite");
        if ui
            .settings
            .dictation_processing
            .default_mode
            .post_processing
            .enabled
        {
            c.add(
                o,
                "opencode-model",
                Some("English"),
                tr_both("OpenCode model"),
            )
            .keywords(
                "ai model claude code sonnet haiku opus gemma local offline provider translate",
            );
        }
        if super::super::output::english::on_this_computer(ui) {
            c.add(
                o,
                "local-model",
                Some("English"),
                english_only(super::super::output::english::download_title(
                    &ui.models.local,
                )),
            )
            .keywords("gemma local offline download delete memory translate");
        }
        if super::super::output::english::backup_shown(ui) {
            c.add(
                o,
                "claude-backup",
                Some("English"),
                english_only("Use Claude if it fails"),
            )
            .keywords("backup fallback provider fails translate");
        }
    }
    c.add(
        o,
        "clean-up-what-i-say",
        Some(tr("Cleanup")),
        tr_both("Clean up what I say"),
    )
    .about(tr(
        "Removes ums and repeats, and writes numbers, emails, and links as text",
    ))
    .keywords("filler words ums cleanup format numbers emails");
    if ui.pared_down && ui.records_shortcuts() {
        c.add(
            o,
            "raw-dictation",
            Some(tr("Without processing")),
            tr_both("Dictate without processing"),
        )
        .about("Pastes your words as you said them, not in English")
        .keywords("raw as spoken arabic no translation shortcut hotkey");
        if ui.settings.raw_dictation_hotkey.is_some() {
            c.add(
                o,
                "raw-dictation-shortcut",
                Some(tr("Without processing")),
                english_only("Shortcut"),
            )
            .about("Dictate without processing")
            .keywords("raw as spoken arabic keys hotkey");
        }
    }
    if general::chinese::shown(ui) {
        c.add(
            o,
            "cjk-spacing",
            None,
            tr_both("Space between Chinese and English"),
        )
        .about(tr(
            "Adds a space between Chinese characters and English words or numbers",
        ))
        .keywords("cjk spacing chinese english mixed");
    }
    if ui.settings.labs.dictation_style {
        c.add(
            o,
            "dictation-style-row",
            Some(tr("Dictation style")),
            tr_both("Style"),
        )
        .about(tr("After the rewrite"))
        .keywords("dictation style tone casual formal rewrite");
    }
    #[cfg(target_os = "linux")]
    if ui.settings.labs.typed_text {
        c.add(
            o,
            "typed-text",
            Some(tr("Typed text")),
            tr_both("Transform typed text"),
        )
        .about(tr("Replaces what you typed where it is"))
        .keywords("typed text transform shortcut hotkey keybind rewrite selection");
    }
}

/// Dev's Modes pane (Labs › Modes editor): its settings rows.
fn modes(ui: &Ui, c: &mut Catalog) {
    if !Pane::Modes.shown(ui) {
        return;
    }
    let m = Pane::Modes;
    c.add(m, "global", None, tr_both("Global"))
        .about(tr("Used unless a more specific mode matches."))
        .keywords("modes global default fallback app application");
    c.add(
        m,
        "processing-enabled",
        Some(tr("Processing")),
        tr_both("Rewrite with OpenCode"),
    )
    .about(tr("Sends the transcript to your OpenCode model"))
    .keywords("modes processing rewrite opencode post processing");
}

/// Annotate's settings, or its setup screen's while Annotate is off.
#[cfg(hex_capture)]
fn annotate(ui: &Ui, c: &mut Catalog) {
    if !Pane::Annotate.shown(ui) {
        return;
    }
    let a = Pane::Annotate;
    let on = ui.settings.capture.enabled;
    let setup = crate::rune_ui::capture::annotate_setup_shown(ui);
    c.off = setup.then(|| Off {
        note: tr("Annotate is off"),
        turn_on: "capture-turn-on",
        setup_row: |key| (key == "capture-shortcut").then_some("capture-shortcut"),
    });

    #[cfg(target_os = "macos")]
    if on
        && ui
            .platform
            .scrawl
            .as_ref()
            .is_some_and(|view| view.screen_needs_restart || !view.screen_recording)
    {
        c.add(a, "screen-recording", None, tr_both("Screen Recording"))
            .keywords("permission screen capture privacy allow");
    }
    c.add(a, "capture-enabled", None, tr_both("Annotate"))
        .about(tr("Record your screen, draw on it, and talk over it"))
        .keywords("turn on enable annotate screen recording draw capture");
    if ui.records_shortcuts() {
        c.add(a, "capture-shortcut", None, tr_both("Shortcut"))
            .about(tr("Hold while recording to draw"))
            .keywords("annotate hotkey keybind capture");
    } else if on {
        c.add(a, "capture-command", None, tr_both("Annotate"))
            .about(tr("Start and stop an annotation"))
            .keywords("annotate shortcut hotkey keybind command desktop");
    }
    if on || setup {
        let annotations = Some(tr("Annotations"));
        c.add(a, "capture-retention", annotations, tr_both("Keep"))
            .about(tr("Retention"))
            .keywords("retention delete days trash how long annotations");
        c.add(a, "capture-folder", annotations, tr_both("Folder"))
            .keywords("folder directory location save annotations");
        #[cfg(target_os = "macos")]
        {
            c.add(
                a,
                "capture-transcriber",
                annotations,
                tr_both("Transcriber"),
            )
            .about(tr("Dictation model"))
            .keywords("speech model apple transcription");
            c.add(
                a,
                "capture-show-in-recordings",
                annotations,
                tr_both("Show Enbate7 in screen recordings"),
            )
            .about(tr("Include the capsule, ink, and HUD"))
            .keywords("screen recording capsule ink hud visible");
        }
    }
    c.off = None;
}

#[cfg(all(test, target_os = "macos", hex_capture))]
#[test]
fn annotate_search_tracks_visible_controls() {
    let mut ui = crate::rune_ui::mac_fixture();
    ui.platform.scrawl = Some(crate::rune_ui::platform::ScrawlView::preview());
    ui.settings.capture.enabled = false;
    let has = |ui: &Ui, pane: Pane, key: &'static str| {
        entries(ui)
            .iter()
            .any(|entry| entry.link == Link::Setting(pane, key))
    };
    assert!(has(&ui, Pane::Annotate, "capture-turn-on"));
    assert!(has(&ui, Pane::Annotate, "capture-shortcut"));
    let annotate_shortcut = entries(&ui)
        .into_iter()
        .find(|entry| entry.link == Link::Setting(Pane::Annotate, "capture-shortcut"))
        .expect("annotate shortcut");
    assert_eq!(annotate_shortcut.title, tr("Shortcut"));

    ui.settings.capture.enabled = true;
    assert!(has(&ui, Pane::Annotate, "capture-show-in-recordings"));
}
