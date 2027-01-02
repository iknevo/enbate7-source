//! The text one processing run hands the paste, History, and Paste Last.

pub struct Processed {
    pub text: String,
    /// A voice prompt that deliberately asked nothing: the listeners finish
    /// quietly instead of failing on empty text. Never true for an ordinary
    /// empty output.
    pub nothing: bool,
    pub observation: Option<ProcessingObservation>,
}

pub type ProcessingObservation = crate::desktop::events::DictationProcessing;

impl Processed {
    /// `text` as heard, with no step run (Dictate without processing on the
    /// Linux and Windows listeners; macOS skips processing in `parakeet`).
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    pub fn unchanged(text: &str) -> Self {
        Self {
            text: text.to_string(),
            nothing: false,
            observation: None,
        }
    }
}
