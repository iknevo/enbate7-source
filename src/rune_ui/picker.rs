//! The local speech model picker: a modal that compares
//! the saved language's first three models side by side
//! ([`compare`]) and lists every model a step away
//! ([`list`]), and the Language select below the model in
//! Settings. Choosing a model asks the service to
//! download, verify, and load it (`ChooseModel`) with the saved language, or
//! the model's default language when it does not support that one; changing
//! only the language prepares the same model again. Progress comes back in
//! the service snapshot, and the service saves the selection when it is
//! ready. Downloaded models other than the active one can be deleted after a
//! confirmation.

mod compare;
mod facts;
mod list;

use rune::{El, col, row, text};
use rune_kit::{ControlSize, IconButton, IconButtonVariant, Placement, Select, SelectAppearance};

use super::controls::{MODAL, Paint, modal_sheet};
use super::lists::{Tone, error_panel};
use super::{Modal, Request, Ui};
use crate::app_settings::AppSettings;
use crate::desktop::i18n::{tr, tr_fill, tr_named};
use crate::transcription::models::{
    self as transcription_models, ModelDefinition, ModelPreparationStage, ModelRef,
    TranscriptionModelId, TranscriptionSelection, language_name,
};

const PANEL_WIDTH: f32 = compare::WIDTH;
/// The full list's height: the window's less a margin above and below.
const PANEL_HEIGHT: f32 = 680.0;

/// A model is the active selection only once it is ready to run.
pub(super) fn transcription_selection_is_active(
    selection: &TranscriptionSelection,
    model: &ModelDefinition,
    installed: bool,
) -> bool {
    installed && selection.model == model.id
}

/// The language a model choice replaced because the model does not support
/// it; Settings names the change until the next choice.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct LanguageFallback {
    pub(super) model: TranscriptionModelId,
    pub(super) from: String,
}

/// What the picker shows: the saved language's first three models side
/// by side, or every model.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum View {
    #[default]
    Compare,
    All,
}

#[derive(Default)]
pub(super) struct Picker {
    pub(super) view: View,
    /// The language shown in the picker when browsing another language; `None`
    /// follows `settings.transcription.language`.
    pub(super) language: Option<String>,
    /// The models that don't speak the saved language, in the full list.
    pub(super) others_open: bool,
    /// The model whose Delete (an import's Remove) is armed.
    pub(super) deletion: Option<TranscriptionModelId>,
    deletion_error: Option<String>,
    /// Installed models for fixtures; live windows ask the filesystem.
    pub(super) installed: Option<Vec<TranscriptionModelId>>,
    pub(super) fallback: Option<LanguageFallback>,
    /// Your own speech models: the file dialog, the import
    /// worker, and the name being edited.
    pub(super) import: super::model_import::ImportState,
    /// The card whose details are open (Orukeet's credit and
    /// published benchmarks).
    pub(super) details: super::model_details::DetailsState,
    /// The installed model in use when the picker opened, listed first; fixed until the picker closes.
    in_use_first: Option<TranscriptionModelId>,
}

impl Picker {
    pub(super) fn installed(&self, model: &ModelDefinition) -> bool {
        match &self.installed {
            Some(installed) => installed.contains(&model.id),
            None => transcription_models::is_installed(model),
        }
    }

    pub(super) fn selected_installed(&self, settings: &AppSettings) -> bool {
        transcription_models::validate(&settings.transcription)
            .is_ok_and(|model| self.installed(&model))
    }

    /// Whether `model` can run here. A fixture's installed stand-ins count as
    /// ready; live, a catalog file another app downloaded must be checked
    /// against its pin before Setup calls it ready (`models::is_ready`).
    pub(super) fn ready(&self, model: &ModelDefinition) -> bool {
        match &self.installed {
            Some(installed) => installed.contains(&model.id),
            None => transcription_models::is_ready(model),
        }
    }

    pub(super) fn selected_ready(&self, settings: &AppSettings) -> bool {
        transcription_models::validate(&settings.transcription)
            .is_ok_and(|model| self.ready(&model))
    }

    fn clear_deletion(&mut self) {
        self.deletion = None;
        self.deletion_error = None;
    }
}

pub(super) fn open(ui: &mut Ui) {
    ui.open_modal(Modal::Picker);
    ui.picker.clear_deletion();
    // Models already on this computer: headers only, on a worker.
    super::found::scan(ui);
    ui.picker.language = None;
    ui.picker.view = View::Compare;
    ui.picker.others_open = false;
    ui.picker.in_use_first = ui
        .picker
        .selected_installed(&ui.settings)
        .then_some(ui.settings.transcription.model);
}

/// Opens the picker directly on `language`'s comparison columns.
pub(super) fn open_for_language(ui: &mut Ui, language: &str) {
    open(ui);
    ui.picker.language = Some(language.to_owned());
}

/// The language the picker compares and chooses for.
pub(super) fn language(ui: &Ui) -> &str {
    ui.picker
        .language
        .as_deref()
        .unwrap_or(&ui.settings.transcription.language)
}

/// Every dictation language Settings and the picker header offer, Auto first,
/// then sorted by name, including any extra language declared by an import.
pub(super) fn language_choices(ui: &Ui) -> Vec<&'static str> {
    let mut codes: Vec<&'static str> = transcription_models::LANGUAGES
        .iter()
        .map(|(code, _)| *code)
        .collect();
    let model = transcription_models::definition(ui.settings.transcription.model);
    for code in model.language_choices() {
        if !codes.contains(&code) {
            codes.push(code);
        }
    }
    for active in [ui.settings.transcription.language.as_str(), language(ui)] {
        if let Some(code) = transcription_models::known_language(active)
            && !codes.contains(&code)
        {
            codes.push(code);
        }
    }
    transcription_models::menu_order(&codes)
}

/// Switches between the comparison and the full list.
pub(super) fn show(ui: &mut Ui, view: View) {
    ui.picker.view = view;
    ui.picker.clear_deletion();
}

/// The model the comparison shows first and the full list leads with: the one in use when the picker
/// opened.
fn pinned(ui: &Ui) -> Option<TranscriptionModelId> {
    ui.picker.in_use_first
}

pub(super) type PickerModel = (ModelRef, Option<transcription_models::Recommendation>);

pub(super) fn close(ui: &mut Ui) {
    ui.close_modal_if(Modal::Picker);
}

pub(super) fn on_close(ui: &mut Ui) {
    if ui.open == Some(super::Menu::Pick("picker-language")) {
        ui.open = None;
    }
    ui.picker.language = None;
    ui.picker.in_use_first = None;
    ui.picker.clear_deletion();
}

fn set_picker_language(ui: &mut Ui, language: &str) {
    ui.open = None;
    ui.picker.clear_deletion();
    ui.picker.language = Some(language.to_owned());
}

pub(super) fn cancel(ui: &mut Ui) {
    if ui.preparing.is_some() {
        ui.send(Request::CancelModel);
    }
}

/// Asks for `model` with the picker's language when it supports it, else with
/// its default language, which Settings then names.
pub(super) fn choose(ui: &mut Ui, model: &ModelDefinition) {
    ui.picker.clear_deletion();
    ui.found.error = None;
    let wanted = language(ui).to_owned();
    let chosen_language = model.language_for(&wanted).to_owned();
    let current = &ui.settings.transcription;
    // A file that is here but not checked is not active yet: choosing it
    // sends it through the model preparation, which verifies and adopts it.
    let ready = ui.picker.ready(model);
    if transcription_selection_is_active(current, model, ready)
        && current.language == chosen_language
    {
        close(ui);
        return;
    }
    ui.picker.fallback = (chosen_language != wanted).then_some(LanguageFallback {
        model: model.id,
        from: wanted,
    });
    ui.picker.language = Some(chosen_language.clone());
    ui.send(Request::ChooseModel {
        model: model.id,
        language: chosen_language,
    });
}

/// Switches dictation to `language`: keeps the current model when it speaks
/// `language`, switches to the best installed model that does, or opens the
/// Speech model picker on `language` ready to download one in a click.
pub(super) fn choose_language(ui: &mut Ui, language: &str) {
    ui.open = None;
    ui.picker.fallback = None;
    let current = &ui.settings.transcription;
    if current.language == language {
        return;
    }
    let current_model = transcription_models::definition(current.model);
    if current_model.supports_language(language) {
        ui.send(Request::ChooseModel {
            model: current.model,
            language: language.to_owned(),
        });
        return;
    }
    let best_installed = transcription_models::picker_models(language)
        .into_iter()
        .map(|(model, _)| model)
        .find(|model| {
            model.available() && model.supports_language(language) && ui.picker.installed(model)
        });
    match best_installed {
        Some(model) => ui.send(Request::ChooseModel {
            model: model.id,
            language: language.to_owned(),
        }),
        None => open_for_language(ui, language),
    }
}

/// The fallback's note, once the service saved the model it was chosen for.
pub(super) fn fallback_note(ui: &Ui) -> Option<String> {
    let fallback = ui.picker.fallback.as_ref()?;
    let selection = &ui.settings.transcription;
    (selection.model == fallback.model && selection.language != fallback.from).then(|| {
        tr_named(
            "{model} doesn't support {previous}, so the language changed to {language}",
            &[
                (
                    "model",
                    &transcription_models::definition(fallback.model).name,
                ),
                ("previous", language_name(&fallback.from)),
                ("language", language_name(&selection.language)),
            ],
        )
    })
}

pub(super) fn delete(ui: &mut Ui, id: TranscriptionModelId) {
    ui.picker.deletion_error = None;
    if ui.picker.deletion != Some(id) {
        ui.picker.deletion = Some(id);
        return;
    }
    ui.picker.deletion = None;
    if !ui.live() {
        return;
    }
    let model = transcription_models::definition(id);
    match transcription_models::remove_installed(&model) {
        Ok(()) => tracing::info!(model = ?model.id, "deleted transcription model"),
        Err(error) => ui.picker.deletion_error = Some(error.to_string()),
    }
}

/// The comparison header's interactive `Speech model for [Language ▾]` line.
fn compare_heading(ui: &Ui, p: Paint, language: &str, menus: &mut Vec<El>) -> El {
    let codes = language_choices(ui);
    let labels: Vec<&'static str> = codes.iter().copied().map(language_name).collect();
    let selected = codes.iter().position(|code| *code == language).unwrap_or(0);
    let current = labels
        .get(selected)
        .copied()
        .unwrap_or_else(|| language_name(language));
    let menu = super::Menu::Pick("picker-language");
    let open = ui.open == Some(menu);
    let choices = codes.clone();
    let picker_select = Select::new("picker-language", &labels)
        .appearance(SelectAppearance::Inline)
        .current(Some(current))
        .open(open)
        .placement(Placement::BottomStart)
        .on_close(|ui: &mut Ui| ui.open = None)
        .on_choose(move |ui: &mut Ui, value: &str, _: &mut rune::Tx| {
            if let Some(code) = choices
                .iter()
                .copied()
                .find(|code| language_name(code) == value)
            {
                set_picker_language(ui, code);
            } else {
                ui.open = None;
            }
        })
        .build(p.k, menus)
        .on_press(super::controls::revealing_press(
            open,
            "picker-language-content".to_owned(),
            Some(format!("option{selected}")),
            move |ui: &mut Ui| super::settings::toggle_menu(ui, menu),
        ))
        .fill(if open { p.k.c.hover } else { p.k.c.layer_02 })
        .label(tr("Language"))
        .a11y_value(current);
    let template = tr("Speech model for {language}");
    let (before, after) = template
        .split_once("{language}")
        .map_or((template.trim(), ""), |(b, a)| (b.trim(), a.trim()));
    let mut line = row()
        .key("picker-title")
        .gap(8.0)
        .center_y()
        .grow(1.0)
        .shrink()
        .min_w(0.0);
    if !before.is_empty() {
        line = line.child(
            text(before.to_owned())
                .key("title")
                .role("heading")
                .level(2)
                .font(p.k.ty.body_medium)
                .color(p.text())
                .shrink()
                .truncate(),
        );
    }
    line = line.child(picker_select);
    if !after.is_empty() {
        let mut trailing = text(after.to_owned())
            .key("title-after")
            .font(p.k.ty.body_medium)
            .color(p.text())
            .shrink()
            .truncate();
        if before.is_empty() {
            trailing = trailing.role("heading").level(2);
        }
        line = line.child(trailing);
    }
    line
}

/// The picker's scrim and panel over the window ([`modal_sheet`]), then any
/// open menu above the sheet.
pub(super) fn modal(ui: &Ui, p: Paint) -> Vec<El> {
    let c = &p.k.c;
    let language = language(ui).to_owned();
    let mut menus = Vec::new();
    let view = ui.picker.view;
    let panel_width = if p.viewport.0 > 0.0 {
        PANEL_WIDTH.min((p.viewport.0 - 2.0 * MODAL.margin).max(0.0))
    } else {
        PANEL_WIDTH
    };
    let inset = match view {
        View::Compare if panel_width < PANEL_WIDTH => 16.0,
        View::Compare => 24.0,
        View::All => 16.0,
    };
    let transcription = ui.view.as_ref().map(|view| &view.transcription);
    let errors = [
        (
            "install-error",
            tr("Model could not be installed."),
            transcription.and_then(|t| t.error.as_deref()),
        ),
        (
            "import-error",
            tr("Model could not be added."),
            ui.picker.import.error.as_deref(),
        ),
        (
            "delete-error",
            tr("Model could not be deleted."),
            ui.picker.deletion_error.as_deref(),
        ),
        (
            "found-error",
            tr("Model could not be used."),
            ui.found.error.as_deref(),
        ),
    ];
    let close_button = IconButton::new(p.k.glyph.close)
        .variant(IconButtonVariant::Ghost)
        .control_size(ControlSize::Regular)
        .label(tr("Close"))
        .on_press(close)
        .build(p.k)
        .key("close-picker");
    let mut header = row()
        .key("picker-header")
        .h(56.0)
        .pr(12.0)
        .gap(8.0)
        .center_y();
    let title = match view {
        View::Compare => facts::title(&language),
        View::All => tr("All speech models").to_owned(),
    };
    let heading = |title: &str| {
        text(title.to_owned())
            .key("title")
            .role("heading")
            .level(2)
            .font(p.k.ty.body_medium)
            .color(p.text())
            .grow(1.0)
    };
    let body = match view {
        View::Compare => {
            let entries = facts::entries(
                ui,
                &language,
                &transcription_models::picker_models(&language),
            );
            header = header
                .pl(inset)
                .child(compare_heading(ui, p, &language, &mut menus));
            compare::body(ui, p, &entries, &language, panel_width)
        }
        View::All => {
            let entries = facts::entries(
                ui,
                &language,
                &transcription_models::picker_models(&language),
            );
            header = header
                .pl(12.0)
                .child(
                    IconButton::new(&rune_theme_opencode::icons::CHEVRON_RIGHT)
                        .variant(IconButtonVariant::Ghost)
                        .control_size(ControlSize::Regular)
                        .label(tr("Back"))
                        .on_press(|ui: &mut Ui| show(ui, View::Compare))
                        .build(p.k)
                        .key("picker-back")
                        .rotate(std::f32::consts::PI),
                )
                .child(heading(&title));
            header = header.child(super::model_import::add_button(ui, p));
            col()
                .key("all")
                .child(list::body(ui, p, &entries, &language))
        }
    };
    let header = header.child(close_button);
    let mut content = col().key("picker-content");
    if errors.iter().any(|(_, _, detail)| detail.is_some()) {
        let mut panels = col().key("errors").gap(8.0).px(inset).pb(8.0);
        for (key, title, detail) in errors {
            if let Some(detail) = detail {
                panels = panels.child(error_panel(p, key, title, detail, Tone::Danger));
            }
        }
        content = content.child(panels);
    }
    let content = content.child(body);
    let mut panel = col()
        .key("transcription-picker")
        .role("dialog")
        .label(title)
        .w_full()
        .max_w(PANEL_WIDTH)
        .radius(p.k.radius.xl)
        .fill(c.bg_base)
        .border(p.hair, c.border_weak)
        // Children sit inside the border, so their fills never paint over it.
        .padding(p.hair)
        .clip_soft(0.0)
        // Presses inside the panel stay inside.
        .on_press(|_: &mut Ui| {})
        .child(header);
    // The comparison hugs its content and scrolls when a zoomed or short
    // window constrains it; the full list scrolls inside the window's height.
    panel = match view {
        View::Compare => panel.child(super::list_detail::fit_scroll_body(
            p.k,
            "picker-compare-scroll",
            content,
        )),
        View::All => panel.h_full().max_h(PANEL_HEIGHT).child(super::faded_body(
            p.k,
            "model-scroll",
            content,
            super::SHEET_FADE,
        )),
    };
    let mut layers = Vec::from(modal_sheet(p, "picker", panel, close));
    layers.extend(menus);
    layers
}

/// `model`'s preparation label and progress while the service prepares it.
pub(super) fn preparation(ui: &Ui, model: &ModelDefinition) -> Option<(String, Option<f32>)> {
    let transcription = ui.view.as_ref().map(|view| &view.transcription)?;
    if transcription.preparing != Some(model.id) {
        return None;
    }
    Some(match transcription.preparation_stage {
        Some(ModelPreparationStage::Verifying) => (tr("Verifying model").into(), None),
        Some(ModelPreparationStage::Loading) => {
            let elapsed = ui
                .preparing
                .map_or(0, |(_, since)| since.elapsed().as_secs());
            (tr_fill("Loading model · {}s", &elapsed.to_string()), None)
        }
        _ => {
            let fraction = (transcription.downloaded_bytes as f32 / model.download_bytes() as f32)
                .clamp(0.0, 1.0);
            (
                tr_fill("Downloading {}%", &format!("{:.0}", fraction * 100.0)),
                Some(fraction),
            )
        }
    })
}

/// The picker open with English and Parakeet saved; `downloading` shows a
/// model mid-download.
pub(super) fn fixture(ui: &mut Ui, downloading: Option<TranscriptionModelId>) {
    ui.open_modal(Modal::Picker);
    if let (Some(model), Some(view)) = (downloading, ui.view.as_mut()) {
        let bytes = transcription_models::definition(model).download_bytes();
        view.transcription.preparing = Some(model);
        view.transcription.downloaded_bytes = bytes * 37 / 100;
        view.transcription.preparation_stage = Some(ModelPreparationStage::Downloading);
        ui.preparing = Some((model, std::time::Instant::now()));
    }
}

/// The full list with English and Parakeet saved.
pub(super) fn all_fixture(ui: &mut Ui) {
    fixture(ui, None);
    ui.picker.view = View::All;
}

/// The picker with Japanese saved and Whisper in use; `downloading` shows
/// a model mid-download.
pub(super) fn japanese_fixture(ui: &mut Ui, downloading: Option<TranscriptionModelId>) {
    ui.settings.transcription = TranscriptionSelection {
        model: TranscriptionModelId::WhisperLargeV3Turbo,
        language: "ja".into(),
    };
    ui.picker.installed = Some(vec![
        TranscriptionModelId::WhisperLargeV3Turbo,
        TranscriptionModelId::ParakeetUnifiedEnglish,
    ]);
    fixture(ui, downloading);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selected_transcription_model_is_not_active_until_ready() {
        let selection = TranscriptionSelection::default();
        let model = transcription_models::definition(selection.model);

        assert!(!transcription_selection_is_active(
            &selection, &model, false
        ));
        assert!(transcription_selection_is_active(&selection, &model, true));
    }

    fn ui_with_installed_model() -> Ui {
        let settings = AppSettings::default();
        let mut ui = Ui::with(settings, super::super::Service::Fixture(Vec::new()));
        ui.picker.installed = Some(vec![ui.settings.transcription.model]);
        ui
    }

    #[test]
    fn the_model_in_use_is_fixed_while_the_picker_is_open() {
        let mut ui = ui_with_installed_model();
        let saved = ui.settings.transcription.model;
        open(&mut ui);
        assert_eq!(pinned(&ui), Some(saved));
        // Another model becomes the saved one while it is open: no change.
        ui.settings.transcription.model = TranscriptionModelId::WhisperLargeV3Turbo;
        assert_eq!(pinned(&ui), Some(saved));
        close(&mut ui);
        assert_eq!(pinned(&ui), None);
    }

    #[test]
    fn an_uninstalled_model_is_never_pinned() {
        let mut ui = ui_with_installed_model();
        ui.picker.installed = Some(Vec::new());
        open(&mut ui);
        assert_eq!(pinned(&ui), None);
    }

    #[test]
    fn browsing_never_saves_or_asks_for_a_model() {
        let settings = AppSettings::default();
        let mut ui = Ui::with(settings, super::super::Service::Fixture(Vec::new()));
        let before = ui.settings.clone();
        open(&mut ui);
        show(&mut ui, View::All);
        assert_eq!(ui.settings, before);
        assert_eq!(ui.saved, 0);
        assert!(matches!(&ui.service, super::super::Service::Fixture(sent) if sent.is_empty()));
    }

    #[test]
    fn choosing_an_unsupported_language_uses_an_installed_model_or_opens_the_picker() {
        let mut ui = ui_with_installed_model();
        choose_language(&mut ui, "zh");
        assert!(ui.is_modal(Modal::Picker));
        assert_eq!(language(&ui), "zh");
        assert!(matches!(&ui.service, super::super::Service::Fixture(sent) if sent.is_empty()));

        close(&mut ui);
        assert_eq!(language(&ui), "en");

        ui.picker.installed = Some(vec![
            TranscriptionModelId::ParakeetUnifiedEnglish,
            TranscriptionModelId::Qwen3Asr06B,
        ]);
        choose_language(&mut ui, "zh");
        assert!(!ui.is_modal(Modal::Picker));
        assert!(matches!(
            &ui.service,
            super::super::Service::Fixture(sent)
                if matches!(
                    sent.as_slice(),
                    [Request::ChooseModel {
                        model: TranscriptionModelId::Qwen3Asr06B,
                        language,
                    }] if language == "zh"
                )
        ));
    }
}
