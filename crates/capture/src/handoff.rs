use std::fs;
use std::path::{Path, PathBuf};
#[cfg(not(target_os = "windows"))]
use std::process::Command;

use anyhow::Result;
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
use anyhow::bail;
#[cfg(not(target_os = "windows"))]
use anyhow::ensure;
use serde::Deserialize;

use crate::model::AnnotationBundle;

pub use annotate_router::bundle::plain_path;

/// Where captures go: `SCRAWL_CAPTURES_DIR`, else `"capturesDir"` in `EngineConfig`,
/// else `builtin_captures_dir`. Tests never see the config file.
pub fn default_captures_dir() -> PathBuf {
    if cfg!(test) {
        if let Some(dir) = std::env::var_os("SCRAWL_CAPTURES_DIR") {
            return PathBuf::from(dir);
        }
        return builtin_captures_dir();
    }
    config().resolved_captures_dir()
}

fn usable_captures_dir(dir: &Path) -> bool {
    let usable = fs::create_dir_all(dir).is_ok()
        && fs::metadata(dir).is_ok_and(|meta| meta.is_dir() && !meta.permissions().readonly());
    if !usable {
        log_config_once(format!(
            "config.json: \"capturesDir\" {} can't be used (missing or not writable); captures go to {}",
            dir.display(),
            builtin_captures_dir().display()
        ));
    }
    usable
}

pub fn configured_captures_dir(value: &str) -> Option<PathBuf> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    let path = match value.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with(['/', '\\']) => {
            annotate_router::user_dirs::home_dir()?.join(rest.trim_start_matches(['/', '\\']))
        }
        _ => PathBuf::from(value),
    };
    if path.is_absolute() {
        Some(path)
    } else {
        log_config_once(format!(
            "config.json: ignoring \"capturesDir\": {value} is not an absolute path"
        ));
        None
    }
}

pub fn builtin_captures_dir() -> PathBuf {
    if cfg!(any(target_os = "windows", target_os = "linux")) {
        annotate_router::user_dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("scrawl")
            .join("captures")
    } else {
        annotate_router::user_dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Library/Application Support/scrawl/captures")
    }
}

/// Opens a file, folder or URL with its default app (Finder, Explorer, the browser).
pub fn open_path(target: &Path) -> Result<()> {
    #[cfg(target_os = "windows")]
    {
        crate::win::shell::open(target)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let opener = if cfg!(target_os = "linux") {
            "xdg-open"
        } else {
            "/usr/bin/open"
        };
        let status = Command::new(opener).arg(target).status()?;
        ensure!(status.success(), "open {} failed", target.display());
        Ok(())
    }
}

pub fn resolve_bundle_dir(path_or_id: &Path) -> Result<PathBuf> {
    if path_or_id.is_absolute() {
        return annotate_router::bundle::resolve_bundle_dir_in(None, path_or_id);
    }
    annotate_router::bundle::resolve_bundle_dir_in(Some(&default_captures_dir()), path_or_id)
}

pub fn load_bundle(bundle_dir: &Path) -> Result<(PathBuf, AnnotationBundle)> {
    if bundle_dir.is_absolute() {
        return annotate_router::bundle::load_bundle_in(None, bundle_dir);
    }
    annotate_router::bundle::load_bundle_in(Some(&default_captures_dir()), bundle_dir)
}

pub fn newest_bundle(root: &Path) -> Result<PathBuf> {
    annotate_router::bundle::newest_bundle(root)
}

pub trait Clipboard: Send + Sync {
    fn copy_bundle(&self, bundle_dir: &Path, bundle: &crate::model::AnnotationBundle)
    -> Result<()>;
    fn copy_text(&self, text: &str) -> Result<()>;
    fn paste_bundle(
        &self,
        bundle_dir: &Path,
        bundle: &crate::model::AnnotationBundle,
        terminal: bool,
    ) -> Result<()>;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SystemClipboard;

impl Clipboard for SystemClipboard {
    fn copy_bundle(
        &self,
        bundle_dir: &Path,
        bundle: &crate::model::AnnotationBundle,
    ) -> Result<()> {
        copy_loaded_bundle_to_clipboard(bundle_dir, bundle)
    }

    fn copy_text(&self, text: &str) -> Result<()> {
        copy_string_to_clipboard(text)
    }

    fn paste_bundle(
        &self,
        bundle_dir: &Path,
        bundle: &crate::model::AnnotationBundle,
        terminal: bool,
    ) -> Result<()> {
        paste_loaded_bundle_image_and_text(bundle_dir, bundle, terminal, &post_paste)
    }
}

#[cfg(target_os = "macos")]
pub fn copy_string_to_clipboard(content: &str) -> Result<()> {
    objc2::rc::autoreleasepool(|_| {
        use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
        use objc2_foundation::{NSArray, NSString};

        let text = NSString::from_str(content);
        let pasteboard = NSPasteboard::generalPasteboard();
        unsafe {
            let types = NSArray::from_slice(&[NSPasteboardTypeString]);
            pasteboard.clearContents();
            pasteboard.declareTypes_owner(&types, None);
            ensure!(
                pasteboard.setString_forType(&text, NSPasteboardTypeString),
                "Could not copy text to clipboard"
            );
        }
        Ok(())
    })
}

#[cfg(target_os = "macos")]
pub fn copy_png_to_clipboard(png_bytes: &[u8]) -> Result<()> {
    objc2::rc::autoreleasepool(|_| {
        use objc2_app_kit::{NSPasteboard, NSPasteboardTypePNG};
        use objc2_foundation::{NSArray, NSData};

        let data = NSData::with_bytes(png_bytes);
        let pasteboard = NSPasteboard::generalPasteboard();
        unsafe {
            let types = NSArray::from_slice(&[NSPasteboardTypePNG]);
            pasteboard.clearContents();
            pasteboard.declareTypes_owner(&types, None);
            ensure!(
                pasteboard.setData_forType(Some(&data), NSPasteboardTypePNG),
                "Could not copy PNG image to clipboard"
            );
        }
        Ok(())
    })
}

#[cfg(target_os = "macos")]
pub fn copy_file_to_clipboard(path: &Path) -> Result<()> {
    objc2::rc::autoreleasepool(|_| {
        copy_file_to_pasteboard(&objc2_app_kit::NSPasteboard::generalPasteboard(), path)
    })
}

/// Write a file URL to the supplied pasteboard, replacing its contents.
#[cfg(target_os = "macos")]
pub fn copy_file_to_pasteboard(
    pasteboard: &objc2_app_kit::NSPasteboard,
    path: &Path,
) -> Result<()> {
    use objc2::runtime::ProtocolObject;
    use objc2_foundation::{NSArray, NSURL};

    let url = NSURL::from_file_path(path)
        .ok_or_else(|| anyhow::anyhow!("not a file path: {}", path.display()))?;
    pasteboard.clearContents();
    let objects = NSArray::from_retained_slice(&[ProtocolObject::from_retained(url)]);
    ensure!(
        pasteboard.writeObjects(&objects),
        "Could not put the file on the clipboard"
    );
    Ok(())
}

/// What was said, one part for each picture that has words.
#[cfg(target_os = "macos")]
fn spoken_parts(bundle: &AnnotationBundle) -> Vec<&str> {
    let said: Vec<&str> = bundle
        .keyframes
        .iter()
        .filter_map(|frame| frame.said.as_deref())
        .map(str::trim)
        .filter(|said| !said.is_empty())
        .collect();
    let text = bundle.transcript.text.trim();
    if said.is_empty() && !text.is_empty() {
        return vec![text];
    }
    said
}

/// One copy that suits whatever it is pasted into: a terminal or a plain text
/// box takes `summary`, which names the folder for a coding agent; an email or
/// a document takes the words with the picture under them; and an app that
/// only takes pictures gets the picture.
#[cfg(target_os = "macos")]
pub fn copy_words_and_picture(
    pasteboard: &objc2_app_kit::NSPasteboard,
    summary: &str,
    parts: &[&str],
    png: &[u8],
) -> Result<()> {
    use objc2_app_kit::{NSPasteboardTypeHTML, NSPasteboardTypePNG, NSPasteboardTypeString};
    use objc2_foundation::{NSArray, NSData, NSDataBase64EncodingOptions, NSString};

    let data = NSData::with_bytes(png);
    let picture = data.base64EncodedStringWithOptions(NSDataBase64EncodingOptions(0));
    let html = NSString::from_str(&words_and_picture_html(parts, &picture.to_string()));
    let text = NSString::from_str(summary);
    unsafe {
        let types = NSArray::from_slice(&[
            NSPasteboardTypeString,
            NSPasteboardTypeHTML,
            NSPasteboardTypePNG,
        ]);
        pasteboard.clearContents();
        pasteboard.declareTypes_owner(&types, None);
        ensure!(
            pasteboard.setString_forType(&text, NSPasteboardTypeString)
                && pasteboard.setString_forType(&html, NSPasteboardTypeHTML)
                && pasteboard.setData_forType(Some(&data), NSPasteboardTypePNG),
            "Could not copy the words and the picture"
        );
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn words_and_picture_html(parts: &[&str], picture: &str) -> String {
    let words: String = parts
        .iter()
        .map(|part| {
            let part = part
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            format!("<p dir=\"auto\">{part}</p>")
        })
        .collect();
    format!("<meta charset=\"utf-8\">{words}<p><img src=\"data:image/png;base64,{picture}\"></p>")
}

/// The words alone, for an app that takes only the picture from a full copy.
pub fn copy_words(bundle_dir: &Path) -> Result<()> {
    let (_, bundle) = load_bundle(bundle_dir)?;
    copy_string_to_clipboard(bundle.transcript.text.trim())
}

/// The picture alone: every frame of the annotation on one sheet.
pub fn copy_picture(bundle_dir: &Path) -> Result<()> {
    let (directory, bundle) = load_bundle(bundle_dir)?;
    let png = crate::contact_sheet::read_png(&directory.join(&bundle.contact_sheet))?;
    copy_png_to_clipboard(&png)
}

#[cfg(target_os = "windows")]
pub fn copy_string_to_clipboard(content: &str) -> Result<()> {
    crate::win::clipboard::set_text(content)
}

#[cfg(target_os = "windows")]
pub fn copy_png_to_clipboard(png_bytes: &[u8]) -> Result<()> {
    crate::win::clipboard::set_png(png_bytes)
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn copy_bundle_to_clipboard(bundle_dir: &Path) -> Result<()> {
    let (directory, bundle) = load_bundle(bundle_dir)?;
    SystemClipboard.copy_bundle(&directory, &bundle)
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn copy_loaded_bundle_to_clipboard(
    directory: &Path,
    bundle: &crate::model::AnnotationBundle,
) -> Result<()> {
    let summary = crate::sketch::summary_markdown(bundle, directory);
    #[cfg(target_os = "macos")]
    if experiment("clipboardImage")
        && !bundle.keyframes.is_empty()
        && let Ok(image) = crate::contact_sheet::read_png(&directory.join(&bundle.contact_sheet))
        && objc2::rc::autoreleasepool(|_| {
            copy_words_and_picture(
                &objc2_app_kit::NSPasteboard::generalPasteboard(),
                &summary,
                &spoken_parts(bundle),
                &image,
            )
        })
        .is_ok()
    {
        return Ok(());
    }
    #[cfg(target_os = "windows")]
    if experiment("clipboardImage")
        && !bundle.keyframes.is_empty()
        && let Ok(image) = crate::contact_sheet::read_png(&directory.join(&bundle.contact_sheet))
        && crate::win::clipboard::set_png_and_text(&image, Some(&summary)).is_ok()
    {
        return Ok(());
    }
    copy_string_to_clipboard(&summary)
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn paste_bundle_image_and_text(bundle_dir: &Path) -> Result<()> {
    crate::capture::ensure_external_app_active();
    let (directory, bundle) = load_bundle(bundle_dir)?;
    SystemClipboard.paste_bundle(&directory, &bundle, crate::capture::is_frontmost_terminal())
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn paste_bundle_with(bundle_dir: &Path, paste: &dyn Fn() -> Result<()>) -> Result<()> {
    crate::capture::ensure_external_app_active();
    let (directory, bundle) = load_bundle(bundle_dir)?;
    paste_loaded_bundle_image_and_text(
        &directory,
        &bundle,
        crate::capture::is_frontmost_terminal(),
        paste,
    )
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn post_paste() -> Result<()> {
    crate::capture::post_synthetic_cmd_v();
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn paste_loaded_bundle_image_and_text(
    directory: &Path,
    bundle: &crate::model::AnnotationBundle,
    terminal: bool,
    paste: &dyn Fn() -> Result<()>,
) -> Result<()> {
    let sheet_path = directory.join(&bundle.contact_sheet);
    let summary = crate::sketch::summary_markdown(bundle, directory);
    if bundle.keyframes.is_empty() {
        crate::capture::wait_for_modifiers_released(350);
        copy_string_to_clipboard(&summary)?;
        std::thread::sleep(std::time::Duration::from_millis(20));
        return paste();
    }
    let image = crate::contact_sheet::read_png(&sheet_path)?;

    crate::capture::wait_for_modifiers_released(350);

    if terminal {
        copy_string_to_clipboard(&sheet_path.display().to_string())?;
    } else {
        copy_png_to_clipboard(&image)?;
    }
    std::thread::sleep(std::time::Duration::from_millis(20));
    paste()?;

    std::thread::sleep(std::time::Duration::from_millis(160));
    copy_string_to_clipboard(&summary)?;
    std::thread::sleep(std::time::Duration::from_millis(20));
    paste()
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn copy_string_to_clipboard(_content: &str) -> Result<()> {
    bail!("Image and text clipboard handoff requires macOS or Windows")
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn copy_png_to_clipboard(_png_bytes: &[u8]) -> Result<()> {
    bail!("Image and text clipboard handoff requires macOS or Windows")
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn copy_loaded_bundle_to_clipboard(
    _directory: &Path,
    _bundle: &crate::model::AnnotationBundle,
) -> Result<()> {
    bail!("Image and text clipboard handoff requires macOS or Windows")
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn paste_loaded_bundle_image_and_text(
    _directory: &Path,
    _bundle: &crate::model::AnnotationBundle,
    _terminal: bool,
    _paste: &dyn Fn() -> Result<()>,
) -> Result<()> {
    bail!("Image and text paste handoff requires macOS or Windows")
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn post_paste() -> Result<()> {
    bail!("Image and text paste handoff requires macOS or Windows")
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn copy_bundle_to_clipboard(_bundle_dir: &Path) -> Result<()> {
    bail!("Image and text clipboard handoff requires macOS or Windows")
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn paste_bundle_image_and_text(_bundle_dir: &Path) -> Result<()> {
    bail!("Image and text paste handoff requires macOS or Windows")
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EngineConfig {
    #[serde(default)]
    pub ingest_token: Option<String>,
    #[serde(default, alias = "tetherApps")]
    pub usb_apps: Vec<String>,
    /// `false` turns Screen-capture auto-crop off; an object overrides its settings.
    #[serde(default)]
    pub autocrop: Option<serde_json::Value>,
    #[serde(default)]
    pub transcriber: Option<String>,
    #[serde(default, rename = "hexModel")]
    pub enbate7_model: Option<String>,
    #[serde(default, rename = "hexLanguage")]
    pub enbate7_language: Option<String>,
    #[serde(default)]
    pub apple_locale: Option<String>,
    #[serde(default, deserialize_with = "lenient_experiments")]
    pub experiments: std::collections::BTreeMap<String, bool>,
    #[serde(default)]
    pub captures_dir: Option<String>,
    #[serde(skip)]
    candidate_budget_bytes: Option<usize>,
}

pub type Config = EngineConfig;

impl EngineConfig {
    pub fn experiment(&self, name: &str) -> bool {
        let overridden = EXPERIMENT_OVERRIDES
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .any(|n| n == name);
        if overridden {
            return true;
        }
        self.experiments.get(name).copied().unwrap_or(false)
    }

    pub fn enbate7_model(&self) -> Option<String> {
        self.enbate7_model
            .as_deref()
            .map(str::trim)
            .filter(|m| !m.is_empty())
            .map(str::to_owned)
    }

    pub fn resolved_captures_dir(&self) -> PathBuf {
        if let Some(dir) = std::env::var_os("SCRAWL_CAPTURES_DIR") {
            return PathBuf::from(dir);
        }
        self.captures_dir
            .as_deref()
            .and_then(configured_captures_dir)
            .filter(|dir| usable_captures_dir(dir))
            .unwrap_or_else(builtin_captures_dir)
    }

    pub fn with_candidate_budget_bytes(mut self, bytes: usize) -> Self {
        self.candidate_budget_bytes = Some(bytes);
        self
    }

    pub fn set_candidate_budget_bytes(&mut self, bytes: Option<usize>) {
        self.candidate_budget_bytes = bytes;
    }

    pub fn candidate_budget_bytes(&self) -> usize {
        self.candidate_budget_bytes
            .unwrap_or(crate::capture::CANDIDATE_BUDGET_BYTES)
            .max(16 << 20)
    }
}

fn lenient_experiments<'de, D>(
    deserializer: D,
) -> std::result::Result<std::collections::BTreeMap<String, bool>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde_json::Value;
    let value = Value::deserialize(deserializer)?;
    let mut out = std::collections::BTreeMap::new();
    let Value::Object(map) = value else {
        if !value.is_null() {
            log_config_once(format!(
                "config.json: ignoring \"experiments\": {value} (expected an object)"
            ));
        }
        return Ok(out);
    };
    for (name, value) in map {
        let on = match &value {
            Value::Bool(b) => Some(*b),
            Value::Number(n) => n.as_f64().map(|n| n != 0.0),
            Value::String(s) => match s.trim().to_ascii_lowercase().as_str() {
                "true" | "yes" | "on" | "1" => Some(true),
                "false" | "no" | "off" | "0" | "" => Some(false),
                _ => None,
            },
            _ => None,
        };
        match on {
            Some(on) => {
                out.insert(name, on);
            }
            None => log_config_once(format!(
                "config.json: ignoring experiment \"{name}\": {value} (expected true or false)"
            )),
        }
    }
    Ok(out)
}

fn log_config_once(message: String) {
    static SEEN: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    let mut seen = SEEN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if !seen.contains(&message) {
        crate::log::annotate_log(&message);
        seen.push(message);
    }
}

static EXPERIMENT_OVERRIDES: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
static SCRAWL_HOST_DEFAULTS: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

pub fn enable_scrawl_host_defaults() {
    SCRAWL_HOST_DEFAULTS.store(true, std::sync::atomic::Ordering::Release);
    crate::log::enable_file_log();
}

pub fn scrawl_host_defaults_enabled() -> bool {
    SCRAWL_HOST_DEFAULTS.load(std::sync::atomic::Ordering::Acquire)
}

pub fn enable_experiment(name: &str) {
    EXPERIMENT_OVERRIDES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .push(name.to_owned());
}

pub fn experiment(name: &str) -> bool {
    let overridden = EXPERIMENT_OVERRIDES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .any(|n| n == name);
    if overridden || cfg!(test) {
        return overridden;
    }
    config().experiments.get(name).copied().unwrap_or(false)
}

pub fn default_config_path() -> PathBuf {
    std::env::var_os("SCRAWL_CONFIG")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            annotate_router::user_dirs::home_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join(".config/scrawl/config.json")
        })
}

pub fn parse_config_from<T: for<'de> Deserialize<'de> + Default>(path: &Path) -> T {
    fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .map(parse_config_value)
        .unwrap_or_default()
}

pub fn parse_scrawl_config(raw: &str) -> EngineConfig {
    serde_json::from_str::<serde_json::Value>(raw)
        .ok()
        .map(parse_config_value::<EngineConfig>)
        .unwrap_or_default()
}

pub fn engine_config_from_scrawl(raw: &str) -> EngineConfig {
    parse_scrawl_config(raw)
}

pub fn load_config_from(path: &Path) -> EngineConfig {
    parse_config_from(path)
}

pub fn engine_config() -> EngineConfig {
    if let Some(cfg) = scoped_engine_config() {
        return cfg;
    }
    if scrawl_host_defaults_enabled() {
        load_config_from(&default_config_path())
    } else {
        EngineConfig::default()
    }
}

fn parse_config_value<T: for<'de> Deserialize<'de> + Default>(value: serde_json::Value) -> T {
    let serde_json::Value::Object(map) = value else {
        return T::default();
    };
    if let Ok(config) = serde_json::from_value(serde_json::Value::Object(map.clone())) {
        return config;
    }
    let mut kept = serde_json::Map::new();
    for (key, value) in map {
        kept.insert(key.clone(), value.clone());
        if let Err(error) = serde_json::from_value::<T>(serde_json::Value::Object(kept.clone())) {
            kept.remove(&key);
            log_config_once(format!("config.json: ignoring \"{key}\": {error}"));
        }
    }
    serde_json::from_value(serde_json::Value::Object(kept)).unwrap_or_default()
}

thread_local! {
    static SCOPED_ENGINE_CONFIG: std::cell::RefCell<Option<EngineConfig>> =
        const { std::cell::RefCell::new(None) };
}

pub fn scoped_engine_config() -> Option<EngineConfig> {
    SCOPED_ENGINE_CONFIG.with(|slot| slot.borrow().clone())
}

pub fn with_scoped_engine_config<R>(config: &EngineConfig, f: impl FnOnce() -> R) -> R {
    struct Guard(Option<EngineConfig>);
    impl Drop for Guard {
        fn drop(&mut self) {
            SCOPED_ENGINE_CONFIG.with(|slot| *slot.borrow_mut() = self.0.take());
        }
    }
    let prev = SCOPED_ENGINE_CONFIG.with(|slot| slot.borrow_mut().replace(config.clone()));
    let _guard = Guard(prev);
    f()
}

fn config() -> EngineConfig {
    engine_config()
}

pub fn apple_locale() -> Option<String> {
    apple_locale_from(&config())
}

pub fn apple_locale_from(config: &EngineConfig) -> Option<String> {
    config
        .apple_locale
        .as_deref()
        .and_then(crate::speech_model::locale_id)
}

#[cfg(test)]
mod tests {
    use annotate_router::bundle::newest_bundle;

    use super::*;

    /// On a pasteboard of its own, never the person's clipboard.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_copy_holds_the_words_and_the_picture() {
        use objc2_app_kit::{
            NSPasteboard, NSPasteboardTypeHTML, NSPasteboardTypePNG, NSPasteboardTypeString,
        };
        let pasteboard = NSPasteboard::pasteboardWithUniqueName();
        copy_words_and_picture(
            &pasteboard,
            "summary",
            &["Is a < b?", "Make it blue."],
            b"png",
        )
        .unwrap();
        let read = |kind| pasteboard.stringForType(kind).map(|text| text.to_string());
        unsafe {
            assert_eq!(read(NSPasteboardTypeString).as_deref(), Some("summary"));
            let html = read(NSPasteboardTypeHTML).unwrap();
            assert!(html.contains("<p dir=\"auto\">Is a &lt; b?</p>"), "{html}");
            assert!(html.contains("<p dir=\"auto\">Make it blue.</p>"), "{html}");
            assert!(html.contains("data:image/png;base64,cG5n"), "{html}");
            let picture = pasteboard.dataForType(NSPasteboardTypePNG).unwrap();
            assert_eq!(picture.to_vec(), b"png");
        }
        pasteboard.clearContents();
    }
    use std::sync::atomic::{AtomicU64, Ordering};

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            static COUNTER: AtomicU64 = AtomicU64::new(0);
            let path = std::env::temp_dir().join(format!(
                "annotate-handoff-{}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                COUNTER.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn bundle(&self, name: &str, created: u64) -> PathBuf {
            let path = self.0.join(format!("{name}.scrawl"));
            fs::create_dir_all(path.join("frames")).unwrap();
            let keyframes: Vec<_> = [0, 1_900, 2_500, 4_000, 5_100, 6_000]
                .into_iter()
                .enumerate()
                .map(|(index, t)| {
                    let file = format!("frames/frame-{index:03}.png");
                    fs::write(path.join(&file), b"fixture").unwrap();
                    serde_json::json!({"index": index, "t": t, "reason": "initial", "file": file, "event": ""})
                })
                .collect();
            let bundle = serde_json::json!({
                "version": 1, "id": name, "createdAtMs": created, "durationMs": 7_000,
                "target": {"mode": "display", "displayId": 1,
                    "frame": {"x": 0.0, "y": 0.0, "width": 100.0, "height": 100.0, "scale": 1.0}},
                "transcript": {"source": "none", "text": "", "segments": []},
                "strokes": [], "marks": [], "events": [], "keyframes": keyframes,
                "contactSheet": "contact-sheet.png"
            });
            fs::write(
                path.join("scrawl.json"),
                serde_json::to_vec(&bundle).unwrap(),
            )
            .unwrap();
            path
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn resolves_directory_manifest_and_newest_capture() {
        let fixture = Fixture::new();
        let older = fixture.bundle("old", 100);
        let newer = fixture.bundle("new", 200);
        assert_eq!(
            resolve_bundle_dir(&older).unwrap(),
            plain_path(older.canonicalize().unwrap())
        );
        assert_eq!(
            resolve_bundle_dir(&older.join("scrawl.json")).unwrap(),
            plain_path(older.canonicalize().unwrap())
        );
        assert_eq!(
            newest_bundle(&fixture.0).unwrap(),
            plain_path(newer.canonicalize().unwrap())
        );
        assert!(resolve_bundle_dir(&fixture.0).is_err());
        assert!(resolve_bundle_dir(&fixture.0.join("missing.scrawl")).is_err());
    }

    #[test]
    fn loads_manifest_and_reports_invalid_json() {
        let fixture = Fixture::new();
        let path = fixture.bundle("example", 123);
        let (resolved, bundle) = load_bundle(&path.join("scrawl.json")).unwrap();
        assert_eq!(resolved, plain_path(path.canonicalize().unwrap()));
        assert_eq!(bundle.id, "example");
        assert_eq!(bundle.created_at_ms, 123);
        fs::write(path.join("scrawl.json"), b"not json").unwrap();
        assert!(load_bundle(&path).is_err());
    }

    #[test]
    fn parse_scrawl_config_parses_engine_settings_purely() {
        let raw = r#"{
            "transcriber": "hex",
            "hexModel": "parakeet-tdt-0.6b-v3",
            "hexLanguage": "pl",
            "capturesDir": "~/Captures",
            "experiments": {"clipboardImage": true}
        }"#;
        let engine = parse_scrawl_config(raw);
        assert_eq!(engine.transcriber.as_deref(), Some("hex"));
        assert_eq!(engine.enbate7_language.as_deref(), Some("pl"));
        assert_eq!(
            engine.enbate7_model().as_deref(),
            Some("parakeet-tdt-0.6b-v3")
        );
        assert!(engine.experiment("clipboardImage"));
    }

    #[test]
    fn one_bad_setting_never_resets_the_others() {
        let fixture = Fixture::new();
        let path = fixture.0.join("config.json");
        fs::write(
            &path,
            r#"{"capturesDir": 7, "usbApps": "not-a-list", "transcriber": "hex", "unknown": {"x": 1}}"#,
        )
        .unwrap();
        let cfg = load_config_from(&path);
        assert_eq!(cfg.transcriber.as_deref(), Some("hex"));
        assert_eq!(cfg.captures_dir, None);
        assert!(cfg.usb_apps.is_empty());
    }
}
