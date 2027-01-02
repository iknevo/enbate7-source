//! The models that can write a dictation's English, and the picker for
//! it: they are looked for off the UI thread only while a pane that
//! uses them shows, and again at a coarse interval while there are none.

use std::sync::mpsc::Receiver;
use std::time::Instant;

use rune::{El, row, text};
use rune_kit::{Badge, Combobox, ComboboxOption, ComboboxState, Placement};

use super::Ui;
use super::controls::{Paint, setting_row};
use crate::app_settings::AppSettings;
use crate::desktop::i18n::tr;
use crate::desktop::model_catalog::{
    ModelCatalogState, RETRY_INTERVAL, model_presentation, provider_label, start_model_catalog_load,
};
use crate::dictation::local_model;
use crate::dictation::processor::{ModelCatalog, ModelChoice};

const MODEL_FIELD_WIDTH: f32 = 240.0;

pub(super) struct Models {
    state: ModelCatalogState,
    /// The download of the model that runs on this computer.
    pub(super) local: local_model::Status,
    receiver: Option<Receiver<ModelCatalogState>>,
    /// When to look for models next; `None` until a pane first wants it.
    retry_at: Option<Instant>,
    /// The model popover: open, its search, and its highlight.
    pub(super) picker: ComboboxState,
    /// Whether the popover was open at the last poll, so opening it reads
    /// the catalog again.
    picker_was_open: bool,
}

impl Default for Models {
    fn default() -> Self {
        Self {
            state: ModelCatalogState::Loading,
            local: local_model::Status::default(),
            receiver: None,
            retry_at: None,
            picker: ComboboxState::default(),
            picker_was_open: false,
        }
    }
}

impl Models {
    fn start_load(&mut self) {
        self.retry_at = Some(Instant::now() + RETRY_INTERVAL);
        self.receiver = Some(start_model_catalog_load());
    }

    /// Opens the model popover with its search focused, as pressing the
    /// field does.
    pub(super) fn open_picker(&mut self) {
        let _ = self
            .picker
            .step(rune_kit::ComboboxEvent::Toggle { current: None });
    }

    /// Adopts a finished load. While `wanted` (a pane that uses the catalog
    /// shows), loads it the first time and looks again now and then while it is
    /// empty; otherwise touches nothing.
    pub(super) fn poll(&mut self, wanted: bool) -> bool {
        let local = if wanted {
            local_model::status()
        } else {
            self.local.clone()
        };
        let moved = local != self.local;
        self.local = local;
        self.poll_catalog(wanted) || moved
    }

    fn poll_catalog(&mut self, wanted: bool) -> bool {
        let opened = self.picker.is_open() && !self.picker_was_open;
        self.picker_was_open = self.picker.is_open();
        // Opening the picker reads the catalog again, keeping the models it
        // shows until the new list arrives.
        if wanted && opened && self.receiver.is_none() {
            self.start_load();
        }
        if let Some(receiver) = &self.receiver {
            let Ok(state) = receiver.try_recv() else {
                return false;
            };
            self.state = state;
            self.receiver = None;
            return true;
        }
        let due = match self.retry_at {
            None => true,
            Some(at) => matches!(self.state, ModelCatalogState::Nothing) && Instant::now() >= at,
        };
        if wanted && due {
            self.start_load();
        }
        false
    }

    pub(super) fn reload(&mut self) {
        if self.receiver.is_some() {
            return;
        }
        self.state = ModelCatalogState::Loading;
        self.start_load();
    }

    /// Whether the search ended without Claude Code's models.
    pub(super) fn no_claude(&self) -> bool {
        match &self.state {
            ModelCatalogState::Loading => false,
            ModelCatalogState::Nothing => true,
            ModelCatalogState::Loaded(catalog) => !catalog
                .models
                .iter()
                .any(|choice| choice.provider == crate::dictation::claude_code::PROVIDER),
        }
    }

    fn catalog(&self) -> Option<&ModelCatalog> {
        match &self.state {
            ModelCatalogState::Loaded(catalog) => Some(catalog),
            _ => None,
        }
    }

    /// [`Models::fixture`] with more models than fit in the window.
    #[cfg(all(test, target_os = "linux"))]
    pub(super) fn fixture_long() -> Self {
        let mut models = Self::fixture(local_model::Status::Missing);
        if let ModelCatalogState::Loaded(catalog) = &mut models.state {
            for version in 1..=48 {
                catalog.models.push(ModelChoice {
                    key: format!("claude-code/claude-{version}"),
                    name: format!("Claude {version}"),
                    provider: "claude-code".into(),
                });
            }
        }
        models
    }

    /// Claude Code's models and the one on this computer.
    pub(super) fn fixture(local: local_model::Status) -> Self {
        let choice = |key: &str, name: &str| ModelChoice {
            key: key.into(),
            name: name.into(),
            provider: key.split_once('/').map_or(key, |(p, _)| p).into(),
        };
        Self {
            state: ModelCatalogState::Loaded(ModelCatalog {
                models: vec![
                    choice("claude-code/sonnet", "Claude Sonnet"),
                    choice("claude-code/haiku", "Claude Haiku"),
                    choice("claude-code/opus", "Claude Opus"),
                    choice(local_model::KEY, local_model::NAME),
                ],
            }),
            local,
            ..Self::default()
        }
    }

    /// The one on this computer, with no Claude Code beside it.
    #[cfg(test)]
    pub(super) fn fixture_without_claude() -> Self {
        let mut models = Self::fixture(local_model::Status::Missing);
        if let ModelCatalogState::Loaded(catalog) = &mut models.state {
            catalog.models.drain(..3);
        }
        models
    }

    #[cfg(test)]
    pub(super) fn fixture_nothing() -> Self {
        Self {
            state: ModelCatalogState::Nothing,
            retry_at: Some(Instant::now() + RETRY_INTERVAL),
            ..Self::default()
        }
    }
}

fn selected(settings: &AppSettings) -> Option<&str> {
    settings
        .dictation_processing
        .default_mode
        .post_processing
        .model
        .as_deref()
}

fn choose_model(ui: &mut Ui, model: String) {
    ui.open = None;
    ui.output.delete_armed = None;
    ui.update(|settings| {
        settings
            .dictation_processing
            .default_mode
            .post_processing
            .model = Some(model);
    });
}

/// Closes the model popover, as leaving the pane or window does.
pub(super) fn close(ui: &mut Ui) {
    ui.models.picker.close();
}

/// The model row.
pub(super) fn model_row(ui: &Ui, p: Paint, layer: &mut Vec<El>) -> El {
    let model = selected(&ui.settings);
    let presentation = model.map(|key| model_presentation(&ui.models.state, key));
    let field_label = tr("OpenCode model");
    let c = &p.k.c;
    let mut field = row()
        .key("model-value")
        .w(MODEL_FIELD_WIDTH)
        .h(32.0)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .radius(p.k.radius.md)
        .fill(c.bg_base)
        .hover(c.hover)
        .press(c.pressed);
    for shadow in &p.k.elevation.button_neutral {
        field = field.box_shadow(*shadow);
    }
    let is_default = model == Some(crate::dictation::claude_code::DEFAULT_KEY);
    field = match &presentation {
        Some(presentation) => field
            .child(
                text(presentation.name.clone())
                    .key("name")
                    .font(p.k.ty.ui_medium)
                    .color(p.text())
                    .grow(1.0)
                    .truncate(),
            )
            // The default's badge takes the provider's place: both don't fit.
            .children((!is_default).then(|| {
                text(presentation.provider.clone())
                    .key("provider")
                    .font(p.k.ty.small)
                    .color(p.muted())
            }))
            .children(is_default.then(|| Badge::new(tr("Default")).build(p.k))),
        None => field.child(
            text(tr("Search available models"))
                .key("placeholder")
                .font(p.k.ty.ui)
                .color(p.muted())
                .grow(1.0),
        ),
    };
    field = field
        .child(
            rune::icon(p.k.glyph.chevron_down, 16.0)
                .key("chevron")
                .color(c.icon_muted),
        )
        .label(field_label);
    let picker = model_picker(ui, p, field, layer);
    let control = row().key("model-control").gap(8.0).center_y().child(picker);
    setting_row(p, "opencode-model", tr("OpenCode model"), None, control)
}

/// The model field's popover: a search over every model. Options are keyed by their
/// place in the catalog, since model keys contain slashes.
fn model_picker(ui: &Ui, p: Paint, field: El, layer: &mut Vec<El>) -> El {
    let catalog = ui.models.catalog();
    let mut keys = Vec::new();
    let mut options = Vec::new();
    if let Some(catalog) = catalog {
        for choice in &catalog.models {
            let mut option = ComboboxOption::new(keys.len().to_string(), choice.name.clone());
            option.detail = provider_label(&choice.provider);
            if let Some(note) = crate::dictation::claude_code::note(&choice.key) {
                option.detail = format!("{} · {note}", option.detail);
            }
            if local_model::is(Some(&choice.key)) && ui.models.local != local_model::Status::Ready {
                option.detail = format!("{} · {}", option.detail, local_model::size());
            }
            options.push(option);
            keys.push(choice.key.clone());
        }
    }
    let current = selected(&ui.settings);
    let current = keys
        .iter()
        .position(|key| Some(key.as_str()) == current)
        .map(|index| index.to_string());
    Combobox::new(
        "model-picker",
        &ui.models.picker,
        &options,
        |ui: &mut Ui| &mut ui.models.picker,
    )
    .trigger(field)
    .placement(Placement::BottomEnd)
    .width(320.0)
    .max_height(400.0)
    .current(current.as_deref())
    .search_placeholder(tr("Search available models"))
    .empty_message(tr("No models match"))
    .on_choose(move |ui: &mut Ui, id: &str, _| {
        if let Some(key) = id.parse::<usize>().ok().and_then(|index| keys.get(index)) {
            choose_model(ui, key.clone());
        }
    })
    .build(p.k, layer)
}
