//! The capabilities each key needs.

/// Settings that act only where Enbate7 has a capability (by its
/// `rune_ui::capabilities` name), the same one that shows their row in the
/// window. The first matching prefix decides.
pub const NEEDS: &[(&str, &str)] = &[
    ("show_dock_icon", "dock_icon"),
    ("screen_vocabulary", "screen_vocabulary"),
    ("learn_from_corrections", "learn_from_corrections"),
    ("enable_on_launch", "listener_control"),
];

/// The capability `key` needs, if any.
pub fn needs(key: &str) -> Option<&'static str> {
    NEEDS
        .iter()
        .find(|(prefix, _)| key == *prefix || key.starts_with(prefix))
        .map(|(_, capability)| *capability)
}
