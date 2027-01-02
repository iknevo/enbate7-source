//! The floating guide beside System Settings' Privacy & Security pane: it
//! opens the pane for one permission, clears stale TCC
//! rows in the background, and offers Enbate7 as a drag tile (or, for a refused
//! microphone, asks to switch Enbate7 on), closing once it is granted.

use std::ffi::CStr;

use objc2::MainThreadMarker;

use crate::desktop::onboarding::{
    DEFAULT_MAC_BUNDLE_ID, PermissionKind, SettingsFocus, TccResetOutcome, classify_tccutil_reset,
    own_tcc_services,
};

unsafe extern "C" {
    fn enbate7_show_permission_guide(permission: i32);
    fn enbate7_close_permission_guide(permission: i32);
    fn enbate7_permission_guide_active(permission: i32) -> bool;
    fn enbate7_permission_list_name(permission: i32) -> *const std::ffi::c_char;
    fn enbate7_permission_drag_supported(permission: i32) -> bool;
    fn enbate7_permission_split_accessibility() -> bool;
    fn enbate7_permission_settings_state() -> i32;
    fn enbate7_prompt_accessibility_trust() -> bool;
    fn enbate7_running_app_bundle_id(buf: *mut u8, cap: usize) -> usize;
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    /// Whether this process may post key events, the privilege behind ⌘V.
    safe fn CGPreflightPostEventAccess() -> bool;
    /// Asks macOS for that privilege and shows its request. macOS 27.3 moved
    /// the grant to System & App Protection Override, where an app appears
    /// only after it asks.
    safe fn CGRequestPostEventAccess() -> bool;
}

const fn code(kind: PermissionKind) -> i32 {
    match kind {
        PermissionKind::Accessibility => 1,
        PermissionKind::Microphone => 2,
        PermissionKind::ScreenRecording => 3,
    }
}

pub(crate) fn show(kind: PermissionKind) {
    if kind == PermissionKind::ScreenRecording {
        // The guide's own preflight keeps the answer it read at launch;
        // the watched read is the one that sees the grant, so start it
        // fresh as the guide opens.
        crate::capture_host::invalidate_screen_access();
    }
    if MainThreadMarker::new().is_some() {
        unsafe { enbate7_show_permission_guide(code(kind)) };
    }
}

/// Whether the native guide for `kind` is open. Main thread only.
pub(crate) fn active(kind: PermissionKind) -> bool {
    MainThreadMarker::new().is_some() && unsafe { enbate7_permission_guide_active(code(kind)) }
}

/// Dismisses the native guide for `kind` once Enbate7 has what it asked for.
/// Main thread only.
pub(crate) fn close(kind: PermissionKind) {
    if MainThreadMarker::new().is_some() {
        unsafe { enbate7_close_permission_guide(code(kind)) };
    }
}

/// Whether a Screen Recording guide has nothing left to ask: the watched
/// read saw the grant (usable now or after a restart).
pub(crate) fn screen_recording_answered(access: crate::capture_host::ScreenAccess) -> bool {
    access != crate::capture_host::ScreenAccess::Off
}

/// What System Settings calls the list: macOS 27 renamed Accessibility, and
/// 27.3 renamed it again to "System & App Protection Override".
pub(crate) fn list_name(kind: PermissionKind) -> &'static str {
    let name = unsafe { CStr::from_ptr(enbate7_permission_list_name(code(kind))) };
    name.to_str().unwrap_or("Accessibility")
}

/// Whether Enbate7's guide can offer a tile to drag into `kind`'s list.
///
/// macOS 27.3's System & App Protection Override rejects dropped tiles: it
/// asks for a click on the Privacy & Security notification instead, and apps
/// are added with the pane's own + control. The Microphone list never takes a
/// tile either, because it only holds apps that already asked.
pub(crate) fn drag_supported(kind: PermissionKind) -> bool {
    unsafe { enbate7_permission_drag_supported(code(kind)) }
}

/// Whether macOS 27.3 split Accessibility into Accessibility and System & App
/// Protection Override. There the Accessibility grant no longer covers posting
/// key events, so setup and paste ask about that privilege separately.
pub(crate) fn split_accessibility() -> bool {
    unsafe { enbate7_permission_split_accessibility() }
}

/// Whether macOS lets this process post key events: the privilege behind ⌘V,
/// Return, and typed text. On macOS 27.3 it is granted through System & App
/// Protection Override, apart from the Accessibility (AX) trust that lets Enbate7
/// read the focused app. The answer keeps its launch-time value, so a grant
/// made while Enbate7 runs shows only after Enbate7 restarts.
pub(crate) fn post_event_access() -> bool {
    CGPreflightPostEventAccess()
}

/// Asks macOS to allow this process to post key events, and shows its request
/// (on macOS 27.3 the Privacy & Security notification that adds Enbate7 to System
/// & App Protection Override). Below 27.3 the Accessibility grant already
/// covers posting, so nothing is asked. The answer is logged: a fresh grant
/// can read as refused until Enbate7 restarts, so no caller can act on it.
pub(crate) fn request_post_event_access() {
    if !split_accessibility() {
        return;
    }
    let granted = CGRequestPostEventAccess();
    tracing::info!(
        granted = granted,
        "asked macOS for permission to post key events (System & App Protection Override)"
    );
}

/// Whether System Settings has an open window, whether it is frontmost, and
/// whether Enbate7 is active. Main thread only.
pub(crate) fn settings_focus() -> SettingsFocus {
    if MainThreadMarker::new().is_none() {
        return SettingsFocus::default();
    }
    let bits = unsafe { enbate7_permission_settings_state() };
    SettingsFocus {
        settings_open: bits & 1 != 0,
        settings_frontmost: bits & 2 != 0,
        enbate7_active: bits & 4 != 0,
    }
}

/// Registers the running binary in TCC's Accessibility list and triggers
/// macOS's prompt when untrusted.
pub(crate) fn prompt_accessibility_trust() -> bool {
    unsafe { enbate7_prompt_accessibility_trust() }
}

/// The running `.app` bundle's `CFBundleIdentifier`, or the build's default
/// Enbate7 identifier (`io.github.iknevo.oolha`) outside a bundle.
pub(crate) fn running_bundle_id() -> String {
    let mut buf = [0u8; 256];
    let len = unsafe { enbate7_running_app_bundle_id(buf.as_mut_ptr(), buf.len()) };
    if len > 0
        && let Ok(id) = std::str::from_utf8(&buf[..len])
    {
        return id.to_owned();
    }
    DEFAULT_MAC_BUNDLE_ID.to_owned()
}

fn tccutil_allowed() -> bool {
    #[cfg(test)]
    {
        false
    }
    #[cfg(not(test))]
    {
        !std::env::args_os()
            .any(|arg| arg == "--snap" || arg == "--video" || arg == "--list-scenes")
    }
}

fn reset_bundle_service(service: &str, bundle_id: &str) {
    if !tccutil_allowed() {
        return;
    }
    let output = crate::desktop::background_process::command("/usr/bin/tccutil")
        .args(["reset", service, bundle_id])
        .output();
    match output {
        Ok(output) => {
            let stderr = String::from_utf8_lossy(&output.stderr);
            match classify_tccutil_reset(output.status.code(), &stderr) {
                TccResetOutcome::Cleared => {
                    tracing::info!(service, bundle_id, "cleared stale TCC permission entry");
                }
                TccResetOutcome::NothingToClear => {
                    tracing::debug!(service, bundle_id, "no TCC entry on disk to clear");
                }
                TccResetOutcome::Failed => {
                    tracing::warn!(
                        service,
                        bundle_id,
                        code = ?output.status.code(),
                        stderr = stderr.trim(),
                        "tccutil reset did not succeed"
                    );
                }
            }
        }
        Err(error) => {
            tracing::warn!(%error, service, bundle_id, "could not run tccutil reset");
        }
    }
}

/// Resets the running bundle ID for `kind` off the UI thread, then calls `done` so the main thread can re-prompt and reopen
/// System Settings.
pub(crate) fn reset_and_reopen_async(
    kind: PermissionKind,
    done: impl FnOnce(PermissionKind) + Send + 'static,
) {
    let own_services = own_tcc_services(kind);
    if own_services.is_empty() {
        done(kind);
        return;
    }
    let bundle_id = running_bundle_id();
    if let Err(error) = std::thread::Builder::new()
        .name("enbate7-tcc-reset".into())
        .spawn(move || {
            for service in own_services {
                reset_bundle_service(service, &bundle_id);
            }
            done(kind);
        })
    {
        tracing::warn!(%error, ?kind, "could not start TCC permission reset");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture_host::ScreenAccess;

    /// A grant Enbate7 can use now, or one it can use only after a restart, both
    /// answer the Screen Recording guide; only an Off read leaves it up.
    #[test]
    fn a_screen_recording_grant_in_either_form_dismisses_the_guide() {
        assert!(!screen_recording_answered(ScreenAccess::Off));
        assert!(screen_recording_answered(ScreenAccess::NeedsRestart));
        assert!(screen_recording_answered(ScreenAccess::Allowed));
    }

    /// Only macOS 27.3's renamed Accessibility list lost the dropped tile;
    /// the Microphone list never took one, and the other lists still do.
    #[test]
    fn only_macos_27_3_accessibility_refuses_the_dragged_tile() {
        assert!(!drag_supported(PermissionKind::Microphone));
        assert!(drag_supported(PermissionKind::ScreenRecording));
        assert_eq!(
            drag_supported(PermissionKind::Accessibility),
            list_name(PermissionKind::Accessibility) != "System & App Protection Override",
        );
    }
}
