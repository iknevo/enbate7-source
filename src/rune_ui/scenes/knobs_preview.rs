//! Local Knobs preview: the new settings layout with a fixture Annotate pane.
//! Compiled only for local `live-knobs` inspector builds, not shipping builds
//! or the regular fixture scenes.

use super::*;

/// `mac-settings-rows` plus fixture Scrawl state and fixture capture history
/// so the Annotate pane is available to tune. It renders fixture
/// data only: no user settings, permissions, or capture history are read or
/// written, and every runtime gate still runs.
pub(super) fn scene(ui: &mut Ui) {
    super::lab_fixtures::settings_window(ui);
    #[cfg(enbate7_capture)]
    {
        ui.captures = captures::CapturesPane::fixture();
        ui.platform.annotate = Some(platform::AnnotateView::preview());
        ui.settings.capture.enabled = true;
        crate::labs::apply(&ui.settings.labs);
    }
}

#[cfg(all(test, enbate7_capture))]
mod tests;
