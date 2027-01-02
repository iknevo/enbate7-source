//! Main-thread-only TIS observation. One observer runs for the app's life:
//! every change of input source rebuilds the keyboard layout snapshot.

use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};

use objc2::MainThreadMarker;

type Ref = *const c_void;

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    static kTISNotifySelectedKeyboardInputSourceChanged: Ref;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFNotificationCenterGetDistributedCenter() -> Ref;
    fn CFNotificationCenterAddObserver(
        center: Ref,
        observer: Ref,
        callback: unsafe extern "C" fn(Ref, *mut c_void, Ref, Ref, Ref),
        name: Ref,
        object: Ref,
        suspension_behavior: isize,
    );
    fn CFNotificationCenterRemoveObserver(center: Ref, observer: Ref, name: Ref, object: Ref);
}

/// Distributed notifications only mark dirty; the app's main-loop pump reads TIS.
/// The marker also keeps this owner on the main thread through teardown.
struct Watcher {
    /// The keyboard layout snapshot must be rebuilt.
    layout_changed: Box<AtomicBool>,
    _main_thread: MainThreadMarker,
}

thread_local! {
    /// Present from GUI startup for the app's life.
    static WATCHER: RefCell<Option<Watcher>> = const { RefCell::new(None) };
}

/// Starts observing input-source changes for the app's life; later calls do
/// nothing. Enbate7 rebuilds its keyboard layout snapshot on every change.
pub(crate) fn start(mtm: MainThreadMarker) {
    WATCHER.with(|slot| {
        slot.borrow_mut().get_or_insert_with(|| Watcher::new(mtm));
    });
}

/// Whether the selected source changed since the last call, so the keyboard
/// layout snapshot must be rebuilt.
pub(crate) fn take_layout_change(_mtm: MainThreadMarker) -> bool {
    WATCHER.with(|slot| {
        slot.borrow()
            .as_ref()
            .is_some_and(|watcher| watcher.layout_changed.swap(false, Ordering::AcqRel))
    })
}

impl Watcher {
    fn new(mtm: MainThreadMarker) -> Self {
        let watcher = Self {
            layout_changed: Box::new(AtomicBool::new(false)),
            _main_thread: mtm,
        };
        // SAFETY: the boxed flag has a stable address and outlives registration.
        // 4 = DeliverImmediately, including when Enbate7 is in the background.
        unsafe {
            CFNotificationCenterAddObserver(
                CFNotificationCenterGetDistributedCenter(),
                (&*watcher.layout_changed as *const AtomicBool).cast(),
                changed,
                kTISNotifySelectedKeyboardInputSourceChanged,
                ptr::null(),
                4,
            );
        }
        watcher
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        // SAFETY: unregister on the main thread before dropping the boxed flag.
        unsafe {
            CFNotificationCenterRemoveObserver(
                CFNotificationCenterGetDistributedCenter(),
                (&*self.layout_changed as *const AtomicBool).cast(),
                kTISNotifySelectedKeyboardInputSourceChanged,
                ptr::null(),
            );
        }
    }
}

unsafe extern "C" fn changed(_: Ref, observer: *mut c_void, _: Ref, _: Ref, _: Ref) {
    // SAFETY: observer is the flag registered by Watcher, removed before free.
    if let Some(layout_changed) = unsafe { observer.cast::<AtomicBool>().as_ref() } {
        layout_changed.store(true, Ordering::Release);
        // The pump idles between events; this wakes it to read the change.
        crate::macos_rune::wake_pump();
    }
}
