//! Foreground context for dictation on Windows: the focused application's
//! executable stem, and for known browsers the page URL read through UI
//! Automation, so web-domain mode rules see the
//! real host. Chromium-family browsers and Firefox expose the page URL on
//! the UIA Document element's value pattern, which is locale-independent.
//! The UIA reads run on a bounded helper thread; a slow or hung accessibility provider degrades to
//! application-only context.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use url::Url;
use windows::Win32::UI::Accessibility::{IUIAutomation, IUIAutomationElement};
use windows_sys::Win32::Foundation::{HWND, LPARAM};

use crate::dictation::context::ContextSnapshot;
use crate::dictation::modes::normalize_host;

/// Executable stems whose foreground document exposes the page URL.
const BROWSER_STEMS: &[&str] = &[
    "arc",
    "brave",
    "chrome",
    "chromium",
    "firefox",
    "helium",
    "librewolf",
    "msedge",
    "opera",
    "opera_gx",
    "thorium",
    "vivaldi",
    "zen",
];

const URL_READ_DEADLINE: Duration = Duration::from_millis(300);

/// A context read in flight: the application stem is immediate, the UIA
/// URL read proceeds on a helper thread while the caller transcribes.
#[derive(Default)]
pub struct PendingContext {
    application: Option<String>,
    url: Option<mpsc::Receiver<Option<String>>>,
}

/// Begin reading the foreground context at the moment the dictation is
/// submitted; `finish` collects the browser host after inference, hiding
/// the UIA walk behind it. The page is read only when `read_page` says
/// processing uses it (`ModeRuntime::reads_page`): a UIA client turns on a
/// Chromium browser's accessibility tree, and `finish` waits for the walk.
pub fn begin_capture(read_page: bool) -> PendingContext {
    let window = unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
    let application = crate::windows::input::window_process_path(window).and_then(|path| {
        path.file_stem()
            .map(|stem| stem.to_string_lossy().to_lowercase())
    });
    let url = application
        .as_deref()
        .filter(|stem| read_page && BROWSER_STEMS.contains(stem))
        .and_then(|_| spawn_url_read(window as isize));
    PendingContext { application, url }
}

impl PendingContext {
    pub fn finish(self) -> ContextSnapshot {
        let browser_url = self
            .url
            .and_then(|receiver| match receiver.recv_timeout(URL_READ_DEADLINE) {
                Ok(url) => url,
                Err(_) => {
                    tracing::warn!(
                        "the browser URL read did not finish in time; using application-only context"
                    );
                    None
                }
            })
            .as_deref()
            .and_then(browser_url);
        ContextSnapshot {
            transcription_model: None,
            heard_language: None,
            application: self.application,
            browser_url,
            window_title: None,
            input_revision: None,
            screen_terms: Vec::new(),
            caret_text: None,
            bundle_name: None,
            mode: None,
        }
    }
}

/// The top-level windows showing an application in the taskbar: visible,
/// titled, unowned, and not tool windows. The application catalog lists their
/// executables.
pub(crate) fn taskbar_windows() -> Vec<HWND> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GW_OWNER, GWL_EXSTYLE, GetWindow, GetWindowLongPtrW, GetWindowTextLengthW,
        IsWindowVisible, WS_EX_TOOLWINDOW,
    };

    unsafe extern "system" fn collect(window: HWND, windows: LPARAM) -> i32 {
        // SAFETY: `taskbar_windows` passes the address of its own vector.
        let windows = unsafe { &mut *(windows as *mut Vec<HWND>) };
        windows.push(window);
        1
    }
    let mut windows: Vec<HWND> = Vec::new();
    // SAFETY: `collect` only appends the handles EnumWindows yields, and
    // `windows` outlives the call.
    unsafe {
        EnumWindows(Some(collect), (&raw mut windows) as LPARAM);
    }
    windows
        .into_iter()
        .filter(|&window| {
            // SAFETY: the handle came from EnumWindows and is only queried.
            unsafe {
                IsWindowVisible(window) != 0
                    && GetWindowTextLengthW(window) > 0
                    && GetWindow(window, GW_OWNER).is_null()
                    && GetWindowLongPtrW(window, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW == 0
            }
        })
        .collect()
}

fn browser_url(url: &str) -> Option<Url> {
    let mut url = Url::parse(url).ok()?;
    let host = normalize_host(url.host_str()?);
    url.set_host(Some(&host)).ok()?;
    Some(url)
}

#[cfg(test)]
fn host_of(url: &str) -> Option<String> {
    browser_url(url).and_then(|url| url.host_str().map(normalize_host))
}

/// Bound UIA provider connection and transaction waits so a hung browser tab
/// never locks out subsequent URL reads permanently.
const UIA_PROVIDER_TIMEOUT_MS: u32 = 1_500;

/// Reusable UI Automation reader owned by one persistent MTA worker thread:
/// avoids per-request thread spawns and COM initialization, bounds hung
/// providers with `IUIAutomation2` timeouts, and prefetches `Value.Value` in
/// a single cached cross-process call.
struct UiaDocumentReader {
    automation: IUIAutomation,
    document_condition: windows::Win32::UI::Accessibility::IUIAutomationCondition,
    value_cache: windows::Win32::UI::Accessibility::IUIAutomationCacheRequest,
}

impl UiaDocumentReader {
    fn new() -> Option<Self> {
        use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
        use windows::Win32::System::Variant::{
            VARIANT, VARIANT_0, VARIANT_0_0, VARIANT_0_0_0, VT_I4,
        };
        use windows::Win32::UI::Accessibility::{
            AutomationElementMode_None, CUIAutomation, CUIAutomation8, IUIAutomation2,
            UIA_ControlTypePropertyId, UIA_DocumentControlTypeId, UIA_ValueValuePropertyId,
        };
        use windows::core::Interface;

        // SAFETY: plain COM calls on this worker's initialized MTA apartment.
        unsafe {
            let automation: IUIAutomation =
                CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)
                    .or_else(|_| CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER))
                    .ok()?;
            if let Ok(timeouts) = automation.cast::<IUIAutomation2>() {
                let _ = timeouts.SetConnectionTimeout(UIA_PROVIDER_TIMEOUT_MS);
                let _ = timeouts.SetTransactionTimeout(UIA_PROVIDER_TIMEOUT_MS);
            }
            let document_type = VARIANT {
                Anonymous: VARIANT_0 {
                    Anonymous: std::mem::ManuallyDrop::new(VARIANT_0_0 {
                        vt: VT_I4,
                        wReserved1: 0,
                        wReserved2: 0,
                        wReserved3: 0,
                        Anonymous: VARIANT_0_0_0 {
                            lVal: UIA_DocumentControlTypeId.0,
                        },
                    }),
                },
            };
            let document_condition = automation
                .CreatePropertyCondition(UIA_ControlTypePropertyId, &document_type)
                .ok()?;
            let value_cache = automation.CreateCacheRequest().ok()?;
            value_cache.AddProperty(UIA_ValueValuePropertyId).ok()?;
            value_cache
                .SetAutomationElementMode(AutomationElementMode_None)
                .ok()?;
            Some(Self {
                automation,
                document_condition,
                value_cache,
            })
        }
    }

    /// Reads the foreground browser's web URL. Tries `FindFirstBuildCache`
    /// first so typical windows stop at the first Document without walking the
    /// whole DOM, falling back to `FindAllBuildCache` only when an earlier
    /// Document (such as docked DevTools or a sidebar) has no web URL.
    fn foreground_url(&self, window: isize) -> Option<String> {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::Accessibility::TreeScope_Descendants;

        if window == 0 {
            return None;
        }
        // SAFETY: read-only UIA queries on this thread's instance.
        unsafe {
            let root = self
                .automation
                .ElementFromHandle(HWND(window as *mut _))
                .ok()?;
            if let Ok(first) = root.FindFirstBuildCache(
                TreeScope_Descendants,
                &self.document_condition,
                &self.value_cache,
            ) && let Some(url) = cached_document_value(&first)
            {
                return Some(url);
            }
            let documents = root
                .FindAllBuildCache(
                    TreeScope_Descendants,
                    &self.document_condition,
                    &self.value_cache,
                )
                .ok()?;
            for index in 0..documents.Length().ok()? {
                let Ok(document) = documents.GetElement(index) else {
                    continue;
                };
                if let Some(url) = cached_document_value(&document) {
                    return Some(url);
                }
            }
            None
        }
    }
}

fn cached_document_value(element: &IUIAutomationElement) -> Option<String> {
    use windows::Win32::UI::Accessibility::UIA_ValueValuePropertyId;
    // SAFETY: reads the cached `Value.Value` property populated by `Find*BuildCache`.
    let variant = unsafe {
        element
            .GetCachedPropertyValue(UIA_ValueValuePropertyId)
            .ok()?
    };
    let value = variant.to_string();
    (value.starts_with("https://") || value.starts_with("http://")).then_some(value)
}

type UrlRequest = (isize, mpsc::Sender<Option<String>>);

/// Persistent single-threaded MTA worker for dictation browser URL reads.
static URL_READ_IN_FLIGHT: AtomicBool = AtomicBool::new(false);
static URL_WORKER: std::sync::OnceLock<Option<mpsc::Sender<UrlRequest>>> =
    std::sync::OnceLock::new();

fn url_worker() -> Option<&'static mpsc::Sender<UrlRequest>> {
    URL_WORKER
        .get_or_init(|| {
            let (tx, rx) = mpsc::channel::<(isize, mpsc::Sender<Option<String>>)>();
            std::thread::Builder::new()
                .name("windows-uia-context".into())
                .spawn(move || {
                    use windows::Win32::System::Com::{
                        COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize,
                    };
                    let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
                    let reader = UiaDocumentReader::new();
                    for (window, reply) in rx {
                        let url = reader.as_ref().and_then(|r| r.foreground_url(window));
                        URL_READ_IN_FLIGHT.store(false, Ordering::Release);
                        if url.is_none() {
                            tracing::debug!("the foreground browser exposed no page URL");
                        }
                        let _ = reply.send(url);
                    }
                    drop(reader);
                    if com.is_ok() {
                        unsafe { CoUninitialize() };
                    }
                })
                .ok()
                .map(|_| tx)
        })
        .as_ref()
}

fn spawn_url_read(window: isize) -> Option<mpsc::Receiver<Option<String>>> {
    if URL_READ_IN_FLIGHT.swap(true, Ordering::AcqRel) {
        tracing::debug!("skipping the browser URL read; a previous read is still blocked");
        return None;
    }
    let Some(worker) = url_worker() else {
        URL_READ_IN_FLIGHT.store(false, Ordering::Release);
        return None;
    };
    let (sender, receiver) = mpsc::channel();
    if worker.send((window, sender)).is_err() {
        URL_READ_IN_FLIGHT.store(false, Ordering::Release);
        return None;
    }
    Some(receiver)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dictation::modes::canonical_host;

    #[test]
    fn queued_context_keeps_the_stopped_application_and_page() {
        let (sender, receiver) = mpsc::channel();
        let pending = PendingContext {
            application: Some("chrome".into()),
            url: Some(receiver),
        };
        sender
            .send(Some("https://example.com/draft".into()))
            .unwrap();
        let context = pending.finish();
        assert_eq!(context.application.as_deref(), Some("chrome"));
        assert_eq!(context.browser_host(), Some("example.com"));
    }

    fn capture() -> ContextSnapshot {
        begin_capture(true).finish()
    }

    #[test]
    fn hosts_normalize_case_and_trailing_dots() {
        assert_eq!(normalize_host("X.com."), "x.com");
        assert_eq!(normalize_host("GitHub.COM"), "github.com");
    }

    #[test]
    fn website_entries_accept_pasted_urls_ports_and_idn() {
        assert_eq!(canonical_host("x.com").as_deref(), Some("x.com"));
        assert_eq!(
            canonical_host("https://x.com/home").as_deref(),
            Some("x.com")
        );
        assert_eq!(
            canonical_host("github.com/hex/pull/1").as_deref(),
            Some("github.com")
        );
        assert_eq!(
            canonical_host("localhost:3000").as_deref(),
            Some("localhost")
        );
        assert_eq!(
            canonical_host("bücher.de").as_deref(),
            Some("xn--bcher-kva.de")
        );
        assert_eq!(canonical_host("   "), None);
    }

    #[test]
    fn urls_reduce_to_their_normalized_host() {
        assert_eq!(
            host_of("https://GitHub.com./hex/pull/1").as_deref(),
            Some("github.com")
        );
        assert_eq!(host_of("about:blank"), None);
        assert_eq!(host_of("not a url"), None);
    }

    #[test]
    fn only_known_browsers_are_probed() {
        assert!(BROWSER_STEMS.contains(&"msedge"));
        assert!(BROWSER_STEMS.contains(&"helium"));
        assert!(BROWSER_STEMS.contains(&"zen"));
        assert!(!BROWSER_STEMS.contains(&"code"));
        assert!(BROWSER_STEMS.is_sorted());
    }

    /// Manual probe: run
    /// `cargo test uia_reads_the_focused_browser -- --ignored --nocapture`
    /// and focus a browser window within fifteen seconds.
    #[test]
    #[ignore]
    fn uia_reads_the_focused_browser() {
        let deadline = std::time::Instant::now() + Duration::from_secs(15);
        loop {
            let context = capture();
            if context.browser_host().is_some() {
                println!("foreground context: {context:?}");
                return;
            }
            if std::time::Instant::now() >= deadline {
                println!("last context: {context:?}");
                panic!("no browser page became foreground within fifteen seconds");
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }
}
