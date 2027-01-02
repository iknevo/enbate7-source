//! Local Knobs preview: the settings window with a fixture Annotate pane.
//! Compiled only for local `live-knobs` inspector builds, not shipping builds
//! or the regular fixture scenes.

use super::*;

/// `mac-settings` plus fixture Scrawl state and fixture capture history
/// so the Annotate pane is available to tune. It renders fixture
/// data only: no user settings, permissions, or capture history are read or
/// written, and every runtime gate still runs.
pub(super) fn scene(ui: &mut Ui) {
    *ui = mac_fixture();
    #[cfg(hex_capture)]
    {
        ui.captures = captures::CapturesPane::fixture();
        ui.platform.scrawl = Some(platform::ScrawlView::preview());
        ui.settings.capture.enabled = true;
    }
}

#[cfg(all(test, hex_capture))]
mod tests;
