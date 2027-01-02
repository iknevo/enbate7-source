//! The one modal sheet and the one anchored menu a window has open at a time.

/// The one modal sheet currently open over the window.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Modal {
    Picker,
    Explainer,
    SoundSets,
    Vocabulary,
    HistoryStats,
    /// History's Fix a word (Enbate7).
    FixWord,
}

/// The one anchored menu or popover that is open.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Menu {
    Microphone,
    /// The installed models History's Transcribe again offers.
    HistoryAgain,
    /// The language of Transcribe again's chosen model, for that run.
    HistoryAgainLanguage,
    /// How long annotations are kept (the Annotate pane).
    #[cfg(hex_capture)]
    CaptureRetention,
    /// A settings row's quiet select, by the row's key.
    Pick(&'static str),
}
