//! The installed applications and the picker that chooses one, for Labs ›
//! YOLO mode's Only in list.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, sync_channel};
use std::thread;

use rune::{Align, El, ScrollSpec, Side, TextEdit, Tx, col, el, row, text};
use rune_kit::{ControlSize, TextInput};

use super::Ui;
use super::controls::{ButtonKind, DESCRIPTION, Highlight, Paint, button};
use super::lists::remove_button;
use crate::application_catalog::InstalledApplication;
use crate::desktop::file_dialog::{Choice, Dialog, Filter, Pending, Target as DialogTarget};
use crate::desktop::i18n::{tr, tr_fill};

mod fixtures;

pub(super) use fixtures::fixture_catalog;

/// Application icons draw at 24 points in the picker and 16 beside names,
/// from one raster per application.
const ICON_SIZE: f32 = 24.0;
/// Past this many icons (each about 12 KB with its mips), the held ones are
/// dropped and those still shown load again.
const MAX_ICONS: usize = 256;

pub(super) type ChosenApplication = Result<Option<InstalledApplication>, String>;

#[derive(Default)]
enum Catalog {
    #[default]
    NotLoaded,
    Loading(Receiver<Vec<InstalledApplication>>),
    Loaded(Vec<InstalledApplication>),
}

#[derive(Default)]
pub(super) struct Applications {
    pub(super) picker_open: bool,
    search: TextEdit,
    highlight: Highlight,
    pub(super) error: Option<String>,
    catalog: Catalog,
    /// The native file dialog, while it is open.
    chooser: Option<Pending>,
    /// Rasterizes application icons off the UI thread; made in `setup`.
    pub(super) icon_cache: Option<rune::ImageCache>,
    /// Icons by catalog path, requested as the view first shows them. The
    /// cache shares only handles kept alive here.
    icons: RefCell<HashMap<PathBuf, rune::Image>>,
    icons_ready: usize,
}

impl Applications {
    fn query(&self) -> String {
        self.search.text.trim().to_lowercase()
    }

    pub(super) fn poll(&mut self) -> bool {
        let mut changed = false;
        if let Catalog::Loading(receiver) = &self.catalog
            && let Ok(applications) = receiver.try_recv()
        {
            self.catalog = Catalog::Loaded(applications);
            changed = true;
        }
        let ready = self
            .icons
            .get_mut()
            .values()
            .filter(|icon| icon.is_ready())
            .count();
        if ready != self.icons_ready {
            self.icons_ready = ready;
            changed = true;
        }
        changed
    }

    /// The decoded icon for a catalog path, requesting it when first shown.
    /// None while it loads, when it has none, or without a cache.
    fn icon(&self, path: &Path) -> Option<rune::Pixels> {
        let mut icons = self.icons.borrow_mut();
        if !icons.contains_key(path) {
            let cache = self.icon_cache.as_ref()?;
            if icons.len() >= MAX_ICONS {
                icons.clear();
            }
            icons.insert(path.to_path_buf(), cache.app_icon(path, ICON_SIZE));
        }
        let icon = &icons[path];
        (icon.is_ready() && icon.error().is_none()).then(|| icon.pixels().clone())
    }

    /// The icon for an application the list names, once the catalog lists it.
    fn named_icon(&self, name: &str) -> Option<rune::Pixels> {
        let Catalog::Loaded(applications) = &self.catalog else {
            return None;
        };
        let application = applications.iter().find(|a| a.name == name)?;
        self.icon(&application.path)
    }

    fn ensure_loaded(&mut self) {
        if matches!(self.catalog, Catalog::NotLoaded) {
            let (sender, receiver) = sync_channel(1);
            thread::spawn(move || {
                let _ = sender.send(crate::application_catalog::discover());
            });
            self.catalog = Catalog::Loading(receiver);
        }
    }

    fn choices(&self, selected: &[String]) -> Vec<&InstalledApplication> {
        let Catalog::Loaded(applications) = &self.catalog else {
            return Vec::new();
        };
        let query = self.query();
        applications
            .iter()
            .filter(|application| {
                !selected.contains(&application.name)
                    && (query.is_empty()
                        || application.name.to_lowercase().contains(&query)
                        || application
                            .bundle_id
                            .as_deref()
                            .is_some_and(|bundle| bundle.to_lowercase().contains(&query)))
            })
            .take(10)
            .collect()
    }
}

// ---------------------------------------------------------------------------
// Edits

/// Opens or closes the picker.
pub(super) fn toggle_picker(ui: &mut Ui) {
    let applications = &mut ui.applications;
    applications.picker_open = !applications.picker_open;
    applications.error = None;
    applications.ensure_loaded();
    applications.search = TextEdit::default();
    applications.search.focused = applications.picker_open;
}

fn add_application(ui: &mut Ui, name: String) {
    if !ui.settings.labs.yolo_mode_apps.contains(&name) {
        ui.update(|settings| {
            let apps = &mut settings.labs.yolo_mode_apps;
            apps.push(name);
            apps.sort_by_key(|name| name.to_lowercase());
        });
    }
    close_picker(ui);
}

/// Closes the application picker, clearing its search.
pub(super) fn close_picker(ui: &mut Ui) {
    let applications = &mut ui.applications;
    applications.picker_open = false;
    applications.search = TextEdit::default();
    applications.highlight = Highlight::default();
}

/// Up and Down move the application search's highlight.
fn move_application_highlight(ui: &mut Ui, event: &rune::KeyEvent) -> bool {
    let query = ui.applications.query();
    let count = ui
        .applications
        .choices(&ui.settings.labs.yolo_mode_apps)
        .len();
    ui.applications.highlight.key(&event.key, &query, count)
}

/// Opens the native file dialog for an application the catalog does not
/// list: a macOS bundle, a Windows executable, or a Linux `.desktop` entry
/// or executable.
fn choose_application(ui: &mut Ui) {
    if !ui.live() || ui.applications.chooser.is_some() {
        return;
    }
    let waker = ui.waker.clone();
    ui.applications.chooser = Some(crate::desktop::file_dialog::open(
        application_dialog(),
        move || {
            if let Some(waker) = &waker {
                waker();
            }
        },
    ));
}

fn application_dialog() -> Dialog {
    let applications = |extensions| Filter {
        label: tr("Applications").into(),
        extensions,
    };
    let any_file = || Filter {
        label: tr("All files").into(),
        extensions: &["*"],
    };
    let (filters, directory) = if cfg!(target_os = "macos") {
        (vec![applications(&["app"])], Some("/Applications".into()))
    } else if cfg!(target_os = "windows") {
        (vec![applications(&["exe"]), any_file()], None)
    } else {
        (vec![applications(&["desktop"]), any_file()], None)
    };
    Dialog {
        title: tr("Add Application").into(),
        target: DialogTarget::File(filters),
        directory,
    }
}

/// Adds what the file dialog returned: the application joins
/// the catalog and the list.
pub(super) fn poll_chooser(ui: &mut Ui) -> bool {
    let Some(choice) = ui.applications.chooser.as_ref().and_then(Pending::poll) else {
        return false;
    };
    ui.applications.chooser = None;
    chosen_application(ui, application_from(choice));
    true
}

fn application_from(choice: Choice) -> ChosenApplication {
    choice.and_then(|path| {
        path.map(|path| {
            crate::application_catalog::metadata(&path).map_err(|error| format!("{error:#}"))
        })
        .transpose()
    })
}

pub(super) fn chosen_application(ui: &mut Ui, result: ChosenApplication) {
    match result {
        Ok(Some(application)) => {
            let name = application.name.clone();
            match &mut ui.applications.catalog {
                Catalog::Loaded(applications) => {
                    crate::application_catalog::insert(applications, application);
                }
                applications => *applications = Catalog::Loaded(vec![application]),
            }
            ui.applications.error = None;
            add_application(ui, name);
        }
        Ok(None) => {}
        Err(error) => ui.applications.error = Some(error),
    }
}

// ---------------------------------------------------------------------------
// View

/// One chosen application: its icon once the catalog lists it, its name,
/// and a remove button.
pub(super) fn application_chip(
    ui: &Ui,
    p: Paint,
    index: usize,
    name: &str,
    remove: impl Fn(&mut Ui) + 'static,
) -> El {
    let icon = ui.applications.named_icon(name);
    row()
        .key(format!("application{index}"))
        .h(24.0)
        .pl(if icon.is_some() { 4.0 } else { 8.0 })
        .gap(if icon.is_some() { 4.0 } else { 2.0 })
        .center_y()
        .radius(p.k.radius.sm)
        .fill(p.k.c.layer_02)
        .children(icon.map(|icon| application_icon("icon", &icon, 16.0)))
        .child(
            text(name.to_owned())
                .key("name")
                .font(p.k.ty.small_medium)
                .color(p.text()),
        )
        .child(remove_button(p, ControlSize::Small, remove))
}

/// The catalog search, results, and Choose a file…, floating under the
/// element keyed `anchor` (the + that opened it); `selected` is what the list
/// already has. Picking an app, a click outside, or Escape closes it.
pub(super) fn application_picker(
    ui: &Ui,
    p: Paint,
    selected: &[String],
    anchor: &'static str,
    layer: &mut Vec<El>,
) {
    let c = &p.k.c;
    let search = TextInput::new(&ui.applications.search)
        .placeholder(tr("Search applications"))
        .leading_icon(p.k.glyph.search)
        .width(None)
        .on_edit(|ui: &mut Ui| &mut ui.applications.search)
        .on_key(|ui: &mut Ui, event: &rune::KeyEvent, _: &mut Tx| {
            move_application_highlight(ui, event)
        })
        .on_submit(|ui: &mut Ui, _: &mut Tx| {
            let picked = {
                let query = ui.applications.query();
                let choices = ui.applications.choices(&ui.settings.labs.yolo_mode_apps);
                ui.applications
                    .highlight
                    .index(&query, choices.len())
                    .map(|index| choices[index].name.clone())
            };
            if let Some(name) = picked {
                add_application(ui, name);
            }
        })
        .build(p.k)
        .key("application-search");
    let choices = ui.applications.choices(selected);
    let query = ui.applications.query();
    let highlighted = ui.applications.highlight.index(&query, choices.len());
    let status = match &ui.applications.catalog {
        Catalog::NotLoaded | Catalog::Loading(_) => Some(tr("Finding applications…").to_string()),
        Catalog::Loaded(all) if all.is_empty() => Some(tr("No applications found.").to_string()),
        Catalog::Loaded(_) if choices.is_empty() && !query.is_empty() => {
            Some(tr_fill("No applications match \"{}\".", &query))
        }
        Catalog::Loaded(_) => None,
    };
    let mut results = col().key("application-results");
    for (index, application) in choices.into_iter().enumerate() {
        let name = application.name.clone();
        let location = application
            .path
            .parent()
            .map_or_else(String::new, |path| path.display().to_string());
        let fill = if highlighted == Some(index) {
            c.hover
        } else {
            rune::Color::TRANSPARENT
        };
        results = results.child(
            row()
                .key(format!("available{index}"))
                .fill(fill)
                .role("button")
                .label(application.name.clone())
                .px(8.0)
                .py(6.0)
                .gap(10.0)
                .center_y()
                .radius(p.k.radius.sm)
                .hover(c.hover)
                .press(c.pressed)
                .on_press(move |ui: &mut Ui| add_application(ui, name.clone()))
                .child(match ui.applications.icon(&application.path) {
                    Some(icon) => application_icon("icon", &icon, ICON_SIZE),
                    None => monogram(p, &application.name, ICON_SIZE),
                })
                .child(
                    col()
                        .key("copy")
                        .grow(1.0)
                        .shrink()
                        .child(
                            text(application.name.clone())
                                .key("name")
                                .font(p.k.ty.ui_medium)
                                .color(p.text())
                                .truncate(),
                        )
                        .child(
                            text(location)
                                .key("location")
                                .font(p.k.ty.small)
                                .color(p.muted())
                                .truncate(),
                        ),
                ),
        );
    }
    let mut picker = col()
        .key("application-picker")
        .role("dialog")
        .label(tr("Add application"))
        .focus_return(anchor)
        .modal(true, close_picker)
        .w(PICKER_WIDTH)
        .shrink()
        .min_h(0.0)
        .padding(8.0)
        .gap(6.0)
        .radius(p.k.radius.md)
        .fill(c.layer_01)
        .child(search)
        .children(ui.applications.error.as_ref().map(|error| {
            text(error.clone())
                .key("application-error")
                .font(DESCRIPTION)
                .color(p.danger())
                .px(8.0)
                .wrap()
        }))
        .children(status.map(|status| {
            text(status)
                .key("status")
                .font(DESCRIPTION)
                .color(p.muted())
                .px(8.0)
                .py(6.0)
        }))
        .child(
            col()
                .key("viewport")
                .shrink()
                .min_h(0.0)
                .max_h(PICKER_RESULTS_HEIGHT)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(results),
        )
        .child(row().key("picker-actions").child(choose_file_button(p)))
        .anchored_fit(anchor, Side::Bottom, Align::Start, 4.0);
    for shadow in &p.k.elevation.floating {
        picker = picker.box_shadow(*shadow);
    }
    layer.push(
        el().key("application-picker-scrim")
            .role("none")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .on_press(close_picker),
    );
    layer.push(picker);
}

const PICKER_WIDTH: f32 = 340.0;
const PICKER_RESULTS_HEIGHT: f32 = 320.0;

/// "Choose a file…" opens the native file dialog.
fn choose_file_button(p: Paint) -> El {
    button(
        p,
        "choose-application-file",
        tr("Choose a file…"),
        ButtonKind::Secondary,
        |ui: &mut Ui, _| choose_application(ui),
    )
}

fn application_icon(key: impl Into<String>, icon: &rune::Pixels, size: f32) -> El {
    el().key(key.into())
        .size(size, size)
        .pixels_fit(icon, rune::SurfaceFit::Fit)
}

/// An app's initial on a tinted square, while its icon loads or when it has
/// none.
fn monogram(p: Paint, name: &str, size: f32) -> El {
    let letter = name
        .chars()
        .find(|c| c.is_alphanumeric())
        .map_or("?".into(), |c| c.to_uppercase().to_string());
    row()
        .key("monogram")
        .size(size, size)
        .center()
        .radius(p.k.radius.sm)
        .fill(p.k.c.layer_03)
        .child(
            text(letter)
                .key("letter")
                .font(p.k.ty.small_medium)
                .color(p.text()),
        )
}
