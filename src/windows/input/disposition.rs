//! Whether what a low-level hook did with one event ends a paste
//! continuation.

use super::Disposition;
use super::activity;

impl Disposition {
    /// Whether the event is the user's own typing or clicking, which ends a
    /// paste continuation: it reached the app in front.
    pub(super) fn ends_continuation(
        self,
        is_down: bool,
        modifier: bool,
        extra_info: usize,
    ) -> bool {
        self == Self::Pass && activity::ends_continuation(is_down, modifier, extra_info)
    }
}
