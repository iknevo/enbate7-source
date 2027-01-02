//! The Output pane: what Enbate7 does to every dictation before it pastes it,
//! read from `dictation_processing`. The pane only shows the steps; the person's agent
//! changes them through `enbate7 settings`, so the pane leads with Edit with
//! agent, which copies a prompt saying where the steps live and what each
//! can be.

use rune::{El, TextEdit, col, row, text};
use rune_kit::TextInput;

use super::controls::{
    self, CardRow, DESCRIPTION, METRICS, Paint, card, note, page, section, toggle_row,
};
use super::icons::MIC;
use super::lists::{Tone, tone_tag};
use super::{ShortcutTarget, Ui};
use crate::app_settings::DictationMode;
use crate::desktop::i18n::tr;
use crate::dictation::text_replacements::ReplacementSet;

mod cleanup;
pub(super) mod english;
pub(super) mod spoken;

/// The Try input's height, the kit's regular field.
const TRY_FIELD: f32 = 28.0;

#[derive(Default)]
pub(super) struct OutputPane {
    /// The Try field's sentence.
    pub(super) trial: TextEdit,
    /// The keys Dictate without processing had when it was last turned off.
    spoken_keys: Option<crate::app_settings::HotkeyBinding>,
    /// Enbate7's English section shows.
    pub(super) english: bool,
    /// When Delete was pressed once for the model on this computer.
    pub(super) delete_armed: Option<std::time::Instant>,
}

impl OutputPane {
    /// The pane for a window.
    pub(super) fn live() -> Self {
        Self {
            english: crate::app_paths::is_enbate7(),
            ..Self::default()
        }
    }
}

/// What runs a step: Enbate7 itself, or a model.
#[derive(Clone, Copy, PartialEq)]
enum Runner {
    BuiltIn,
    Rewrite,
}

struct Step {
    title: String,
    detail: Option<String>,
    runner: Runner,
}

/// A mode's steps in the order they run: the names it hears, its
/// corrections, then rewriting when it is on.
fn steps(mode: &DictationMode) -> Vec<Step> {
    let mut steps = Vec::new();
    if !mode.vocabulary.is_empty() {
        let terms = mode
            .vocabulary
            .iter()
            .map(|entry| entry.term.as_str())
            .collect::<Vec<_>>()
            .join(" · ");
        steps.push(Step {
            title: tr("Vocabulary").into(),
            detail: Some(terms),
            runner: Runner::BuiltIn,
        });
    }
    if !mode.replacements.is_empty() {
        let pairs = mode
            .replacements
            .iter()
            .filter(|pair| !pair.matched_phrase.trim().is_empty())
            .map(|pair| {
                let output = if pair.output.is_empty() {
                    tr("(nothing)")
                } else {
                    pair.output.as_str()
                };
                format!("{} → {output}", pair.matched_phrase)
            })
            .collect::<Vec<_>>()
            .join(" · ");
        steps.push(Step {
            title: tr("Replace words").into(),
            detail: (!pairs.is_empty()).then_some(pairs),
            runner: Runner::BuiltIn,
        });
    }
    if mode.post_processing.enabled {
        steps.push(Step {
            title: tr("Rewrite with OpenCode").into(),
            detail: mode.post_processing.model.clone(),
            runner: Runner::Rewrite,
        });
    }
    steps
}

/// The Try field's sentence after every dictation's corrections. Rewriting
/// runs only when dictating.
fn preview(mode: &DictationMode, input: &str) -> String {
    ReplacementSet::new(&mode.replacements).replace(input)
}

// ---------------------------------------------------------------------------
// View

pub(super) fn pane(ui: &Ui, p: Paint, layer: &mut Vec<El>) -> El {
    let processing = &ui.settings.dictation_processing;
    let mut content = page(p, "output-content")
        .children(english::shown(ui).then(|| english::english(ui, p, layer)));
    content = content.child(cleanup::clean_up_what_i_say(ui, p));
    if super::general::chinese::shown(ui) {
        content = content.child(chinese_spacing(ui, p));
    }
    // Enbate7's one step is the English section above.
    if !ui.pared_down {
        content = content.child(every_dictation(ui, p, &processing.default_mode));
    }
    if ui.records_shortcuts() {
        content = content.child(if ui.pared_down {
            spoken::spoken(ui, p)
        } else {
            without_processing(ui, p)
        });
    }
    super::settings_body(p, "output-scroll", content)
}

/// The ordered steps and the preview of those that can run on a sample.
fn every_dictation(ui: &Ui, p: Paint, mode: &DictationMode) -> El {
    let steps = steps(mode);
    let mut rows: Vec<CardRow> = if steps.is_empty() {
        vec![
            note(
                "no-steps",
                tr("No steps yet. Enbate7 pastes your words as it heard them"),
                p.muted(),
            )
            .min_h(METRICS.row_h)
            .center_y()
            .into(),
        ]
    } else {
        steps
            .iter()
            .enumerate()
            .map(|(index, step)| step_row(p, &format!("step{index}"), index, step).into())
            .collect()
    };
    rows.push(try_row(ui, p, mode).into());
    section(p, "every-dictation", tr("Every dictation"), rows)
}

/// Space between Chinese characters and English words or numbers, shown in
/// Output while Chinese or Cantonese is the dictation language.
fn chinese_spacing(ui: &Ui, p: Paint) -> El {
    card(
        p,
        "chinese-output",
        vec![toggle_row(
            p,
            "cjk-spacing",
            tr("Space between Chinese and English"),
            tr("Adds a space between Chinese characters and English words or numbers"),
            ui.settings.cjk_spacing,
            |ui: &mut Ui| {
                let spacing = !ui.settings.cjk_spacing;
                ui.update(|settings| settings.cjk_spacing = spacing);
            },
        )],
    )
}

/// Dictate without processing: a second dictation shortcut that skips
/// every step above. Unbound until the person records one.
fn without_processing(ui: &Ui, p: Paint) -> El {
    section(
        p,
        "without-processing",
        tr("Without processing"),
        super::general::shortcut_rows(
            ui,
            p,
            "raw-dictation",
            &MIC,
            tr("Dictate without processing"),
            ShortcutTarget::RawDictation,
            Some(tr("Pastes your words as Enbate7 heard them")),
        ),
    )
}

fn step_row(p: Paint, key: &str, index: usize, step: &Step) -> El {
    let tag = match step.runner {
        Runner::BuiltIn => None,
        Runner::Rewrite => Some(tone_tag(p, "runner", "AI", Tone::Accent)),
    };
    super::controls::step_row(p, key, index + 1, &step.title, step.detail.as_deref(), tag)
}

/// A preview, not a live dictation. Keep the two halves together until
/// either would get less than a line of body copy, then stack them.
fn try_row(ui: &Ui, p: Paint, mode: &DictationMode) -> El {
    let c = &p.k.c;
    let input = TextInput::new(&ui.output.trial)
        .label(tr("Try"))
        .placeholder(tr("Type what you might say"))
        .width(None)
        .on_edit(|ui: &mut Ui| &mut ui.output.trial)
        .build(p.k)
        .key("try-input");
    let trial = ui.output.trial.text.trim();
    let (result, ink) = if trial.is_empty() {
        (tr("Preview").to_string(), p.muted())
    } else {
        (preview(mode, trial), p.text())
    };
    // As tall as the input, so the row keeps its height when text appears.
    let result = row()
        .key("try-result")
        .min_h(TRY_FIELD)
        .py(4.0)
        .center_y()
        .child(
            text(result)
                .key("text")
                .font(p.k.ty.ui_compact)
                .color(ink)
                .wrap()
                .grow(1.0),
        );
    let half = |key: &str| {
        row()
            .key(key)
            .grow(1.0)
            .flex_basis(METRICS.copy_w + METRICS.icon_lead)
            .min_w(0.0)
            .gap(8.0)
            .center_y()
    };
    let pair = row()
        .key("try")
        .min_h(TRY_FIELD)
        .gap(12.0)
        .center_y()
        .flex_wrap()
        .child(
            half("in")
                .child(
                    text(tr("Try"))
                        .key("label")
                        .font(controls::row_title(p))
                        .color(p.muted()),
                )
                .child(col().grow(1.0).shrink().min_w(0.0).child(input)),
        )
        .child(
            half("out")
                .child(
                    rune::icon(&rune_kit::glyphs::ARROW_RIGHT, METRICS.icon)
                        .key("arrow")
                        .color(c.icon_muted)
                        .a11y_hidden(),
                )
                .child(result.grow(1.0).shrink().min_w(0.0)),
        );
    let mut preview = col()
        .key("preview")
        .px(controls::row_px(p))
        .py(12.0)
        .gap(8.0)
        .child(pair);
    if mode.post_processing.enabled
        || !mode.vocabulary.is_empty()
        || ui.settings.clean_up_what_i_say
    {
        preview = preview.child(
            text(tr(
                "The preview only applies word replacements and built-in steps",
            ))
            .key("scope")
            .font(DESCRIPTION)
            .color(p.muted())
            .wrap(),
        );
    }
    col().key("try-row").child(preview)
}

// ---------------------------------------------------------------------------
// Actions

// ---------------------------------------------------------------------------
// Fixture

/// Every dictation corrects words.
pub(super) fn fixture(ui: &mut Ui) {
    use crate::dictation::text_replacements::TextReplacement;
    let pair = |phrase: &str, output: &str| TextReplacement {
        matched_phrase: phrase.into(),
        output: output.into(),
    };
    ui.settings.dictation_processing.default_mode.replacements = vec![
        pair("open code", "OpenCode"),
        pair("enbate7 app", "Enbate7"),
        pair("um", ""),
    ];
    ui.output.trial = TextEdit::new("Um, open code shipped the enbate7 app today.".to_string());
}
