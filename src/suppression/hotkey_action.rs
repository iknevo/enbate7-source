//! What a dictation shortcut machine asks the recognizer to do.

use super::DiscardCause;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HotkeyAction {
    Start,
    Finish,
    Discard(DiscardCause),
    /// Enbate7 ended the recording: its input was lost or suspended.
    Cancel,
    /// A cancel shortcut discarded the recording: Toggle's, or Escape while a Hold capture is held.
    CancelShortcut,
    PasteLast,
}

impl HotkeyAction {
    pub fn discard_cause(self) -> Option<DiscardCause> {
        match self {
            Self::Discard(cause) => Some(cause),
            _ => None,
        }
    }
}
