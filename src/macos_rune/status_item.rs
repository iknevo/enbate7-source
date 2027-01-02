use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};

use color_eyre::eyre::{Result, eyre};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol, Sel};
use objc2::{AnyThread, DefinedClass, MainThreadOnly, msg_send, sel};
use objc2_app_kit::{
    NSCellImagePosition, NSEventModifierFlags, NSImage, NSMenu, NSMenuItem, NSStatusBar,
    NSStatusItem, NSVariableStatusItemLength,
};
use objc2_foundation::{MainThreadMarker, NSData, NSObject, NSSize, NSString};

use crate::app_settings::{AppSettings, HotkeyBinding};
use crate::desktop::i18n::{menu_label as label, tr, tr_fill};
use crate::transcription::models::TranscriptionModelId;

mod dictate;
mod icons;
mod model_menu;
mod vocabulary_menu;

use icons::MenuIcon;
use model_menu::model_from_tag;
pub use model_menu::update_transcription;
use vocabulary_menu::refresh_vocabulary;

const ENBATE7_IDLE_ICON_PNG: &[u8] =
    include_bytes!("../../assets/icons/enbate7-menubar-idle@2x.png");
const STATUS_ICON_POINTS: f64 = 18.0;

#[derive(Clone, Debug, PartialEq)]
pub enum StatusItemAction {
    /// The window on the page it last showed.
    OpenWindow,
    OpenSettings,
    OpenModels,
    /// Labs › Vocabulary menu: the Vocabulary sheet, with a new focused term
    /// row at its end.
    AddVocabularyTerm,
    /// Labs › Vocabulary menu: the Vocabulary sheet alone.
    OpenVocabulary,
    /// Labs › Dictate from menu bar: start a dictation, or stop the one recording.
    ToggleDictation,
    SelectModel(TranscriptionModelId),
    CancelModelPreparation,
    PasteLast,
    /// Labs › Copy dictation audio: the newest kept recording as a file on
    /// the clipboard.
    CopyLastDictationAudio,
    /// Copy History entry `id` (Labs › Copy recent dictations).
    CopyRecentDictation(u64),
    /// Pause Enbate7, or Resume Enbate7 while shortcuts are suspended (Labs › Pause
    /// from menu bar).
    TogglePause,
    /// Start or stop an annotation (Annotate on and Scrawl.app not owning it).
    ToggleAnnotate,
    /// The update item: check, download, or restart into an update.
    Update,
    Quit,
}

#[derive(Debug)]
struct StatusItemTargetIvars {
    actions: SyncSender<StatusItemAction>,
}

objc2::define_class!(
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = StatusItemTargetIvars]
    struct StatusItemTarget;

    unsafe impl NSObjectProtocol for StatusItemTarget {}

    impl StatusItemTarget {
        #[unsafe(method(openWindow:))]
        fn open_window(&self, _sender: &AnyObject) {
            let _ = self.ivars().actions.try_send(StatusItemAction::OpenWindow);
        }

        #[unsafe(method(openSettings:))]
        fn open_settings(&self, _sender: &AnyObject) {
            let _ = self.ivars().actions.try_send(StatusItemAction::OpenSettings);
        }

        #[unsafe(method(openModels:))]
        fn open_models(&self, _sender: &AnyObject) {
            let _ = self.ivars().actions.try_send(StatusItemAction::OpenModels);
        }

        #[unsafe(method(addVocabularyTerm:))]
        fn add_vocabulary_term(&self, _sender: &AnyObject) {
            let _ = self
                .ivars()
                .actions
                .try_send(StatusItemAction::AddVocabularyTerm);
        }

        #[unsafe(method(openVocabulary:))]
        fn open_vocabulary(&self, _sender: &AnyObject) {
            let _ = self
                .ivars()
                .actions
                .try_send(StatusItemAction::OpenVocabulary);
        }

        #[unsafe(method(selectModel:))]
        fn select_model(&self, sender: &NSMenuItem) {
            if let Some(model) = model_from_tag(sender.tag()) {
                let _ = self.ivars().actions.try_send(StatusItemAction::SelectModel(model));
            }
        }

        #[unsafe(method(cancelModelPreparation:))]
        fn cancel_model_preparation(&self, _sender: &AnyObject) {
            let _ = self.ivars().actions.try_send(StatusItemAction::CancelModelPreparation);
        }

        #[unsafe(method(pasteLast:))]
        fn paste_last(&self, _sender: &AnyObject) {
            let _ = self.ivars().actions.try_send(StatusItemAction::PasteLast);
        }

        #[unsafe(method(copyLastDictationAudio:))]
        fn copy_last_dictation_audio(&self, _sender: &AnyObject) {
            let _ = self
                .ivars()
                .actions
                .try_send(StatusItemAction::CopyLastDictationAudio);
        }

        #[unsafe(method(copyRecentDictation:))]
        fn copy_recent_dictation(&self, sender: &NSMenuItem) {
            if let Ok(id) = u64::try_from(sender.tag()) {
                let _ = self
                    .ivars()
                    .actions
                    .try_send(StatusItemAction::CopyRecentDictation(id));
            }
        }

        /// The status menu's delegate: it is about to open.
        #[unsafe(method(menuNeedsUpdate:))]
        fn menu_needs_update(&self, _menu: &NSMenu) {
            relabel();
            refresh_recent_dictations();
            refresh_vocabulary();
            refresh_copy_dictation_audio();
            update_pause();
            update_software(&crate::macos_rune::update_status());
            refresh_annotate();
            refresh_status_button();
            dictate::refresh();
        }

        #[unsafe(method(menuWillOpen:))]
        fn menu_will_open(&self, _menu: &NSMenu) {
            MENU_OPEN.store(true, Ordering::Release);
            crate::macos_rune::wake_pump();
        }

        #[unsafe(method(menuDidClose:))]
        fn menu_did_close(&self, _menu: &NSMenu) {
            MENU_OPEN.store(false, Ordering::Release);
            crate::macos_rune::wake_pump();
        }

        /// Copy Last Dictation Audio is dimmed while no kept recording can be
        /// copied; every other item stays enabled.
        #[unsafe(method(validateMenuItem:))]
        fn validate_menu_item(&self, item: &NSMenuItem) -> bool {
            match item.action() {
                Some(action) if action == sel!(toggleDictation:) => dictate::enabled(),
                Some(action) if action == sel!(copyLastDictationAudio:) => {
                    copy_last_dictation_audio_enabled()
                }
                _ => true,
            }
        }

        #[unsafe(method(toggleDictation:))]
        fn toggle_dictation(&self, _sender: &AnyObject) {
            let _ = self.ivars().actions.try_send(StatusItemAction::ToggleDictation);
        }

        /// Labs › Pause from menu bar: every capture shortcut goes inert, or
        /// comes back once the keyboard is neutral.
        #[unsafe(method(togglePause:))]
        fn toggle_pause(&self, _sender: &AnyObject) {
            let _ = self.ivars().actions.try_send(StatusItemAction::TogglePause);
        }

        #[unsafe(method(toggleAnnotate:))]
        fn toggle_annotate(&self, _sender: &AnyObject) {
            let _ = self.ivars().actions.try_send(StatusItemAction::ToggleAnnotate);
        }

        #[unsafe(method(checkForUpdates:))]
        fn check_for_updates(&self, _sender: &AnyObject) {
            let _ = self
                .ivars()
                .actions
                .try_send(StatusItemAction::Update);
        }

        #[unsafe(method(quit:))]
        fn quit(&self, _sender: &AnyObject) {
            let _ = self.ivars().actions.try_send(StatusItemAction::Quit);
        }
    }
);

impl StatusItemTarget {
    fn new(actions: SyncSender<StatusItemAction>, mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(StatusItemTargetIvars { actions });
        unsafe { msg_send![super(this), init] }
    }
}

/// One row of the status menu, top to bottom: things to do, then the app.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Row {
    /// Labs › Dictate from menu bar: hidden until the menu opens with it on.
    Dictate,
    /// Labs › Pause from menu bar: hidden until the menu opens with it on.
    PauseEnbate7,
    /// Annotate (or Stop Annotating while recording), shown while Annotate is
    /// on and Scrawl.app is not owning it.
    Annotate,
    PasteLast,
    /// Labs › Copy dictation audio: hidden until the menu opens with it on.
    CopyLastDictationAudio,
    /// Labs › Copy recent dictations: hidden until the menu opens with it on.
    CopyRecentDictation,
    SpeechModel,
    /// Labs › Vocabulary menu: hidden until the menu opens with it on.
    Vocabulary,
    Separator,
    Open,
    Settings,
    Update,
    Quit,
}

const ROWS: [Row; 13] = [
    Row::Dictate,
    Row::PauseEnbate7,
    Row::Annotate,
    Row::PasteLast,
    Row::CopyLastDictationAudio,
    Row::CopyRecentDictation,
    Row::SpeechModel,
    Row::Vocabulary,
    Row::Separator,
    Row::Open,
    Row::Settings,
    Row::Update,
    Row::Quit,
];

impl Row {
    /// The title it is built with, in the interface language; `None` for
    /// a separator.
    fn title(self) -> Option<String> {
        Some(match self {
            Row::Separator => return None,
            Row::Dictate => dictate::title(false),
            Row::PauseEnbate7 => pause_title(false),
            Row::Annotate => annotate_title(false),
            #[cfg(enbate7_capture)]
            Row::PasteLast => label("Paste Last", tr("Paste last")),
            #[cfg(not(enbate7_capture))]
            Row::PasteLast => label("Paste Last Dictation", tr("Paste last dictation")),
            Row::CopyLastDictationAudio => {
                label("Copy Last Dictation Audio", tr("Copy last dictation audio"))
            }
            Row::CopyRecentDictation => {
                label("Copy Recent Dictation", tr("Copy recent dictations"))
            }
            Row::SpeechModel => label("Speech Model", tr("Speech model")),
            Row::Vocabulary => label("Vocabulary", tr("Vocabulary")),
            Row::Open => tr_fill("Open {}", crate::app_paths::app_name()),
            Row::Settings => label("Settings…", tr("Settings")),
            Row::Update => update_title(&crate::desktop::host::DesktopUpdateStatus::Checking),
            Row::Quit => tr_fill("Quit {}", crate::app_paths::app_name()),
        })
    }

    /// Rows whose title follows state, set by their own update.
    fn titled_by_state(self) -> bool {
        matches!(
            self,
            Row::Dictate | Row::PauseEnbate7 | Row::Annotate | Row::Update
        )
    }

    fn action(self) -> Option<Sel> {
        Some(match self {
            Row::Dictate => sel!(toggleDictation:),
            Row::PauseEnbate7 => sel!(togglePause:),
            Row::Annotate => sel!(toggleAnnotate:),
            Row::PasteLast => sel!(pasteLast:),
            Row::CopyLastDictationAudio => sel!(copyLastDictationAudio:),
            Row::Open => sel!(openWindow:),
            Row::Settings => sel!(openSettings:),
            Row::Update => sel!(checkForUpdates:),
            Row::Quit => sel!(quit:),
            Row::Separator | Row::CopyRecentDictation | Row::SpeechModel | Row::Vocabulary => {
                return None;
            }
        })
    }

    /// A fixed ⌘ key equivalent. Paste Last Dictation follows the saved
    /// binding instead ([`update_paste_last`]).
    fn command_key(self) -> Option<&'static str> {
        match self {
            Row::Settings => Some(","),
            Row::Quit => Some("q"),
            _ => None,
        }
    }

    /// Rows shown only by a setting or a Lab, from the first refresh on.
    fn starts_hidden(self) -> bool {
        matches!(
            self,
            Row::Dictate
                | Row::PauseEnbate7
                | Row::Annotate
                | Row::CopyLastDictationAudio
                | Row::CopyRecentDictation
                | Row::Vocabulary
        )
    }

    /// Selective SF Symbol for this row; Open, Settings, Update, and Quit stay
    /// icon-free.
    fn icon(self) -> Option<MenuIcon> {
        Some(match self {
            Row::Dictate => MenuIcon::Dictate,
            Row::PauseEnbate7 => MenuIcon::PauseEnbate7,
            Row::Annotate => MenuIcon::Annotate,
            Row::PasteLast => MenuIcon::PasteLast,
            Row::CopyLastDictationAudio => MenuIcon::CopyAudio,
            Row::CopyRecentDictation => MenuIcon::CopyRecent,
            Row::SpeechModel => MenuIcon::SpeechModel,
            Row::Vocabulary => MenuIcon::Vocabulary,
            _ => return None,
        })
    }
}

/// A menu item's key equivalent: the key and its modifiers.
#[derive(Clone, Debug, Eq, PartialEq)]
struct KeyEquivalent {
    key: String,
    modifiers: NSEventModifierFlags,
}

/// What Paste Last Dictation shows for the saved binding: nothing when it is
/// unbound, modifier-only, or a key a menu can't name (a mouse button).
fn paste_last_key(binding: Option<&HotkeyBinding>) -> Option<KeyEquivalent> {
    let binding = binding?;
    let key = menu_key(&binding.key.as_ref()?.label)?;
    let shortcut = binding.modifiers;
    let mut modifiers = NSEventModifierFlags::empty();
    for (held, flag) in [
        (shortcut.control.is_some(), NSEventModifierFlags::Control),
        (shortcut.option.is_some(), NSEventModifierFlags::Option),
        (shortcut.shift.is_some(), NSEventModifierFlags::Shift),
        (shortcut.command.is_some(), NSEventModifierFlags::Command),
    ] {
        if held {
            modifiers |= flag;
        }
    }
    Some(KeyEquivalent { key, modifiers })
}

/// The key equivalent string for a keycap label: one character in lowercase
/// (the modifier mask carries Shift), Space, or F1 to F20.
fn menu_key(label: &str) -> Option<String> {
    let mut characters = label.chars();
    if let (Some(character), None) = (characters.next(), characters.next()) {
        return Some(character.to_lowercase().collect());
    }
    if label == "Space" {
        return Some(" ".into());
    }
    let number = label.strip_prefix('F')?.parse::<u32>().ok()?;
    // NSF1FunctionKey and on.
    (1..=20)
        .contains(&number)
        .then(|| char::from_u32(0xF704 + number - 1))
        .flatten()
        .map(String::from)
}

/// The Speech Model submenu's fixed items, with their titles.
fn no_models() -> String {
    tr("No downloaded models").into()
}

fn cancel_switch() -> String {
    label("Cancel Model Switch", tr("Cancel model switch"))
}

fn switch_failed() -> String {
    tr("Model switch failed — open Settings…").into()
}

fn manage_models() -> String {
    label("Manage Models…", tr("Manage models"))
}

fn managed_updates() -> String {
    label(
        crate::updater::MANAGED_LABEL,
        tr("Updates managed by your organization"),
    )
}

struct StatusItemController {
    item: Retained<NSStatusItem>,
    /// Labs › Dictate from menu bar's row and the title on it now.
    dictate: Retained<NSMenuItem>,
    dictate_title: RefCell<String>,
    annotate: Retained<NSMenuItem>,
    annotate_state: RefCell<(Option<bool>, String, Option<KeyEquivalent>)>,
    paste_last: Retained<NSMenuItem>,
    paste_last_key: RefCell<Option<KeyEquivalent>>,
    copy_last_dictation_audio: Retained<NSMenuItem>,
    pause: Retained<NSMenuItem>,
    pause_state: RefCell<(Option<bool>, String)>,
    recent: Retained<NSMenuItem>,
    recent_menu: Retained<NSMenu>,
    /// The row and the term items its menu-open refresh rebuilds
    /// (Labs › Vocabulary menu).
    vocabulary: Retained<NSMenuItem>,
    vocabulary_menu: Retained<NSMenu>,
    update: Option<Retained<NSMenuItem>>,
    update_title: RefCell<String>,
    _menu: Retained<NSMenu>,
    target: Retained<StatusItemTarget>,
    /// The Speech Model submenu and its model items, by tag
    /// (`model_menu::update_transcription` rebuilds them).
    models_menu: Retained<NSMenu>,
    model_items: RefCell<Vec<(TranscriptionModelId, Retained<NSMenuItem>)>>,
    model_empty: Retained<NSMenuItem>,
    model_preparing: Retained<NSMenuItem>,
    model_cancel: Retained<NSMenuItem>,
    model_error: Retained<NSMenuItem>,
    /// Items whose titles change only with the interface language, retitled
    /// as the menu opens.
    fixed: Vec<FixedTitle>,
}

/// A menu item and how to title it in the current interface language.
type FixedTitle = (Retained<NSMenuItem>, Box<dyn Fn() -> String>);

static MENU_OPEN: AtomicBool = AtomicBool::new(false);

pub fn is_menu_open() -> bool {
    MENU_OPEN.load(Ordering::Acquire)
}

thread_local! {
    static STATUS_ITEM: RefCell<Option<StatusItemController>> = const { RefCell::new(None) };
}

pub fn install() -> Result<Receiver<StatusItemAction>> {
    let mtm =
        MainThreadMarker::new().ok_or_else(|| eyre!("status item requires the main thread"))?;
    let (actions, receiver) = sync_channel(8);
    let target = StatusItemTarget::new(actions, mtm);
    let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str("Enbate7"));
    let recent_menu = NSMenu::initWithTitle(
        NSMenu::alloc(mtm),
        &NSString::from_str("Copy Recent Dictation"),
    );
    let models = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str("Speech Model"));
    models.setAutoenablesItems(false);
    let vocabulary = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str("Vocabulary"));
    vocabulary.setAutoenablesItems(false);
    let model_empty = add_item(&models, &target, &no_models(), sel!(openModels:), mtm);
    model_empty.setEnabled(false);
    models.addItem(&NSMenuItem::separatorItem(mtm));
    let model_preparing = add_item(&models, &target, "…", sel!(openModels:), mtm);
    model_preparing.setEnabled(false);
    model_preparing.setHidden(true);
    let model_cancel = add_item(
        &models,
        &target,
        &cancel_switch(),
        sel!(cancelModelPreparation:),
        mtm,
    );
    model_cancel.setHidden(true);
    let model_error = add_item(&models, &target, &switch_failed(), sel!(openModels:), mtm);
    model_error.setHidden(true);
    let manage = add_item(&models, &target, &manage_models(), sel!(openModels:), mtm);
    let mut fixed: Vec<FixedTitle> = vec![
        (model_empty.clone(), Box::new(no_models)),
        (model_cancel.clone(), Box::new(cancel_switch)),
        (model_error.clone(), Box::new(switch_failed)),
        (manage, Box::new(manage_models)),
    ];

    let update_managed = crate::updater::managed_by_policy();
    let mut rows = Vec::with_capacity(ROWS.len());
    for row in ROWS {
        let item = match (row, row.title()) {
            (_, None) => NSMenuItem::separatorItem(mtm),
            // An item without an action is shown disabled.
            (Row::Update, Some(_)) if update_managed => {
                let item = plain_item(&managed_updates(), mtm);
                fixed.push((item.clone(), Box::new(managed_updates)));
                item
            }
            (row, Some(title)) => match row.action() {
                Some(action) => action_item(&target, &title, action, mtm),
                None => {
                    let item = plain_item(&title, mtm);
                    match row {
                        Row::CopyRecentDictation => item.setSubmenu(Some(&recent_menu)),
                        Row::SpeechModel => item.setSubmenu(Some(&models)),
                        Row::Vocabulary => item.setSubmenu(Some(&vocabulary)),
                        _ => {}
                    }
                    item
                }
            },
        };
        icons::apply_icon(&item, row.icon());
        if let Some(key) = row.command_key() {
            item.setKeyEquivalent(&NSString::from_str(key));
            item.setKeyEquivalentModifierMask(NSEventModifierFlags::Command);
        }
        item.setHidden(row.starts_hidden());
        menu.addItem(&item);
        if !row.titled_by_state() && row.title().is_some() {
            fixed.push((
                item.clone(),
                Box::new(move || row.title().unwrap_or_default()),
            ));
        }
        rows.push((row, item));
    }
    let row = |wanted: Row| {
        rows.iter()
            .find(|(row, _)| *row == wanted)
            .map(|(_, item)| item.clone())
            .expect("every row is built")
    };

    let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
    let button = item
        .button(mtm)
        .ok_or_else(|| eyre!("status item button is unavailable"))?;
    let name = crate::app_paths::app_name();
    let symbol = status_bar_icon(ENBATE7_IDLE_ICON_PNG, name)?;
    button.setImage(Some(&symbol));
    button.setImagePosition(NSCellImagePosition::ImageLeading);
    // SAFETY: the target answers `menuNeedsUpdate:` and outlives the menu's
    // weak delegate reference (both live in STATUS_ITEM for the app's life).
    unsafe {
        let _: () = msg_send![&*menu, setDelegate: &*target];
    }
    item.setMenu(Some(&menu));
    // Labs › Hide menu bar icon: the item stays installed, only hidden.
    item.setVisible(!crate::labs::hide_menu_bar_icon());

    STATUS_ITEM.with(|status_item| {
        *status_item.borrow_mut() = Some(StatusItemController {
            item,
            dictate: row(Row::Dictate),
            dictate_title: RefCell::new(dictate::title(false)),
            annotate: row(Row::Annotate),
            annotate_state: RefCell::new((None, annotate_title(false), None)),
            paste_last: row(Row::PasteLast),
            paste_last_key: RefCell::new(None),
            copy_last_dictation_audio: row(Row::CopyLastDictationAudio),
            pause: row(Row::PauseEnbate7),
            pause_state: RefCell::new((None, pause_title(false))),
            recent: row(Row::CopyRecentDictation),
            recent_menu,
            vocabulary: row(Row::Vocabulary),
            vocabulary_menu: vocabulary,
            update: (!update_managed).then(|| row(Row::Update)),
            update_title: RefCell::new(Row::Update.title().unwrap_or_default()),
            _menu: menu,
            target,
            models_menu: models,
            model_items: RefCell::new(Vec::new()),
            model_empty,
            model_preparing,
            model_cancel,
            model_error,
            fixed,
        });
    });
    Ok(receiver)
}

fn status_bar_icon(png: &[u8], accessibility_description: &str) -> Result<Retained<NSImage>> {
    let data = NSData::with_bytes(png);
    let image = NSImage::initWithData(NSImage::alloc(), &data)
        .ok_or_else(|| eyre!("could not decode Enbate7 status item icon"))?;
    image.setSize(NSSize::new(STATUS_ICON_POINTS, STATUS_ICON_POINTS));
    image.setTemplate(true);
    image.setAccessibilityDescription(Some(&NSString::from_str(accessibility_description)));
    Ok(image)
}

fn plain_item(title: &str, mtm: MainThreadMarker) -> Retained<NSMenuItem> {
    unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            &NSString::from_str(title),
            None,
            &NSString::new(),
        )
    }
}

fn action_item(
    target: &StatusItemTarget,
    title: &str,
    action: Sel,
    mtm: MainThreadMarker,
) -> Retained<NSMenuItem> {
    let item = unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            &NSString::from_str(title),
            Some(action),
            &NSString::new(),
        )
    };
    unsafe { item.setTarget(Some(target)) };
    item
}

fn add_item(
    menu: &NSMenu,
    target: &StatusItemTarget,
    title: &str,
    action: Sel,
    mtm: MainThreadMarker,
) -> Retained<NSMenuItem> {
    let item = action_item(target, title, action, mtm);
    menu.addItem(&item);
    item
}

pub fn installed() -> bool {
    STATUS_ITEM.with(|controller| controller.borrow().is_some())
}

/// Labs › Pause from menu bar's row: Pause Enbate7 while shortcuts run, Resume
/// Enbate7 while they are paused or a resume waits for a neutral keyboard.
fn pause_title(suspended: bool) -> String {
    if suspended {
        tr("Resume Enbate7").into()
    } else {
        tr("Pause Enbate7").into()
    }
}

fn annotate_title(recording: bool) -> String {
    if recording {
        label("Stop Annotating", tr("Stop annotating"))
    } else {
        label("Annotate", tr("Annotate"))
    }
}

#[derive(Debug, Eq, PartialEq)]
struct AnnotateMenu {
    shown: bool,
    title: String,
    key: Option<KeyEquivalent>,
}

fn annotate_menu(settings: &AppSettings, scrawl_running: bool, recording: bool) -> AnnotateMenu {
    #[cfg(enbate7_capture)]
    let shown = !crate::policy::Policy::current().locks(crate::policy::Lock::Annotate)
        && (recording || (settings.capture.enabled && !scrawl_running));
    #[cfg(not(enbate7_capture))]
    let shown = {
        let _ = (settings, scrawl_running, recording);
        false
    };
    AnnotateMenu {
        shown,
        title: annotate_title(recording),
        key: shown
            .then(|| paste_last_key(Some(&settings.capture.hotkey)))
            .flatten(),
    }
}

/// How many dictations Copy Recent Dictation lists.
const RECENT_DICTATIONS: usize = 5;

/// A dictation on one menu line: whitespace and line breaks collapsed, then
/// cut to fit.
fn recent_title(text: &str) -> String {
    menu_title(&text.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// A title cut to one menu line.
fn menu_title(title: &str) -> String {
    const MAX_CHARS: usize = 48;
    let title = title.trim();
    if title.chars().count() <= MAX_CHARS {
        return title.into();
    }
    let cut = title.chars().take(MAX_CHARS - 1).collect::<String>();
    format!("{}…", cut.trim_end())
}

/// Rebuilds Copy Recent Dictation as the menu opens. History is read only
/// while Labs › Copy recent dictations is on; the item stays hidden while
/// it is off, History is off, or nothing is listed.
fn refresh_recent_dictations() {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let entries = if crate::labs::recent_dictations() {
        crate::macos_rune::runtime()
            .and_then(|runtime| runtime.history())
            .map(|history| history.recent(RECENT_DICTATIONS))
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    STATUS_ITEM.with(|controller| {
        let controller = controller.borrow();
        let Some(controller) = controller.as_ref() else {
            return;
        };
        controller.recent_menu.removeAllItems();
        let mut listed = false;
        for entry in &entries {
            let Ok(tag) = isize::try_from(entry.id) else {
                continue;
            };
            let item = add_item(
                &controller.recent_menu,
                &controller.target,
                &recent_title(&entry.final_text),
                sel!(copyRecentDictation:),
                mtm,
            );
            item.setTag(tag);
            listed = true;
        }
        controller.recent.setHidden(!listed);
    });
}

/// Retitles the fixed items as the menu opens, so a change of interface
/// language shows without a restart. Rows that follow state retitle with
/// their own updates.
fn relabel() {
    STATUS_ITEM.with(|controller| {
        let controller = controller.borrow();
        let Some(controller) = controller.as_ref() else {
            return;
        };
        for (item, title) in &controller.fixed {
            let title = title();
            if item.title().to_string() != title {
                item.setTitle(&NSString::from_str(&title));
            }
        }
    });
}

/// Shows Copy Last Dictation Audio while Labs › Copy dictation audio is on,
/// as the menu opens; `validateMenuItem:` dims it while nothing kept audio.
fn refresh_copy_dictation_audio() {
    let shown = crate::labs::copy_dictation_audio();
    STATUS_ITEM.with(|controller| {
        if let Some(controller) = controller.borrow().as_ref() {
            controller.copy_last_dictation_audio.setHidden(!shown);
        }
    });
}

/// Whether Copy Last Dictation Audio has a kept recording to copy: the lab
/// is on (the row is hidden otherwise) and the newest History entry that
/// kept its audio still has its WAV.
fn copy_last_dictation_audio_enabled() -> bool {
    crate::macos_rune::runtime()
        .and_then(|runtime| runtime.history())
        .as_ref()
        .and_then(crate::history::recordings::newest_copyable)
        .is_some()
}

/// Labs › Hide menu bar icon: shows or hides the icon as the lab says.
pub fn refresh_status_button() {
    STATUS_ITEM.with(|controller| {
        let controller = controller.borrow();
        let Some(controller) = controller.as_ref() else {
            return;
        };
        let shown = !crate::labs::hide_menu_bar_icon();
        if controller.item.isVisible() != shown {
            controller.item.setVisible(shown);
        }
    });
}

/// Shows Pause Enbate7 while Labs › Pause from menu bar is on, reads Resume Enbate7
/// while shortcuts are suspended, and resumes at once if the lab turned off
/// under a pause. The title follows the pause state itself, so it reads
/// Resume Enbate7 while a resume waits for a neutral keyboard too.
pub fn update_pause() {
    let on = crate::labs::pause_menu();
    if !on && crate::shortcut_pause::suspended() {
        crate::shortcut_pause::reconcile(false);
    }
    let title = pause_title(crate::shortcut_pause::suspended());
    STATUS_ITEM.with(|controller| {
        let controller = controller.borrow();
        let Some(controller) = controller.as_ref() else {
            return;
        };
        let mut state = controller.pause_state.borrow_mut();
        if state.0 != Some(on) {
            controller.pause.setHidden(!on);
            state.0 = Some(on);
        }
        if state.1 != title {
            controller.pause.setTitle(&NSString::from_str(&title));
            icons::apply_icon(
                &controller.pause,
                Some(if crate::shortcut_pause::suspended() {
                    MenuIcon::ResumeEnbate7
                } else {
                    MenuIcon::PauseEnbate7
                }),
            );
            state.1 = title;
        }
    });
}

fn update_title(status: &crate::desktop::host::DesktopUpdateStatus) -> String {
    crate::updater::menu_title(status)
}

fn apply_key_equivalent(item: &NSMenuItem, key: Option<&KeyEquivalent>) {
    let (equivalent, modifiers) = key
        .map(|key| (key.key.as_str(), key.modifiers))
        .unwrap_or(("", NSEventModifierFlags::empty()));
    item.setKeyEquivalent(&NSString::from_str(equivalent));
    item.setKeyEquivalentModifierMask(modifiers);
}

/// Shows Annotate (or Stop Annotating while recording) with its shortcut
/// while Annotate is on and Scrawl.app is not owning it.
pub fn update_annotate(settings: &AppSettings) {
    #[cfg(enbate7_capture)]
    let (scrawl_running, recording) = (
        crate::capture_host::scrawl_running(),
        crate::capture_host::snapshot().recording.is_some(),
    );
    #[cfg(not(enbate7_capture))]
    let (scrawl_running, recording) = (false, false);
    let menu = annotate_menu(settings, scrawl_running, recording);
    STATUS_ITEM.with(|c| {
        let c = c.borrow();
        let Some(c) = c.as_ref() else { return };
        let mut state = c.annotate_state.borrow_mut();
        if state.0 != Some(menu.shown) {
            c.annotate.setHidden(!menu.shown);
            state.0 = Some(menu.shown);
        }
        if state.1 != menu.title {
            c.annotate.setTitle(&NSString::from_str(&menu.title));
            state.1 = menu.title;
        }
        if state.2 != menu.key {
            apply_key_equivalent(&c.annotate, menu.key.as_ref());
            state.2 = menu.key;
        }
    });
}

fn refresh_annotate() {
    if let Some(published) = crate::macos_rune::runtime().and_then(|r| r.published()) {
        update_annotate(&published.settings);
        update_paste_last(&published.settings);
    }
}

/// Shows the saved Paste Last binding beside Paste Last Dictation, or
/// nothing when it is unbound.
pub fn update_paste_last(settings: &AppSettings) {
    let key = paste_last_key(settings.paste_last_hotkey.as_ref());
    STATUS_ITEM.with(|c| {
        let c = c.borrow();
        let Some(c) = c.as_ref() else { return };
        if *c.paste_last_key.borrow() != key {
            apply_key_equivalent(&c.paste_last, key.as_ref());
            c.paste_last_key.replace(key);
        }
    });
}

/// Retitles the update item after the updater's status, so an update ready
/// or available stays reachable from the menu bar.
pub fn update_software(status: &crate::desktop::host::DesktopUpdateStatus) {
    let title = update_title(status);
    STATUS_ITEM.with(|controller| {
        let controller = controller.borrow();
        let Some(controller) = controller.as_ref() else {
            return;
        };
        if let Some(item) = &controller.update
            && *controller.update_title.borrow() != title
        {
            item.setTitle(&NSString::from_str(&title));
            controller.update_title.replace(title);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::vocabulary_menu::{add_vocabulary_term, open_vocabulary, vocabulary_list};
    use super::*;
    use crate::dictation::vocabulary::VocabularyEntry;

    #[test]
    fn the_menu_reads_actions_then_the_app() {
        let titles = ROWS
            .iter()
            .map(|row| row.title().unwrap_or_else(|| "—".into()))
            .collect::<Vec<_>>();
        assert_eq!(
            titles,
            [
                "Start Dictation".to_string(),
                "Pause Enbate7".into(),
                "Annotate".into(),
                "Paste Last".into(),
                "Copy Last Dictation Audio".into(),
                "Copy Recent Dictation".into(),
                "Speech Model".into(),
                "Vocabulary".into(),
                "—".into(),
                format!("Open {}", crate::app_paths::app_name()),
                "Settings…".into(),
                "Check for Updates…".into(),
                format!("Quit {}", crate::app_paths::app_name()),
            ]
        );
        assert_eq!(Row::Settings.command_key(), Some(","));
        assert_eq!(Row::Quit.command_key(), Some("q"));
        // Every row with neither a submenu nor a separator does something.
        for row in ROWS {
            let opens_submenu = matches!(
                row,
                Row::CopyRecentDictation | Row::SpeechModel | Row::Vocabulary
            );
            assert_eq!(
                row.action().is_some(),
                row.title().is_some() && !opens_submenu,
                "{row:?}"
            );
        }
    }

    #[test]
    fn paste_last_shows_the_saved_binding_or_nothing() {
        let default = paste_last_key(Some(&HotkeyBinding::paste_last_default())).unwrap();
        assert_eq!(default.key, "v");
        assert_eq!(
            default.modifiers,
            NSEventModifierFlags::Option | NSEventModifierFlags::Shift
        );
        assert_eq!(paste_last_key(None), None);
        let modifier_only = HotkeyBinding {
            key: None,
            ..HotkeyBinding::paste_last_default()
        };
        assert_eq!(paste_last_key(Some(&modifier_only)), None);
        let mut with_fn = HotkeyBinding::paste_last_default();
        with_fn.modifiers.function = true;
        assert_eq!(
            paste_last_key(Some(&with_fn)).unwrap().modifiers,
            NSEventModifierFlags::Option | NSEventModifierFlags::Shift
        );
        assert_eq!(menu_key("F12").as_deref(), Some("\u{F70F}"));
        assert_eq!(menu_key("Space").as_deref(), Some(" "));
        assert_eq!(menu_key(","), Some(",".into()));
        assert_eq!(menu_key("Mouse 4"), None);
        assert_eq!(menu_key("F99"), None);
    }

    #[cfg(enbate7_capture)]
    #[test]
    fn annotate_menu_shows_shortcut_when_enabled_and_hides_for_scrawl() {
        let mut settings = AppSettings::default();
        settings.capture.enabled = true;
        let idle = annotate_menu(&settings, false, false);
        assert!(idle.shown);
        assert_eq!(idle.title, "Annotate");
        let key = idle.key.expect("default ⌥⇧S key equivalent");
        assert_eq!(key.key, "s");
        assert_eq!(
            key.modifiers,
            NSEventModifierFlags::Option | NSEventModifierFlags::Shift
        );

        let recording = annotate_menu(&settings, false, true);
        assert!(recording.shown);
        assert_eq!(recording.title, "Stop Annotating");

        assert!(!annotate_menu(&settings, true, false).shown);
        settings.capture.enabled = false;
        assert!(!annotate_menu(&settings, false, false).shown);
    }

    #[test]
    fn the_menu_follows_the_interface_language() {
        use crate::desktop::host::DesktopUpdateStatus;
        use crate::desktop::i18n;

        i18n::apply(Some("en"));
        assert_eq!(Row::SpeechModel.title().as_deref(), Some("Speech Model"));
        assert_eq!(Row::Settings.title().as_deref(), Some("Settings…"));
        assert_eq!(
            update_title(&DesktopUpdateStatus::ReadyToRestart),
            "Restart to Update"
        );

        i18n::apply(Some("zh"));
        assert_eq!(Row::SpeechModel.title().as_deref(), Some("语音模型"));
        assert_eq!(Row::Settings.title().as_deref(), Some("设置…"));
        assert_eq!(
            update_title(&DesktopUpdateStatus::ReadyToRestart),
            "重启以更新"
        );
        assert_eq!(update_title(&DesktopUpdateStatus::Current), "检查更新…");
        i18n::apply(Some("en"));
    }

    #[test]
    fn the_pause_row_reads_pause_or_resume() {
        // Suspended covers a pause and the resume that waits for a neutral
        // keyboard, so the row never says Pause Enbate7 while keys are inert.
        assert_eq!(pause_title(false), "Pause Enbate7");
        assert_eq!(pause_title(true), "Resume Enbate7");
        assert_eq!(Row::PauseEnbate7.title().as_deref(), Some("Pause Enbate7"));
        assert!(Row::PauseEnbate7.action().is_some());
        assert!(Row::PauseEnbate7.starts_hidden());
    }

    #[test]
    fn the_dictation_row_reads_start_or_stop() {
        assert_eq!(super::dictate::title(false), "Start Dictation");
        assert_eq!(super::dictate::title(true), "Stop Dictation");
        assert_eq!(Row::Dictate.title().as_deref(), Some("Start Dictation"));
        assert!(Row::Dictate.action().is_some());
        assert!(Row::Dictate.starts_hidden());
        assert!(Row::Dictate.titled_by_state());
    }

    #[test]
    fn recent_dictations_show_on_one_short_line() {
        assert_eq!(
            recent_title("  Hello\nthere,\n\n  world  "),
            "Hello there, world"
        );
        let long = recent_title(
            "A long dictation that goes on\nand on well past what fits on one menu line",
        );
        assert_eq!(long, "A long dictation that goes on and on well past…");
        assert_eq!(long.chars().count(), 47);
    }

    #[test]
    fn vocabulary_lists_the_last_five_terms_newest_first() {
        let entry = |term: &str| VocabularyEntry {
            term: term.into(),
            sounds_like: Vec::new(),
            note: String::new(),
        };
        let entries: Vec<_> = ["one", "two", "three", "four", "five", "six"]
            .into_iter()
            .map(entry)
            .collect();
        assert_eq!(
            vocabulary_list(&entries).terms,
            ["six", "five", "four", "three", "two"]
        );
        assert!(vocabulary_list(&[]).terms.is_empty());
        assert_eq!(
            vocabulary_list(&[entry(
                "  A very long term that goes on and on well past one menu line  "
            )])
            .terms,
            ["A very long term that goes on and on well past…"]
        );
        assert_eq!(
            vocabulary_list(&[entry("Dax   Inc.\n")]).terms,
            ["Dax Inc."]
        );
        assert_eq!(add_vocabulary_term(), "Add Term…");
        assert_eq!(open_vocabulary(), "Open Vocabulary…");
    }

    #[test]
    fn the_status_bar_icon_loads_as_an_18pt_retina_template() {
        let icon = status_bar_icon(ENBATE7_IDLE_ICON_PNG, "Enbate7").unwrap();
        assert!(icon.isTemplate());
        assert_eq!(
            icon.size(),
            NSSize::new(STATUS_ICON_POINTS, STATUS_ICON_POINTS)
        );
        assert_eq!(
            icon.accessibilityDescription().unwrap().to_string(),
            "Enbate7"
        );
        let rep = icon.representations().firstObject().unwrap();
        assert_eq!(rep.pixelsWide(), 36);
        assert_eq!(rep.pixelsHigh(), 36);
    }
}
