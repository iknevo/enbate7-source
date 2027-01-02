//! Output › English: Enbate7's switch between writing English and pasting the
//! words as spoken, and the AI model that writes it. Both edit Global, the
//! mode every dictation uses unless an app has its own.

use std::time::{Duration, Instant};

use rune::{El, row};

use super::super::Ui;
use super::super::controls::{
    ButtonKind, Paint, button, described_row, icon_button, setting_row, toggle_row,
};
use super::super::models;
use super::section;
use crate::dictation::local_model::{self, Status};

/// Whether the pane shows it, and so needs the model list.
pub(in crate::rune_ui) fn shown(ui: &Ui) -> bool {
    ui.output.english
}

/// Claude is its own provider's only backup, so it needs no switch.
pub(in crate::rune_ui) fn backup_shown(ui: &Ui) -> bool {
    let rewrite = &ui
        .settings
        .dictation_processing
        .default_mode
        .post_processing;
    let claude = rewrite.model.as_deref().is_some_and(|key| {
        key.split_once('/')
            .is_some_and(|(provider, _)| provider == crate::dictation::claude_code::PROVIDER)
    });
    rewrite.enabled && !claude
}

pub(super) fn english(ui: &Ui, p: Paint, layer: &mut Vec<El>) -> El {
    let rewrite = &ui
        .settings
        .dictation_processing
        .default_mode
        .post_processing;
    let on = rewrite.enabled;
    let mut rows = vec![toggle_row(
        p,
        "write-in-english",
        "Write in English",
        if on {
            if on_this_computer(ui) {
                "Turns what you say into English, on this computer"
            } else {
                "Turns what you say into English. Sends the text to the model below, never the audio"
            }
        } else {
            "Off: pastes your words in the language you said them"
        },
        on,
        flip,
    )];
    if on {
        rows.push(models::model_row(ui, p, layer));
        if on_this_computer(ui) {
            rows.push(download(ui, p));
        } else if ui.models.no_claude() {
            rows.push(setting_row(
                p,
                "no-claude",
                "Claude Code isn't installed",
                Some(if local_model::available() {
                    "Install it and sign in, or choose Gemma above, which needs no account"
                } else {
                    "Install it and sign in, then check again"
                }),
                button(
                    p,
                    "check-for-ai",
                    "Check again",
                    ButtonKind::Secondary,
                    |ui: &mut Ui, _| ui.models.reload(),
                ),
            ));
        }
        if backup_shown(ui) {
            rows.push(toggle_row(
                p,
                "claude-backup",
                "Use Claude if it fails",
                "Sends the text to Claude Sonnet when this model stops or is too slow",
                rewrite.claude_backup,
                |ui: &mut Ui| {
                    ui.update(|settings| {
                        let rewrite =
                            &mut settings.dictation_processing.default_mode.post_processing;
                        rewrite.claude_backup = !rewrite.claude_backup;
                    });
                },
            ));
        }
    }
    section(p, "english", "English", rows)
}

/// Whether the chosen model runs on this computer.
pub(in crate::rune_ui) fn on_this_computer(ui: &Ui) -> bool {
    let rewrite = &ui
        .settings
        .dictation_processing
        .default_mode
        .post_processing;
    local_model::is(rewrite.model.as_deref())
}

/// What its row is called at each stage of the download.
pub(in crate::rune_ui) fn download_title(status: &Status) -> &'static str {
    match status {
        Status::Missing => "Download Gemma 4",
        Status::Downloading(_) => "Downloading Gemma 4",
        Status::Checking => "Checking the download",
        Status::Failed(_) => "The download stopped",
        Status::Ready => "Gemma 4 is on this computer",
        Status::Deleting => "Deleting Gemma 4",
    }
}

/// The chosen model's own files: getting them, how far that is, and removing
/// them again.
fn download(ui: &Ui, p: Paint) -> El {
    let press = |key, label, kind, act: fn()| {
        button(p, key, label, kind, move |ui: &mut Ui, _| {
            if ui.live() {
                act();
                ui.models.local = local_model::status();
            }
        })
    };
    let get = |label| {
        press(
            "local-download",
            label,
            ButtonKind::Primary,
            local_model::download,
        )
    };
    let stop = || {
        press(
            "local-cancel",
            "Cancel",
            ButtonKind::Secondary,
            local_model::cancel,
        )
    };
    let (about, control) = match &ui.models.local {
        Status::Missing => (
            (
                format!(
                    "{}, once. Then it works offline, with no account",
                    local_model::size()
                ),
                p.muted(),
            ),
            get("Download"),
        ),
        Status::Failed(why) => ((why.clone(), p.danger()), get("Try again")),
        Status::Downloading(part) => (
            (
                format!("{}. You can close this window", local_model::size()),
                p.muted(),
            ),
            row()
                .key("local-progress")
                .gap(8.0)
                .center_y()
                .child(
                    rune_kit::Progress::new(Some(*part))
                        .show_value()
                        .build(p.k)
                        .key("bar")
                        .w(120.0),
                )
                .child(stop()),
        ),
        Status::Checking => (("A few seconds".to_owned(), p.muted()), stop()),
        Status::Deleting => (
            ("A few seconds".to_owned(), p.muted()),
            row().key("local-deleting"),
        ),
        Status::Ready => (
            (
                format!(
                    "Uses {} of memory while you dictate, and gives it back 5 minutes later",
                    local_model::MEMORY
                ),
                p.muted(),
            ),
            delete(ui, p),
        ),
    };
    let title = download_title(&ui.models.local);
    described_row(p, "local-model", title, Some(about), control)
}

/// A double click on Delete lands partly on the question that takes its
/// place, so for this long it isn't an answer.
const DOUBLE_CLICK: Duration = Duration::from_millis(500);

/// Asks once more before 4 GB have to be downloaded again, with a × to say no.
fn delete(ui: &Ui, p: Paint) -> El {
    if ui.output.delete_armed.is_none() {
        return button(
            p,
            "local-delete",
            "Delete",
            ButtonKind::Secondary,
            |ui: &mut Ui, _| ui.output.delete_armed = Some(Instant::now()),
        );
    }
    let sure = button(
        p,
        "local-delete-sure",
        &format!("Delete {}?", local_model::size()),
        ButtonKind::Danger,
        |ui: &mut Ui, _| {
            let asked = ui.output.delete_armed;
            if asked.is_some_and(|asked| asked.elapsed() < DOUBLE_CLICK) {
                return;
            }
            ui.output.delete_armed = None;
            if ui.live() {
                local_model::delete();
                ui.models.local = local_model::status();
            }
        },
    );
    let keep = icon_button(p, "local-keep", p.k.glyph.close, "Cancel", |ui: &mut Ui| {
        ui.output.delete_armed = None;
    });
    row()
        .key("local-delete-ask")
        .gap(8.0)
        .center_y()
        .child(sure)
        .child(keep)
}

fn flip(ui: &mut Ui) {
    ui.update(|settings| {
        let rewrite = &mut settings.dictation_processing.default_mode.post_processing;
        rewrite.enabled = !rewrite.enabled;
    });
}

/// The section as a new Enbate7 shows it: on, written by Claude Code.
pub(in crate::rune_ui) fn fixture(ui: &mut Ui) {
    ui.output.english = true;
    ui.models = models::Models::fixture(Status::Missing);
    let rewrite = &mut ui
        .settings
        .dictation_processing
        .default_mode
        .post_processing;
    rewrite.enabled = true;
    rewrite.model = Some(crate::dictation::claude_code::DEFAULT_KEY.into());
    ui.pane = super::super::Pane::Output;
}

/// The model on this computer, with its download at `status`.
pub(in crate::rune_ui) fn local_fixture(ui: &mut Ui, status: Status) {
    fixture(ui);
    ui.models = models::Models::fixture(status);
    let rewrite = &mut ui
        .settings
        .dictation_processing
        .default_mode
        .post_processing;
    rewrite.model = Some(local_model::KEY.into());
}
