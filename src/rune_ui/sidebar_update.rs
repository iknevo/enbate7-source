//! The sidebar's update: Restart to update or Download update, and under Restart to update what the staged update changes.

use super::controls::PushSize;
use super::sidebar::{FOOTER_LINE, SIDEBAR_PAD};
use super::*;
use rune::{Color, TextStyle};

const SHOWN: usize = 3;
const NOTES_TOP: f32 = 4.0;
const NOTE_GAP: f32 = 2.0;
/// An Enbate7 release's notes are sentences, which one line cuts short. The gap
/// between them keeps a second line from reading as another note.
const ENBATE7_NOTE_LINES: usize = 2;
const ENBATE7_NOTE_GAP: f32 = 6.0;

/// An available update, as a secondary button with a dot, as wide as the
/// sidebar's items.
pub(super) fn control(ui: &Ui, p: Paint) -> Option<El> {
    let status = &ui.view.as_ref()?.update_status;
    let offer = crate::updater::offer(status)?;
    let action = offer.action;
    let label = offer.label;
    let dot = p.accent();
    // An available update is a state, not the screen's main action.
    let button = rune_kit::Button::new(label.clone())
        .variant(rune_kit::ButtonVariant::Neutral)
        .on_press(move |ui: &mut Ui| ui.send(Request::Desktop(action.clone())));
    Some(
        button
            .label_with(move |font, color| {
                row()
                    .key("sidebar-update-control")
                    .gap(8.0)
                    .center_y()
                    .child(controls::status_dot(dot))
                    .child(text(label).key("label").font(font).color(color))
            })
            .build_push(p.k)
            .key("sidebar-update"),
    )
}

/// What the staged update changes, while Restart to update shows: a link to its
/// release notes and the first of them.
pub(super) fn notes(ui: &Ui, p: Paint) -> Option<El> {
    let view = ui.view.as_ref()?;
    let notes = view.update_notes.as_ref()?;
    if view.update_status != DesktopUpdateStatus::ReadyToRestart || notes.items.is_empty() {
        return None;
    }
    let (lines, gap) = if ui.pared_down {
        (ENBATE7_NOTE_LINES, ENBATE7_NOTE_GAP)
    } else {
        (1, NOTE_GAP)
    };
    let c = &p.k.c;
    let url = notes.url.clone();
    let link = row()
        .key("whats-new")
        .h(FOOTER_LINE)
        .px(SIDEBAR_PAD)
        .center_y()
        .self_start()
        .radius(p.k.radius.sm)
        .role("link")
        .label(tr("Release notes"))
        .hover(c.hover)
        .press(c.pressed)
        .focusable(true)
        .focus_ring(2.0, -2.0, c.border_focus)
        .on_press(move |ui: &mut Ui| {
            if ui.live()
                && let Err(error) = crate::desktop::links::open_url(&url)
            {
                ui.error = Some(format!("{error:#}"));
            }
        })
        .child(
            text(tr("Release notes"))
                .key("label")
                .font(p.k.ty.small)
                .color(c.text_muted)
                .truncate(),
        );
    let items = notes
        .items
        .iter()
        .take(SHOWN)
        .enumerate()
        .map(|(index, item)| {
            let note = text(format!("· {item}"))
                .key(format!("item{index}"))
                .font(p.k.ty.small)
                .color(p.faint())
                .px(SIDEBAR_PAD);
            // Either way a screen reader gets the whole note.
            if lines == 1 {
                note.truncate()
            } else {
                note.max_lines(lines)
            }
        });
    Some(
        col()
            .key("sidebar-update-notes")
            .mt(NOTES_TOP)
            .gap(gap)
            .child(link)
            .children(items),
    )
}

/// One of the footer's lines: small words in a hit area as tall as the
/// others, inset like the items above.
pub(super) fn styled_line(p: Paint, key: &str, words: &str, font: TextStyle, color: Color) -> El {
    row()
        .key(key)
        .h(FOOTER_LINE)
        .px(SIDEBAR_PAD)
        .center_y()
        .self_start()
        .radius(p.k.radius.sm)
        .child(text(words).key("label").font(font).color(color).truncate())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rune_ui::accessibility_tests::{node, runtime};
    use rune::a11y::Action;

    fn press_update(rt: &mut rune::Runtime<Ui>, expected: DesktopAction) {
        assert!(rt.accessibility_action("sidebar-update", Action::Click, None));
        rt.frame(0.0);
        let Service::Fixture(sent) = &rt.state.service else {
            unreachable!()
        };
        assert!(matches!(sent.as_slice(), [Request::Desktop(action)] if *action == expected));
    }

    #[test]
    fn restart_to_update_restarts_on_one_press() {
        let mut rt = runtime("mac-update-ready");
        rt.invalidate();
        rt.settle_all();
        rt.frame(0.0);
        assert_eq!(node(&rt, "sidebar-update")["name"], "Restart to update");
        press_update(&mut rt, DesktopAction::RestartIntoUpdate);
    }

    #[test]
    fn a_download_is_offered_beside_an_error() {
        let mut rt = runtime("mac-update-ready");
        rt.state.error = Some("Settings could not be saved".into());
        rt.state.view.as_mut().unwrap().update_status = DesktopUpdateStatus::Available;
        rt.invalidate();
        rt.settle_all();
        rt.frame(0.0);
        assert!(rt.find("save-error").is_some());
        press_update(&mut rt, DesktopAction::OpenUpdate);
    }
}
