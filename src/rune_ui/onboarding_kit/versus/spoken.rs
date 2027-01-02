//! What you say in `"With Enbate7"`, when it's Arabic: each word lights up under
//! the indicator as it's heard, then the line steps back as its English lands
//! in the field, and goes once that is sent.

use rune::{El, TextStyle, row, text};

use super::super::super::controls::Paint;
use super::super::stories::Onboard;
use super::{STAGE_W, enbate7_beats, hud_centre, script, smoothstep, take, take_time};

const FONT: TextStyle = TextStyle::new(18.0, 500.0).lh(28.0);
const GAP: f32 = 5.0;
/// From the indicator's centre to the line's.
const BELOW: f32 = 58.0;
/// The keys go dark behind the line, this far out from its centre.
const POCKET: [f32; 2] = [250.0, 24.0];
/// How long a word takes to light up.
const WORD: f64 = 0.14;
/// The line while its English has the eye.
const HEARD: f32 = 0.62;
/// How long the line stays once its English is sent, and takes to go.
const STAYS: f64 = 0.3;
const GOES: f64 = 0.35;

fn centre() -> [f32; 2] {
    let [x, y] = hud_centre();
    [x, y + BELOW]
}

/// How much of the line shows, from the first word until it goes.
fn shown(s: &Onboard) -> f32 {
    let (Some(said), Some(t)) = (script().said(), take_time(s)) else {
        return 0.0;
    };
    let first = said.updates.first().map_or(0.0, |(at, _)| *at);
    let gone = enbate7_beats(s.streams(), &s.timing).send + STAYS;
    smoothstep(((t - first) / WORD) as f32) * (1.0 - smoothstep(((t - gone) / GOES) as f32))
}

/// How dark the key centred on the stage at `at` goes, behind the line.
pub(super) fn hollow(s: &Onboard, at: [f32; 2]) -> f32 {
    let [x, y] = centre();
    let (dx, dy) = ((at[0] - x) / POCKET[0], (at[1] - y) / POCKET[1]);
    shown(s) * (1.0 - smoothstep(((dx * dx + dy * dy).sqrt() - 1.0) / 0.35))
}

/// The line, right to left. Every word has its place from the start, so none
/// moves as the next is heard.
pub(super) fn line(p: Paint, s: &Onboard) -> Option<El> {
    let said = script().said()?;
    let t = take_time(s)?;
    let shown = shown(s);
    if shown <= 0.0 {
        return None;
    }
    let written = smoothstep(((t - take().updates.first()?.0) / 0.3) as f32);
    let level = shown * (1.0 + (HEARD - 1.0) * written);
    let words: Vec<El> = said
        .text()
        .split_whitespace()
        .zip(said.updates)
        .enumerate()
        .map(|(i, (word, &(at, _)))| {
            let lit = if s.reduced.get() {
                1.0
            } else {
                smoothstep(((t - at) / WORD) as f32)
            };
            text(word)
                .key(format!("said{i}"))
                .font(FONT)
                .color(p.text().alpha(level * lit))
        })
        .collect();
    let [x, y] = centre();
    Some(
        row()
            .key("said")
            .absolute(x - STAGE_W * 0.5, y - FONT.line_height * 0.5)
            .w(STAGE_W)
            .gap(GAP)
            .justify_center()
            .center_y()
            .instant_changes()
            .children(words.into_iter().rev()),
    )
}
