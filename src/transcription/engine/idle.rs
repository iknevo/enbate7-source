//! Labs › Free memory when idle: the worker's wait between commands and
//! unloading an idle model.

use super::*;

/// How often an idle engine looks again at Labs › Free memory when idle.
const IDLE_RECHECK: Duration = Duration::from_secs(30);

/// How long the idle worker waits before its next unload check. Once the
/// deadline has passed with the model still loaded (something records), it
/// rechecks at the idle pace instead of every millisecond.
fn idle_wait(after: Duration, idle: Duration) -> Duration {
    match after.checked_sub(idle) {
        Some(left) if !left.is_zero() => left.clamp(Duration::from_millis(1), IDLE_RECHECK),
        _ => IDLE_RECHECK,
    }
}

impl Worker {
    /// The next command. With Labs › Free memory when idle on, it unloads
    /// the model once nothing has used it for the chosen time and nothing
    /// records (a dictation or a capture); between commands no request runs.
    pub(super) fn wait(&mut self, commands: &Receiver<Command>) -> Option<Command> {
        loop {
            // Nothing to refresh or unload: only a command can load a model,
            // so sleep until one arrives (or the engine shuts down).
            if self.slot.model().is_none() {
                return commands.recv().ok();
            }
            let Some(after) = crate::labs::unload_idle() else {
                // Settings may turn it on meanwhile.
                match commands.recv_timeout(IDLE_RECHECK) {
                    Ok(command) => return Some(command),
                    Err(RecvTimeoutError::Timeout) => {
                        continue;
                    }
                    Err(RecvTimeoutError::Disconnected) => return None,
                }
            };
            let wait = idle_wait(after, self.idle_since.elapsed());
            match commands.recv_timeout(wait) {
                Ok(command) => return Some(command),
                Err(RecvTimeoutError::Disconnected) => return None,
                Err(RecvTimeoutError::Timeout) => {
                    if !recording() && self.idle_since.elapsed() >= after {
                        self.park();
                    }
                }
            }
        }
    }

    /// Unloads a loaded GGUF model, freeing its memory, and keeps its
    /// selection to reload.
    pub(super) fn park(&mut self) {
        let Some(selection) = self.slot.park() else {
            return;
        };
        tracing::info!(model = ?selection.model, "parked the speech model");
        // The device goes with the model: `enbate7 status` must not keep naming it.
        self.publish_slot();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_overdue_unload_never_spins_the_idle_worker() {
        let minute = Duration::from_secs(60);
        assert_eq!(
            idle_wait(minute, Duration::from_secs(50)),
            Duration::from_secs(10)
        );
        assert_eq!(idle_wait(minute * 10, Duration::ZERO), IDLE_RECHECK);
        assert_eq!(idle_wait(minute, minute), IDLE_RECHECK);
        assert_eq!(idle_wait(minute, Duration::from_secs(600)), IDLE_RECHECK);
    }
}
