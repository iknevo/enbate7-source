//! Quitting by hand while the window is open closes the window and leaves
//! Enbate7 in the menu bar: ⌘Q, and Quit in the Dock or the app switcher. The
//! menu bar's Quit, `enbate7 quit`, logout, and System Settings' Quit & Reopen
//! still end it.

use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::sel;
use objc2_app_kit::{NSApplication, NSRunningApplication};
use objc2_foundation::{MainThreadMarker, NSAppleEventDescriptor, NSAppleEventManager};

use super::{CORE_EVENT_CLASS, MenuTarget, window_visible, with_window};

/// 'quit': the Apple event that asks an app to quit.
const QUIT_APPLICATION: u32 = u32::from_be_bytes(*b"quit");
/// 'spid': the process that sent an Apple event.
const SENDER_PID: u32 = u32::from_be_bytes(*b"spid");
const DOCK: &str = "com.apple.dock";

/// Whether a quit by hand only closes the window: there is one to close, and
/// the menu bar icon is there to open it again.
pub(super) fn stays_in_menu_bar(window_visible: bool, icon_shown: bool) -> bool {
    window_visible && icon_shown
}

/// ⌘Q or the Dock's Quit: closes the window, or quits when that would leave
/// nothing to close or no way back.
pub(super) fn by_hand() {
    let icon_shown = super::status_item::installed();
    if stays_in_menu_bar(window_visible(), icon_shown) {
        tracing::info!("closing the window; Enbate7 stays in the menu bar");
        with_window(|window| window.close());
    } else {
        with_window(|window| window.quit());
    }
}

/// Sends quit Apple events to the target's `handleQuit:withReplyEvent:`.
/// Install inside the loop, once AppKit has set up its own handler.
pub(super) fn handle_quit_events(target: &MenuTarget) {
    // SAFETY: the target outlives the handler (kept in PUMP for the app's
    // life), and the selector matches its method.
    unsafe {
        let _: () = msg_send![
            &*NSAppleEventManager::sharedAppleEventManager(),
            setEventHandler: target,
            andSelector: sel!(handleQuit:withReplyEvent:),
            forEventClass: CORE_EVENT_CLASS,
            andEventID: QUIT_APPLICATION,
        ];
    }
}

/// Answers a quit Apple event. Only the Dock's is a person closing Enbate7;
/// anything else (logout, System Settings, a script) needs it gone, so it goes
/// to AppKit's terminate as it would without this handler.
pub(super) fn answer(event: Option<&AnyObject>, mtm: MainThreadMarker) {
    if event.is_some_and(sent_by_dock) {
        by_hand();
    } else {
        NSApplication::sharedApplication(mtm).terminate(None);
    }
}

fn sent_by_dock(event: &AnyObject) -> bool {
    // SAFETY: `event` is the NSAppleEventDescriptor AppKit passes a handler;
    // `attributeDescriptorForKeyword:` takes a four-character code and returns
    // an optional descriptor.
    let sender: Option<Retained<NSAppleEventDescriptor>> =
        unsafe { msg_send![event, attributeDescriptorForKeyword: SENDER_PID] };
    sender
        .and_then(|pid| {
            NSRunningApplication::runningApplicationWithProcessIdentifier(pid.int32Value())
        })
        .and_then(|app| app.bundleIdentifier())
        .is_some_and(|id| id.to_string() == DOCK)
}
