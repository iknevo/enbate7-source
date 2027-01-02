//! Selective SF Symbol icons for Enbate7's macOS menu bar (`NSMenuItem`).
//!
//! Only rows that carry a meaningful visual cue get a symbol. `View History`, `Settings…`, `Check for Updates…` and `Quit Enbate7`
//! intentionally have none: they stay plain text like most items in macOS's
//! own menus, so the few icons that do appear stand out.

use objc2::rc::Retained;
use objc2_app_kit::{NSImage, NSMenuItem};
use objc2_foundation::NSString;

/// An SF Symbol for a menu bar action item.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum MenuIcon {
    Dictate,
    PauseEnbate7,
    ResumeEnbate7,
    Annotate,
    PasteLast,
    CopyAudio,
    CopyRecent,
    SpeechModel,
    Vocabulary,
}

impl MenuIcon {
    /// The SF Symbols name for this item.
    pub(super) fn symbol_name(self) -> &'static str {
        match self {
            Self::Dictate => "waveform",
            Self::PauseEnbate7 => "pause.circle",
            Self::ResumeEnbate7 => "play.circle",
            Self::Annotate => "pencil.tip.crop.circle",
            Self::PasteLast => "doc.on.clipboard",
            Self::CopyAudio => "waveform.circle",
            Self::CopyRecent => "clock.arrow.circlepath",
            Self::SpeechModel => "waveform.badge.mic",
            Self::Vocabulary => "text.book.closed",
        }
    }
}

/// Creates the symbol image for `icon`, or `None` when macOS lacks the
/// symbol (or the symbol catalog is unavailable). Never panics.
///
/// Every icon is a template image so AppKit tints it for the menu's
/// appearance.
pub(super) fn image(icon: MenuIcon) -> Option<Retained<NSImage>> {
    let name = NSString::from_str(icon.symbol_name());
    let symbol = NSImage::imageWithSystemSymbolName_accessibilityDescription(&name, None)?;
    symbol.setTemplate(true);
    Some(symbol)
}

/// Sets `item`'s image to `icon`'s symbol, or clears it when `icon` is `None`
/// or unavailable.
pub(super) fn apply_icon(item: &NSMenuItem, icon: Option<MenuIcon>) {
    item.setImage(icon.and_then(image).as_deref());
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVERY_ICON: [MenuIcon; 9] = [
        MenuIcon::Dictate,
        MenuIcon::PauseEnbate7,
        MenuIcon::ResumeEnbate7,
        MenuIcon::Annotate,
        MenuIcon::PasteLast,
        MenuIcon::CopyAudio,
        MenuIcon::CopyRecent,
        MenuIcon::SpeechModel,
        MenuIcon::Vocabulary,
    ];

    #[test]
    fn every_variant_names_a_symbol() {
        for icon in EVERY_ICON {
            let name = icon.symbol_name();
            assert!(!name.is_empty(), "{icon:?} has no symbol name");
            assert!(
                name.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.'),
                "{icon:?} symbol name {name:?} is not a valid SF Symbol identifier"
            );
        }
    }

    #[test]
    fn every_symbol_resolves_to_a_valid_image() {
        for icon in EVERY_ICON {
            let symbol = image(icon)
                .unwrap_or_else(|| panic!("{icon:?} ({}) did not resolve", icon.symbol_name()));
            assert!(
                symbol.isValid(),
                "{icon:?} ({}) resolved to an invalid image",
                icon.symbol_name()
            );
        }
    }
}
