//! The overlay dock: where Enbate7's floating surfaces sit when two of them want
//! the same edge of the same display.
//!
//! Every surface that rests on a screen edge (Annotate's capsule, the dictation
//! HUD) claims the body it draws there:
//! its display, its edge, how far it sits from the middle of that edge, its
//! size, and its distance from the edge. A surface asks [`clearance`] how much
//! farther from the edge than its natural place it must sit to clear every
//! surface that
//! outranks it on that edge of that display, [`GAP`] apart. Ranks are fixed:
//!
//! ```text
//! Annotate capsule     rank 0  never moves for another surface
//! Dictation HUD        rank 1  clears it
//! ```
//!
//! A surface only ever moves for one that outranks it, and claims where it
//! actually sits (natural place plus clearance), so placing settles in one pass
//! per rank and never oscillates. Each surface asks again as it places itself
//! (the HUD every frame on macOS, the others as they poll), so one that hides,
//! shrinks, or moves to another display lets the others fall back to their
//! natural places.
//!
//! Geometry is in each display's own points, measured from the edge a claim
//! names. Displays on either side of a claim are told apart by the OS's own
//! name for them ([`Display::Id`]: `NSScreenNumber` on macOS, the monitor's
//! device name on Windows); [`Display::Primary`] is a surface that only knows it
//! is on the primary display.

use std::sync::Mutex;

/// The room a surface leaves between itself and one it clears: the spatial
/// scale's 8 pt step (`docs/design-system.md`).
pub(crate) const GAP: f32 = 8.0;

/// A surface that floats on a screen edge.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Surface {
    /// Annotate's capture capsule under the menu bar or in the notch.
    AnnotateCapsule,
    /// The dictation HUD.
    Dictation,
}

impl Surface {
    /// Lower ranks stay put; a surface clears every one ranked below it.
    pub(crate) const fn rank(self) -> u8 {
        match self {
            Self::AnnotateCapsule => 0,
            Self::Dictation => 1,
        }
    }
}

/// The screen edge a surface rests on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Edge {
    Top,
    Bottom,
}

/// The display a claim is on.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Display {
    /// The primary display, by a surface that can't name it.
    Primary,
    /// The OS's own name for the display. Linux has no surface that knows it.
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    Id(String),
}

/// The body a surface draws on its edge.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Claim {
    pub(crate) display: Display,
    pub(crate) edge: Edge,
    /// How far right of the display's middle the body's middle sits, points.
    pub(crate) inset: f32,
    /// Points from the edge to the body's near side.
    pub(crate) margin: f32,
    /// The body's width and height in points.
    pub(crate) size: (f32, f32),
}

impl Claim {
    /// The body's left and right, in points right of the display's middle.
    fn span(&self) -> (f32, f32) {
        let half = self.size.0 / 2.0;
        (self.inset - half, self.inset + half)
    }

    /// Whether this body and `other`'s share any of the edge, `GAP` included.
    fn meets_along(&self, other: &Self) -> bool {
        let (a0, a1) = self.span();
        let (b0, b1) = other.span();
        a0 < b1 + GAP && b0 < a1 + GAP
    }
}

/// Whether two claims' displays are one. A surface that only knows it is on
/// the primary display is taken to share any other's.
fn same_display(a: &Display, b: &Display) -> bool {
    match (a, b) {
        (Display::Id(a), Display::Id(b)) => a == b,
        (Display::Primary, _) | (_, Display::Primary) => true,
    }
}

/// Every surface's claim.
#[derive(Debug, Default)]
pub(crate) struct Dock {
    claims: Vec<(Surface, Claim)>,
}

impl Dock {
    pub(crate) const fn new() -> Self {
        Self { claims: Vec::new() }
    }

    /// Sets `surface`'s claim, `None` when it hides. True when it changed.
    pub(crate) fn claim(&mut self, surface: Surface, claim: Option<Claim>) -> bool {
        let at = self.claims.iter().position(|(held, _)| *held == surface);
        match (at, claim) {
            (Some(at), Some(claim)) if self.claims[at].1 == claim => false,
            (Some(at), Some(claim)) => {
                self.claims[at].1 = claim;
                true
            }
            (Some(at), None) => {
                self.claims.remove(at);
                true
            }
            (None, Some(claim)) => {
                self.claims.push((surface, claim));
                true
            }
            (None, None) => false,
        }
    }

    /// How many points farther from its edge than `natural` the body of
    /// `surface` must sit to clear every outranking surface on that edge of
    /// that display, [`GAP`] apart; 0 when nothing is in the way. A blocker
    /// it meets moves it to just past that blocker's far side, so it stacks
    /// past each in turn.
    pub(crate) fn clearance(&self, surface: Surface, natural: &Claim) -> f32 {
        let blockers: Vec<&Claim> = self
            .claims
            .iter()
            .filter(|(held, claim)| {
                held.rank() < surface.rank()
                    && claim.edge == natural.edge
                    && same_display(&claim.display, &natural.display)
                    && claim.meets_along(natural)
            })
            .map(|(_, claim)| claim)
            .collect();
        let height = natural.size.1;
        let mut margin = natural.margin;
        // Each pass moves past at least one more blocker, or settles.
        for _ in 0..=blockers.len() {
            let mut moved = false;
            for blocker in &blockers {
                let (near, far) = (blocker.margin, blocker.margin + blocker.size.1);
                if margin < far + GAP && near < margin + height + GAP {
                    margin = far + GAP;
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
        margin - natural.margin
    }
}

static DOCK: Mutex<Dock> = Mutex::new(Dock::new());

fn dock() -> std::sync::MutexGuard<'static, Dock> {
    DOCK.lock().unwrap_or_else(|error| error.into_inner())
}

/// Sets `surface`'s claim in this process's dock, `None` once it hides.
pub(crate) fn claim(surface: Surface, claim: Option<Claim>) {
    dock().claim(surface, claim);
}

/// See [`Dock::clearance`], against this process's claims.
pub(crate) fn clearance(surface: Surface, natural: &Claim) -> f32 {
    dock().clearance(surface, natural)
}

/// The display under the pointer: what a surface Rune places `UnderPointer`
/// is on. Main thread on macOS; Linux can't name its displays, so it answers
/// the primary display.
pub(crate) fn pointer_display() -> Display {
    #[cfg(target_os = "macos")]
    {
        if let Some((_, _, _, Some(id))) =
            objc2::MainThreadMarker::new().and_then(crate::rune_hud::pointer_screen)
        {
            return Display::Id(id.to_string());
        }
    }
    #[cfg(target_os = "windows")]
    {
        let monitors = annotate_capture::win::monitors();
        let under = annotate_capture::win::cursor_position().and_then(|(x, y)| {
            monitors.iter().find(|monitor| {
                let [left, top, width, height] = monitor.rect;
                x >= left && y >= top && x < left + width && y < top + height
            })
        });
        if let Some(monitor) = under {
            return Display::Id(monitor.device.clone());
        }
    }
    Display::Primary
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on(display: &str) -> Display {
        Display::Id(display.into())
    }

    /// A body in the top-right corner of a 1512 pt laptop: 12 pt in, under the
    /// 28 pt menu bar allowance, 220 × 40.
    fn cornered() -> Claim {
        Claim {
            display: on("1"),
            edge: Edge::Top,
            inset: 1512.0 / 2.0 - 12.0 - 110.0,
            margin: 40.0,
            size: (220.0, 40.0),
        }
    }

    /// Annotate's capsule, centred under the menu bar.
    fn capsule(width: f32) -> Claim {
        Claim {
            display: on("1"),
            edge: Edge::Top,
            inset: 0.0,
            margin: 24.0,
            size: (width, 44.0),
        }
    }

    /// The dictation HUD's plate, centred.
    fn hud(edge: Edge) -> Claim {
        Claim {
            display: on("1"),
            edge,
            inset: 0.0,
            margin: 30.0,
            size: (120.0, 26.0),
        }
    }

    #[test]
    fn nothing_in_the_way_leaves_every_surface_where_it_is() {
        let dock = Dock::new();
        assert_eq!(dock.clearance(Surface::Dictation, &hud(Edge::Top)), 0.0);
        assert_eq!(
            dock.clearance(Surface::AnnotateCapsule, &capsule(300.0)),
            0.0
        );
    }

    /// A capsule in the top-right corner and a resting HUD in the middle never meet
    /// on a laptop; one that spans the middle pushes the HUD below it.
    #[test]
    fn dictation_clears_only_what_it_meets_along_its_edge() {
        let mut dock = Dock::new();
        let corner = cornered();
        dock.claim(Surface::AnnotateCapsule, Some(corner.clone()));
        assert_eq!(dock.clearance(Surface::Dictation, &hud(Edge::Top)), 0.0);
        let mut wide = corner;
        wide.size.0 = 900.0;
        wide.inset = 1512.0 / 2.0 - 12.0 - 450.0;
        dock.claim(Surface::AnnotateCapsule, Some(wide.clone()));
        let natural = hud(Edge::Top);
        assert_eq!(
            natural.margin + dock.clearance(Surface::Dictation, &natural),
            40.0 + 40.0 + GAP
        );
        // The capsule never moves for the HUD.
        dock.claim(Surface::Dictation, Some(natural));
        assert_eq!(dock.clearance(Surface::AnnotateCapsule, &wide), 0.0);
    }

    /// The bottom edge stacks upward the same way, and never reads claims on
    /// the top edge.
    #[test]
    fn the_bottom_edge_stacks_on_its_own() {
        let mut dock = Dock::new();
        dock.claim(Surface::AnnotateCapsule, Some(capsule(400.0)));
        let natural = hud(Edge::Bottom);
        assert_eq!(dock.clearance(Surface::Dictation, &natural), 0.0);
        let bottom = Claim {
            display: on("1"),
            edge: Edge::Bottom,
            inset: 0.0,
            margin: 40.0,
            size: (520.0, 80.0),
        };
        dock.claim(Surface::AnnotateCapsule, Some(bottom));
        assert_eq!(
            natural.margin + dock.clearance(Surface::Dictation, &natural),
            40.0 + 80.0 + GAP
        );
        // A HUD that already sits clear below it (nearer the edge) stays.
        let mut under = natural.clone();
        under.margin = 4.0;
        under.size.1 = 26.0;
        assert_eq!(dock.clearance(Surface::Dictation, &under), 0.0);
    }

    /// A surface on another display never moves for one here; one that only
    /// knows it is on the primary display may be on this one.
    #[test]
    fn different_displays_never_offset() {
        let mut dock = Dock::new();
        dock.claim(Surface::AnnotateCapsule, Some(capsule(400.0)));
        let mut elsewhere = hud(Edge::Top);
        elsewhere.display = on("2");
        assert_eq!(dock.clearance(Surface::Dictation, &elsewhere), 0.0);
        let mut primary = hud(Edge::Top);
        primary.display = Display::Primary;
        assert!(dock.clearance(Surface::Dictation, &primary) > 0.0);
    }

    /// Hiding a surface takes its claim away, so the ones it pushed fall back
    /// to their natural places; showing it again pushes them once more.
    #[test]
    fn hiding_and_showing_again_reflows() {
        let mut dock = Dock::new();
        let natural = hud(Edge::Top);
        assert!(dock.claim(Surface::AnnotateCapsule, Some(capsule(400.0))));
        assert!(
            !dock.claim(Surface::AnnotateCapsule, Some(capsule(400.0))),
            "unchanged"
        );
        assert!(dock.clearance(Surface::Dictation, &natural) > 0.0);
        assert!(dock.claim(Surface::AnnotateCapsule, None));
        assert_eq!(dock.clearance(Surface::Dictation, &natural), 0.0);
        assert!(!dock.claim(Surface::AnnotateCapsule, None), "already gone");
        // It grows (the routing list opens): the HUD moves farther.
        dock.claim(Surface::AnnotateCapsule, Some(capsule(400.0)));
        let before = dock.clearance(Surface::Dictation, &natural);
        let mut grown = capsule(400.0);
        grown.size.1 += 100.0;
        assert!(dock.claim(Surface::AnnotateCapsule, Some(grown)));
        assert_eq!(dock.clearance(Surface::Dictation, &natural), before + 100.0);
    }

    /// The notch: a capsule hung from it (margin 0, its walls past the top)
    /// and a flat display's capsule under the menu bar both push the HUD past
    /// their bottom; the HUD's natural place there decides nothing else.
    #[test]
    fn notched_and_flat_displays_clear_alike() {
        for (margin, height) in [(0.0, 76.0), (24.0, 44.0)] {
            let mut dock = Dock::new();
            dock.claim(
                Surface::AnnotateCapsule,
                Some(Claim {
                    margin,
                    size: (209.0, height),
                    ..capsule(209.0)
                }),
            );
            let natural = hud(Edge::Top);
            assert_eq!(
                natural.margin + dock.clearance(Surface::Dictation, &natural),
                margin + height + GAP
            );
        }
    }
}
