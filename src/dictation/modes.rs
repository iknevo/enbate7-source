//! The Windows and Linux listeners' snapshot of the shared processing pipeline.

pub(crate) mod output;

use std::sync::atomic::AtomicBool;

use crate::app_settings::{AppSettings, DictationProcessingSettings};
use crate::dictation::context::ContextSnapshot;
use crate::dictation::processor::{Processed, Profiles};

/// Live processing snapshot. The output worker clones it before any
/// deadline-bounded rewrite, so settings writes never wait on
/// inference.
#[derive(Clone)]
pub struct ModeRuntime {
    profiles: Profiles,
    reads_page: bool,
}

/// The live runtime a listener shares with the local API's `process=global`
/// processor, so saved settings apply to both.
#[cfg(any(target_os = "linux", target_os = "windows"))]
pub type SharedRuntime = std::sync::Arc<std::sync::RwLock<ModeRuntime>>;

impl ModeRuntime {
    pub fn from_settings(settings: &AppSettings) -> Self {
        let processing = &settings.dictation_processing;
        Self {
            profiles: Profiles::from_settings(processing),
            // Labs › Rewrite by voice carries the browser host in its request,
            // so it reads the page too.
            reads_page: uses_page(processing) || settings.labs.voice_prompt,
        }
    }

    /// Reads `settings` once; a listener replaces the runtime as they change.
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    pub fn shared(settings: &AppSettings) -> SharedRuntime {
        std::sync::Arc::new(std::sync::RwLock::new(Self::from_settings(settings)))
    }

    /// Whether the rewrite looks at the focused page. Otherwise the listener
    /// never asks the browser for its address, as on macOS.
    pub fn reads_page(&self) -> bool {
        self.reads_page
    }

    /// Speech preparation, corrections, and the rewrite, through the same
    /// profiles macOS uses.
    pub fn process(&self, raw_text: &str, language: &str, context: &ContextSnapshot) -> Processed {
        self.process_cancellable(raw_text, language, context, &AtomicBool::new(false))
    }

    /// [`Self::process`] with a cancellation flag the stages check, for work
    /// that ends early when Enbate7 quits.
    pub fn process_cancellable(
        &self,
        raw_text: &str,
        language: &str,
        context: &ContextSnapshot,
        cancelled: &AtomicBool,
    ) -> Processed {
        self.profiles
            .process_cancellable(raw_text, language, context, cancelled)
    }

    /// The local API's `process=global`: the same steps, without
    /// Labs › Dictation style, which belongs to a dictation's own paste.
    pub fn process_api_cancellable(
        &self,
        raw_text: &str,
        language: &str,
        context: &ContextSnapshot,
        cancelled: &AtomicBool,
    ) -> Processed {
        self.profiles
            .process_api_cancellable(raw_text, language, context, cancelled)
    }
}

/// Whether the rewrite, whose prompt names the site, runs. Every OS asks the
/// browser for its page only for it or Labs › Rewrite by voice (macOS
/// through `config::reads_browser`).
pub(crate) fn uses_page(settings: &DictationProcessingSettings) -> bool {
    settings.default_mode.post_processing.enabled
}

/// Hosts compare case-insensitively with any trailing dot removed,
/// matching the macOS browser-host semantics.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn normalize_host(host: &str) -> String {
    host.trim_end_matches('.').to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn runtime(settings: impl FnOnce(&mut AppSettings)) -> ModeRuntime {
        let mut value = AppSettings::default();
        settings(&mut value);
        ModeRuntime::from_settings(&value)
    }

    #[test]
    fn the_page_is_read_only_when_processing_uses_it() {
        assert!(!runtime(|_| {}).reads_page());
        assert!(
            runtime(|settings| {
                settings
                    .dictation_processing
                    .default_mode
                    .post_processing
                    .enabled = true;
            })
            .reads_page()
        );
        // A voice prompt's request carries the browser host, so its lab
        // reads the page even with no rewrite.
        assert!(
            runtime(|settings| {
                settings.labs.voice_prompt = true;
            })
            .reads_page()
        );
    }

    #[test]
    fn saved_replacements_correct_the_transcript() {
        let runtime = runtime(|settings| {
            settings.dictation_processing.default_mode.replacements =
                vec![crate::dictation::text_replacements::TextReplacement {
                    matched_phrase: "hex".into(),
                    output: "Enbate7".into(),
                }];
        });
        let context = ContextSnapshot {
            application: Some("code".into()),
            ..ContextSnapshot::default()
        };

        let processed = runtime.process("Write it in hex.", "en", &context);

        assert_eq!(processed.text, "Write it in Enbate7.");
        assert!(processed.observation.is_none());
    }

    #[test]
    fn saved_post_processing_enables_the_global_rewrite() {
        let path = std::env::temp_dir().join(format!("enbate7-970-{}.json", std::process::id()));
        std::fs::write(
            &path,
            br#"{"dictation_processing":{"default_mode":{"post_processing":{"enabled":true,"prompt":"Fix it.","model":"opencode/big-pickle","deadline_seconds":30}}}}"#,
        )
        .unwrap();
        let (settings, _) = AppSettings::read_from(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert!(ModeRuntime::from_settings(&settings).profiles.rewrites());
    }

    #[test]
    fn hosts_compare_without_case_or_a_final_dot() {
        assert_eq!(normalize_host("X.com."), "x.com");
    }
}
