//! Persisted default-on dictation preferences graduated from Labs:
//! `clean_up_what_i_say` (on-device 4-head English cleanup tagger),
//! `screen_vocabulary` (focused-window terms on macOS), and
//! `learn_from_corrections` (post-paste vocabulary learning on macOS).

use std::sync::atomic::{AtomicBool, Ordering};

use super::AppSettings;

static CLEAN_UP_WHAT_I_SAY: AtomicBool = AtomicBool::new(true);
static CLEAN_UP_MAY_RUN: AtomicBool = AtomicBool::new(true);
static SCREEN_VOCABULARY: AtomicBool = AtomicBool::new(true);
static LEARN_FROM_CORRECTIONS: AtomicBool = AtomicBool::new(true);

pub(super) const fn default_clean_up_what_i_say() -> bool {
    true
}

pub(super) const fn default_screen_vocabulary() -> bool {
    true
}

pub(super) const fn default_learn_from_corrections() -> bool {
    true
}

/// Whether Clean up what I say may run on some dictation: English is
/// configured, or the language is Auto on a model that reports the language it
/// heard. The Output pane asks this of its settings, so a language changed
/// there reads honestly before any save.
pub(crate) fn clean_up_may_run(settings: &AppSettings) -> bool {
    let choice = &settings.transcription;
    crate::dictation::cleanup::applies_to(&choice.language)
        || (choice
            .language
            .trim()
            .eq_ignore_ascii_case(crate::transcription::models::AUTO_LANGUAGE)
            && crate::transcription::models::definition(choice.model).reports_language())
}

pub(crate) fn apply_dictation_defaults(settings: &AppSettings) {
    CLEAN_UP_MAY_RUN.store(clean_up_may_run(settings), Ordering::Release);
    CLEAN_UP_WHAT_I_SAY.store(settings.clean_up_what_i_say, Ordering::Release);
    SCREEN_VOCABULARY.store(settings.screen_vocabulary, Ordering::Release);
    LEARN_FROM_CORRECTIONS.store(settings.learn_from_corrections, Ordering::Release);
    crate::dictation::cleanup::reconcile(settings.clean_up_what_i_say);
}

pub fn clean_up_what_i_say() -> bool {
    CLEAN_UP_WHAT_I_SAY.load(Ordering::Acquire)
}

/// [`clean_up_may_run`] for the settings last applied.
pub fn clean_up_may_run_now() -> bool {
    CLEAN_UP_MAY_RUN.load(Ordering::Acquire)
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn screen_vocabulary() -> bool {
    SCREEN_VOCABULARY.load(Ordering::Acquire)
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn learn_from_corrections() -> bool {
    LEARN_FROM_CORRECTIONS.load(Ordering::Acquire)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transcription::models::{TranscriptionModelId, TranscriptionSelection};

    #[test]
    fn graduated_dictation_settings_default_on_and_track_english_configuration() {
        let mut settings = AppSettings::default();
        assert!(settings.clean_up_what_i_say);
        assert!(settings.screen_vocabulary);
        assert!(settings.learn_from_corrections);
        settings.transcription = TranscriptionSelection {
            model: TranscriptionModelId::Qwen3Asr17B,
            language: "en".into(),
        };
        apply_dictation_defaults(&settings);
        assert!(clean_up_what_i_say());
        assert!(crate::app_settings::clean_up_may_run_now());
        assert!(screen_vocabulary());
        assert!(learn_from_corrections());

        settings.transcription.language = "zh".into();
        apply_dictation_defaults(&settings);
        assert!(!crate::app_settings::clean_up_may_run_now());
    }

    /// The cleanup model is prepared for Auto only when the Auto choice's
    /// model reports the language it heard.
    #[test]
    fn auto_prepares_the_cleanup_model_only_with_a_model_that_reports_its_language() {
        let mut settings = AppSettings::default();
        settings.transcription.language = "auto".into();
        for model in [
            TranscriptionModelId::WhisperLargeV3Turbo,
            TranscriptionModelId::Qwen3Asr06B,
            TranscriptionModelId::Qwen3Asr17B,
            TranscriptionModelId::CohereTranscribe2,
            TranscriptionModelId::CohereTranscribe2Nano,
        ] {
            settings.transcription.model = model;
            assert!(clean_up_may_run(&settings), "{model:?}");
        }
        for model in [
            TranscriptionModelId::ParakeetV3,
            TranscriptionModelId::Orukeet,
            TranscriptionModelId::FluidSpeechPro,
            TranscriptionModelId::ParakeetUltra,
            TranscriptionModelId::GraniteSpeech5,
        ] {
            settings.transcription.model = model;
            assert!(!clean_up_may_run(&settings), "{model:?}");
        }
        // A fixed language other than English never prepares it, whatever
        // the model; English always does.
        settings.transcription = TranscriptionSelection {
            model: TranscriptionModelId::WhisperLargeV3Turbo,
            language: "es".into(),
        };
        assert!(!clean_up_may_run(&settings));
        settings.transcription.language = "en".into();
        assert!(clean_up_may_run(&settings));
    }
}
