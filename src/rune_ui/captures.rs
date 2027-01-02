//! Annotate's annotations as unified History lists them. A row opens its
//! movie or picture in the default app, and offers Copy, Reveal, and Move to
//! Trash.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rune::{El, Icon};

use super::Ui;
use super::controls::Paint;
use super::list_detail as ld;
use crate::desktop::i18n::tr;
use crate::history::annotations::Annotation;

pub(super) static FINDER_ICON: &Icon = &rune_theme_opencode::icons::FOLDER;

/// The row whose copy just reached the clipboard, set by the copying thread.
static COPIED: Mutex<Option<u64>> = Mutex::new(None);

/// An annotation's words, else a name.
pub(super) fn title(annotation: &Annotation) -> String {
    let words = annotation
        .words
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if !words.is_empty() {
        return words;
    }
    annotation.app.clone().unwrap_or_else(|| {
        annotation
            .bundle
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default()
    })
}

/// What Show in Finder points at: an annotation's movie, else its picture,
/// else its bundle.
fn file(annotation: &Annotation) -> &Path {
    open_target(annotation).unwrap_or(&annotation.bundle)
}

#[derive(Default)]
pub(super) struct CapturesPane {
    pub(super) confirm_trash: Option<(u64, PathBuf)>,
    pub(super) entries: Vec<Annotation>,
    /// Bumped whenever `entries` changes.
    pub(super) entries_version: u64,
    /// Decodes the pictures off the window's thread; the window sets it.
    cache: Option<rune::ImageCache>,
    /// Larger pictures for the unified History's detail, decoded from the
    /// files; a fixture fills them directly.
    #[cfg(enbate7_capture)]
    pictures: RefCell<HashMap<u64, rune::Image>>,
    /// The entry whose Copy was pressed last.
    copied: Option<u64>,
    /// A fixture: its entries and pictures are set, never read.
    pub(super) fixture: bool,
}

impl CapturesPane {
    pub(super) fn set_cache(&mut self, cache: rune::ImageCache) {
        self.cache = Some(cache);
    }

    /// `annotation`'s picture at `width` points, for unified History's
    /// detail.
    #[cfg(enbate7_capture)]
    pub(super) fn picture(&self, annotation: &Annotation, width: f32) -> Option<rune::Pixels> {
        if let Some(image) = self.pictures.borrow().get(&annotation.id)
            && image.is_ready()
            && image.error().is_none()
        {
            return Some(image.pixels().clone());
        }
        let cache = self.cache.as_ref()?;
        let image: rune::Image = cache.file(annotation.picture.clone()?, width, 2.0);
        (image.is_ready() && image.error().is_none()).then(|| image.pixels().clone())
    }

    /// Shows a copy that reached the clipboard.
    pub(super) fn poll(&mut self) -> bool {
        let copied = COPIED.lock().unwrap_or_else(|e| e.into_inner()).take();
        let changed = copied.is_some();
        if copied.is_some() {
            self.copied = copied;
        }
        changed
    }

    /// Annotation `id`, with its words.
    pub(super) fn annotation(&self, id: u64) -> Option<&Annotation> {
        self.entries.iter().find(|annotation| annotation.id == id)
    }

    /// Puts a word right in annotation `id`, in its files and in the list.
    #[cfg(enbate7_capture)]
    pub(super) fn fix_annotation(
        &mut self,
        id: u64,
        replace: impl Fn(&str) -> String,
    ) -> anyhow::Result<()> {
        let fixture = self.fixture;
        let Some(annotation) = self.entries.iter_mut().find(|entry| entry.id == id) else {
            return Ok(());
        };
        if !fixture {
            crate::capture_host::english::fix(&annotation.bundle, &replace)?;
        }
        annotation.words = replace(&annotation.words);
        self.copied = None;
        self.entries_version += 1;
        Ok(())
    }

    /// Puts a word right in what was heard in annotation `id`.
    #[cfg(enbate7_capture)]
    pub(super) fn fix_heard(
        &mut self,
        id: u64,
        replace: impl Fn(&str) -> String,
    ) -> anyhow::Result<()> {
        let fixture = self.fixture;
        let Some(annotation) = self.entries.iter_mut().find(|entry| entry.id == id) else {
            return Ok(());
        };
        let Some(heard) = &annotation.heard else {
            return Ok(());
        };
        let heard = replace(heard);
        if !fixture {
            crate::capture_host::english::fix_heard(&annotation.bundle, &replace)?;
        }
        annotation.heard = Some(heard);
        self.entries_version += 1;
        Ok(())
    }

    /// Shows annotation `id`'s words as they were written again.
    #[cfg(enbate7_capture)]
    pub(super) fn rewritten(&mut self, id: u64, words: String) {
        if let Some(annotation) = self.entries.iter_mut().find(|entry| entry.id == id) {
            annotation.words = words;
            self.copied = None;
            self.entries_version += 1;
        }
    }

    /// An annotation with words said over it and a drawn picture, for scenes.
    pub(super) fn fixture() -> Self {
        let now = crate::history::now_ms();
        let bundle =
            PathBuf::from("/Users/alex/Library/Application Support/Scrawl/captures/1.scrawl");
        let annotation = Annotation {
            id: 4,
            manifest_id: "1".into(),
            movie: Some(bundle.join("recording.mp4")),
            bundle,
            at_ms: now - 20 * 60_000,
            duration_ms: 18_000,
            app: Some("Brave Browser".into()),
            words: "The send button overlaps the counter once the list scrolls.".into(),
            heard: None,
            timed: Vec::new(),
            sent_to: Some("Enbate7".into()),
            expired: false,
            picture: None,
        };
        let pane = Self {
            entries: vec![annotation],
            fixture: true,
            ..Self::default()
        };
        let cache = rune::ImageCache::new(std::sync::Arc::new(|| {}));
        #[cfg(enbate7_capture)]
        pane.pictures.borrow_mut().insert(
            4,
            cache.rgba(720, 450, fixture_thumbnail(720, 450, [190, 110, 50])),
        );
        Self {
            cache: Some(cache),
            ..pane
        }
    }

    /// No captures yet, for scenes.
    #[cfg(test)]
    pub(super) fn fixture_empty() -> Self {
        Self {
            fixture: true,
            ..Self::default()
        }
    }
}

/// A desktop-ish thumbnail: a light window on a backdrop of `rgb`.
fn fixture_thumbnail(w: u32, h: u32, [r, g, b]: [u8; 3]) -> Vec<u8> {
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let window = x > w / 6 && x < w * 5 / 6 && y > h / 5 && y < h * 4 / 5;
            let bar = window && y < h / 5 + h / 14;
            rgba.extend(match (window, bar) {
                (true, true) => [222, 222, 226, 255],
                (true, false) => [250, 250, 250, 255],
                _ => [r, g.saturating_add((40 * y / h) as u8), b, 255],
            });
        }
    }
    rgba
}

/// A movie's length as `0:13`, its part seconds rounded up.
pub(super) fn duration_label(ms: u64) -> String {
    let seconds = ms.div_ceil(1000);
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// What a row says under its title: the kind, and the movie's length or
/// that it has expired.
pub(super) fn meta(annotation: &Annotation) -> String {
    if annotation.expired {
        format!("{} · {}", tr("Annotation"), tr("Video expired"))
    } else if annotation.duration_ms > 0 {
        format!(
            "{} · {}",
            tr("Annotation"),
            duration_label(annotation.duration_ms)
        )
    } else {
        tr("Annotation").to_owned()
    }
}

/// Opens entry `id`'s movie or picture in its default app.
pub(super) fn open(ui: &mut Ui, id: u64) {
    if let Some(annotation) = ui.captures.annotation(id) {
        open_annotation(annotation);
    }
}

/// Opens an annotation's movie, or its picture once the movie has expired,
/// in its default app. Safe from any thread.
pub(super) fn open_annotation(annotation: &Annotation) {
    if let Some(path) = open_target(annotation)
        && let Err(error) = rune::open_path(path)
    {
        tracing::warn!(%error, "could not open the capture");
        crate::feedback::play(crate::feedback::Tone::Error);
    }
}

/// What a click opens: an annotation's movie, else its picture once the movie
/// expired.
/// An annotation with neither opens nothing rather than its package folder.
pub(super) fn open_target(annotation: &Annotation) -> Option<&Path> {
    annotation
        .movie
        .as_deref()
        .or(annotation.picture.as_deref())
}

/// Copies annotation `id` as Annotate would; its Copy shows a check
/// once the clipboard has it.
pub(super) fn copy(ui: &mut Ui, id: u64) {
    let Some(annotation) = ui.captures.annotation(id) else {
        return;
    };
    let bundle = annotation.bundle.clone();
    ui.captures.copied = None;
    let spawned = std::thread::Builder::new()
        .name("enbate7-capture-copy".into())
        .spawn(move || {
            #[cfg(target_os = "macos")]
            let outcome =
                objc2::rc::autoreleasepool(|_| crate::capture_host::copy_to_clipboard(&bundle));
            #[cfg(not(target_os = "macos"))]
            let outcome = crate::capture_host::copy_to_clipboard(&bundle);
            match outcome {
                Ok(()) => *COPIED.lock().unwrap_or_else(|e| e.into_inner()) = Some(id),
                Err(error) => {
                    tracing::warn!(error = format!("{error:#}"), "could not copy the capture");
                    crate::feedback::play(crate::feedback::Tone::Error);
                }
            }
        });
    if let Err(error) = spawned {
        tracing::warn!(%error, "could not copy the capture");
    }
}

/// Copies only annotation `id`'s words, or only its picture, for an app that
/// takes one thing from a full copy.
#[cfg(enbate7_capture)]
pub(super) fn copy_part(ui: &mut Ui, id: u64, picture: bool) {
    let Some(annotation) = ui.captures.annotation(id) else {
        return;
    };
    let bundle = annotation.bundle.clone();
    if ui.captures.fixture {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("enbate7-capture-copy".into())
        .spawn(move || {
            let copied = if picture {
                annotate_capture::handoff::copy_picture(&bundle)
            } else {
                annotate_capture::handoff::copy_words(&bundle)
            };
            if let Err(error) = copied {
                tracing::warn!(error = format!("{error:#}"), "could not copy the capture");
                crate::feedback::play(crate::feedback::Tone::Error);
            }
        });
    if let Err(error) = spawned {
        tracing::warn!(%error, "could not copy the capture");
    }
}

/// What the reveal action reads: Finder on macOS, the file manager's
/// folder (Explorer with the item selected, or its folder on Linux)
/// elsewhere.
pub(super) fn reveal_label() -> &'static str {
    if cfg!(target_os = "macos") {
        tr("Show in Finder")
    } else {
        tr("Show in folder")
    }
}

/// Shows annotation `id`'s file selected in Finder or Explorer, or opens its
/// folder on Linux.
pub(super) fn reveal(ui: &mut Ui, id: u64) {
    if let Some(annotation) = ui.captures.annotation(id) {
        crate::desktop::files::reveal(file(annotation));
    }
}

/// Arms two-step confirmation on the first click, and moves annotation `id`'s
/// bundle to the Trash on the confirming click.
pub(super) fn trash(ui: &mut Ui, id: u64) {
    let Some(at) = ui.captures.entries.iter().position(|entry| entry.id == id) else {
        return;
    };
    let target = (id, ui.captures.entries[at].bundle.clone());
    if ui.captures.confirm_trash.take().as_ref() != Some(&target) {
        ui.captures.confirm_trash = Some(target);
        return;
    }
    let bundle = ui.captures.entries.remove(at).bundle;
    ui.captures.entries_version = ui.captures.entries_version.wrapping_add(1);
    if !ui.captures.fixture {
        move_to_trash(bundle);
    }
}

/// Moves a capture to the Trash on a thread of its own, and out of the lists
/// it was read into.
fn move_to_trash(path: PathBuf) {
    let spawned = std::thread::Builder::new()
        .name("enbate7-card-trash".into())
        .spawn(move || {
            #[cfg(target_os = "macos")]
            let moved =
                objc2::rc::autoreleasepool(|_| crate::desktop::files::move_to_trash(&path).is_ok());
            #[cfg(not(target_os = "macos"))]
            let moved = crate::desktop::files::move_to_trash(&path).is_ok();
            if moved {
                #[cfg(enbate7_capture)]
                crate::history::annotations::forget(&path);
            } else {
                tracing::warn!("could not trash the capture");
                crate::feedback::play(crate::feedback::Tone::Error);
            }
        });
    if let Err(error) = spawned {
        tracing::warn!(%error, "could not start enbate7-card-trash");
    }
}

/// The Copy action a unified History row shows in its hover, in the age's
/// place.
#[cfg(enbate7_capture)]
pub(super) fn copy_action(ui: &Ui, p: Paint, id: u64, in_row: bool) -> El {
    let copied = ui.captures.copied == Some(id);
    ld::row_action(
        p,
        if in_row { "row-copy" } else { "detail-copy" },
        if copied {
            p.k.glyph.check_small
        } else {
            ld::COPY_ICON
        },
        if copied { tr("Copied") } else { tr("Copy") },
        move |ui: &mut Ui, _| {
            if !super::history::rewrite::pending(ui, id) {
                copy(ui, id);
            }
        },
    )
    .opacity(super::history::rewrite::copy_opacity(ui, id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_movie_s_length_rounds_its_part_seconds_up() {
        assert_eq!(duration_label(12_400), "0:13");
        assert_eq!(duration_label(725_000), "12:05");
    }

    /// A click opens an annotation's movie, else its
    /// picture, and never its package folder.
    #[test]
    fn a_click_opens_the_movie_then_the_picture_never_the_package() {
        let pane = CapturesPane::fixture();
        let mut annotation = pane.entries[0].clone();
        let movie = annotation.movie.clone().expect("fixture movie");
        assert_eq!(open_target(&annotation), Some(movie.as_path()));

        annotation.movie = None;
        annotation.expired = true;
        let picture = annotation.bundle.join("frames/frame-01.png");
        annotation.picture = Some(picture.clone());
        assert_eq!(open_target(&annotation), Some(picture.as_path()));

        annotation.picture = None;
        assert_eq!(open_target(&annotation), None, "no package folder");
    }

    #[test]
    fn deleting_a_capture_asks_for_a_second_click() {
        let mut ui = super::super::scenes::portal_fixture();
        ui.captures = CapturesPane::fixture();
        let before = ui.captures.entries.len();
        let id = ui.captures.entries[0].id;
        trash(&mut ui, id);
        assert_eq!(ui.captures.entries.len(), before);
        assert_eq!(
            ui.captures.confirm_trash.as_ref().map(|(a, _)| *a),
            Some(id)
        );
        trash(&mut ui, id);
        assert_eq!(ui.captures.entries.len(), before - 1);
        assert!(ui.captures.confirm_trash.is_none());
    }
}
