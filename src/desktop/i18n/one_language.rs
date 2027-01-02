//! The French, Portuguese, Russian, Hungarian, and Turkish tables, each with
//! the sections that live beside [`super::TRANSLATIONS`] added, so the main
//! tables stay under the source cap.

use std::collections::HashMap;

/// The language whose own table merges over the main rows.
#[derive(Clone, Copy)]
pub(super) enum Language {
    French,
    Portuguese,
    Russian,
    Hungarian,
    Turkish,
}

/// Every `(english, translated)` entry for a one-language table plus all
/// overflow sections, preserving duplicates so tests can catch them.
pub(super) fn entries(
    table: &'static [(&'static str, &'static str)],
    language: Language,
) -> impl Iterator<Item = (&'static str, &'static str)> {
    let sections: &'static [&'static [(&'static str, &'static str)]] = match language {
        Language::French => &[
            super::signature::FRENCH,
            super::style::FRENCH,
            super::hud_height::FRENCH,
            super::cleanup::FRENCH,
            super::shared::FRENCH,
            super::routing::FRENCH,
            super::dictation_menu::FRENCH,
            super::paste_inspector::FRENCH,
            super::model_switch::FRENCH,
            super::confirm_cancel::FRENCH,
            super::arabic_dialect::FRENCH,
            super::chinese_output::FRENCH,
            super::cohere_v2::FRENCH,
            super::rise_and_fall::FRENCH,
            super::window_refresh::FRENCH,
            super::only_my_languages::FRENCH,
            super::navigation::FRENCH,
            super::shortcuts::FRENCH,
            super::history_actions::FRENCH,
            super::settings_search::FRENCH,
            super::cleanup_language::FRENCH,
            super::settings::FRENCH,
            super::sound_server::FRENCH,
            super::translate_lab::FRENCH,
        ],
        Language::Portuguese => &[
            super::signature::PORTUGUESE,
            super::style::PORTUGUESE,
            super::hud_height::PORTUGUESE,
            super::cleanup::PORTUGUESE,
            super::shared::PORTUGUESE,
            super::routing::PORTUGUESE,
            super::dictation_menu::PORTUGUESE,
            super::paste_inspector::PORTUGUESE,
            super::model_switch::PORTUGUESE,
            super::confirm_cancel::PORTUGUESE,
            super::arabic_dialect::PORTUGUESE,
            super::chinese_output::PORTUGUESE,
            super::cohere_v2::PORTUGUESE,
            super::rise_and_fall::PORTUGUESE,
            super::window_refresh::PORTUGUESE,
            super::only_my_languages::PORTUGUESE,
            super::navigation::PORTUGUESE,
            super::shortcuts::PORTUGUESE,
            super::history_actions::PORTUGUESE,
            super::settings_search::PORTUGUESE,
            super::cleanup_language::PORTUGUESE,
            super::settings::PORTUGUESE,
            super::sound_server::PORTUGUESE,
            super::translate_lab::PORTUGUESE,
        ],
        Language::Russian => &[
            super::signature::RUSSIAN,
            super::style::RUSSIAN,
            super::hud_height::RUSSIAN,
            super::cleanup::RUSSIAN,
            super::shared::RUSSIAN,
            super::routing::RUSSIAN,
            super::dictation_menu::RUSSIAN,
            super::paste_inspector::RUSSIAN,
            super::model_switch::RUSSIAN,
            super::confirm_cancel::RUSSIAN,
            super::arabic_dialect::RUSSIAN,
            super::chinese_output::RUSSIAN,
            super::cohere_v2::RUSSIAN,
            super::rise_and_fall::RUSSIAN,
            super::window_refresh::RUSSIAN,
            super::only_my_languages::RUSSIAN,
            super::navigation::RUSSIAN,
            super::shortcuts::RUSSIAN,
            super::history_actions::RUSSIAN,
            super::settings_search::RUSSIAN,
            super::cleanup_language::RUSSIAN,
            super::settings::RUSSIAN,
            super::sound_server::RUSSIAN,
            super::translate_lab::RUSSIAN,
        ],
        Language::Hungarian => &[
            super::signature::HUNGARIAN,
            super::style::HUNGARIAN,
            super::hud_height::HUNGARIAN,
            super::cleanup::HUNGARIAN,
            super::shared::HUNGARIAN,
            super::routing::HUNGARIAN,
            super::dictation_menu::HUNGARIAN,
            super::paste_inspector::HUNGARIAN,
            super::model_switch::HUNGARIAN,
            super::confirm_cancel::HUNGARIAN,
            super::arabic_dialect::HUNGARIAN,
            super::chinese_output::HUNGARIAN,
            super::cohere_v2::HUNGARIAN,
            super::rise_and_fall::HUNGARIAN,
            super::window_refresh::HUNGARIAN,
            super::only_my_languages::HUNGARIAN,
            super::navigation::HUNGARIAN,
            super::shortcuts::HUNGARIAN,
            super::history_actions::HUNGARIAN,
            super::settings_search::HUNGARIAN,
            super::cleanup_language::HUNGARIAN,
            super::settings::HUNGARIAN,
            super::sound_server::HUNGARIAN,
            super::translate_lab::HUNGARIAN,
        ],
        Language::Turkish => &[
            super::signature::TURKISH,
            super::style::TURKISH,
            super::hud_height::TURKISH,
            super::cleanup::TURKISH,
            super::shared::TURKISH,
            super::routing::TURKISH,
            super::dictation_menu::TURKISH,
            super::paste_inspector::TURKISH,
            super::model_switch::TURKISH,
            super::confirm_cancel::TURKISH,
            super::arabic_dialect::TURKISH,
            super::chinese_output::TURKISH,
            super::cohere_v2::TURKISH,
            super::rise_and_fall::TURKISH,
            super::window_refresh::TURKISH,
            super::only_my_languages::TURKISH,
            super::navigation::TURKISH,
            super::shortcuts::TURKISH,
            super::history_actions::TURKISH,
            super::settings_search::TURKISH,
            super::cleanup_language::TURKISH,
            super::settings::TURKISH,
            super::sound_server::TURKISH,
            super::translate_lab::TURKISH,
        ],
    };

    table
        .iter()
        .chain(sections.iter().flat_map(|section| section.iter()))
        .copied()
}

/// A one-language table with these strings added.
pub(super) fn merged(
    table: &'static [(&'static str, &'static str)],
    language: Language,
) -> HashMap<&'static str, &'static str> {
    entries(table, language).collect()
}
