//! Annotate on GNOME. A Wayland compositor without layer-shell (GNOME) gives
//! Rune no surface for Annotate's capsule or ink, so there they open on
//! XWayland as override-redirect windows that take the pointer and never
//! keyboard focus, and only while this user's XWayland already runs: Enbate7
//! never starts it, and without it a capture records but shows neither. The
//! capsule, ink, and the picker's overlay share one decision. They take no
//! keys there, so Esc can't stop drawing: the capsule's pen button or letting
//! go of a held Annotate key does.

/// Whether Annotate's overlays may float on XWayland, read as each shows:
/// only on a Wayland compositor without layer-shell (GNOME), and only while
/// this user's XWayland already runs.
pub(crate) fn on_xwayland() -> bool {
    floats_on_xwayland(
        without_layer_shell,
        crate::linux::clipboard::xwayland_running,
    )
}

/// Whether the ink overlay can only ever show on XWayland here. Its input
/// and key policy are fixed when it is made, so on such a session it takes
/// the pointer in regions and no keys from the start: an XWayland window
/// made click-through can never take the pointer later, and Rune never shows
/// a `KeyPolicy::OnDemand` overlay on XWayland.
pub(crate) fn ink_uses_xwayland_pointer() -> bool {
    without_layer_shell()
}

/// Whether this session is Wayland on a compositor without layer-shell
/// (GNOME), where an overlay that takes clicks can only show on XWayland.
fn without_layer_shell() -> bool {
    crate::linux::session::LinuxSession::detect().is_wayland()
        && !crate::linux::paste::wayland_offers(crate::linux::rune_hud::LAYER_SHELL)
}

fn floats_on_xwayland(
    without_layer_shell: impl FnOnce() -> bool,
    running: impl FnOnce() -> bool,
) -> bool {
    without_layer_shell() && running()
}

#[cfg(test)]
mod tests {
    use super::floats_on_xwayland;

    #[test]
    fn floats_only_without_layer_shell_while_xwayland_runs() {
        assert!(floats_on_xwayland(|| true, || true));
        assert!(
            !floats_on_xwayland(|| false, || true),
            "layer-shell (or X11) keeps its own overlays"
        );
        assert!(
            !floats_on_xwayland(|| true, || false),
            "never starts XWayland"
        );
    }

    #[test]
    fn looks_for_xwayland_only_without_layer_shell() {
        let looked = std::cell::Cell::new(false);
        let look = || {
            looked.set(true);
            true
        };
        assert!(!floats_on_xwayland(|| false, look));
        assert!(!looked.get());
    }
}
