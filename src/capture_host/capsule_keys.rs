//! The keys the capsule's picker takes while it is on screen, and the grab that
//! holds them.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

/// A key the capsule gets while its picker is open: it never takes focus, so
/// these never reach the app in front.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CapsuleKey {
    /// The capture shortcut: the picker records what it is on.
    Shortcut,
    /// Only the macOS listener hands the capsule Escape.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Escape,
}

/// What an [`OnCapsuleKey`] does with one key.
type OnCapsuleKey = Arc<dyn Fn(CapsuleKey) + Send + Sync>;

struct KeyGrab {
    id: u64,
    on_key: OnCapsuleKey,
}

static GRAB: Mutex<Option<KeyGrab>> = Mutex::new(None);
static GRABS: AtomicU64 = AtomicU64::new(0);
/// Whether [`GRAB`] holds the keys, for the tap, without its lock.
static GRABBED: AtomicBool = AtomicBool::new(false);

fn grab() -> MutexGuard<'static, Option<KeyGrab>> {
    GRAB.lock().unwrap_or_else(|error| error.into_inner())
}

/// The capsule takes its keys until the guard drops. Each key goes to `on_key`
/// on the listener's thread: it must not block. A newer grab replaces an older
/// one.
pub fn take_keys(on_key: impl Fn(CapsuleKey) + Send + Sync + 'static) -> CapsuleKeyGrab {
    let id = GRABS.fetch_add(1, Ordering::Relaxed) + 1;
    *grab() = Some(KeyGrab {
        id,
        on_key: Arc::new(on_key),
    });
    GRABBED.store(true, Ordering::Release);
    CapsuleKeyGrab(id)
}

/// The capsule's keys; see [`take_keys`].
#[must_use = "the capsule lets the keys go when this drops"]
pub struct CapsuleKeyGrab(u64);

impl Drop for CapsuleKeyGrab {
    fn drop(&mut self) {
        let mut grab = grab();
        if grab.as_ref().is_some_and(|grab| grab.id == self.0) {
            *grab = None;
            GRABBED.store(false, Ordering::Release);
        }
    }
}

/// Whether the capsule's picker is open.
pub fn picking() -> bool {
    GRABBED.load(Ordering::Acquire)
}

/// Hands `key` to the capsule while it takes keys; false otherwise.
pub fn capsule_key(key: CapsuleKey) -> bool {
    let on_key = grab().as_ref().map(|grab| grab.on_key.clone());
    on_key.map(|on_key| on_key(key)).is_some()
}
