//! The Petal's wings around a glass: a straight cylinder outside, and inside it the Petal's
//! wings, whose inner rings meet all the way round into the glass's wall (see docs/glass.md).
//!
//! Each layer is the Petal's wing-zone layer, one line: the outer wall round, every point at
//! its angle's height (a vase spiral, no seam); at each of the two entries the line turns in
//! through the Petal's slot (rounded off the wall, two lines side by side), runs out along the
//! middle ring to one tip, round onto the inner ring and along it past the slot to the other
//! tip, round onto the middle ring, back to the slot and out. Unlike the Petal's, the wings
//! reach all the way round: each tip runs a little past where the neighbouring wing's tip
//! starts (`overlap`), so the beads fuse and the inner rings close into a wall that holds a
//! drink. The inner ring's inside follows the drawn inside curve at every height, bottom to top.
//! Between the cylinder and the wings it's open at both ends, as the Petal is; the glass's
//! bottom is a flat spiral on the bed inside the inner ring, joined to the line by a travel.

use crate::geom::P3;
use crate::pendant::{Handle, Radius};
use std::f64::consts::{PI, TAU};

/// Entries (two wings each), as the Petal's default.
pub const ENTRIES: usize = 2;

/// The glass's settings.
#[derive(Clone, Debug)]
pub struct Settings {
    /// The glass's inside (the inner ring's inside edge) against height 0..1.
    pub profile: Vec<Handle>,
    /// Height (the top: the nearest whole layer).
    pub height: f64,
    /// The cylinder's outside diameter.
    pub diameter: f64,
    /// The glass's bottom on the bed (mm): a flat spiral inside the inner ring.
    pub bottom: f64,
    /// How far each wing tip runs past the neighbouring one's (mm), so the beads fuse.
    pub overlap: f64,
    pub line: f64,
    pub layer: f64,
    /// The longest step along an arc (mm).
    pub step: f64,
    /// How far a chord may stray from its arc (mm): small arcs get shorter steps than `step`.
    /// While a handle moves (`preview`) four times as far, and twice the step.
    pub tolerance: f64,
    pub preview: bool,
}

/// What came out, for the template's checks.
#[derive(Clone, Debug, Default)]
pub struct Info {
    pub layers: usize,
    /// The inside came closer to the wall than the wings allow: pushed in.
    pub pushed: bool,
    /// The most the inner ring moves in or out from one layer to the next (mm), and where.
    pub max_step: f64,
    pub max_step_at: f64,
    /// The drink's volume from the bottom up to the top (ml).
    pub volume_ml: f64,
    /// The inside, (radius, height) from the bed to the top, for show.
    pub inside: Vec<(f64, f64)>,
}

/// One piece of line: its points (a layer below the nozzle) and each move's bead [width, layer].
#[derive(Clone, Debug, Default)]
pub struct Piece {
    pub points: Vec<P3>,
    pub bead: Vec<[f64; 2]>,
}

#[derive(Clone, Copy)]
struct Res {
    step: f64,
    sag: f64,
}

/// One turn being built: points, and each one's angle round the axis (its height comes from it).
struct Turn {
    xs: Vec<f64>,
    ys: Vec<f64>,
    a: Vec<f64>,
    res: Res,
}

impl Turn {
    fn p(&mut self, x: f64, y: f64, a: f64) {
        if let (Some(&px), Some(&py)) = (self.xs.last(), self.ys.last())
            && (x - px).hypot(y - py) < 1e-6
        {
            return;
        }
        self.xs.push(x);
        self.ys.push(y);
        self.a.push(a);
    }

    /// Along a circle from angle `a0` to `a1`, at most `step` apart, at most `sag` off it.
    fn arc(&mut self, r: f64, a0: f64, a1: f64) {
        let n = ((a1 - a0).abs() / step_angle(r, self.res))
            .ceil()
            .clamp(1.0, 4000.0) as usize;
        for j in 0..=n {
            let a = a0 + (a1 - a0) * j as f64 / n as f64;
            self.p(r * a.cos(), r * a.sin(), a);
        }
    }

    /// A point in an entry's own frame: `lr` out along its direction `al`, `lt` to the side
    /// (counter-clockwise positive).
    fn loc(&mut self, al: f64, lr: f64, lt: f64) {
        let (c, s) = (al.cos(), al.sin());
        self.p(lr * c - lt * s, lr * s + lt * c, ang(al, lr, lt));
    }
}

fn ang(al: f64, lr: f64, lt: f64) -> f64 {
    al + lt.atan2(lr)
}

/// The angle between points along a circle of radius `r`: at most `step` apart and at most
/// `sag` off the circle.
fn step_angle(r: f64, res: Res) -> f64 {
    let by_sag = if r > res.sag {
        2.0 * (1.0 - res.sag / r).acos()
    } else {
        PI
    };
    by_sag.min(res.step / r.max(1e-9)).max(1e-4)
}

/// How far out along an entry's axis a point `t` to the side sits on radius `r`.
fn on_radius(r: f64, t: f64) -> f64 {
    (r * r - t * t).max(0.0).sqrt()
}

/// The Petal's slot in from the wall: a quarter turn of radius `q` off the outer wall (`ro`),
/// straight in at `-dn`, then (with `qb`) a quarter turn onto radius `r1` going clockwise.
fn neck_pts(ro: f64, r1: f64, dn: f64, step: f64, q: f64, qb: f64) -> Vec<(f64, f64)> {
    let mut pts = Vec::new();
    let ro = on_radius(ro, dn + q);
    let r1 = if qb > 0.05 {
        on_radius(r1, dn + qb)
    } else {
        on_radius(r1, dn)
    };
    for j in 0..=4 {
        let s = j as f64 / 4.0 * PI / 2.0;
        pts.push((ro - q + q * s.cos(), -dn - q + q * s.sin()));
    }
    let len = (ro - q) - (r1 + qb);
    let n = (len / step).ceil().max(0.0) as usize;
    for j in 1..n {
        pts.push((ro - q - len * j as f64 / n as f64, -dn));
    }
    if qb > 0.05 {
        for j in 0..=4 {
            let s = j as f64 / 4.0 * PI / 2.0;
            pts.push((r1 + qb - qb * s.sin(), -dn - qb + qb * s.cos()));
        }
    } else {
        pts.push((r1, -dn));
    }
    pts
}

/// The Petal's two wings of the entry at `al`: in through the slot, out along the middle ring
/// (`rm`) to one tip, round onto the inner ring (`ri`) and along it past the slot to the other
/// tip, round onto the middle ring, back to the slot and out. `l` is each wing's length along
/// the rings' middle. Returns the angle where it's back on the wall.
#[allow(clippy::too_many_arguments)]
fn wings(
    t: &mut Turn,
    ro: f64,
    rm: f64,
    ri: f64,
    al: f64,
    l: f64,
    dn: f64,
    q: f64,
    cur: f64,
) -> f64 {
    let rt = (rm + ri) / 2.0;
    let rho2 = (rm - ri) / 2.0;
    let qb = q.min((l - dn).max(0.0));
    let nin = neck_pts(ro, rm, dn, t.res.step, q, qb);
    let nout: Vec<(f64, f64)> = nin.iter().rev().map(|&(r, s)| (r, -s)).collect();
    let Some(&(r0, t0)) = nin.first() else {
        return cur;
    };
    t.arc(ro, cur, ang(al, r0, t0));
    for &(r, s) in &nin {
        t.loc(al, r, s);
    }
    let (ba, bb) = (al - l / rt, al + l / rt);
    let a_in = nin.last().map_or(al, |&(r, s)| ang(al, r, s));
    let a_out = nout.first().map_or(al, |&(r, s)| ang(al, r, s));
    t.arc(rm, a_in, ba);
    for j in 0..=8 {
        let s = j as f64 / 8.0 * PI;
        t.loc(ba, rt + rho2 * s.cos(), -rho2 * s.sin());
    }
    t.arc(ri, ba, bb);
    for j in 0..=8 {
        let s = j as f64 / 8.0 * PI;
        t.loc(bb, rt - rho2 * s.cos(), rho2 * s.sin());
    }
    t.arc(rm, bb, a_out);
    for &(r, s) in &nout {
        t.loc(al, r, s);
    }
    nout.last().map_or(cur, |&(r, s)| ang(al, r, s))
}

/// A flat spiral filling a disc whose outermost bead's middle is at `r`, `w` apart: once round
/// at `r`, then in to the middle, at height `z`.
fn disc_inward(r: f64, w: f64, z: f64, h: f64, res: Res) -> Piece {
    let mut p = Piece::default();
    if r < w * 0.3 {
        return p;
    }
    let r0 = (w / 2.0).min(r);
    let turns = ((r - r0) / w).ceil().max(1.0);
    let total = TAU * turns;
    let mut pts: Vec<(f64, f64)> = Vec::new();
    let mut a = 0.0_f64;
    while a < TAU && pts.len() < 400_000 {
        pts.push((r * a.cos(), r * a.sin()));
        a += step_angle(r, res);
    }
    let mut a = 0.0_f64;
    while pts.len() < 400_000 {
        let rr = r - (r - r0) * (a / total).min(1.0);
        pts.push((rr * a.cos(), rr * a.sin()));
        if a >= total {
            break;
        }
        a = (a + step_angle(rr, res).min(PI / 3.0)).min(total);
    }
    for (x, y) in pts {
        p.points.push([x, y, z]);
        p.bead.push([w, h]);
    }
    p
}

fn check(s: &Settings) -> Result<(), String> {
    for (name, v) in [
        ("height", s.height),
        ("diameter", s.diameter),
        ("line", s.line),
        ("layer", s.layer),
        ("step", s.step),
        ("tolerance", s.tolerance),
    ] {
        if !(v.is_finite() && v > 0.0) {
            return Err(format!("`{name}` must be more than 0, got {v}"));
        }
    }
    for (name, v) in [("bottom", s.bottom), ("overlap", s.overlap)] {
        if !(v.is_finite() && v >= 0.0) {
            return Err(format!("`{name}` must be 0 or more, got {v}"));
        }
    }
    if s.overlap > s.line {
        return Err(format!(
            "`overlap` can be at most a line width ({} mm), got {}",
            s.line, s.overlap
        ));
    }
    if s.profile.len() < 2 {
        return Err("the inside needs at least 2 points".into());
    }
    if s.profile
        .iter()
        .any(|h| !(h.u.is_finite() && h.v.is_finite()))
    {
        return Err("the inside's points must be numbers".into());
    }
    if s.diameter < 10.0 * s.line {
        return Err(format!(
            "the diameter ({} mm) needs to be at least 10 line widths",
            s.diameter
        ));
    }
    if (s.height / s.layer).round() > 20_000.0 {
        return Err("too many layers: use a thicker layer".into());
    }
    Ok(())
}

fn too_many(max: usize) -> String {
    format!(
        "the glass needs more than {max} points: a thicker layer or line, or the draft resolution"
    )
}

/// The glass's layers, as pieces of line in print order (none unless `lines`: the numbers and the
/// inside alone are quick), and what came out. Stops with an error as soon as the lines pass
/// `max_points`.
pub fn glass(s: &Settings, lines: bool, max_points: usize) -> Result<(Vec<Piece>, Info), String> {
    check(s)?;
    let (bw, h) = (s.line, s.layer);
    let res = if s.preview {
        Res {
            step: 2.0 * s.step,
            sag: 4.0 * s.tolerance,
        }
    } else {
        Res {
            step: s.step,
            sag: s.tolerance,
        }
    };
    let radius = Radius::new(&s.profile, s.height, 1.0);
    let n = (s.height / h).round().max(1.0) as usize;
    let top = n as f64 * h;
    let ro = s.diameter / 2.0 - bw / 2.0;
    // The Petal's slot: two lines side by side (no gap), its corners rounded half a line.
    let (dn, q) = (bw / 2.0, bw / 2.0);
    // The inside at a height: at least on the axis, and room for the two rings and the wall.
    let max_in = ro - 2.5 * bw;
    let mut info = Info {
        layers: n,
        ..Info::default()
    };
    let inside = |z: f64, info: &mut Info| -> f64 {
        let r = radius.at(z);
        let r = if r.is_finite() { r } else { 0.0 };
        if r > max_in + 1e-9 {
            info.pushed = true;
        }
        r.clamp(0.0, max_in.max(0.0))
    };
    // The drink, and the inside shown.
    let dz = 0.25_f64;
    let mut z = 0.0;
    while z < top {
        let z1 = (z + dz).min(top);
        let (a, b) = (inside(z, &mut info), inside(z1, &mut info));
        if z1 > s.bottom {
            let from = z.max(s.bottom);
            info.volume_ml += PI * ((a + b) / 2.0).powi(2) * (z1 - from) / 1000.0;
        }
        info.inside.push((a, z));
        z = z1;
    }
    let r_top = inside(top, &mut info);
    info.inside.push((r_top, top));

    let mut pieces: Vec<Piece> = Vec::new();
    let mut total = 0usize;
    let mut prev: Option<f64> = None;
    let start = PI / 2.0; // each turn starts on the wall between the entries
    for i in 0..n {
        let base = i as f64 * h; // the nozzle at the turn's start
        let zc = base + h / 2.0;
        let r_in = inside(zc, &mut info);
        if let Some(p) = prev
            && (r_in - p).abs() > info.max_step
        {
            info.max_step = (r_in - p).abs();
            info.max_step_at = zc;
        }
        prev = Some(r_in);
        if !lines {
            continue;
        }
        let ri = r_in + bw / 2.0;
        let rm = ri + bw;
        let rt = (ri + rm) / 2.0;
        let rho2 = (rm - ri) / 2.0;
        // Each wing reaches its sector's edge, less half a line and its turn, plus half the
        // overlap: neighbouring tips run past each other by the overlap.
        let l = (PI * rt / ENTRIES as f64 - (bw - s.overlap) / 2.0 - rho2).max(dn);
        let mut t = Turn {
            xs: Vec::new(),
            ys: Vec::new(),
            a: Vec::new(),
            res,
        };
        let mut cur = start;
        for k in 0..ENTRIES {
            let al = start + (k as f64 + 0.5) * TAU / ENTRIES as f64;
            cur = wings(&mut t, ro, rm, ri, al, l, dn, q, cur);
        }
        t.arc(ro, cur, start + TAU);
        // Heights from the angles: the nozzle rises a layer a turn; the first turn starts on
        // the bed, each move extruded for the gap under it.
        let mut f = Piece::default();
        for j in 0..t.xs.len() {
            let frac = ((t.a[j] - start) / TAU).clamp(0.0, 1.0);
            let nozzle = base + h * frac;
            let layer = if i == 0 { nozzle.max(0.02) } else { h };
            f.points.push([t.xs[j], t.ys[j], nozzle - h]);
            f.bead.push([bw, layer]);
        }
        total += f.points.len();
        pieces.push(f);
        // The glass's bottom: flat at the turn's top, inside the inner ring.
        if base + h <= s.bottom + 1e-9 {
            let d = disc_inward(ri - bw, bw, base, h, res);
            total += d.points.len();
            pieces.push(d);
        }
        if total > max_points {
            return Err(too_many(max_points));
        }
    }
    // Turns that end where the next starts are one line.
    let mut joined: Vec<Piece> = Vec::with_capacity(pieces.len());
    for p in pieces {
        if p.points.is_empty() {
            continue;
        }
        if let Some(last) = joined.last_mut()
            && let (Some(a), Some(b)) = (last.points.last(), p.points.first())
            && (a[0] - b[0]).abs() < 1e-6
            && (a[1] - b[1]).abs() < 1e-6
            && (a[2] - b[2]).abs() < 1e-6
        {
            last.points.extend_from_slice(&p.points[1..]);
            last.bead.extend_from_slice(&p.bead[1..]);
            continue;
        }
        joined.push(p);
    }
    Ok((joined, info))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flute() -> Settings {
        let rows = [
            (0.0, 6.0),
            (0.15, 12.0),
            (0.5, 22.0),
            (0.85, 26.5),
            (1.0, 26.0),
        ];
        Settings {
            profile: rows
                .iter()
                .map(|&(u, v)| Handle { u, v, sharp: false })
                .collect(),
            height: 220.0,
            diameter: 70.0,
            bottom: 1.2,
            overlap: 0.25,
            line: 0.45,
            layer: 0.2,
            step: 4.0,
            tolerance: 0.05,
            preview: false,
        }
    }

    fn r(p: &P3) -> f64 {
        p[0].hypot(p[1])
    }

    #[test]
    fn the_flute_is_one_line_with_its_bottom_spirals_under_the_point_limit() {
        let (pieces, info) = glass(&flute(), true, 1_000_000).unwrap();
        let points: usize = pieces.iter().map(|p| p.points.len()).sum();
        assert!(points < 600_000, "{points} points");
        assert_eq!(info.layers, 1100);
        // The bottom's 6 layers: a turn and a spiral each; then one line to the top.
        assert!(pieces.len() <= 13, "{} pieces", pieces.len());
        assert!(!info.pushed);
        assert!(
            info.volume_ml > 200.0 && info.volume_ml < 450.0,
            "{}",
            info.volume_ml
        );
        for p in &pieces {
            assert_eq!(p.points.len(), p.bead.len());
            assert!(p.points.iter().all(|q| r(q) <= 35.0 - 0.225 + 1e-6));
        }
    }

    #[test]
    fn the_outer_wall_rises_a_layer_a_turn_from_the_bed() {
        let (pieces, _) = glass(&flute(), true, 1_000_000).unwrap();
        let first = &pieces[0];
        // A layer below the nozzle: the first turn's nozzle starts on the bed.
        assert!((first.points[0][2] + 0.2).abs() < 1e-9);
        let long = pieces.iter().max_by_key(|p| p.points.len()).unwrap();
        let wall: Vec<&P3> = long
            .points
            .iter()
            .filter(|p| (r(p) - 34.775).abs() < 1e-6)
            .collect();
        assert!(wall.len() > 10_000);
        for pair in wall.windows(2) {
            let dz = pair[1][2] - pair[0][2];
            assert!(dz > -1e-9 && dz < 0.2 + 1e-9, "{dz}");
        }
    }

    #[test]
    fn the_inner_ring_sits_on_the_inside_all_the_way_round() {
        let s = flute();
        let (pieces, _) = glass(&s, true, 1_000_000).unwrap();
        let z = 150.0;
        let r_in = Radius::new(&s.profile, s.height, 1.0).at(z + 0.1);
        let ri = r_in + 0.225;
        // One turn at that height: the moves along the inner ring, and which 2° of angle they
        // cover.
        let on = |p: &P3| p[2] >= z - 0.2 - 1e-9 && p[2] < z - 1e-9 && (r(p) - ri).abs() < 1e-6;
        let mut seen = [false; 180];
        let mut moves = 0;
        for piece in &pieces {
            for m in piece.points.windows(2) {
                if !(on(&m[0]) && on(&m[1])) {
                    continue;
                }
                moves += 1;
                let (a0, a1) = (m[0][1].atan2(m[0][0]), m[1][1].atan2(m[1][0]));
                let d = (a1 - a0 + PI).rem_euclid(TAU) - PI;
                for k in 0..=20 {
                    let a = (a0 + d * k as f64 / 20.0).rem_euclid(TAU);
                    seen[((a / TAU * 180.0) as usize).min(179)] = true;
                }
            }
        }
        assert!(moves > 20);
        // All of it but where two tips meet (their turns, just off the ring, cover those).
        let holes = seen.iter().filter(|&&b| !b).count();
        assert!(holes <= 4, "{holes} two-degree gaps in the inner ring");
    }

    #[test]
    fn the_tips_run_past_each_other_by_the_overlap() {
        // Two neighbouring tips' turns: their centres sit a line and a half less the overlap
        // apart along the rings' middle, so their beads (a line each side of the centre) cross.
        let s = flute();
        let (ri, bw) = (20.0 + 0.225, 0.45);
        let rt = ri + bw / 2.0;
        let l = PI * rt / 2.0 - (bw - s.overlap) / 2.0 - bw / 2.0;
        let gap_between_centres = PI * rt - 2.0 * l;
        assert!((gap_between_centres - (2.0 * bw - s.overlap)).abs() < 1e-9);
        assert!(gap_between_centres < 2.0 * bw);
    }

    #[test]
    fn the_bottom_is_a_spiral_on_the_bed_inside_the_inner_ring() {
        let s = flute();
        let (pieces, _) = glass(&s, true, 1_000_000).unwrap();
        let disc = &pieces[1];
        let r_in = Radius::new(&s.profile, s.height, 1.0).at(0.1);
        assert!(disc.points.iter().all(|p| r(p) <= r_in - 0.225 + 1e-6));
        assert!(disc.points.iter().any(|p| r(p) < 0.3));
        assert!(disc.points.iter().all(|p| p[2].abs() < 1e-9));
    }

    #[test]
    fn too_wide_an_inside_is_pushed_in_and_bad_input_is_refused() {
        let mut s = flute();
        for h in &mut s.profile {
            h.v = 40.0;
        }
        assert!(glass(&s, false, 1_000_000).unwrap().1.pushed);
        let mut s = flute();
        s.overlap = 1.0;
        assert!(glass(&s, true, 1_000_000).is_err());
        let mut s = flute();
        s.layer = f64::NAN;
        assert!(glass(&s, true, 1_000_000).is_err());
        let mut s = flute();
        s.profile.truncate(1);
        assert!(glass(&s, true, 1_000_000).is_err());
        let e = glass(&flute(), true, 50_000).unwrap_err();
        assert!(e.contains("50000 points"), "{e}");
    }

    #[test]
    fn a_closing_inside_steps_and_says_so() {
        let mut s = flute();
        s.profile = [(0.0, 2.0), (0.02, 25.0), (1.0, 25.0)]
            .iter()
            .map(|&(u, v)| Handle { u, v, sharp: false })
            .collect();
        let (_, info) = glass(&s, false, 1_000_000).unwrap();
        assert!(info.max_step > 0.225, "{}", info.max_step);
        assert!(info.max_step_at < 5.0);
    }
}
