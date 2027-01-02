use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{OnceLock, RwLock};

use crate::app_settings::DictationProcessingSettings;
use crate::dictation::processor::Profiles;

static DICTATION_PROFILES: OnceLock<RwLock<Profiles>> = OnceLock::new();
static READS_BROWSER: AtomicBool = AtomicBool::new(false);

/// Whether anything the user set up looks at the page: the rewrite (its prompt
/// names the site), or Labs › Rewrite by voice (its request carries the
/// browser host). Otherwise Enbate7 never asks a
/// browser for its page. On macOS, any of these, the voice prompt's lab
/// included, can bring up the Automation prompt for the browser.
pub fn reads_browser() -> bool {
    READS_BROWSER.load(Ordering::Acquire)
}

fn uses_browser(settings: &DictationProcessingSettings, voice_prompt: bool) -> bool {
    // Labs › Rewrite by voice's request carries the browser host, so its lab
    // asks for the page too.
    crate::dictation::modes::uses_page(settings) || voice_prompt
}

pub fn dictation_profiles() -> Profiles {
    dictation_profiles_lock()
        .read()
        .unwrap_or_else(|error| error.into_inner())
        .clone()
}

pub fn update_dictation_profiles(settings: &DictationProcessingSettings, voice_prompt: bool) {
    let profiles = build_dictation_profiles(settings);
    READS_BROWSER.store(uses_browser(settings, voice_prompt), Ordering::Release);
    *dictation_profiles_lock()
        .write()
        .unwrap_or_else(|error| error.into_inner()) = profiles;
}

fn dictation_profiles_lock() -> &'static RwLock<Profiles> {
    DICTATION_PROFILES.get_or_init(|| {
        RwLock::new(build_dictation_profiles(
            &DictationProcessingSettings::default(),
        ))
    })
}

fn build_dictation_profiles(settings: &DictationProcessingSettings) -> Profiles {
    Profiles::from_settings(settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browsers_are_asked_only_when_something_uses_the_page() {
        let mut settings = DictationProcessingSettings::default();
        assert!(!uses_browser(&settings, false));
        assert!(uses_browser(&settings, true));
        settings.default_mode.post_processing.enabled = true;
        assert!(uses_browser(&settings, false));
    }
}
