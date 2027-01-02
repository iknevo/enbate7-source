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

mod icons;
mod model_menu;

use icons::MenuIcon;
use model_menu::model_from_tag;
pub use model_menu::update_transcription;

const ENBATE7_IDLE_ICON_PNG: &[u8] =
    include_bytes!("../../assets/icons/enbate7-menubar-idle@2x.png");
const STATUS_ICON_POINTS: f64 = 18.0;

#[derive(Clone, Debug, PartialEq)]
pub enum StatusItemAction {
    /// The window on the page it last showed.
    OpenWindow,
    OpenSettings,
    OpenModels,
    SelectModel(TranscriptionModelId),
    CancelModelPreparation,
    PasteLast,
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

        /// The status menu's delegate: it is about to open.
        #[unsafe(method(menuNeedsUpdate:))]
        fn menu_needs_update(&self, _menu: &NSMenu) {
            relabel();
            update_software(&crate::macos_rune::update_status());
            refresh_annotate();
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
    /// Annotate (or Stop Annotating while recording), shown while Annotate is
    /// on and Scrawl.app is not owning it.
    Annotate,
    PasteLast,
    SpeechModel,
    Separator,
    Open,
    Settings,
    Update,
    Quit,
}

const ROWS: [Row; 8] = [
    Row::Annotate,
    Row::PasteLast,
    Row::SpeechModel,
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
            Row::Annotate => annotate_title(false),
            #[cfg(hex_capture)]
            Row::PasteLast => label("Paste Last", tr("Paste last")),
            #[cfg(not(hex_capture))]
            Row::PasteLast => label("Paste Last Dictation", tr("Paste last dictation")),
            Row::SpeechModel => label("Speech Model", tr("Speech model")),
            Row::Open => tr_fill("Open {}", crate::app_paths::app_name()),
            Row::Settings => label("Settings…", tr("Settings")),
            Row::Update => update_title(&crate::desktop::host::DesktopUpdateStatus::Checking),
            Row::Quit => tr_fill("Quit {}", crate::app_paths::app_name()),
        })
    }

    /// Rows whose title follows state, set by their own update.
    fn titled_by_state(self) -> bool {
        matches!(self, Row::Annotate | Row::Update)
    }

    fn action(self) -> Option<Sel> {
        Some(match self {
            Row::Annotate => sel!(toggleAnnotate:),
            Row::PasteLast => sel!(pasteLast:),
            Row::Open => sel!(openWindow:),
            Row::Settings => sel!(openSettings:),
            Row::Update => sel!(checkForUpdates:),
            Row::Quit => sel!(quit:),
            Row::Separator | Row::SpeechModel => return None,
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

    /// Rows shown only by a setting, from the first refresh on.
    fn starts_hidden(self) -> bool {
        matches!(self, Row::Annotate)
    }

    /// Selective SF Symbol for this row; Open, Settings, Update, and Quit stay
    /// icon-free.
    fn icon(self) -> Option<MenuIcon> {
        Some(match self {
            Row::Annotate => MenuIcon::Annotate,
            Row::PasteLast => MenuIcon::PasteLast,
            Row::SpeechModel => MenuIcon::SpeechModel,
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
    _item: Retained<NSStatusItem>,
    annotate: Retained<NSMenuItem>,
    annotate_state: RefCell<(Option<bool>, String, Option<KeyEquivalent>)>,
    paste_last: Retained<NSMenuItem>,
    paste_last_key: RefCell<Option<KeyEquivalent>>,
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
    let models = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str("Speech Model"));
    models.setAutoenablesItems(false);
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
                    if row == Row::SpeechModel {
                        item.setSubmenu(Some(&models));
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
    item.setVisible(true);

    STATUS_ITEM.with(|status_item| {
        *status_item.borrow_mut() = Some(StatusItemController {
            _item: item,
            annotate: row(Row::Annotate),
            annotate_state: RefCell::new((None, annotate_title(false), None)),
            paste_last: row(Row::PasteLast),
            paste_last_key: RefCell::new(None),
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
    #[cfg(hex_capture)]
    let shown = !crate::policy::Policy::current().locks(crate::policy::Lock::Annotate)
        && (recording || (settings.capture.enabled && !scrawl_running));
    #[cfg(not(hex_capture))]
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
    #[cfg(hex_capture)]
    let (scrawl_running, recording) = (
        crate::capture_host::scrawl_running(),
        crate::capture_host::snapshot().recording.is_some(),
    );
    #[cfg(not(hex_capture))]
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
    use super::*;

    #[test]
    fn the_menu_reads_actions_then_the_app() {
        let titles = ROWS
            .iter()
            .map(|row| row.title().unwrap_or_else(|| "—".into()))
            .collect::<Vec<_>>();
        assert_eq!(
            titles,
            [
                "Annotate".to_string(),
                "Paste Last".into(),
                "Speech Model".into(),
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
            let opens_submenu = row == Row::SpeechModel;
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

    #[cfg(hex_capture)]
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
