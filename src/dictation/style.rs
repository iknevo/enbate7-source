//! How a dictation's final text is written after its corrections and any
//! rewrite: the Chinese script and spacing chosen on Output.

pub(crate) mod cjk;

/// Applies Chinese output formatting (`chinese_script` + `cjk_spacing`,
/// strictly gated on `contains_cjk`) to a spoken dictation.
pub(crate) fn format_dictation(text: String, language: &str) -> String {
    if cjk::applies_to_language(language) {
        cjk::format(
            &text,
            crate::app_settings::chinese_script(),
            crate::app_settings::cjk_spacing(),
        )
    } else {
        text
    }
}
