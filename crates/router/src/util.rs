//! Small helpers this crate shares with its host.

use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

/// `annotation-<ms>-<pid>[-n]`: unique within this process even in the same millisecond.
pub fn make_bundle_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let ms = now_epoch_ms();
    let pid = std::process::id();
    match COUNT.fetch_add(1, Ordering::Relaxed) {
        0 => format!("annotation-{ms}-{pid:x}"),
        n => format!("annotation-{ms}-{pid:x}-{n}"),
    }
}
