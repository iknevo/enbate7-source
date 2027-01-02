//! The 30-minute dictation cap: a hands-free capture that reaches it finishes
//! as its shortcut's finishing press would. Only a machine recording
//! hands-free (a Toggle press released, a completed double tap, or a command's
//! lock) finishes, so a held press records on.

use color_eyre::Result;

use super::capture_actions::finish_hotkey_dictation;
use super::{ContextWatch, DictationSink, Hotkeys};
use crate::desktop::events::EventLog;
use crate::dictation::POST_RELEASE_TAIL;
use crate::dictation::audio::{DictationAudio, FinishTail};
use crate::parakeet::DictationWorker;

#[allow(clippy::too_many_arguments)]
pub(super) fn finish_at_limit(
    hotkeys: &mut Hotkeys,
    input: &DictationAudio,
    worker: &DictationWorker,
    context: &mut ContextWatch,
    events: &mut EventLog,
    indicator: DictationSink<'_>,
    pressed_cold: bool,
) -> Result<()> {
    if !input.is_recording() {
        return Ok(());
    }
    let Some((shortcut, action)) = hotkeys.finish_hands_free() else {
        return Ok(());
    };
    let (raw, print) = hotkeys.resolve_action(shortcut, action);
    tracing::info!("reached the 30-minute dictation cap; finishing hands-free capture");
    let context = context.finish(events)?;
    finish_hotkey_dictation(
        input.captured_through(),
        input,
        worker,
        &context,
        &input.device_name(),
        events,
        indicator,
        pressed_cold,
        print,
        raw,
        FinishTail::After(POST_RELEASE_TAIL),
    )
    .map(drop)
}
