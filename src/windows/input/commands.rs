//! Adopt ordinary listener commands into the physical shortcut's lifecycle,
//! and let the dictation cap finish a hands-free capture as its press would.

use windows_sys::Win32::System::SystemInformation::GetTickCount;

use super::{
    CALLBACK_STATE, Capture, CaptureState, DictationFlavour, HotkeyAction, WindowsHotkeyMonitor,
    send_event,
};

impl CaptureState {
    /// A CLI/tray start is hands-free, like a completed double tap. Only
    /// ordinary dictations enter this state; SDK captures keep their owner.
    /// If a physical shortcut hold is already down, keep its release edge
    /// instead of orphaning it behind a lock.
    pub(super) fn start_command(&mut self, flavour: DictationFlavour) {
        match self.phase {
            Capture::Held { .. } => {}
            Capture::Idle { .. } | Capture::Armed { .. } | Capture::Locked { .. } => {
                self.phase = Capture::Locked { flavour };
            }
        }
    }

    /// The dictation cap: only a locked capture (a Toggle press released, or a
    /// completed double tap) is hands-free. A held press records on, and an
    /// armed first tap or an idle shortcut does nothing.
    pub(super) fn finish_hands_free(&mut self) -> bool {
        match self.phase {
            Capture::Locked { flavour } => {
                self.phase = Capture::Idle {
                    flavour,
                    last_release_ms: None,
                };
                true
            }
            Capture::Idle { .. } | Capture::Armed { .. } | Capture::Held { .. } => false,
        }
    }
}

impl WindowsHotkeyMonitor {
    /// Adopt a command the listener accepted, without generating another
    /// shortcut event. Physical input then finishes/cancels the same capture.
    pub(crate) fn command_capture(&self, recording: Option<DictationFlavour>) {
        let mut guard = CALLBACK_STATE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(state) = guard.as_mut() {
            match recording {
                Some(flavour) => {
                    // Confirm long cancels counts from a new capture
                    // only; one already recording keeps its start.
                    if !matches!(
                        state.capture.phase,
                        Capture::Held { .. } | Capture::Locked { .. }
                    ) {
                        state.cancel_confirm.started(std::time::Instant::now());
                    }
                    state.capture.start_command(flavour);
                }
                None => {
                    state.capture.cancel();
                    state.cancel_confirm.ended();
                }
            }
        }
    }

    /// The dictation cap: a hands-free capture ends now, exactly as the
    /// shortcut's finishing press ends it. Anything else records on, and
    /// returns false.
    pub(crate) fn finish_at_limit(&self) -> bool {
        let mut guard = CALLBACK_STATE.lock().unwrap_or_else(|e| e.into_inner());
        let Some(state) = guard.as_mut() else {
            return false;
        };
        if !state.capture.finish_hands_free() {
            return false;
        }
        let time = unsafe { GetTickCount() };
        send_event(state, HotkeyAction::Finish, time);
        true
    }
}
