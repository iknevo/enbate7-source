//! The progress ring of a model download, the app's own small mark, and the
//! logo `"Enbate7 is ready"` builds.

use rune::{El, LineCap, Shape, canvas};

use super::super::controls::Paint;

type Point = [f32; 2];

/// The ring's line: thin in the menu bar, still thin as the hero.
fn stroke_width(size: f32) -> f32 {
    1.2 + ((size - 16.0) / 120.0).clamp(0.0, 1.0)
}

fn sweep_poly(poly: &[Point], fraction: f32) -> (Vec<Point>, Option<Point>) {
    let f = fraction.clamp(0.0, 1.0);
    if f <= 0.0 || poly.len() < 2 {
        return (Vec::new(), None);
    }
    if f >= 1.0 {
        let mut closed = poly.to_vec();
        closed.pop();
        return (closed, None);
    }
    let segs: Vec<f32> = poly
        .windows(2)
        .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
        .collect();
    let total: f32 = segs.iter().sum();
    let target = total * f;
    let mut acc = 0.0;
    let mut out = vec![poly[0]];
    for (i, &len) in segs.iter().enumerate() {
        if acc + len >= target {
            let u = if len > 1e-5 {
                ((target - acc) / len).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let a = poly[i];
            let b = poly[i + 1];
            let tip = [a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u];
            out.push(tip);
            return (out, Some(tip));
        }
        acc += len;
        out.push(poly[i + 1]);
    }
    let last = *out.last().unwrap_or(&poly[0]);
    (out, Some(last))
}

fn disc_points(centre: Point, radius: f32) -> Vec<Point> {
    (0..16)
        .map(|i| {
            let a = i as f32 / 16.0 * std::f32::consts::TAU;
            [centre[0] + radius * a.cos(), centre[1] + radius * a.sin()]
        })
        .collect()
}

pub(crate) fn enbate7_meter(p: Paint, key: &str, size: f32, progress: f32, closed: f32) -> El {
    canvas(meter_shape(p, size, progress, closed))
        .key(key)
        .size(size, size)
        .label(format!("{}%", (progress.clamp(0.0, 1.0) * 100.0).round()))
}

/// The app's own small mark, as its menu bar icon.
pub(crate) fn app_mark(p: Paint, key: &str, size: f32) -> El {
    canvas(super::logo::logo(size, 0.0, |_| (1.0, 1.0), p.text()))
        .key(key)
        .size(size, size)
        .label("Enbate7")
}

/// When each of the logo's three steps lands on `"Enbate7 is ready"`, outside in,
/// in seconds after the page appears; each sounds one rising note.
pub(crate) const BUILD_AT: [f64; 3] = [0.0, 0.15, 0.30];
/// When the last step has settled.
pub(crate) const BUILD_SECS: f64 = 0.30 + SETTLE.0 * 1.5;
/// Each step's spring: duration and bounce.
const SETTLE: (f64, f64) = (0.36, 0.12);
/// How long a step takes to appear as it starts to settle.
const APPEAR: f64 = 0.08;

/// How far beyond its place each step starts, as a fraction of its size.
const TRAVEL: [f32; 3] = [0.12, 0.22, 0.45];

/// Progress of a critically-ish damped spring from 0 to 1 at `t` seconds.
fn settle(t: f64) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    let (duration, bounce) = SETTLE;
    let omega = std::f64::consts::TAU / duration;
    let zeta = 1.0 - bounce;
    let damped = omega * (1.0 - zeta * zeta).sqrt();
    let decay = (-zeta * omega * t).exp();
    (1.0 - decay * ((damped * t).cos() + zeta * omega / damped * (damped * t).sin())) as f32
}

/// The Enbate7 logo for `"Enbate7 is ready"`, built outside in `age` seconds after
/// the page appears, each of its three steps springing in from just beyond its
/// place. `handed`: the first step arrives from the download pill already
/// drawn. Reduced Motion shows it built.
pub(crate) fn enbate7_logo(
    p: Paint,
    key: &str,
    size: f32,
    age: f64,
    reduced: bool,
    handed: bool,
) -> El {
    let pad = 12.0;
    let total = size + 2.0 * pad;
    let stage = |i: usize| -> (f32, f32) {
        if reduced || (i == 0 && handed) {
            return (1.0, 1.0);
        }
        let t = age - BUILD_AT[i];
        let shown = (t / APPEAR).clamp(0.0, 1.0) as f32;
        (1.0 + TRAVEL[i] * (1.0 - settle(t)), shown)
    };

    canvas(super::logo::logo(size, pad, stage, p.text()))
        .key(key)
        .size(total, total)
        .label("Enbate7")
}

/// The progress ring: a circle from the top, clockwise, its first point again
/// at the end.
fn ring_poly(size: f32) -> Vec<Point> {
    let half = size * 0.5;
    (0..=48)
        .map(|i| {
            let a = (i % 48) as f32 / 48.0 * std::f32::consts::TAU;
            [half + 0.88 * half * a.sin(), half - 0.88 * half * a.cos()]
        })
        .collect()
}

fn meter_shape(p: Paint, size: f32, progress: f32, closed: f32) -> Shape {
    let w = stroke_width(size);
    let poly = ring_poly(size);
    let mut ring = poly.clone();
    ring.pop();

    let progress = progress.clamp(0.0, 1.0);
    let closed = closed.clamp(0.0, 1.0);
    let track = p.k.c.bg_deep.mix(p.k.c.border_base, 0.9);
    let lit = p.text();

    let mut shape = Shape::new();
    if progress < 1.0 {
        shape = shape.stroke_with(ring.clone(), true, w, LineCap::Round, track);
    }
    if progress >= 1.0 && closed >= 1.0 {
        shape = shape.stroke_with(ring, true, w, LineCap::Round, lit);
    } else if progress > 0.002 {
        let (arc, tip) = sweep_poly(&poly, progress);
        let closed_loop = progress >= 1.0;
        shape = shape.stroke_with(arc, closed_loop, w, LineCap::Round, lit);
        if let Some(pt) = tip.filter(|_| size >= 36.0) {
            shape = shape.fill(disc_points(pt, w * 1.15), lit);
        }
    }
    shape
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stroke_stays_thin_from_menu_bar_to_hero() {
        assert!((1.1..=1.6).contains(&stroke_width(14.0)));
        assert!(stroke_width(136.0) <= 3.0);
    }

    #[test]
    fn the_logo_builds_outside_in_and_settles() {
        assert_eq!(settle(-0.1), 0.0);
        let peak = (1..200)
            .map(|i| settle(i as f64 / 200.0))
            .fold(0.0, f32::max);
        assert!(
            peak > 1.0 && peak < 1.05,
            "a soft settle, not a bounce: {peak}"
        );
        assert!((settle(BUILD_SECS - BUILD_AT[2]) - 1.0).abs() < 0.01);
        assert!(
            BUILD_AT
                .windows(2)
                .all(|w| (0.12..=0.18).contains(&(w[1] - w[0])))
        );
    }

    #[test]
    fn sweep_covers_none_half_and_all_of_the_ring() {
        let poly = ring_poly(100.0);
        assert!(sweep_poly(&poly, 0.0).0.is_empty());
        let (half, tip) = sweep_poly(&poly, 0.5);
        assert!(half.len() >= 3 && tip.is_some());
        let (full, tip) = sweep_poly(&poly, 1.0);
        assert_eq!(full.len(), 48);
        assert!(tip.is_none());
    }
}
