//! What the current OS's runtime can do, the OS-only state the panes show,
//! and the requests they make of it.
//!
//! The panes never call macOS or Windows APIs. Permissions and the login item
//! reach them as plain data in
//! [`PlatformState`], and every action they take goes out as a
//! [`PlatformRequest`] through [`PlatformHost`]. Linux scenes and tests feed
//! preview data and record the requests, so macOS and Windows surfaces render
//! and are tested on Linux; a native host fills the same data on its own OS.

use std::path::PathBuf;

use crate::desktop::login_item::{LoginItemResult, LoginItemStatus};
use crate::desktop::onboarding::{
    Input, PermissionAction, PermissionKind, PermissionState, SetupStatus,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Os {
    Linux,
    Macos,
    Windows,
}

/// What the runtime can do. A missing capability omits its pane or row; the
/// window never shows an imitation of a feature the runtime cannot perform.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Capabilities {
    pub(super) os: Os,
    /// Privacy permissions gate dictation (macOS).
    pub(super) permissions: bool,
    pub(super) launch_at_login: bool,
    pub(super) dock_icon: bool,
    /// The listener can be off: the status card and Enable on launch.
    pub(super) listener_control: bool,
    /// The Terminal paste row in General (Linux; on Windows it is in Labs).
    pub(super) terminal_paste: bool,
    /// The dictation shortcut can pass through to other apps (Windows).
    pub(super) share_shortcut: bool,
    /// The window sees dictation events, so the tour can end with a
    /// practice dictation into its own field.
    pub(super) practice_dictation: bool,
    /// Modifier-only shortcuts can require the left or right key (macOS,
    /// Windows; X11 grabs and the Wayland portal see no sides).
    pub(super) modifier_sides: bool,
    /// Input-source changes can operate the installed-model picker (macOS,
    /// Windows, and Linux on X11; Wayland has no general layout protocol).
    pub(super) keyboard_model_switching: bool,
    /// A mode's speech model and language follow the frontmost application
    /// (macOS and Windows; Labs › Switch model with app).
    pub(super) app_model_switching: bool,
    /// Labs › Transform typed text: run Output steps on text already typed in
    /// the focused field and replace it (Linux).
    pub(super) typed_text: bool,
    /// Words on screen: read names and terms visible in the focused window
    /// through Accessibility as temporary vocabulary (macOS).
    pub(super) screen_vocabulary: bool,
    /// Learn from corrections: watch the pasted field through Accessibility
    /// and add corrected names to Vocabulary (macOS).
    pub(super) learn_from_corrections: bool,
    /// Enbate7 links its own `hex` onto PATH: General's Control with an agent
    /// installs the link and its sheet has a Command-line tool row (macOS).
    pub(super) cli_link: bool,
}

impl Capabilities {
    pub(super) const LINUX: Self = Self {
        os: Os::Linux,
        permissions: false,
        launch_at_login: true,
        dock_icon: false,
        listener_control: true,
        terminal_paste: true,
        share_shortcut: false,
        practice_dictation: true,
        modifier_sides: false,
        keyboard_model_switching: true,
        app_model_switching: false,
        typed_text: true,
        screen_vocabulary: false,
        learn_from_corrections: false,
        cli_link: false,
    };

    pub(super) const MACOS: Self = Self {
        os: Os::Macos,
        permissions: true,
        launch_at_login: true,
        dock_icon: true,
        listener_control: false,
        terminal_paste: false,
        share_shortcut: false,
        practice_dictation: true,
        modifier_sides: true,
        keyboard_model_switching: true,
        app_model_switching: true,
        typed_text: false,
        screen_vocabulary: true,
        learn_from_corrections: true,
        cli_link: true,
    };

    pub(super) const WINDOWS: Self = Self {
        os: Os::Windows,
        permissions: false,
        launch_at_login: true,
        dock_icon: false,
        listener_control: true,
        terminal_paste: false,
        share_shortcut: true,
        practice_dictation: true,
        modifier_sides: true,
        keyboard_model_switching: true,
        app_model_switching: true,
        typed_text: false,
        screen_vocabulary: false,
        learn_from_corrections: false,
        cli_link: false,
    };

    /// This OS's capabilities, with the rows its window host decides.
    pub(super) fn current() -> Self {
        let os = if cfg!(target_os = "macos") {
            Self::MACOS
        } else if cfg!(target_os = "windows") {
            Self::WINDOWS
        } else {
            Self::LINUX
        };
        Self {
            terminal_paste: super::host::TERMINAL_PASTE,
            keyboard_model_switching: os.keyboard_model_switching
                && crate::keyboard_input_sources::available(),
            ..os
        }
    }
}

/// Whether Apple Intelligence can run on this Mac, as
/// `apple_intelligence::Availability` reports it.
// Only the macOS host reports the states fixtures do not show.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum NotesAvailability {
    #[default]
    Available,
    DeviceNotEligible,
    NotEnabled,
    ModelNotReady,
    UnsupportedSystem,
    Unknown,
}

impl NotesAvailability {
    pub(super) fn is_available(self) -> bool {
        self == Self::Available
    }
}

/// What the Annotate pane shows.
#[cfg(hex_capture)]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct ScrawlView {
    /// Screen Recording, which a capture needs to record the screen.
    pub(super) screen_recording: bool,
    /// Screen Recording is on in System Settings, but this Enbate7 can't use it
    /// until it restarts.
    pub(super) screen_needs_restart: bool,
    /// Scrawl's own app runs, so it owns the capture shortcut.
    pub(super) scrawl_running: bool,
    /// Use Enbate7 for annotations was pressed and Scrawl has not quit yet.
    pub(super) quitting_scrawl: bool,
    /// A captures folder that could not be revealed or chosen.
    pub(super) folder_error: Option<String>,
    /// Turning captures on or off failed (the pane sets it).
    pub(super) enable_error: Option<String>,
}

#[cfg(hex_capture)]
impl ScrawlView {
    /// Screen Recording allowed and Scrawl not running.
    pub(super) fn preview() -> Self {
        Self {
            screen_recording: true,
            ..Self::default()
        }
    }
}

/// What the Annotate pane asks the host for.
#[cfg(hex_capture)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ScrawlRequest {
    /// Read Screen Recording and Scrawl's app again now (the pane opened
    /// or the window became key), not at the next once-a-second refresh.
    Refresh,
    /// Use Enbate7 for annotations: ask Scrawl's own app to quit. Nothing else
    /// ever quits it.
    QuitScrawl,
    RevealFolder,
    /// Open the captures folder chooser. Linux and Windows open it from the
    /// window (`scrawl::folder`), which saves their settings.
    #[cfg(target_os = "macos")]
    ChooseFolder,
}

/// The OS-only state the panes show; the host keeps it current.
#[derive(Clone, Debug)]
pub(super) struct PlatformState {
    pub(super) caps: Capabilities,
    /// Whether this Linux window is on Wayland (previews are).
    pub(super) wayland: bool,
    pub(super) input_sources: Vec<crate::transcription::keyboard_model_switching::InputSource>,
    /// Microphone, Accessibility, and whether the selected
    /// speech model is installed. Every permission is ready where the OS has
    /// none.
    pub(super) permissions: SetupStatus,
    /// Permissions whose Allow was pressed since they were last granted.
    pub(super) permissions_asked: Vec<PermissionKind>,
    /// Permissions that stayed untrusted after returning from System Settings,
    /// so their row offers `"Still grey? Fix it"`.
    pub(super) permissions_stale: Vec<PermissionKind>,
    /// Untrusted permissions whose row is visible right now, so the native
    /// host clears retired Enbate7 bundle IDs' stale TCC rows once in the
    /// background.
    pub(super) permissions_shown: Vec<PermissionKind>,
    /// Screen & System Audio Recording.
    pub(super) system_audio: bool,
    /// `None` while the login item worker checks, or when it is unavailable.
    pub(super) login_item: Option<LoginItemStatus>,
    pub(super) login_item_checking: bool,
    pub(super) login_item_error: Option<String>,
    /// The last Launch at login click while macOS registers or unregisters
    /// the login item, so the switch moves at once. Memory only: macOS's
    /// answer replaces it.
    pub(super) login_item_requested: Option<bool>,
    pub(super) notes: NotesAvailability,
    /// The tour's relaunch failed; the person must reopen Enbate7.
    pub(super) relaunch_failed: bool,
    /// The desktop's paste permission where Enbate7 pastes through the
    /// RemoteDesktop portal (GNOME and KDE on Wayland); `None` elsewhere.
    pub(super) paste: Option<super::paste_access::PasteAccess>,
    /// A Wayland desktop without data-control (GNOME): a paste can't put
    /// the clipboard back unless Labs › Restore clipboard on GNOME is on.
    pub(super) clipboard_unrestorable: bool,
    /// This Wayland desktop offers no input-method protocol, so Labs › Live
    /// typing can't work here (GNOME, KDE): its card says so. Fixtures keep
    /// it false.
    pub(super) live_typing_unsupported: bool,
    /// This Wayland compositor offers `xx-hotkey-v1`, so Labs › Compositor
    /// shortcuts can bind there (Hyprland 0.57+). Fixtures keep it false.
    pub(super) compositor_hotkeys: bool,
    /// A scene's state: [`Self::setup_status`] reports `permissions` on
    /// every OS rather than asking this computer.
    preview: bool,
    /// macOS 27 lists Accessibility as "Device Control and Data Access", and
    /// 27.3 as "System & App Protection Override"
    /// (`permission_guide::list_name`); the permission rows use that name.
    pub(super) accessibility_renamed: bool,
    /// Whether System Settings takes a tile dragged into the Accessibility
    /// list (`permission_guide::drag_supported`); macOS 27.3 adds Enbate7 with +
    /// instead, so no copy asks for a drag there.
    pub(super) accessibility_drag_supported: bool,
    /// Whether macOS 27.3 split Accessibility from System & App Protection
    /// Override (`permission_guide::split_accessibility`). There posting key
    /// events is its own grant, and the post-event preflight can stay false
    /// after a grant until Enbate7 restarts, so a stale row offers a restart
    /// rather than a TCC reset that would drop the grant.
    pub(super) accessibility_split: bool,
    /// Whether that one restart was already used (`onboarding::
    /// post_event_restart_recorded`). A row that still reads stale then takes
    /// the reset flow, so a grant that never lands cannot restart forever.
    pub(super) accessibility_restart_done: bool,
    /// The Annotate and Capture panes' host state; `None` hides them.
    #[cfg(hex_capture)]
    pub(super) scrawl: Option<ScrawlView>,
}

/// Whether this real Linux session is Wayland; other OSes have no row that
/// asks, and a preview is Wayland so its Linux scenes show the Wayland labs.
fn wayland_session() -> bool {
    #[cfg(target_os = "linux")]
    {
        crate::linux::session::LinuxSession::detect().is_wayland()
    }
    #[cfg(not(target_os = "linux"))]
    {
        true
    }
}

impl PlatformState {
    pub(super) fn new(caps: Capabilities) -> Self {
        Self {
            caps,
            wayland: wayland_session(),
            input_sources: Vec::new(),
            permissions: crate::desktop::onboarding::status_with_transcription_model(false),
            permissions_asked: Vec::new(),
            permissions_stale: Vec::new(),
            permissions_shown: Vec::new(),
            system_audio: false,
            login_item: None,
            login_item_checking: false,
            login_item_error: None,
            login_item_requested: None,
            notes: NotesAvailability::Available,
            relaunch_failed: false,
            paste: None,
            clipboard_unrestorable: false,
            live_typing_unsupported: false,
            compositor_hotkeys: false,
            preview: false,
            accessibility_renamed: false,
            accessibility_drag_supported: true,
            accessibility_split: false,
            accessibility_restart_done: false,
            #[cfg(hex_capture)]
            scrawl: None,
        }
    }

    /// The permission state with `transcription_model` from the caller,
    /// which knows the selected model.
    pub(super) fn setup_status(&self, transcription_model: bool) -> SetupStatus {
        if !self.caps.permissions && !self.preview {
            return crate::desktop::onboarding::status_with_transcription_model(
                transcription_model,
            );
        }
        SetupStatus {
            transcription_model,
            ..self.permissions
        }
    }

    /// Adopts what the window host's login item reported: `None` where the
    /// host has no such row (it stays unavailable), an error beside the last
    /// known state.
    pub(super) fn set_login_item(&mut self, result: Option<Result<LoginItemStatus, String>>) {
        match result {
            None => {}
            Some(Ok(status)) => {
                self.login_item = Some(status);
                self.login_item_error = None;
            }
            Some(Err(error)) => {
                self.login_item.get_or_insert(LoginItemStatus::Disabled);
                self.login_item_error = Some(error);
            }
        }
    }

    /// Whether the Launch at login switch shows on: the pending click, else
    /// what macOS last reported.
    pub(super) fn login_item_on(&self) -> bool {
        self.login_item_requested
            .unwrap_or(self.login_item == Some(LoginItemStatus::Enabled))
    }

    /// The switch was pressed: it shows `enabled` while the host asks macOS.
    pub(super) fn request_login_item(&mut self, enabled: bool) {
        self.login_item_requested = Some(enabled);
        self.login_item_error = None;
    }

    /// Adopts the login item worker's answer. `settled` is false while a
    /// later click still waits behind it: the switch keeps that click and
    /// only the reported status is remembered. Once settled, the switch
    /// shows macOS's state, springing back beside the error if the request
    /// failed or macOS kept the other state.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub(super) fn login_item_answered(&mut self, answer: LoginItemResult, settled: bool) {
        let current = settled || self.login_item_requested.is_none();
        let error = match answer {
            Ok(status) => {
                self.login_item = Some(status);
                None
            }
            Err(failure) => {
                if failure.status.is_some() {
                    self.login_item = failure.status;
                }
                Some(failure.message)
            }
        };
        if current {
            self.login_item_requested = None;
            self.login_item_error = error;
        }
    }

    pub(super) fn asked(&self, kind: PermissionKind) -> bool {
        self.permissions_asked.contains(&kind)
    }

    pub(super) fn note_asked(&mut self, kind: PermissionKind) {
        if !self.asked(kind) {
            self.permissions_asked.push(kind);
        }
    }

    pub(super) fn stale(&self, kind: PermissionKind) -> bool {
        self.permissions_stale.contains(&kind)
    }

    pub(super) fn note_stale(&mut self, kind: PermissionKind) {
        self.note_asked(kind);
        if !self.stale(kind) {
            self.permissions_stale.push(kind);
        }
    }

    pub(super) fn clear_stale(&mut self, kind: PermissionKind) {
        self.permissions_stale.retain(|entry| *entry != kind);
    }

    /// Whether a stale row should offer Restart Enbate7 rather than resetting TCC:
    /// macOS 27.3's post-event preflight keeps its launch-time answer, so a
    /// reset there would drop a grant that may already be on. One restart is
    /// offered per pending grant; a row stale after it takes the reset flow.
    fn restart_on_stale(&self, kind: PermissionKind) -> bool {
        self.accessibility_split
            && !self.accessibility_restart_done
            && kind == PermissionKind::Accessibility
    }

    pub(super) fn control_for(
        &self,
        kind: PermissionKind,
        permitted: bool,
    ) -> super::lists::PermissionControl {
        use super::lists::PermissionControl;
        if permitted {
            PermissionControl::Allowed
        } else if self.stale(kind) && self.restart_on_stale(kind) {
            // macOS 27.3: the post-event preflight reads stale until Enbate7
            // restarts, so resetting TCC would drop a grant that is already on.
            PermissionControl::Restart
        } else if self.stale(kind) {
            PermissionControl::Stale
        } else if self.asked(kind) {
            PermissionControl::Waiting
        } else {
            PermissionControl::Allow
        }
    }

    /// Deterministic macOS state for scenes: every permission granted, the
    /// login item off.
    pub(super) fn preview(caps: Capabilities) -> Self {
        let mut state = Self::new(caps);
        state.preview = true;
        state.wayland = true;
        let ready = PermissionState::Ready;
        state.permissions = SetupStatus {
            microphone: ready,
            accessibility: ready,
            transcription_model: true,
        };
        state.system_audio = true;
        state.login_item = caps.launch_at_login.then_some(LoginItemStatus::Disabled);
        state
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum PlatformRequest {
    /// Request the microphone or open the System Settings guide.
    Permission(PermissionAction),
    /// Screen & System Audio Recording.
    SystemAudio,
    SetLaunchAtLogin(bool),
    OpenLoginItemSettings,
    RefreshLoginItem,
    /// Quit and reopen Enbate7 so macOS applies new permissions.
    Relaunch,
    /// Show a file selected in the system's file manager.
    RevealFile(PathBuf),
    #[cfg(hex_capture)]
    Scrawl(ScrawlRequest),
}

/// The host that performs [`PlatformRequest`]s and refreshes
/// [`PlatformState`] on its own OS.
// Only macOS has a native host.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(super) trait NativeHost {
    fn send(&mut self, request: PlatformRequest) -> Result<(), String>;
    /// Copies fresh state in; true when anything shown changed.
    fn poll(&mut self, state: &mut PlatformState) -> bool;
    /// What the tour hears from the runtime: practice dictation outcomes
    /// while `practicing`, and a shortcut listener that failed to start.
    fn tour_inputs(&mut self, practicing: bool) -> Vec<Input>;
}

pub(super) enum PlatformHost {
    /// Linux and Windows: their runtimes own everything but the practice
    /// dictation, which the window reads from the listener's event log. On
    /// Linux the dictation host runs in this process, so Annotate is asked of
    /// it directly.
    Local(super::practice::LocalPractice),
    /// Scenes and tests: requests are recorded, never performed.
    Fixture(Vec<PlatformRequest>),
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Native(Box<dyn NativeHost>),
}

impl PlatformHost {
    pub(super) fn send(&mut self, request: PlatformRequest) -> Result<(), String> {
        if let (Self::Local(_), PlatformRequest::RevealFile(path)) = (&self, &request) {
            crate::desktop::files::reveal(path);
            return Ok(());
        }
        match self {
            #[cfg(target_os = "linux")]
            Self::Local(_) => {
                if let PlatformRequest::Scrawl(request) = request {
                    scrawl_request(request);
                }
                Ok(())
            }
            // Windows: the one permission is the microphone switch in Settings.
            #[cfg(target_os = "windows")]
            Self::Local(_) => {
                if request
                    == PlatformRequest::Permission(PermissionAction::ShowGuide(
                        PermissionKind::Microphone,
                    ))
                {
                    crate::desktop::links::open_url(
                        crate::desktop::onboarding::WINDOWS_MICROPHONE_SETTINGS,
                    )
                    .map_err(|error| format!("{error:#}"))?;
                }
                if request == PlatformRequest::OpenLoginItemSettings {
                    crate::desktop::links::open_url("ms-settings:startupapps")
                        .map_err(|error| format!("{error:#}"))?;
                }
                if let PlatformRequest::Scrawl(request) = request {
                    scrawl_request(request);
                }
                Ok(())
            }
            #[cfg(target_os = "macos")]
            Self::Local(_) => Ok(()),
            Self::Fixture(sent) => {
                sent.push(request);
                Ok(())
            }
            Self::Native(host) => host.send(request),
        }
    }

    pub(super) fn poll(&mut self, state: &mut PlatformState) -> bool {
        match self {
            Self::Native(host) => host.poll(state),
            #[cfg(not(target_os = "macos"))]
            Self::Local(_) => scrawl_poll(state),
            _ => false,
        }
    }

    pub(super) fn tour_inputs(&mut self, practicing: bool) -> Vec<Input> {
        match self {
            Self::Native(host) => host.tour_inputs(practicing),
            Self::Local(practice) => practice.tour_inputs(practicing),
            Self::Fixture(_) => Vec::new(),
        }
    }

    pub(super) fn is_fixture(&self) -> bool {
        matches!(self, Self::Fixture(_))
    }

    /// Re-reads Launch at login from the OS (non-blocking worker refresh on
    /// macOS, direct registry/autostart read on Windows and Linux). Fixtures
    /// keep their scripted state untouched.
    pub(super) fn refresh_login_item(&mut self, state: &mut PlatformState) {
        match self {
            Self::Local(_) => state.set_login_item(super::host::launch_at_login()),
            Self::Native(host) => {
                state.login_item_checking = true;
                let _ = host.send(PlatformRequest::RefreshLoginItem);
            }
            Self::Fixture(_) => {}
        }
    }
}

/// The Annotate pane on Linux and Windows. Linux's portal asks for the screen at each capture and
/// Windows asks nothing, so nothing is granted ahead of time, and Scrawl's
/// own app is macOS's.
#[cfg(not(target_os = "macos"))]
fn scrawl_poll(state: &mut PlatformState) -> bool {
    if state.scrawl.is_some() {
        return false;
    }
    state.scrawl = Some(ScrawlView::preview());
    true
}

/// Reveals the captures folder. Choosing another is the window's own
/// (`scrawl::folder`), since it saves the settings here.
#[cfg(not(target_os = "macos"))]
fn scrawl_request(request: ScrawlRequest) {
    if request == ScrawlRequest::RevealFolder {
        let folder = crate::app_settings::capture_settings().captures_dir();
        if std::fs::create_dir_all(&folder).is_ok()
            && let Err(error) = scrawl_capture::handoff::open_path(&folder)
        {
            tracing::warn!(
                error = format!("{error:#}"),
                "could not reveal the captures folder"
            );
        }
    }
}

/// Why a capability is on for some OSes and off for others. Every
/// difference between [`Capabilities::LINUX`], [`Capabilities::MACOS`], and
/// [`Capabilities::WINDOWS`] names one in [`DIFFERENCES`], so a Mac-only
/// feature is a recorded, reviewed choice rather than drift.
#[cfg(test)]
#[derive(Clone, Copy, Debug)]
enum Difference {
    /// Belongs to one OS's own pattern (the Dock, TCC).
    OsPattern(&'static str),
    /// Can't be done there as policy stands.
    Impossible(&'static str),
    /// Can be done there; nobody has built the adapter yet.
    Pending(&'static str),
}

#[cfg(test)]
impl Difference {
    fn why(self) -> &'static str {
        match self {
            Self::OsPattern(why) | Self::Impossible(why) | Self::Pending(why) => why,
        }
    }
}

#[cfg(test)]
const DIFFERENCES: &[(&str, Difference)] = &[
    (
        "permissions",
        Difference::OsPattern("only macOS gates dictation on privacy permissions (TCC)"),
    ),
    (
        "dock_icon",
        Difference::OsPattern("the Dock; Windows and Linux have no dock policy"),
    ),
    (
        "listener_control",
        Difference::OsPattern("macOS listens once setup is ready; its menu bar is the control"),
    ),
    (
        "terminal_paste",
        Difference::OsPattern("macOS terminals take ⌘V; Windows keeps the row in Labs"),
    ),
    (
        "share_shortcut",
        Difference::Pending("a macOS event tap could pass the shortcut through too"),
    ),
    (
        "modifier_sides",
        Difference::Impossible("X11 grabs and the Wayland portal see no sides"),
    ),
    (
        "app_model_switching",
        Difference::Pending(
            "the Linux service has no foreground-mode model switch; X11 could watch the \
             focused app the way mode matching already does",
        ),
    ),
    (
        "typed_text",
        Difference::OsPattern(
            "the feature reads and replaces text in the focused Linux app; macOS and Windows \
             would need their own adapters",
        ),
    ),
    (
        "screen_vocabulary",
        Difference::Pending(
            "only macOS reads terms from the focused window through Accessibility so far",
        ),
    ),
    (
        "learn_from_corrections",
        Difference::Pending(
            "only macOS watches the pasted text field through Accessibility so far",
        ),
    ),
    (
        "cli_link",
        Difference::OsPattern(
            "hex stays inside Enbate7.app on macOS; the Linux and Windows installers put it on PATH",
        ),
    ),
];

impl Capabilities {
    /// Every capability by name. Destructuring makes a new capability a
    /// compile error here until it is named.
    pub(super) fn fields(self) -> [(&'static str, bool); 14] {
        let Self {
            os: _,
            permissions,
            launch_at_login,
            dock_icon,
            listener_control,
            terminal_paste,
            share_shortcut,
            practice_dictation,
            modifier_sides,
            keyboard_model_switching,
            app_model_switching,
            typed_text,
            screen_vocabulary,
            learn_from_corrections,
            cli_link,
        } = self;
        [
            ("permissions", permissions),
            ("launch_at_login", launch_at_login),
            ("dock_icon", dock_icon),
            ("listener_control", listener_control),
            ("terminal_paste", terminal_paste),
            ("share_shortcut", share_shortcut),
            ("practice_dictation", practice_dictation),
            ("modifier_sides", modifier_sides),
            ("keyboard_model_switching", keyboard_model_switching),
            ("app_model_switching", app_model_switching),
            ("typed_text", typed_text),
            ("screen_vocabulary", screen_vocabulary),
            ("learn_from_corrections", learn_from_corrections),
            ("cli_link", cli_link),
        ]
    }
}

/// What this OS's Enbate7 can do, by capability name, for `enbate7 status` and the
/// settings `enbate7 settings` can change here.
pub(crate) fn capabilities() -> std::collections::BTreeMap<String, bool> {
    Capabilities::current()
        .fields()
        .into_iter()
        .map(|(name, on)| (name.to_owned(), on))
        .collect()
}

/// Whether this OS's Enbate7 has the capability `name` ([`capabilities`]).
pub(crate) fn capability(name: &str) -> bool {
    Capabilities::current()
        .fields()
        .into_iter()
        .any(|(field, on)| field == name && on)
}

#[cfg(test)]
mod parity_tests {
    use super::*;

    #[test]
    fn capabilities_differ_across_oses_only_for_a_recorded_reason() {
        let [linux, macos, windows] = [
            Capabilities::LINUX,
            Capabilities::MACOS,
            Capabilities::WINDOWS,
        ]
        .map(Capabilities::fields);
        let reason = |name: &str| {
            DIFFERENCES
                .iter()
                .find(|(field, _)| *field == name)
                .map(|(_, why)| why.why())
        };
        for index in 0..linux.len() {
            let (name, on_linux) = linux[index];
            let (on_macos, on_windows) = (macos[index].1, windows[index].1);
            let differs = !(on_linux == on_macos && on_macos == on_windows);
            match (differs, reason(name)) {
                (true, None) => panic!(
                    "`{name}` is linux {on_linux}, macOS {on_macos}, windows {on_windows}; \
                     port it or record why in DIFFERENCES"
                ),
                (false, Some(why)) => panic!(
                    "`{name}` is the same on every OS now; drop its DIFFERENCES entry ({why})"
                ),
                _ => {}
            }
        }
        for (name, _) in DIFFERENCES {
            assert!(
                linux.iter().any(|(field, _)| field == name),
                "DIFFERENCES names `{name}`, which is no capability"
            );
        }
    }
}
