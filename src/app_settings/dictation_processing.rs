//! What happens to a dictation's text before it pastes.

use serde::{Deserialize, Serialize};

use super::TextReplacement;
use crate::dictation::vocabulary::{VocabularyEntry, serialize_saved};

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct DictationProcessingSettings {
    pub default_mode: DictationMode,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct DictationMode {
    pub replacements: Vec<TextReplacement>,
    pub post_processing: DictationPostProcessing,
    /// Names heard and spelled here ahead of the shared vocabulary.
    #[serde(
        skip_serializing_if = "Vec::is_empty",
        serialize_with = "serialize_saved"
    )]
    pub vocabulary: Vec<VocabularyEntry>,
}

/// Persisted rewrite settings for one mode.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct DictationPostProcessing {
    pub enabled: bool,
    pub prompt: String,
    /// Optional `provider/model` key: one of Claude Code's or the model on
    /// this computer.
    pub model: Option<String>,
    pub deadline_seconds: u64,
    /// Dictations under this many words paste without the rewrite (Labs ›
    /// Paste short dictations fast). 0, every existing mode's
    /// value, always rewrites.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub skip_under_words: u32,
    /// Enbate7: Claude Code rewrites when the chosen model fails, so a refused
    /// or stopped provider doesn't paste the words untranslated.
    #[serde(default = "yes", skip_serializing_if = "is_yes")]
    pub claude_backup: bool,
}

fn yes() -> bool {
    true
}

fn is_yes(value: &bool) -> bool {
    *value
}

fn is_zero(words: &u32) -> bool {
    *words == 0
}

impl Default for DictationPostProcessing {
    /// Enbate7 writes English with Claude Code unless told otherwise.
    fn default() -> Self {
        if crate::app_paths::is_enbate7() {
            Self::enbate7_english()
        } else {
            Self::enbate7_off()
        }
    }
}

impl DictationPostProcessing {
    fn enbate7_english() -> Self {
        Self {
            enabled: true,
            prompt: crate::dictation::claude_code::ENGLISH_PROMPT.into(),
            model: Some(crate::dictation::claude_code::DEFAULT_KEY.into()),
            deadline_seconds: 20,
            ..Self::enbate7_off()
        }
    }

    /// Settings saved before Enbate7 wrote English hold Enbate7's default, off.
    /// Untouched ones take Enbate7's; anything the person changed stays.
    pub(super) fn adopt_enbate7_english(&mut self) {
        if *self == Self::enbate7_off() {
            *self = Self::enbate7_english();
        }
    }

    fn enbate7_off() -> Self {
        Self {
            enabled: false,
            prompt: "Rewrite the transcript into clear, natural text while preserving the speaker's intended meaning.".into(),
            model: None,
            deadline_seconds: 30,
            skip_under_words: 0,
            claude_backup: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::DictationMode;

    #[test]
    fn only_an_untouched_rewrite_becomes_enbate7s_english() {
        use super::DictationPostProcessing;
        let mut untouched = DictationPostProcessing::enbate7_off();
        untouched.adopt_enbate7_english();
        assert!(untouched.enabled);
        assert_eq!(untouched.model.as_deref(), Some("claude-code/sonnet"));
        let edited = DictationPostProcessing {
            prompt: "Mine".into(),
            ..DictationPostProcessing::enbate7_off()
        };
        let mut kept = edited.clone();
        kept.adopt_enbate7_english();
        assert_eq!(kept, edited);
    }

    #[test]
    fn a_mode_keeps_its_short_dictation_cutoff() {
        let mode: DictationMode =
            serde_json::from_str(r#"{"post_processing":{"enabled":true,"skip_under_words":30}}"#)
                .unwrap();
        assert_eq!(mode.post_processing.skip_under_words, 30);
        let saved = serde_json::to_value(&mode).unwrap();
        assert_eq!(saved["post_processing"]["skip_under_words"], 30);
        let off = serde_json::to_value(DictationMode::default()).unwrap();
        assert!(off["post_processing"].get("skip_under_words").is_none());
    }
}
