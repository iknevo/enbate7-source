//! The in-app updater. Enbate7 looks for its own releases ([`enbate7`]) 10 seconds
//! after launch, then daily or on "Check for updates".
//!
//! One worker asks, and for an install that can replace itself downloads the
//! release, checks its size and SHA-256 and who signed it, and stages it until the
//! user restarts. Checks continue while an update is staged, so a newer release
//! replaces it, and Restart to update checks once more before it switches over.
//! Other installs get a link to the download. Source builds, test builds, and
//! installs whose administrator set `DisableUpdates` never check.

#[cfg(any(not(target_os = "macos"), test))]
#[cfg_attr(target_os = "macos", allow(dead_code))]
mod contents;
mod enbate7;
#[cfg(any(not(target_os = "macos"), test))]
#[cfg_attr(target_os = "macos", allow(dead_code))]
mod install;
pub(crate) mod notes;
#[cfg_attr(target_os = "linux", path = "updater/linux.rs")]
#[cfg_attr(target_os = "macos", path = "updater/macos.rs")]
#[cfg_attr(target_os = "windows", path = "updater/windows.rs")]
mod platform;
mod presentation;
#[cfg(any(not(target_os = "macos"), test))]
#[cfg_attr(target_os = "macos", allow(dead_code))]
mod signature;
mod staging;
mod transport;
#[cfg(any(not(target_os = "macos"), test))]
#[cfg_attr(target_os = "macos", allow(dead_code))]
mod waiting;

pub(crate) use enbate7::release_page;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use color_eyre::eyre::{Result, eyre};

use crate::desktop::host::{DesktopAction, DesktopUpdateStatus, UpdateNotes};

use platform::Staged;
#[cfg(target_os = "macos")]
pub use platform::{finish_on_launch, take_new_name};
#[cfg(target_os = "macos")]
pub(crate) use presentation::menu_title;
#[cfg_attr(target_os = "macos", allow(unused_imports))]
pub(crate) use presentation::{UpdateOffer, check_line, offer};

const STARTUP_DELAY: Duration = Duration::from_secs(10);
/// How often a wait looks at the clock on the wall.
const CLOCK_INTERVAL: Duration = Duration::from_secs(60 * 60);
/// The longest wait after a first failed check, so a laptop that was offline
/// soon catches up.
const FIRST_RETRY: Duration = Duration::from_secs(60 * 60);
/// The request of an ordinary check.
const MANIFEST_TIMEOUT: Duration = Duration::from_secs(60);
/// The final check behind Restart to update, which must not hold the restart
/// for long when GitHub can't be reached.
const RESTART_MANIFEST_TIMEOUT: Duration = Duration::from_secs(15);

/// How this install receives updates, which decides what the updater does.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Method {
    /// The installer's own folder (or, on macOS, a writable `Enbate7.app`):
    /// Enbate7 downloads and stages updates itself.
    Direct,
    /// A direct install Enbate7 cannot replace (macOS: a read-only or translocated
    /// location); updates link to the download.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    DownloadOnly,
    /// A package manager (Nix) updates it.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Package,
    /// Built from a checkout, which updates it.
    Source,
    /// Anything else, such as a downloaded executable run in place.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    Unknown,
}

#[derive(Clone, Debug)]
enum Phase {
    Disabled(DesktopUpdateStatus),
    Idle,
    Checking,
    /// A newer release this install cannot apply itself, and its download.
    Available {
        url: String,
    },
    Downloading,
    /// `Core::staged` waits for Restart to update.
    Staged,
    /// Switched over (by Restart to update or quit); terminal so no later
    /// check or download can ever un-apply it.
    Applied,
    Error,
}

/// All mutable updater state under one lock so phase transitions, staging,
/// restart requests, and wake signals are atomic.
struct Core {
    phase: Phase,
    /// The newest staged update. Checks continue while one waits, and a
    /// different current release replaces it before the restart.
    staged: Option<StagedUpdate>,
    /// What the staged update changes, when its release said.
    notes: Option<UpdateNotes>,
    /// Whether this launch has checked yet.
    checked: bool,
    restart: Restart,
    /// Set by "Check for updates", the window's first focus, or a check arriving
    /// mid-download; cleared when the worker wakes.
    check_requested: bool,
    stop: bool,
}

struct CheckStart {
    restarting: bool,
    staged: Option<StagedUpdate>,
}

enum AdoptOutcome {
    Adopted,
    Discarded(Phase),
}

impl Core {
    fn new(phase: Phase) -> Self {
        Self {
            phase,
            staged: None,
            notes: None,
            checked: false,
            restart: Restart::Idle,
            check_requested: false,
            stop: false,
        }
    }

    fn is_restarting(&self) -> bool {
        matches!(self.restart, Restart::Requested)
    }

    fn status(&self, packaged: bool) -> DesktopUpdateStatus {
        match &self.phase {
            Phase::Disabled(status) => status.clone(),
            Phase::Applied | Phase::Staged => DesktopUpdateStatus::ReadyToRestart,
            // A staged update stays offered while a background check or
            // download looks for a newer release, unless Restart to update
            // is running its final check.
            Phase::Checking | Phase::Downloading
                if self.staged.is_some() && !self.is_restarting() =>
            {
                DesktopUpdateStatus::ReadyToRestart
            }
            // A package manager updates Enbate7, so its own checks show nothing.
            Phase::Checking | Phase::Idle | Phase::Error if packaged => {
                DesktopUpdateStatus::PackageManager
            }
            Phase::Checking => DesktopUpdateStatus::Checking,
            Phase::Idle => DesktopUpdateStatus::Current,
            Phase::Error => DesktopUpdateStatus::Failed,
            Phase::Downloading => DesktopUpdateStatus::Downloading,
            Phase::Available { .. } => DesktopUpdateStatus::Available,
        }
    }

    fn notes(&self, packaged: bool) -> Option<UpdateNotes> {
        (self.status(packaged) == DesktopUpdateStatus::ReadyToRestart)
            .then(|| self.notes.clone())
            .flatten()
    }

    /// Requests an immediate check. Mid-download requests record
    /// `check_requested` without clobbering `Phase::Downloading`, so the
    /// worker runs the check as soon as the download completes.
    fn request_check(&mut self) -> bool {
        match &self.phase {
            Phase::Disabled(_) | Phase::Applied => return false,
            Phase::Staged | Phase::Downloading | Phase::Checking => {}
            Phase::Idle | Phase::Error | Phase::Available { .. } => {
                self.phase = Phase::Checking;
            }
        }
        self.check_requested = true;
        true
    }

    fn request_restart(&mut self) -> Result<bool> {
        // A second click while the restart is under way changes nothing.
        if matches!(self.restart, Restart::Requested) || matches!(self.phase, Phase::Applied) {
            return Ok(false);
        }
        let ready = matches!(self.phase, Phase::Staged)
            || (self.staged.is_some()
                && matches!(self.phase, Phase::Checking | Phase::Downloading));
        if !ready {
            return Err(eyre!("no update is ready"));
        }
        self.restart = Restart::Requested;
        if matches!(self.phase, Phase::Staged) {
            self.phase = Phase::Checking;
        }
        self.check_requested = true;
        Ok(true)
    }

    fn take_restart(&mut self) -> Option<Result<()>> {
        if !matches!(self.restart, Restart::Done(_)) {
            return None;
        }
        match std::mem::take(&mut self.restart) {
            Restart::Done(result) => Some(result.map_err(|error| eyre!(error))),
            Restart::Idle | Restart::Requested => None,
        }
    }

    fn begin_check(&mut self) -> CheckStart {
        let restarting = matches!(self.restart, Restart::Requested);
        let staged = self.staged.clone();
        if !matches!(self.phase, Phase::Disabled(_) | Phase::Applied) {
            self.phase = Phase::Checking;
        }
        CheckStart { restarting, staged }
    }

    fn begin_download(&mut self) {
        if !matches!(self.phase, Phase::Applied | Phase::Disabled(_)) {
            self.phase = Phase::Downloading;
        }
    }

    /// Adopts a newly staged release unless a quit is installing (or already
    /// installed) another. On discard, an older staged update stays
    /// installable (`Staged`), an installed one stays `Applied`, and nothing
    /// staged yields `Idle`. `notes` are the new release's: they replace the
    /// older one's when it is adopted, and go with it when it is discarded.
    fn adopt_staged(
        &mut self,
        update: StagedUpdate,
        notes: Option<UpdateNotes>,
        quitting: bool,
    ) -> AdoptOutcome {
        if quitting || matches!(self.phase, Phase::Applied | Phase::Disabled(_)) {
            let next = if matches!(self.phase, Phase::Applied) {
                Phase::Applied
            } else if self.staged.is_some() {
                Phase::Staged
            } else {
                Phase::Idle
            };
            return AdoptOutcome::Discarded(next);
        }
        self.staged = Some(update);
        self.notes = notes;
        AdoptOutcome::Adopted
    }

    /// Takes `notes`, which are `version`'s, if that is the staged update and it
    /// has none yet.
    fn add_notes(&mut self, version: &str, notes: Option<UpdateNotes>) {
        let staged = self.staged.as_ref();
        if self.notes.is_none() && staged.is_some_and(|staged| staged.version == version) {
            self.notes = notes;
        }
    }

    fn finish_check(&mut self, next: Phase) {
        // Restart to update was pressed during this check: the next check,
        // which starts at once, finishes it.
        if matches!(self.restart, Restart::Requested) {
            return;
        }
        if !matches!(self.phase, Phase::Applied | Phase::Disabled(_)) {
            self.phase = next;
        }
    }

    /// Switches to the newest staged update once Restart to update's final
    /// check has run, whatever its result. True when Enbate7 now quits. A quit
    /// that began during the check never swaps: on a Mac the drain installs the
    /// update itself, and elsewhere it waits for another Restart to update.
    fn finish_restart(&mut self, next: Phase, quitting: bool) -> bool {
        // Quitting installs the staged update itself (`install_on_quit`), and
        // it holds this lock while it does; a swap here would exchange the same
        // two bundles back and lose the update.
        if matches!(self.phase, Phase::Applied) {
            self.restart = Restart::Done(Ok(()));
            return true;
        }
        if quitting {
            // A Mac's drain installs what is staged; this check must not swap,
            // nor hold the quit for an update that is already being installed.
            self.restart = Restart::Done(Ok(()));
            tracing::info!(
                "a quit started during Restart to update, which leaves the update to it"
            );
            return true;
        }
        let result = match &self.staged {
            Some(update) => {
                platform::restart_into(&update.staged).map_err(|error| format!("{error:#}"))
            }
            None => Err("no update is ready".into()),
        };
        let restarted = result.is_ok();
        if let Err(error) = &result {
            tracing::warn!(%error, "could not restart into the update");
        }
        self.phase = if restarted {
            Phase::Applied
        } else if self.staged.is_some() {
            Phase::Staged
        } else {
            next
        };
        self.restart = Restart::Done(result);
        restarted
    }

    #[cfg(target_os = "macos")]
    fn install_on_quit(&mut self) {
        if matches!(self.phase, Phase::Applied | Phase::Disabled(_)) {
            return;
        }
        if let Some(update) = &self.staged {
            platform::install_on_quit(&update.staged);
            self.phase = Phase::Applied;
        }
    }
}

/// How long `Updater::stop` waits for an in-flight download worker to close
/// its `.partial` handle before process exit.
const STOP_WAIT: Duration = Duration::from_secs(1);

struct Shared {
    core: Mutex<Core>,
    signal: Condvar,
    /// Set by `Updater::stop` so an in-flight download closes its `.partial`
    /// file cleanly before process exit instead of pushing cleanup into kernel
    /// teardown (Defender `MpScanFile` stall).
    canceled: AtomicBool,
    /// True once the updater worker thread has exited (or never started).
    worker_running: AtomicBool,
    worker_done: Mutex<bool>,
    worker_done_signal: Condvar,
    /// A package manager installed Enbate7, so "up to date" is its to say.
    packaged: bool,
}

impl Shared {
    fn new(phase: Phase, packaged: bool) -> Self {
        Self {
            core: Mutex::new(Core::new(phase)),
            signal: Condvar::new(),
            canceled: AtomicBool::new(false),
            worker_running: AtomicBool::new(false),
            worker_done: Mutex::new(true),
            worker_done_signal: Condvar::new(),
            packaged,
        }
    }
}

#[derive(Clone, Debug)]
struct StagedUpdate {
    staged: Staged,
    version: String,
}

#[derive(Debug, Default)]
enum Restart {
    #[default]
    Idle,
    /// Restart to update was pressed: the worker checks once more, then switches to the newest staged update.
    Requested,
    /// The worker switched over (the host quits) or could not.
    Done(std::result::Result<(), String>),
}

#[derive(Clone)]
pub struct Updater {
    shared: Arc<Shared>,
}

impl Updater {
    pub fn start() -> Self {
        let method = platform::method();
        let disabled = disabled(&method);
        let checks = disabled.is_none();
        let shared = Arc::new(Shared::new(
            match disabled {
                Some(status) => Phase::Disabled(status),
                None => Phase::Checking,
            },
            method == Method::Package,
        ));
        if checks {
            let worker = shared.clone();
            *lock(&shared.worker_done) = false;
            shared.worker_running.store(true, Ordering::Release);
            if let Err(error) =
                std::thread::Builder::new()
                    .name("updater".into())
                    .spawn(move || {
                        run(&worker, &method);
                        *lock(&worker.worker_done) = true;
                        worker.worker_done_signal.notify_all();
                    })
            {
                shared.worker_running.store(false, Ordering::Release);
                *lock(&shared.worker_done) = true;
                tracing::error!(%error, "could not start the updater");
                lock(&shared.core).phase = Phase::Error;
            }
        }
        Self { shared }
    }

    /// An updater with no worker in the Idle state, for tests of when it
    /// asks for a check.
    #[cfg(test)]
    fn idle_checking() -> Self {
        Self {
            shared: Arc::new(Shared::new(Phase::Idle, false)),
        }
    }

    /// An updater that never checks, for tests of the hosts that own one.
    #[cfg(all(test, target_os = "linux"))]
    pub fn idle() -> Self {
        Self {
            shared: Arc::new(Shared::new(
                Phase::Disabled(DesktopUpdateStatus::Unavailable),
                false,
            )),
        }
    }

    /// Checks now instead of at the next interval. A staged update stays
    /// offered while the check looks for a newer release, and a request that
    /// arrives mid-download is queued to run as soon as the download ends.
    pub fn check_now(&self) {
        let wake = lock(&self.shared.core).request_check();
        if wake {
            self.shared.signal.notify_all();
        }
    }

    /// The window opened or gained focus: check now if this launch hasn't yet.
    pub fn window_focused(&self) {
        let wake = {
            let mut core = lock(&self.shared.core);
            !core.checked && core.request_check()
        };
        if wake {
            self.shared.signal.notify_all();
        }
    }

    pub fn stop(&self) {
        self.shared.canceled.store(true, Ordering::Release);
        lock(&self.shared.core).stop = true;
        self.shared.signal.notify_all();
        if self.shared.worker_running.load(Ordering::Acquire) {
            let done = lock(&self.shared.worker_done);
            let _ = self
                .shared
                .worker_done_signal
                .wait_timeout_while(done, STOP_WAIT, |done| !*done);
        }
    }

    /// What the staged update changes, while Restart to update shows.
    pub fn notes(&self) -> Option<UpdateNotes> {
        lock(&self.shared.core).notes(self.shared.packaged)
    }

    pub fn status(&self) -> DesktopUpdateStatus {
        lock(&self.shared.core).status(self.shared.packaged)
    }

    /// Carries out an update control: check now, open the download, or
    /// restart into the staged update. A restart finishes on the worker;
    /// [`Self::take_restart`] says when Enbate7 must quit.
    pub fn act(&self, action: &DesktopAction) -> Result<()> {
        match action {
            DesktopAction::CheckForUpdates => self.check_now(),
            DesktopAction::WindowFocused => self.window_focused(),
            DesktopAction::OpenUpdate => self.open_download(),
            DesktopAction::RestartIntoUpdate => self.request_restart()?,
            _ => {}
        }
        Ok(())
    }

    /// Restart to update: the worker checks once more, so a release published
    /// since the update was staged replaces it first, then switches to the
    /// newest staged update.
    fn request_restart(&self) -> Result<()> {
        let wake = lock(&self.shared.core).request_restart()?;
        if wake {
            self.shared.signal.notify_all();
        }
        Ok(())
    }

    /// The outcome of Restart to update, once: `Ok` when the update starts
    /// as soon as Enbate7 quits, which the caller must now do.
    pub fn take_restart(&self) -> Option<Result<()>> {
        lock(&self.shared.core).take_restart()
    }

    /// The action of a single "update" menu item, which follows the status.
    #[cfg(target_os = "macos")]
    pub fn menu_action(&self) -> DesktopAction {
        presentation::menu_action(&self.status())
    }

    /// Opens the download an install that cannot update itself needs.
    fn open_download(&self) {
        let url = match &lock(&self.shared.core).phase {
            Phase::Available { url } => url.clone(),
            _ => return,
        };
        if let Err(error) = crate::desktop::links::open_url(&url) {
            tracing::warn!(%error, "could not open the Enbate7 download");
        }
    }

    /// Quitting a Mac with an update ready installs it for the next launch. On
    /// Windows and Linux the next launch does that itself ([`apply_at_launch`]):
    /// the process it leaves behind (`install.rs`) watches the new version start
    /// and puts the old one back if it can't, and nothing would watch a launch
    /// that comes after a swap while quitting.
    #[cfg(target_os = "macos")]
    pub fn install_on_quit(&self) {
        lock(&self.shared.core).install_on_quit();
    }
}

/// Whether this Enbate7 is a debug build or the update check's, neither of which
/// was ever released.
pub fn is_test_build() -> bool {
    cfg!(debug_assertions) || enbate7::TEST.is_some()
}

/// Why this launch has no updater, if it has none.
fn disabled(method: &Method) -> Option<DesktopUpdateStatus> {
    // A debug build is somebody working on Enbate7.
    let checkout = crate::app_paths::is_enbate7() && cfg!(debug_assertions);
    if updates_off_by_env() {
        Some(DesktopUpdateStatus::Unavailable)
    } else if crate::app_paths::is_local_build() {
        Some(DesktopUpdateStatus::SourceBuild)
    } else if managed_by_policy() {
        Some(DesktopUpdateStatus::Managed)
    // An `ENBATE7_X86_BASELINE=ivybridge` source build targets an older processor
    // than every published artifact, so it never takes one: installing it
    // would leave an Enbate7 that can't start. A source build never checks,
    // downloads, or installs, and its footer says so.
    } else if *method == Method::Source || checkout || cfg!(enbate7_x86_ivybridge) {
        Some(DesktopUpdateStatus::SourceBuild)
    } else {
        None
    }
}

/// Switches to an update that an earlier launch left ready, on Windows and Linux.
/// Called by the one Enbate7 of its login session before it loads anything. True
/// when the process must now quit, which opens the new version; any trouble
/// means false, and this version starts as if there were no update.
#[cfg(not(target_os = "macos"))]
pub fn apply_at_launch() -> bool {
    crate::app_paths::is_enbate7()
        && std::panic::catch_unwind(|| {
            let method = platform::method();
            disabled(&method).is_none() && install::apply_at_launch(&method)
        })
        .unwrap_or(false)
}

/// `ENBATE7_DISABLE_UPDATES=1` turns this launch's updater off, as a test build
/// has it: no checks, no network, nothing offered. For copies of Enbate7 that
/// must stay quiet, such as benchmarks (docs/perf.md).
fn updates_off_by_env() -> bool {
    std::env::var_os("ENBATE7_DISABLE_UPDATES").is_some_and(|value| value == "1")
}

/// Whether an administrator turned updates off (`DisableUpdates`), read
/// once per launch so a managed value applies at the next one.
pub fn managed_by_policy() -> bool {
    static MANAGED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *MANAGED.get_or_init(platform::updates_disabled_by_policy)
}

/// Shown in place of update actions when an administrator turned them off.
#[cfg(target_os = "macos")]
pub const MANAGED_LABEL: &str = "Updates Managed by Your Organization";

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|error| error.into_inner())
}

/// Waits `delay` or until woken; true when the updater should stop.
fn wait(shared: &Shared, delay: Duration) -> bool {
    let mut core = lock(&shared.core);
    let deadline = std::time::Instant::now() + delay;
    // `Instant` stops while a Mac sleeps, so a day's wait follows the clock
    // on the wall too, looked at hourly.
    let due = std::time::SystemTime::now() + delay;
    while !core.check_requested && !core.stop {
        let left = deadline
            .saturating_duration_since(std::time::Instant::now())
            .min(
                due.duration_since(std::time::SystemTime::now())
                    .unwrap_or_default(),
            );
        if left.is_zero() {
            break;
        }
        core = shared
            .signal
            .wait_timeout(core, left.min(CLOCK_INTERVAL))
            .unwrap_or_else(|error| error.into_inner())
            .0;
    }
    core.check_requested = false;
    core.stop
}

/// How long to wait after the last `failures` checks all failed: an hour, then
/// twice as long each time up to a day. A computer that can't take a release must
/// not ask more often than one that can.
fn retry_delay(failures: u32) -> Duration {
    let doubled = FIRST_RETRY * 2u32.pow(failures.saturating_sub(1));
    doubled.min(enbate7::CHECK_INTERVAL)
}

fn run(shared: &Shared, method: &Method) {
    let mut cache = transport::ManifestCache::default();
    let mut failures = 0;
    if wait(shared, STARTUP_DELAY) {
        return;
    }
    #[cfg(not(target_os = "macos"))]
    if crate::app_paths::is_enbate7()
        && let Some(update) = install::finish()
    {
        adopt(
            shared,
            Staged(update.folder),
            &update.version,
            // The check below asks GitHub for its notes.
            None,
        );
    }
    loop {
        let start = lock(&shared.core).begin_check();
        let result = check(
            shared,
            method,
            &mut cache,
            start.staged.as_ref(),
            start.restarting,
        );
        let delay = {
            let mut core = lock(&shared.core);
            let (next, delay) = match result {
                Ok(next) => {
                    failures = 0;
                    (next, enbate7::CHECK_INTERVAL)
                }
                Err(error) => {
                    tracing::warn!(error = %format!("{error:#}"), "update check failed");
                    failures = (failures + 1).min(8);
                    let next = if core.staged.is_some() {
                        Phase::Staged
                    } else {
                        Phase::Error
                    };
                    (next, retry_delay(failures))
                }
            };
            if start.restarting {
                if core.finish_restart(next, crate::desktop::process_exit::quitting()) {
                    return;
                }
            } else {
                core.finish_check(next);
            }
            delay
        };
        if wait(shared, delay) {
            return;
        }
    }
}

fn check(
    shared: &Shared,
    method: &Method,
    cache: &mut transport::ManifestCache,
    staged: Option<&StagedUpdate>,
    restarting: bool,
) -> Result<Phase> {
    let updates = updates_dir()?;
    let timeout = if restarting {
        RESTART_MANIFEST_TIMEOUT
    } else {
        MANIFEST_TIMEOUT
    };
    enbate7::check(shared, method, cache, &updates, staged, timeout)
}

/// Offers `staged` as the update Restart to update switches to, or returns
/// the phase to go to when a quit is already installing another: it installs
/// the staged update itself (`install_on_quit`) under the same lock, so a
/// release that lands afterwards is discarded instead of replacing it.
fn adopt(
    shared: &Shared,
    staged: Staged,
    version: &str,
    notes: Option<UpdateNotes>,
) -> Option<Phase> {
    #[cfg(target_os = "macos")]
    let kept = staged.clone();
    let outcome = lock(&shared.core).adopt_staged(
        StagedUpdate {
            staged,
            version: version.to_owned(),
        },
        notes,
        crate::desktop::process_exit::quitting(),
    );
    if let AdoptOutcome::Discarded(next) = outcome {
        #[cfg(target_os = "macos")]
        platform::discard(&kept);
        return Some(next);
    }
    // Now that this release is the staged update, the unpacked folder
    // of the release it replaced is no longer needed.
    #[cfg(target_os = "macos")]
    platform::remove_superseded(&kept);
    None
}

fn updates_dir() -> Result<PathBuf> {
    let updates = crate::app_paths::support_dir()?.join("updates");
    std::fs::create_dir_all(&updates)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&updates, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(updates)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stop_cancels_in_flight_download_and_waits_for_worker_exit() {
        let shared = Arc::new(Shared::new(Phase::Downloading, false));
        let path = std::env::temp_dir().join(format!(
            "enbate7-updater-stop-{}.partial",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        *lock(&shared.worker_done) = false;
        shared.worker_running.store(true, Ordering::Release);
        let (opened_tx, opened_rx) = std::sync::mpsc::sync_channel(1);
        let worker_shared = shared.clone();
        let worker_path = path.clone();
        std::thread::spawn(move || {
            let file = std::fs::File::create(&worker_path).unwrap();
            let _ = opened_tx.send(());
            while !worker_shared.canceled.load(Ordering::Acquire) {
                std::thread::sleep(Duration::from_millis(5));
            }
            drop(file);
            *lock(&worker_shared.worker_done) = true;
            worker_shared.worker_done_signal.notify_all();
        });
        opened_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let updater = Updater { shared };
        updater.stop();
        assert!(
            *lock(&updater.shared.worker_done),
            "stop() must wait for the worker to close its partial file"
        );
        // On Windows, remove_file fails with ERROR_SHARING_VIOLATION if the handle is still open.
        std::fs::remove_file(&path).expect("partial file handle must be closed after stop()");
    }

    fn staged_update(version: &str) -> StagedUpdate {
        StagedUpdate {
            staged: Staged::dummy(),
            version: version.into(),
        }
    }

    #[test]
    fn a_package_manager_install_never_shows_its_own_checks() {
        let updater = |phase: Phase, packaged: bool| Updater {
            shared: Arc::new(Shared::new(phase, packaged)),
        };
        for phase in [Phase::Checking, Phase::Idle, Phase::Error] {
            assert_eq!(
                updater(phase, true).status(),
                DesktopUpdateStatus::PackageManager
            );
        }
        assert_eq!(
            updater(Phase::Checking, false,).status(),
            DesktopUpdateStatus::Checking
        );
        assert_eq!(
            updater(Phase::Error, false).status(),
            DesktopUpdateStatus::Failed
        );
    }

    #[test]
    fn check_now_arriving_mid_download_is_queued_without_clobbering_downloading() {
        let updater = Updater::idle_checking();
        lock(&updater.shared.core).begin_download();
        assert_eq!(updater.status(), DesktopUpdateStatus::Downloading);

        updater.check_now();
        assert_eq!(
            updater.status(),
            DesktopUpdateStatus::Downloading,
            "a mid-download check keeps the Downloading status"
        );
        assert!(
            lock(&updater.shared.core).check_requested,
            "the request is recorded instead of silently dropped"
        );

        // Once the download finishes, wait() returns immediately to run the
        // queued check rather than sleeping for the full interval.
        lock(&updater.shared.core).finish_check(Phase::Staged);
        let started = std::time::Instant::now();
        assert!(
            !wait(&updater.shared, Duration::from_secs(60)),
            "queued check wakes wait() without stopping"
        );
        assert!(
            started.elapsed() < Duration::from_secs(1),
            "wait() returned immediately for the queued check"
        );
        assert!(!lock(&updater.shared.core).check_requested);
    }

    #[test]
    fn staged_update_stays_offered_during_background_check_and_download() {
        let updater = Updater::idle_checking();
        {
            let mut core = lock(&updater.shared.core);
            assert!(matches!(
                core.adopt_staged(staged_update("0.0.0-dev-41"), None, false),
                AdoptOutcome::Adopted
            ));
            core.finish_check(Phase::Staged);
        }
        assert_eq!(updater.status(), DesktopUpdateStatus::ReadyToRestart);

        // Background check keeps the staged update offered.
        let start = lock(&updater.shared.core).begin_check();
        assert!(!start.restarting);
        assert_eq!(
            start.staged.as_ref().map(|s| s.version.as_str()),
            Some("0.0.0-dev-41")
        );
        assert_eq!(updater.status(), DesktopUpdateStatus::ReadyToRestart);

        // Background download of a newer release also keeps the older staged
        // update offered, and a check_now during it is queued.
        lock(&updater.shared.core).begin_download();
        assert_eq!(updater.status(), DesktopUpdateStatus::ReadyToRestart);
        updater.check_now();
        assert!(lock(&updater.shared.core).check_requested);

        // Clicking Restart to update while a background download is running
        // switches status to Downloading for the restart flow.
        updater.act(&DesktopAction::RestartIntoUpdate).unwrap();
        assert_eq!(updater.status(), DesktopUpdateStatus::Downloading);
    }

    #[test]
    fn a_restart_after_a_quit_installed_the_update_does_not_swap_again() {
        let updater = Updater::idle_checking();
        // Quitting installed the staged update and set Applied; the final
        // restart check finishes afterwards.
        {
            let mut core = lock(&updater.shared.core);
            core.phase = Phase::Applied;
            core.restart = Restart::Requested;
            assert!(
                core.finish_restart(Phase::Staged, false),
                "the quit already installed the update; Enbate7 still quits"
            );
            assert!(matches!(core.restart, Restart::Done(Ok(()))));
            assert!(matches!(core.phase, Phase::Applied));
        }
    }

    #[test]
    fn a_restart_check_that_races_a_quit_never_swaps() {
        let updater = Updater::idle_checking();
        {
            let mut core = lock(&updater.shared.core);
            core.phase = Phase::Staged;
            core.restart = Restart::Requested;
            // A quit began during the final check: the drain installs whatever
            // is staged, so this check must not swap (nor report "no update").
            assert!(core.finish_restart(Phase::Staged, true));
            assert!(matches!(core.restart, Restart::Done(Ok(()))));
            assert!(matches!(core.phase, Phase::Staged));
        }
    }

    #[test]
    fn a_release_discarded_at_quit_leaves_the_older_one_installable() {
        // v1 is staged and a quit begins while v2 finishes downloading: v2 is
        // discarded, but the state must stay Staged so install_on_quit (which
        // skips only Applied) still installs v1.
        let mut core = Core::new(Phase::Downloading);
        core.staged = Some(staged_update("0.0.0-dev-41"));
        assert!(matches!(
            core.adopt_staged(staged_update("0.0.0-dev-42"), None, true),
            AdoptOutcome::Discarded(Phase::Staged)
        ));
        assert_eq!(
            core.staged.as_ref().map(|u| u.version.as_str()),
            Some("0.0.0-dev-41"),
            "the older staged update is preserved"
        );

        // A quit that already installed the update keeps Applied.
        let mut core = Core::new(Phase::Applied);
        core.staged = Some(staged_update("0.0.0-dev-41"));
        assert!(matches!(
            core.adopt_staged(staged_update("0.0.0-dev-42"), None, true),
            AdoptOutcome::Discarded(Phase::Applied)
        ));

        // Nothing staged: a plain Idle result, not a claim of installation.
        let mut core = Core::new(Phase::Downloading);
        assert!(matches!(
            core.adopt_staged(staged_update("0.0.0-dev-42"), None, true),
            AdoptOutcome::Discarded(Phase::Idle)
        ));
    }

    fn notes(version: &str, items: &[&str]) -> Option<UpdateNotes> {
        Some(UpdateNotes {
            items: items.iter().map(|item| item.to_string()).collect(),
            url: release_page(version).unwrap(),
        })
    }

    #[test]
    fn the_notes_are_those_of_the_update_that_is_staged() {
        let updater = Updater::idle_checking();
        let core = || lock(&updater.shared.core);
        let adopt = |version: &str, notes, quitting| {
            core().adopt_staged(staged_update(version), notes, quitting)
        };
        assert_eq!(updater.notes(), None);

        // They appear with the update.
        let first = notes("4.5.0", &["One", "Two"]);
        adopt("4.5.0", first.clone(), false);
        core().finish_check(Phase::Staged);
        assert_eq!(updater.notes(), first);

        // A newer release leaves them while it downloads, then brings its own.
        core().begin_check();
        core().begin_download();
        assert_eq!(updater.notes(), first);
        let second = notes("4.6.0", &["Three"]);
        adopt("4.6.0", second.clone(), false);
        assert_eq!(updater.notes(), second);

        // One discarded because Enbate7 is quitting changes nothing.
        adopt("4.7.0", notes("4.7.0", &["Four"]), true);
        core().add_notes("4.7.0", notes("4.7.0", &["Four"]));
        assert_eq!(updater.notes(), second);

        // A release without notes takes the older one's away.
        adopt("4.8.0", None, false);
        core().finish_check(Phase::Staged);
        assert_eq!(updater.status(), DesktopUpdateStatus::ReadyToRestart);
        assert_eq!(updater.notes(), None);
    }

    #[test]
    fn a_discarded_update_leaves_no_notes() {
        let mut core = Core::new(Phase::Downloading);
        let outcome = core.adopt_staged(staged_update("4.5.0"), notes("4.5.0", &["One"]), true);
        assert!(matches!(outcome, AdoptOutcome::Discarded(Phase::Idle)));
        core.add_notes("4.5.0", notes("4.5.0", &["One"]));
        assert_eq!(core.notes, None);
    }

    #[test]
    fn an_update_from_an_earlier_launch_gets_its_notes_from_the_next_check() {
        let mut core = Core::new(Phase::Checking);
        core.adopt_staged(staged_update("4.5.0"), None, false);
        core.add_notes("4.4.0", notes("4.4.0", &["Another release's"]));
        assert_eq!(core.notes(false), None);
        core.add_notes("4.5.0", None);
        assert_eq!(core.notes(false), None);
        let found = notes("4.5.0", &["One"]);
        core.add_notes("4.5.0", found.clone());
        assert_eq!(core.notes(false), found);
        // Later checks leave them as they are.
        core.add_notes("4.5.0", None);
        assert_eq!(core.notes(false), found);
    }

    #[test]
    fn applied_and_disabled_are_terminal_across_transitions() {
        let mut applied = Core::new(Phase::Applied);
        assert!(!applied.request_check());
        assert!(!applied.check_requested);
        applied.begin_check();
        applied.begin_download();
        applied.finish_check(Phase::Idle);
        assert!(matches!(applied.phase, Phase::Applied));

        let mut disabled = Core::new(Phase::Disabled(DesktopUpdateStatus::Unavailable));
        assert!(!disabled.request_check());
        assert!(!disabled.check_requested);
        disabled.begin_check();
        disabled.begin_download();
        disabled.finish_check(Phase::Idle);
        assert!(matches!(
            disabled.phase,
            Phase::Disabled(DesktopUpdateStatus::Unavailable)
        ));

        let mut staged = Core::new(Phase::Staged);
        staged.finish_check(Phase::Idle);
        assert!(matches!(staged.phase, Phase::Idle));
    }

    #[test]
    fn a_release_that_finishes_staging_after_a_quit_installed_one_is_discarded() {
        // Enbate7 is still running: the release becomes the staged update.
        for phase in [
            Phase::Staged,
            Phase::Checking,
            Phase::Downloading,
            Phase::Idle,
        ] {
            let mut core = Core::new(phase);
            assert!(matches!(
                core.adopt_staged(staged_update("0.0.0-dev-42"), None, false),
                AdoptOutcome::Adopted
            ));
            assert_eq!(
                core.staged.as_ref().map(|u| u.version.as_str()),
                Some("0.0.0-dev-42")
            );
        }
        // Quitting installs what was staged (`install_on_quit`), so a release
        // that lands later must not replace it: the folder it unpacked into
        // holds the bundle the installed update replaced.
        for (phase, quitting) in [
            (Phase::Staged, true),
            (Phase::Downloading, true),
            (Phase::Applied, false),
            (Phase::Applied, true),
        ] {
            let mut core = Core::new(phase);
            assert!(matches!(
                core.adopt_staged(staged_update("0.0.0-dev-42"), None, quitting),
                AdoptOutcome::Discarded(_)
            ));
            assert!(core.staged.is_none());
        }
    }

    #[test]
    fn restart_to_update_checks_once_more_and_reports_once() {
        let updater = Updater::idle_checking();
        assert!(
            updater.act(&DesktopAction::RestartIntoUpdate).is_err(),
            "nothing is staged"
        );
        lock(&updater.shared.core).phase = Phase::Staged;
        updater.check_now();
        assert_eq!(
            updater.status(),
            DesktopUpdateStatus::ReadyToRestart,
            "a check keeps the staged update offered"
        );
        assert!(
            lock(&updater.shared.core).check_requested,
            "a staged update still checks"
        );
        lock(&updater.shared.core).check_requested = false;

        updater.act(&DesktopAction::RestartIntoUpdate).unwrap();
        assert_eq!(updater.status(), DesktopUpdateStatus::Checking);
        assert!(
            lock(&updater.shared.core).check_requested,
            "the final check starts at once"
        );
        updater
            .act(&DesktopAction::RestartIntoUpdate)
            .expect("a second click changes nothing");
        assert!(
            updater.take_restart().is_none(),
            "the final check is running"
        );

        lock(&updater.shared.core).restart = Restart::Done(Ok(()));
        assert!(matches!(updater.take_restart(), Some(Ok(()))));
        assert!(updater.take_restart().is_none(), "reported once");
    }

    #[test]
    fn a_daily_check_that_fails_retries_in_an_hour_then_less_and_less_often() {
        let hours = [1, 2, 3, 4, 5, 6, 7, 8].map(|failures| retry_delay(failures).as_secs() / 3600);
        assert_eq!(hours, [1, 2, 4, 8, 16, 24, 24, 24]);
    }

    #[test]
    fn focusing_the_window_checks_only_before_the_first_check() {
        let updater = Updater::idle_checking();
        updater.window_focused();
        assert!(lock(&updater.shared.core).check_requested);
        lock(&updater.shared.core).check_requested = false;
        lock(&updater.shared.core).checked = true;
        updater.window_focused();
        assert!(!lock(&updater.shared.core).check_requested);
    }
}
