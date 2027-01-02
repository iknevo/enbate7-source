//! Pieces for the next onboarding, and the options built from them as
//! playground stories (only with Labs; the shipping
//! tour in [`onboarding`](super::onboarding) doesn't use them yet).
//!
//! - [`gpu_stage`] & [`hud_stage`]: flat Rune UI + Enbate7's real `Dot scope`
//!   phosphor dot-matrix HUD (`IndicatorModel` + `rune_hud::Painter` on
//!   `rune_hud.wgsl`).
//! - [`enbate7_meter`], [`pill`]: the thin progress ring, subtle Ready
//!   outline glow, download pill, and language capsule.
//! - [`cards`]: example macOS notifications to answer, drawn on theme tokens.
//! - [`field_text`]: a reply laid out by hand, for a caret mid-line and
//!   the slots words fly into.
//! - [`words`]: live words with a caret, and shout words.
//! - [`flight`] & [`sparks`]: word flight and crisp landing rings/sparks.
//! - [`keyboard`]: 14.5u constant-pitch 2D Apple Magic Keyboard with slow
//!   arrival and smooth transitions, and [`typing`], the CEO typo script.
//! - [`permissions`]: calm permission grants and the escaping Accessibility
//!   helper panel that detaches from Enbate7's card and parks under System Settings.
//! - [`sfx`]: four auditionable typing sound candidates (`Taptic tick`,
//!   `Muted felt`, `Soft warm`, `Silent typing`), shortcut keycap clicks,
//!   motion cues, and Enbate7's `#292` `feedback` tones.
//! - [`mic`] & [`mic_line`]: microphone level bars and selector capsule.
//! - [`landing`]: shared typography, zero-bounce transitions, and `"Enbate7 is ready"`.

mod cards;
mod composition;
mod dictated;
mod enbate7_meter;
mod field_text;
mod fireworks;
mod first_run;
mod first_screen;
mod fixture;
mod flight;
mod flows;
pub(crate) mod game;
pub(crate) mod gpu_stage;
mod high_score;
mod hud_stage;
mod inbox;
mod keyboard;
mod landing;
pub(super) mod live;
mod login;
mod logo;
mod mic;
mod mic_line;
mod permissions;
mod pill;
mod scene_script;
pub(super) mod scenes;
mod sfx;
mod sketches;
mod sparks;
mod stories;
mod triumph;
mod typing;
mod versus;
mod words;

pub(super) use sketches::fixture as sketch_fixture;
pub(super) use stories::Onboard;
pub(crate) use stories::set_live_window;
