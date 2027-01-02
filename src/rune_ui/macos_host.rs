//! The macOS window's host: the runtime thread `macos_rune` starts in this
//! process, which owns model preparation and publishes the listener, model,
//! update, and settings state, plus the OS-only work the panes ask for
//! (permissions, the login item, Hex Microphone).
//!
//! Shortcut capture stays in the window: an AppKit local event
//! monitor records the chord, because a modifier-only binding such as Option
//! or Fn never reaches Rune as a key event. The listener's event tap is
//! suspended meanwhile so the current binding can be recorded again.

use std::cell::RefCell;
use std::ptr::NonNull;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use block2::RcBlock;
use color_eyre::Result;
use color_eyre::eyre::eyre;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{NSEvent, NSEventMask, NSEventType};

use super::hotkey_keys::hotkey_key;
use super::platform::{NativeHost, PlatformRequest, PlatformState};
use super::practice::PracticeFeed;
use super::settings::Chord;
use super::{HostState, ServiceView};
use crate::app_settings::{HotkeyBinding, HotkeyKey, HotkeyModifiers, modifiers_from_flags};
use crate::desktop::host::DesktopAction;
use crate::desktop::i18n::tr;
use crate::desktop::login_item::{
    LoginItemFailure, LoginItemRequest, LoginItemStatus, LoginItemWorker,
};
use crate::desktop::onboarding::{
    Input, PermissionAction, PermissionKind, PermissionState, ReturnFromSettings,
    StalePermissionTracker,
};
use crate::macos_rune::RuntimeHandle;
pub(super) use crate::macos_rune::{Request, ShortcutTarget};

/// The window saves a recorded shortcut; the listener follows `settings.json`.
pub(super) const HOST_SAVES_SHORTCUTS: bool = false;
pub(super) const RECORDS_KEY_EVENTS: bool = false;
pub(super) const TERMINAL_PASTE: bool = false;
/// Quit Enbate7 lives in the menu bar and the app menu (⌘Q).
pub(super) const QUIT_IN_WINDOW: bool = false;

/// How often the native host re-reads permissions and driver state.
const PLATFORM_REFRESH: Duration = Duration::from_secs(1);
const ESCAPE_KEY_CODE: u16 = 53;

/// The runtime is found through its own module; nothing is handed over.
#[derive(Default)]
pub(crate) struct Connect {
    _nothing: (),
}

pub(super) struct Backend {
    runtime: Option<RuntimeHandle>,
    wake: Arc<dyn Fn() + Send + Sync>,
    chords: Option<ChordWatch>,
}

impl Backend {
    pub(super) fn connect(_: Connect, wake: Arc<dyn Fn() + Send + Sync>) -> Self {
        let runtime = crate::macos_rune::runtime();
        if let Some(runtime) = &runtime {
            runtime.subscribe(wake.clone());
        }
        Self {
            runtime,
            wake,
            chords: None,
        }
    }

    /// Runs on the main thread (Rune's handlers), where the event monitor
    /// lives.
    pub(super) fn send(&mut self, request: Request) -> Result<()> {
        match request {
            Request::CaptureShortcutFor(_) => {
                self.chords = Some(ChordWatch::start(self.wake.clone())?);
                Ok(())
            }
            Request::CancelShortcut => {
                self.chords = None;
                Ok(())
            }
            Request::Desktop(
                action @ (DesktopAction::CheckForUpdates
                | DesktopAction::OpenUpdate
                | DesktopAction::RestartIntoUpdate
                | DesktopAction::WindowFocused),
            ) => crate::macos_rune::update_action(&action),
            request => match &self.runtime {
                Some(runtime) => runtime.send(request),
                None => Err(eyre!("Enbate7's runtime is not running")),
            },
        }
    }

    /// Saves `settings.json`, then asks the runtime to reload it. The
    /// listener follows the saved file itself.
    pub(super) fn save(
        &mut self,
        base: &crate::app_settings::AppSettings,
        settings: &crate::app_settings::AppSettings,
    ) -> Result<crate::app_settings::AppSettings> {
        let saved = base.update(settings)?;
        if let Err(error) = self.send(Request::ReloadSettings) {
            tracing::warn!(%error, "settings saved but runtime reload could not be queued");
        }
        Ok(saved)
    }

    pub(super) fn quit(&mut self) {
        crate::macos_rune::quit();
    }

    /// Rune hides the window (`keep_running`); the window's own close hook
    /// restores the Dock policy (`macos_rune::window_closed`).
    pub(super) fn closed(&mut self) {}

    /// The runtime publishes into shared memory; nothing to pull.
    pub(super) fn refresh(&mut self) {}

    pub(super) fn error(&self) -> Option<String> {
        self.runtime
            .is_none()
            .then(|| "Enbate7's runtime is not running".into())
    }

    pub(super) fn state(&self) -> Option<HostState> {
        let published = self.runtime.as_ref()?.published()?;
        Some(HostState {
            view: ServiceView {
                listener: published.listener.clone(),
                operation_error: None,
                transcription: published.transcription.clone(),
                update_status: published.update_status.clone(),
                update_notes: published.update_notes.clone(),
                editing: false,
            },
            settings: published.settings.clone(),
        })
    }

    pub(super) fn take_chord(&mut self) -> Option<Chord> {
        let watch = self.chords.as_mut()?;
        let chord = watch.results.try_recv().ok();
        if matches!(chord, Some(Chord::Cancelled)) {
            self.chords = None;
        }
        chord
    }
}

/// Records chords from the window's keyboard events while Settings listens,
/// with the listener's event tap suspended. Removing the monitor ends it.
struct ChordWatch {
    results: Receiver<Chord>,
    monitor: Retained<AnyObject>,
}

impl ChordWatch {
    fn start(wake: Arc<dyn Fn() + Send + Sync>) -> Result<Self> {
        crate::app_settings::set_hotkey_capture_active(true);
        let (sender, results) = mpsc::channel();
        let events = RefCell::new(ChordCapture::new());
        let block = RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
            // SAFETY: AppKit passes a live event for the handler's duration.
            let event_ref = unsafe { event.as_ref() };
            // NSEvent's flags carry the same device-dependent side bits, and
            // macOS's filter can rewrite a remapped Caps Lock there too.
            let flags = crate::app_settings::normalized_modifier_flags(
                event_ref.modifierFlags().bits() as u64,
                crate::suppression::physical_keys::snapshot(),
            );
            let chord = match event_ref.r#type() {
                NSEventType::KeyDown => {
                    let characters = event_ref
                        .charactersIgnoringModifiers()
                        .map(|characters| characters.to_string());
                    events.borrow_mut().key_down(
                        event_ref.keyCode(),
                        event_ref.isARepeat(),
                        characters.as_deref(),
                        flags,
                    )
                }
                NSEventType::FlagsChanged => events.borrow_mut().flags_changed(flags),
                // Key releases still reach the window so its key state
                // stays balanced.
                _ => return event.as_ptr(),
            };
            if let Some(chord) = chord
                && sender.send(chord).is_ok()
            {
                wake();
            }
            std::ptr::null_mut()
        });
        // SAFETY: the block lives as long as AppKit retains it; the monitor
        // is removed on drop, on the main thread that installed it.
        let monitor = unsafe {
            NSEvent::addLocalMonitorForEventsMatchingMask_handler(
                NSEventMask::KeyDown | NSEventMask::FlagsChanged,
                &block,
            )
        };
        match monitor {
            Some(monitor) => Ok(Self { results, monitor }),
            None => {
                crate::app_settings::set_hotkey_capture_active(false);
                Err(eyre!("could not watch the keyboard to record a shortcut"))
            }
        }
    }
}

impl Drop for ChordWatch {
    fn drop(&mut self) {
        // SAFETY: the monitor came from addLocalMonitor on this thread.
        unsafe { NSEvent::removeMonitor(&self.monitor) };
        crate::app_settings::set_hotkey_capture_active(false);
    }
}

/// Turns key and modifier events into a chord: a key with its held
/// modifiers, or the most modifier keys held at once when they are all
/// released without a key, with the sides `recorded_sides` keeps.
struct ChordCapture {
    peak: HotkeyModifiers,
    /// A key went down with these modifiers; their release records nothing.
    keyed: bool,
    /// Names a key from the active layout when AppKit's characters are empty,
    /// as they are for a dead key (`^`, `´`, `` ` ``).
    layout_label: fn(u16) -> Option<String>,
}

impl Default for ChordCapture {
    fn default() -> Self {
        Self {
            peak: HotkeyModifiers::default(),
            keyed: false,
            layout_label: |_| None,
        }
    }
}

impl ChordCapture {
    fn new() -> Self {
        Self {
            layout_label: crate::keyboard::key_label,
            ..Self::default()
        }
    }

    fn key_down(
        &mut self,
        code: u16,
        repeat: bool,
        characters: Option<&str>,
        flags: u64,
    ) -> Option<Chord> {
        if repeat {
            return None;
        }
        if code == ESCAPE_KEY_CODE {
            return Some(Chord::Cancelled);
        }
        let mut modifiers = modifiers_from_flags(flags).without_side_constraints();
        // Arrow and function keys report Fn; a chord never binds it.
        modifiers.function = false;
        // Only modifiers held with the key are spent by it.
        self.keyed = !modifiers.is_empty();
        self.peak = HotkeyModifiers::default();
        let key = match hotkey_key(code, characters, || (self.layout_label)(code)) {
            Ok(key) => key,
            Err(message) => return Some(Chord::Captured(Err(message))),
        };
        // Function and navigation keys type nothing, so one may be a shortcut
        // alone. The section key does type something, but the recorder takes it
        // alone too: `settings::validate` refuses it, as Linux's recorder does.
        // The microphone key has no character either, and the recorder likewise
        // takes it alone for `validate` to refuse. Plain ⌫ turns an
        // optional shortcut off, and `settings::validate` refuses it as a
        // binding.
        let stands_alone = HotkeyKey::is_function_name(&key.label)
            || is_navigation_key(code)
            || key.is_section()
            || key.is_microphone()
            || key.is_erase();
        if modifiers.is_empty() && !stands_alone {
            return Some(Chord::Captured(Err(tr("Add a modifier"))));
        }
        Some(Chord::Captured(Ok(HotkeyBinding {
            modifiers,
            key: Some(key),
        })))
    }

    /// While modifiers are down, reports the ones their release would record.
    fn flags_changed(&mut self, flags: u64) -> Option<Chord> {
        let current = modifiers_from_flags(flags).recorded_sides();
        if !current.is_empty() {
            if self.keyed {
                return None;
            }
            if current.count() >= self.peak.count() {
                self.peak = current;
            }
            return Some(Chord::Held(self.peak));
        }
        let keyed = std::mem::take(&mut self.keyed);
        let peak = std::mem::take(&mut self.peak);
        if keyed || peak.is_empty() {
            return None;
        }
        Some(Chord::Captured(Ok(HotkeyBinding {
            modifiers: peak,
            key: None,
        })))
    }
}

/// Home, End, Page Up, Page Down, and Help (Insert on PC keyboards): keys
/// that type nothing, so, like a function key, one may be a shortcut alone,
/// as it could before (#1138).
fn is_navigation_key(code: u16) -> bool {
    matches!(code, 115 | 119 | 116 | 121 | 114)
}

/// macOS accepts every binding the capture can produce, except that Paste
/// Last fires only on a key press (`suppression::paste_action`), and the
/// capture shortcut, pressed once to start and again to finish, needs a key.
pub(super) fn validate_hotkey(
    target: ShortcutTarget,
    binding: &HotkeyBinding,
) -> Result<(), &'static str> {
    if matches!(target, ShortcutTarget::PasteLast | ShortcutTarget::Cancel) && binding.key.is_none()
    {
        return Err(tr("Add a key"));
    }
    #[cfg(hex_capture)]
    if target == ShortcutTarget::Capture && binding.key.is_none() {
        return Err(tr("Add a key"));
    }
    Ok(())
}

/// The listener's retained history, shared with the window.
pub(super) fn history(
    _: &Connect,
    retention: crate::history::HistoryRetention,
) -> Option<crate::history::History> {
    match crate::macos_rune::runtime() {
        Some(runtime) => runtime.history(),
        None => crate::history::History::open_default(retention)
            .inspect_err(|error| tracing::warn!(%error, "could not open retained history"))
            .ok(),
    }
}

/// The native host reports the login item (`PlatformState::login_item`).
pub(super) fn launch_at_login() -> Option<Result<LoginItemStatus, String>> {
    None
}

pub(super) fn set_launch_at_login(_: bool) -> Result<LoginItemStatus, String> {
    Err("Launch at login goes through the macOS host".into())
}

pub(super) fn native_host(wake: Arc<dyn Fn() + Send + Sync>) -> Box<dyn NativeHost> {
    Box::new(MacHost::new(wake))
}

fn stale_slot(kind: PermissionKind) -> Option<usize> {
    match kind {
        PermissionKind::Accessibility => Some(0),
        PermissionKind::ScreenRecording => Some(1),
        PermissionKind::Microphone => None,
    }
}

/// Performs the panes' OS-only requests and refreshes their state once a
/// second (permission checks and the driver status are not free per frame).
struct MacHost {
    wake: Arc<dyn Fn() + Send + Sync>,
    login: Option<LoginItemWorker>,
    login_checking: bool,
    refresh_at: Instant,
    practice: Option<PracticeFeed>,
    /// Tracks System Settings return timing for Accessibility and Screen
    /// Recording.
    stale: [StalePermissionTracker; 2],
    /// Brings Enbate7 back once an asked permission is granted in System Settings.
    returning: ReturnFromSettings,
    /// In-flight `"Still grey? Fix it"` resets, indexed by [`stale_slot`].
    resetting: [bool; 2],
    reset_tx: mpsc::Sender<PermissionKind>,
    reset_rx: Receiver<PermissionKind>,
    #[cfg(hex_capture)]
    scrawl: ScrawlHost,
}

impl MacHost {
    fn new(wake: Arc<dyn Fn() + Send + Sync>) -> Self {
        let login = LoginItemWorker::new()
            .inspect_err(|error| tracing::warn!(%error, "login item worker is unavailable"))
            .ok();
        let (reset_tx, reset_rx) = mpsc::channel();
        let mut host = Self {
            wake,
            login,
            login_checking: false,
            refresh_at: Instant::now(),
            practice: None,
            stale: Default::default(),
            returning: ReturnFromSettings::default(),
            resetting: [false; 2],
            reset_tx,
            reset_rx,
            #[cfg(hex_capture)]
            scrawl: ScrawlHost::default(),
        };
        let _ = host.request_login(LoginItemRequest::Status);
        host
    }

    fn note_permission_asked(&mut self, kind: PermissionKind) {
        if let Some(slot) = stale_slot(kind) {
            self.stale[slot].note_asked(Instant::now());
        }
    }

    fn finish_permission_reset(&mut self, kind: PermissionKind) {
        if let Some(slot) = stale_slot(kind) {
            self.resetting[slot] = false;
            self.stale[slot].note_asked(Instant::now());
        }
        match kind {
            PermissionKind::Accessibility => {
                if crate::desktop::onboarding::status_with_transcription_model(true).accessibility
                    != PermissionState::Ready
                {
                    let _ = crate::desktop::permission_guide::prompt_accessibility_trust();
                    // macOS 27.3 moved posting key events to System & App
                    // Protection Override, which lists Enbate7 only after it asks.
                    crate::desktop::permission_guide::request_post_event_access();
                    crate::desktop::permission_guide::show(PermissionKind::Accessibility);
                }
            }
            PermissionKind::ScreenRecording => {
                #[cfg(hex_capture)]
                crate::capture_host::invalidate_screen_access();
                if !crate::capture_host::screen_recording_permitted() {
                    let _ = crate::capture_host::request_screen_recording();
                    crate::desktop::permission_guide::show(PermissionKind::ScreenRecording);
                }
            }
            PermissionKind::Microphone => {}
        }
        self.refresh_at = Instant::now();
    }

    fn request_login(&mut self, request: LoginItemRequest) -> Result<(), String> {
        let login = self
            .login
            .as_mut()
            .ok_or("Launch at login is unavailable")?;
        login.request(request).inspect_err(|error| {
            tracing::warn!(%error, "could not ask for the login item");
        })?;
        self.login_checking = true;
        Ok(())
    }
}

impl NativeHost for MacHost {
    fn send(&mut self, request: PlatformRequest) -> Result<(), String> {
        match request {
            PlatformRequest::Permission(PermissionAction::RequestMicrophone) => {
                crate::desktop::onboarding::request_microphone();
            }
            PlatformRequest::Permission(PermissionAction::ShowGuide(kind)) => {
                // Screen Recording may have been granted since the last
                // refresh; the refresh below then shows Allowed, or Restart.
                if kind != PermissionKind::ScreenRecording
                    || crate::capture_host::screen_access()
                        == crate::capture_host::ScreenAccess::Off
                {
                    self.note_permission_asked(kind);
                    if kind == PermissionKind::Accessibility {
                        // macOS 27.3 adds an app to System & App Protection
                        // Override only after it requests posting key events
                        // (and may show its Privacy & Security notification).
                        // Below 27.3 the guide's switch already covers it.
                        crate::desktop::permission_guide::request_post_event_access();
                    }
                    crate::desktop::permission_guide::show(kind);
                }
            }
            PlatformRequest::Permission(PermissionAction::ResetAndPrompt(kind)) => {
                if let Some(slot) = stale_slot(kind)
                    && !self.resetting[slot]
                {
                    // A reset starts a fresh grant cycle: the next grant may
                    // spend the one 27.3 keystroke restart again.
                    if kind == PermissionKind::Accessibility
                        && crate::desktop::permission_guide::split_accessibility()
                    {
                        crate::desktop::onboarding::clear_post_event_restart();
                    }
                    self.resetting[slot] = true;
                    self.stale[slot].note_asked(Instant::now());
                    let tx = self.reset_tx.clone();
                    let wake = self.wake.clone();
                    crate::desktop::permission_guide::reset_and_reopen_async(kind, move |done| {
                        let _ = tx.send(done);
                        wake();
                    });
                }
            }
            PlatformRequest::Permission(PermissionAction::Restart) => {
                if !crate::desktop::onboarding::spawn_relaunch() {
                    return Err("could not restart Enbate7".into());
                }
                crate::macos_rune::quit();
            }
            PlatformRequest::SetLaunchAtLogin(enabled) => {
                self.request_login(LoginItemRequest::SetEnabled(enabled))?;
            }
            PlatformRequest::OpenLoginItemSettings => {
                let _ = self.request_login(LoginItemRequest::OpenSettings);
            }
            PlatformRequest::RefreshLoginItem => {
                let _ = self.request_login(LoginItemRequest::Status);
            }
            PlatformRequest::Relaunch => {
                if let Err(error) = crate::desktop::onboarding::record_relaunch(
                    crate::desktop::onboarding::unix_ms(),
                ) {
                    tracing::warn!(%error, "could not record the onboarding relaunch");
                }
                if !crate::desktop::onboarding::spawn_relaunch() {
                    return Err("could not relaunch Enbate7".into());
                }
                crate::macos_rune::quit();
            }
            #[cfg(hex_capture)]
            PlatformRequest::Scrawl(request) => self.scrawl.send(request),
        }
        // Show the result of an action at once, not on the next refresh.
        self.refresh_at = Instant::now();
        Ok(())
    }

    fn poll(&mut self, state: &mut PlatformState) -> bool {
        let mut changed = false;
        while let Ok(kind) = self.reset_rx.try_recv() {
            self.finish_permission_reset(kind);
            state.clear_stale(kind);
            changed = true;
        }
        if let Some(login) = &mut self.login {
            match login.poll() {
                Ok(Some(answer)) => {
                    // A later click may already be running behind this answer.
                    let settled = login.idle();
                    self.login_checking = !settled;
                    state.login_item_answered(answer, settled);
                    changed = true;
                }
                Ok(None) => {}
                Err(message) => {
                    self.login = None;
                    self.login_checking = false;
                    let failure = LoginItemFailure {
                        status: None,
                        message,
                    };
                    state.login_item_answered(Err(failure), true);
                    changed = true;
                }
            }
        }
        #[cfg(hex_capture)]
        {
            changed |= self.scrawl.poll(state, Instant::now() >= self.refresh_at);
        }
        if Instant::now() < self.refresh_at {
            return changed;
        }
        self.refresh_at = Instant::now() + PLATFORM_REFRESH;
        changed |= update(
            &mut state.accessibility_renamed,
            crate::desktop::permission_guide::list_name(PermissionKind::Accessibility)
                != "Accessibility",
        );
        changed |= update(
            &mut state.accessibility_drag_supported,
            crate::desktop::permission_guide::drag_supported(PermissionKind::Accessibility),
        );
        changed |= update(
            &mut state.accessibility_split,
            crate::desktop::permission_guide::split_accessibility(),
        );
        let permissions = crate::desktop::onboarding::status_with_transcription_model(
            state.permissions.transcription_model,
        );
        changed |= update(&mut state.permissions, permissions);
        // Below 27.3 there is no marker to read or clear, so neither the stat
        // nor the removal runs.
        if state.accessibility_split {
            if state.accessibility_restart_done
                && permissions.accessibility == PermissionState::Ready
            {
                // The grant is in: a later revocation may spend another restart.
                crate::desktop::onboarding::clear_post_event_restart();
            }
            changed |= update(
                &mut state.accessibility_restart_done,
                crate::desktop::onboarding::post_event_restart_recorded(),
            );
        }
        // A Screen Recording guide has nothing left to point at once Enbate7 can
        // record, or knows it must restart to: the guide's own preflight
        // keeps the answer it read at launch, so the read that saw the grant
        // closes it. It is watched while it shows, like the pane's row.
        let screen_recording_guide =
            crate::desktop::permission_guide::active(PermissionKind::ScreenRecording);
        let screen_access = if screen_recording_guide
            || state
                .permissions_shown
                .contains(&PermissionKind::ScreenRecording)
        {
            crate::capture_host::screen_access_watched()
        } else {
            crate::capture_host::screen_access()
        };
        if screen_recording_guide
            && crate::desktop::permission_guide::screen_recording_answered(screen_access)
        {
            crate::desktop::permission_guide::close(PermissionKind::ScreenRecording);
        }
        let asked_len = state.permissions_asked.len();
        state.permissions_asked.retain(|kind| match kind {
            PermissionKind::Microphone => permissions.microphone != PermissionState::Ready,
            PermissionKind::Accessibility => permissions.accessibility != PermissionState::Ready,
            PermissionKind::ScreenRecording => {
                screen_access == crate::capture_host::ScreenAccess::Off
            }
        });
        changed |= state.permissions_asked.len() != asked_len;
        let now = Instant::now();
        let focus = (self.returning.is_pending()
            || self.stale.iter().any(StalePermissionTracker::is_waiting))
        .then(crate::desktop::permission_guide::settings_focus)
        .unwrap_or_default();
        let mut next_stale = Vec::new();
        for (kind, untrusted) in [
            (
                PermissionKind::Accessibility,
                matches!(
                    permissions.accessibility,
                    PermissionState::NeedsRequest | PermissionState::NeedsSettings
                ),
            ),
            (PermissionKind::ScreenRecording, {
                screen_access == crate::capture_host::ScreenAccess::Off
            }),
        ] {
            let Some(slot) = stale_slot(kind) else {
                continue;
            };
            if !untrusted && self.stale[slot].is_waiting() {
                self.returning.note_granted(now);
            }
            if !self.resetting[slot] && self.stale[slot].poll(now, untrusted, focus) {
                next_stale.push(kind);
            }
        }
        if self.returning.poll(now, focus) {
            tracing::info!("permission granted in System Settings; bringing Enbate7 back");
            crate::macos_rune::bring_window_forward();
        }
        changed |= update(&mut state.permissions_stale, next_stale);
        changed |= update(&mut state.login_item_checking, self.login_checking);
        changed
    }

    fn tour_inputs(&mut self, practicing: bool) -> Vec<Input> {
        let mut inputs = Vec::new();
        if crate::desktop::onboarding::take_listener_failure() {
            inputs.push(Input::ListenerFailed {
                relaunch_allowed: crate::desktop::onboarding::relaunch_allowed(
                    crate::desktop::onboarding::unix_ms(),
                ),
            });
        }
        if !practicing {
            self.practice = None;
            return inputs;
        }
        if self.practice.is_none() {
            self.practice =
                crate::macos_rune::runtime().map(|runtime| PracticeFeed::new(runtime.event_path()));
        }
        if let Some(practice) = &mut self.practice {
            inputs.extend(practice.observations().into_iter().map(Input::Dictation));
        }
        inputs
    }
}

/// The Scrawl pane's OS work: Scrawl's own app and the captures folder.
/// Its Screen Recording Allow opens the permission guide.
#[cfg(hex_capture)]
#[derive(Default)]
struct ScrawlHost {
    folder_choice: Option<crate::desktop::file_dialog::Pending>,
    folder_error: Option<String>,
}

#[cfg(hex_capture)]
impl ScrawlHost {
    fn send(&mut self, request: super::platform::ScrawlRequest) {
        use super::platform::ScrawlRequest;
        match request {
            // The pane opened or the window became key: read now.
            ScrawlRequest::Refresh => crate::capture_host::invalidate_screen_access(),
            ScrawlRequest::QuitScrawl => crate::capture_host::quit_scrawl(),
            ScrawlRequest::RevealFolder => {
                let folder = crate::app_settings::capture_settings().captures_dir();
                match std::fs::create_dir_all(&folder) {
                    Ok(()) => {
                        crate::desktop::files::open_folder(&folder);
                        self.folder_error = None;
                    }
                    Err(error) => self.folder_error = Some(error.to_string()),
                }
            }
            ScrawlRequest::ChooseFolder => {
                if self.folder_choice.is_none() {
                    use crate::desktop::file_dialog::{Dialog, Target};
                    self.folder_choice = Some(crate::desktop::file_dialog::open(
                        Dialog {
                            title: tr("Annotations folder").into(),
                            target: Target::Folder,
                            directory: Some(crate::app_settings::capture_settings().captures_dir()),
                        },
                        || crate::macos_rune::on_main_thread(|| {}),
                    ));
                }
            }
        }
    }

    /// The pane shows while the `capture` experiment is on; `refresh` also
    /// rereads the permission and whether Scrawl runs.
    fn poll(&mut self, state: &mut PlatformState, refresh: bool) -> bool {
        let mut changed = state.scrawl.is_none();
        let view = state.scrawl.get_or_insert_default();
        if let Some(choice) = self.folder_choice.as_ref().and_then(|p| p.poll()) {
            self.folder_choice = None;
            match choice {
                Ok(Some(folder)) => {
                    self.folder_error = save_settings(|settings| {
                        settings.capture.folder = Some(folder);
                    })
                    .err();
                }
                Ok(None) => {}
                Err(error) => self.folder_error = Some(error),
            }
            changed = true;
        }
        changed |= update(&mut view.folder_error, self.folder_error.clone());
        if !(refresh || changed) {
            return changed;
        }
        // The row on screen follows the grant within seconds; without it an
        // idle read stands, so no helper runs just because a window polls.
        let screen = if state
            .permissions_shown
            .contains(&PermissionKind::ScreenRecording)
        {
            crate::capture_host::screen_access_watched()
        } else {
            crate::capture_host::screen_access()
        };
        let screen_recording = screen == crate::capture_host::ScreenAccess::Allowed;
        let needs_restart = screen == crate::capture_host::ScreenAccess::NeedsRestart;
        changed |= update(&mut view.screen_needs_restart, needs_restart);
        let running = crate::capture_host::scrawl_running();
        changed |= update(&mut view.screen_recording, screen_recording);
        changed |= update(&mut view.scrawl_running, running);
        if !running {
            changed |= update(&mut view.quitting_scrawl, false);
        }
        changed
    }
}

/// Saves one change to the settings; the runtime publishes it to the
/// window.
#[cfg(hex_capture)]
pub(in crate::rune_ui) fn save_settings(
    change: impl FnOnce(&mut crate::app_settings::AppSettings),
) -> Result<(), String> {
    let mut settings =
        crate::app_settings::AppSettings::load().map_err(|error| format!("{error:#}"))?;
    let base = settings.clone();
    change(&mut settings);
    base.update(&settings)
        .map_err(|error| format!("{error:#}"))?;
    if let Some(runtime) = crate::macos_rune::runtime() {
        runtime
            .send(Request::ReloadSettings)
            .map_err(|error| format!("{error:#}"))?;
    }
    Ok(())
}

fn update<T: PartialEq>(slot: &mut T, value: T) -> bool {
    if *slot == value {
        false
    } else {
        *slot = value;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::hotkey_keys::hotkey_key_named;
    use super::*;
    use crate::app_settings::{ISO_SECTION_KEY_CODE, MICROPHONE_KEY_CODE, ModifierSide};

    #[test]
    fn paste_last_needs_a_key() {
        let modifiers_only = HotkeyBinding {
            modifiers: crate::app_settings::HotkeyModifiers::option_command(),
            key: None,
        };
        assert_eq!(
            validate_hotkey(ShortcutTarget::PasteLast, &modifiers_only),
            Err(tr("Add a key"))
        );
        assert_eq!(
            validate_hotkey(ShortcutTarget::Dictation, &modifiers_only),
            Ok(())
        );
        let chord = HotkeyBinding::paste_last_default();
        assert_eq!(validate_hotkey(ShortcutTarget::PasteLast, &chord), Ok(()));
    }

    const LEFT_OPTION: u64 = 0x0008_0020;
    const RIGHT_OPTION: u64 = 0x0008_0040;
    const LEFT_COMMAND: u64 = 0x0010_0008;
    const FUNCTION: u64 = 0x0080_0000;

    fn captured(chord: Option<Chord>) -> Result<HotkeyBinding, &'static str> {
        match chord {
            Some(Chord::Captured(result)) => result,
            Some(Chord::Held(_)) => panic!("still held"),
            Some(Chord::Cancelled) => panic!("cancelled"),
            None => panic!("nothing recorded"),
        }
    }

    fn held(chord: Option<Chord>) -> Vec<String> {
        match chord {
            Some(Chord::Held(modifiers)) => HotkeyBinding {
                modifiers,
                key: None,
            }
            .keycaps(),
            _ => panic!("not holding"),
        }
    }

    #[test]
    fn releasing_modifiers_records_the_most_held_with_their_side() {
        let mut capture = ChordCapture::default();
        assert_eq!(held(capture.flags_changed(LEFT_OPTION)), ["L⌥"]);
        assert_eq!(
            held(capture.flags_changed(LEFT_OPTION | LEFT_COMMAND)),
            ["⌥", "⌘"],
            "two modifiers record from either side"
        );
        assert_eq!(
            held(capture.flags_changed(LEFT_OPTION)),
            ["⌥", "⌘"],
            "letting one go still shows what releasing records"
        );
        let binding = captured(capture.flags_changed(0)).unwrap();
        assert_eq!(binding.key, None);
        assert_eq!(binding.modifiers.option, Some(ModifierSide::Either));
        assert_eq!(binding.modifiers.command, Some(ModifierSide::Either));
        let binding = {
            assert_eq!(held(capture.flags_changed(RIGHT_OPTION)), ["R⌥"]);
            captured(capture.flags_changed(0)).unwrap()
        };
        assert_eq!(binding.modifiers.option, Some(ModifierSide::Right));
        assert_eq!(held(capture.flags_changed(FUNCTION)), ["fn"]);
        assert!(
            captured(capture.flags_changed(0))
                .unwrap()
                .modifiers
                .function
        );
    }

    const RIGHT_COMMAND: u64 = 0x0010_0010;

    #[test]
    fn two_modifiers_record_from_either_side() {
        let mut capture = ChordCapture::new();
        capture.flags_changed(RIGHT_COMMAND);
        assert_eq!(
            held(capture.flags_changed(RIGHT_COMMAND | RIGHT_OPTION)),
            ["⌥", "⌘"]
        );
        let binding = captured(capture.flags_changed(0)).unwrap();
        assert_eq!(binding.modifiers, HotkeyModifiers::option_command());
        assert!(
            binding
                .runtime()
                .exact_modifiers(LEFT_COMMAND | LEFT_OPTION)
        );
    }

    #[test]
    fn both_options_record_as_one_chord_of_two_keys() {
        let mut capture = ChordCapture::default();
        assert_eq!(held(capture.flags_changed(RIGHT_OPTION)), ["R⌥"]);
        assert_eq!(
            held(capture.flags_changed(LEFT_OPTION | RIGHT_OPTION)),
            ["L⌥", "R⌥"]
        );
        assert_eq!(
            held(capture.flags_changed(LEFT_OPTION)),
            ["L⌥", "R⌥"],
            "the peak stays"
        );
        let binding = captured(capture.flags_changed(0)).unwrap();
        assert_eq!(binding.modifiers.option, Some(ModifierSide::Both));
        assert_eq!(binding.modifiers.count(), 2);
        assert_eq!(binding.standalone_side(), None, "no side picker");
        assert_eq!(
            crate::control::settings::format_hotkey(&binding),
            "left-option+right-option"
        );
        assert!(!binding.overlaps(&HotkeyBinding {
            modifiers: HotkeyModifiers {
                option: Some(ModifierSide::Right),
                ..Default::default()
            },
            key: None,
        }));
        assert!(
            binding.overlaps(&HotkeyBinding::default()),
            "⌥ takes both too"
        );
        assert_eq!(
            held(capture.flags_changed(LEFT_OPTION | RIGHT_OPTION | LEFT_COMMAND)),
            ["L⌥", "R⌥", "⌘"],
            "an extra key shows while held"
        );
    }

    #[test]
    fn a_key_records_its_modifiers_on_either_side_and_their_release_nothing() {
        let mut capture = ChordCapture::default();
        assert_eq!(held(capture.flags_changed(LEFT_OPTION)), ["L⌥"]);
        let binding = captured(capture.key_down(9, false, Some("v"), LEFT_OPTION)).unwrap();
        assert_eq!(binding.modifiers.option, Some(ModifierSide::Either));
        assert_eq!(
            binding.key,
            Some(HotkeyKey {
                code: 9,
                label: "V".into()
            })
        );
        assert!(capture.flags_changed(0).is_none());
        assert!(capture.key_down(9, true, Some("v"), LEFT_OPTION).is_none());
    }

    #[test]
    fn keys_without_modifiers_need_one_except_function_keys() {
        let mut capture = ChordCapture::default();
        assert_eq!(
            captured(capture.key_down(0, false, Some("a"), 0)),
            Err(tr("Add a modifier"))
        );
        assert_eq!(
            held(capture.flags_changed(LEFT_OPTION)),
            ["L⌥"],
            "a rejected bare key spends no modifiers"
        );
        assert!(captured(capture.flags_changed(0)).is_ok());
        let f12 = captured(capture.key_down(111, false, None, FUNCTION)).unwrap();
        assert!(f12.modifiers.is_empty());
        assert_eq!(f12.key.unwrap().label, "F12");
        // Issue 1138: End, and the other keys that type nothing, record alone.
        for (code, label) in [
            (119, "End"),
            (115, "Home"),
            (116, "Page Up"),
            (121, "Page Down"),
            (114, "Help"),
        ] {
            let binding = captured(capture.key_down(code, false, None, FUNCTION)).unwrap();
            assert!(binding.modifiers.is_empty());
            assert_eq!(binding.key.as_ref().unwrap().label, label);
            assert!(binding.runtime().matches_key_press(code, FUNCTION));
        }
        assert_eq!(
            captured(capture.key_down(123, false, None, FUNCTION)),
            Err(tr("Add a modifier")),
            "arrows still need one"
        );
        assert!(matches!(
            capture.key_down(ESCAPE_KEY_CODE, false, None, 0),
            Some(Chord::Cancelled)
        ));
    }

    /// The recorder names a dead key from the active layout when AppKit gives
    /// no characters, and with neither it still refuses the key.
    #[test]
    fn a_dead_key_records_its_layout_label() {
        let mut capture = ChordCapture {
            layout_label: |code| (code == ISO_SECTION_KEY_CODE).then(|| "^".into()),
            ..Default::default()
        };
        let binding =
            captured(capture.key_down(ISO_SECTION_KEY_CODE, false, None, LEFT_OPTION)).unwrap();
        assert_eq!(
            binding.key,
            Some(HotkeyKey {
                code: ISO_SECTION_KEY_CODE,
                label: "^".into()
            })
        );
        assert!(
            binding
                .runtime()
                .matches_key_press(ISO_SECTION_KEY_CODE, LEFT_OPTION)
        );

        let mut none = ChordCapture::default();
        assert_eq!(
            captured(none.key_down(ISO_SECTION_KEY_CODE, false, None, LEFT_OPTION)),
            Err(tr("Unsupported key"))
        );
        assert_eq!(
            hotkey_key(ISO_SECTION_KEY_CODE, None, || None),
            Err(tr("Unsupported key"))
        );
        assert_eq!(
            hotkey_key(ISO_SECTION_KEY_CODE, None, || Some("^".into()))
                .unwrap()
                .label,
            "^"
        );
    }

    /// The recorder takes the microphone (dictation) key alone, as it takes
    /// the section key; `settings::validate` refuses it before saving, not
    /// the recorder.
    #[test]
    fn the_microphone_key_records_alone() {
        let mut capture = ChordCapture::default();
        let binding =
            captured(capture.key_down(MICROPHONE_KEY_CODE, false, None, FUNCTION)).unwrap();
        assert!(binding.modifiers.is_empty());
        assert_eq!(
            binding.key,
            Some(HotkeyKey {
                code: MICROPHONE_KEY_CODE,
                label: "Mic".into()
            })
        );
        assert!(binding.uses_microphone_key());
        assert!(
            binding
                .runtime()
                .matches_key_press(MICROPHONE_KEY_CODE, FUNCTION)
        );
        assert_eq!(
            hotkey_key(MICROPHONE_KEY_CODE, None, || None)
                .unwrap()
                .label,
            "Mic"
        );
        assert_eq!(
            hotkey_key_named("microphone").unwrap(),
            HotkeyKey {
                code: MICROPHONE_KEY_CODE,
                label: "Mic".into()
            }
        );
        assert_eq!(hotkey_key_named("mic").unwrap().code, MICROPHONE_KEY_CODE);
    }

    /// The recorder takes the ISO section key alone, as Linux's does;
    /// `settings::validate` refuses it before saving, not the recorder.
    #[test]
    fn the_section_key_records_alone() {
        let mut capture = ChordCapture {
            layout_label: |_| Some("^".into()),
            ..Default::default()
        };
        let binding = captured(capture.key_down(ISO_SECTION_KEY_CODE, false, None, 0)).unwrap();
        assert!(binding.modifiers.is_empty());
        assert_eq!(
            binding.key,
            Some(HotkeyKey {
                code: ISO_SECTION_KEY_CODE,
                label: "^".into()
            })
        );
        assert!(binding.is_lone_section_key());
        assert!(binding.runtime().matches_key_press(ISO_SECTION_KEY_CODE, 0));
        // Another key alone still needs a modifier.
        assert_eq!(
            captured(capture.key_down(0, false, Some("a"), 0)),
            Err(tr("Add a modifier"))
        );
    }

    /// Plain ⌫ and Forward Delete reach the window, which turns an optional
    /// shortcut off with them; with a modifier they record as usual.
    #[test]
    fn delete_records_alone_for_the_window_to_turn_a_shortcut_off() {
        let mut capture = ChordCapture::default();
        for (code, flags) in [(51, 0), (117, FUNCTION)] {
            let binding = captured(capture.key_down(code, false, None, flags)).unwrap();
            assert!(binding.is_bare_erase(), "{code}");
        }
        let with_command = captured(capture.key_down(51, false, None, LEFT_COMMAND)).unwrap();
        assert!(!with_command.is_bare_erase());
        assert_eq!(with_command.modifiers.command, Some(ModifierSide::Either));
    }
}
