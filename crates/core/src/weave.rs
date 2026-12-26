//! A line drawing printed as one continuous line, a wall one bead wide, its crossings woven
//! (`weave`): a logo drawn in one stroke, a knot, a signature.
//!
//! The nozzle never stops and never travels:
//! - it goes back and forth along the stroke, a layer a pass, climbing to the next layer over
//!   the last `turn` mm before each end and turning back on itself;
//! - each crossing is passed twice a pass, so the two passages share its layer: the first to
//!   arrive dips (`share`: it lays that much of the layer) and the second runs across at full
//!   height and lays the rest on top. Both run unbroken through every crossing; the direction
//!   changes every pass, so which one is underneath does too: the strands interlace layer by
//!   layer, and the last pass decides which ends on top;
//! - every move extrudes what's empty under it: the space between what's been laid (a height map
//!   of the passes so far) and the nozzle, across the bead's width. Thinner over a crossing,
//!   thicker where a climb leaves room, never twice; whatever a pass leaves short, the next one
//!   fills.
//!
//! The passes come out as curves a layer under the nozzle, each starting where the last ended
//! and carrying each move's bead, for `toolpath(…, layered: true)` (docs/logo.md).

use crate::bead::bead_area;
use crate::curve::Curve;
use crate::geom::P3;
use std::collections::HashMap;

/// Which passage ends on top at the crossings: the last pass's second.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Top {
    /// The one drawn later (as the pen draws: its last pass lies on top).
    Later,
    /// The one drawn earlier.
    Earlier,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    pub line: f64,
    pub layer: f64,
    /// The wall's height: a whole number of passes.
    pub height: f64,
    /// How much of a layer the first passage over a crossing lays (the second lays the rest).
    pub share: f64,
    /// How far before each end the line climbs to the next layer (0: two lines).
    pub turn: f64,
    pub top: Top,
}

/// One pass of the line: nozzle positions and each move's bead [width, layer height].
#[derive(Debug, Clone, PartialEq)]
pub struct Pass {
    /// Each a layer under the nozzle (as `toolpath` takes curves: z = 0 prints on the bed).
    pub points: Vec<P3>,
    pub bead: Vec<[f64; 2]>,
}

/// The stroke as printed.
#[derive(Debug, Clone, PartialEq)]
pub struct Weave {
    pub passes: Vec<Pass>,
    /// Places where the stroke crosses (or touches) itself.
    pub crossings: usize,
    /// The tightest bend's radius along the stroke's centre line (mm).
    pub tightest: f64,
    /// The stroke's length (mm).
    pub length: f64,
    /// The thinnest and thickest beads, as a share of a full layer.
    pub thinnest: f64,
    pub thickest: f64,
}

/// Most samples along the stroke.
const MAX_SAMPLES: usize = 20_000;
/// Most cells in the height map.
const MAX_CELLS: usize = 4_000_000;
/// A move's bead stays within these shares of a layer: the turn, going back over its own fresh
/// bead, would otherwise ask for nothing (and, at a set flow, race), a climb for too much.
const MIN_SHARE: f64 = 0.25;
const MAX_SHARE: f64 = 2.0;
/// The least a bead lays for a line's length after a turn.
const AFTER_TURN: f64 = 0.7;

fn check(name: &str, value: f64, min: f64, max: f64, unit: &str) -> Result<(), String> {
    if !value.is_finite() || value < min || value > max {
        return Err(format!(
            "`{name}` must be between {min} and {max}{unit}, got {value}"
        ));
    }
    Ok(())
}

/// Points every `ds` (about) along the curve, flat (x, y), with their distance along it. A closed
/// curve is opened at its first point (and comes back to it).
fn samples(curve: &Curve, ds: f64) -> (Vec<[f64; 2]>, Vec<f64>, f64) {
    let mut pts: Vec<[f64; 2]> = curve.points.iter().map(|p| [p[0], p[1]]).collect();
    if curve.closed
        && let Some(&first) = pts.first()
    {
        pts.push(first);
    }
    let mut along = vec![0.0];
    for w in pts.windows(2) {
        let d = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        along.push(along.last().copied().unwrap_or(0.0) + d);
    }
    let total = along.last().copied().unwrap_or(0.0);
    let n = ((total / ds).ceil() as usize).clamp(1, MAX_SAMPLES);
    let mut out = Vec::with_capacity(n + 1);
    let mut s_out = Vec::with_capacity(n + 1);
    let mut seg = 0;
    for k in 0..=n {
        let s = total * k as f64 / n as f64;
        while seg + 2 < along.len() && along[seg + 1] < s {
            seg += 1;
        }
        let (a, b) = (pts[seg], pts[(seg + 1).min(pts.len() - 1)]);
        let len = along[(seg + 1).min(along.len() - 1)] - along[seg];
        let t = if len > 1e-12 {
            ((s - along[seg]) / len).clamp(0.0, 1.0)
        } else {
            0.0
        };
        out.push([a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]);
        s_out.push(s);
    }
    (out, s_out, total)
}

fn find(parent: &mut [usize], mut x: usize) -> usize {
    while parent[x] != x {
        parent[x] = parent[parent[x]];
        x = parent[x];
    }
    x
}

/// A crossing: the samples of its earlier and of its later passage that come within a line of
/// the other.
type Crossing = ([usize; 2], [usize; 2]);

/// Where the stroke crosses itself: samples within a line of each other but more than two lines
/// apart along the stroke (a bend can't bring its own samples that close: a chord under a line
/// spans at most π/2 lines of arc), on a grid of cells a line wide. Close pairs next to each other
/// (in both samples) are one crossing.
fn crossings(
    p: &[[f64; 2]],
    along: &[f64],
    line: f64,
    closed: bool,
) -> Result<Vec<Crossing>, String> {
    let total = along.last().copied().unwrap_or(0.0);
    let apart = |i: usize, j: usize| {
        let d = along[j] - along[i];
        if closed { d.min(total - d) } else { d }
    };
    let cell = |q: [f64; 2]| ((q[0] / line).floor() as i64, (q[1] / line).floor() as i64);
    let mut grid: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (i, &q) in p.iter().enumerate() {
        grid.entry(cell(q)).or_default().push(i);
    }
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for (i, &q) in p.iter().enumerate() {
        let (cx, cy) = cell(q);
        for dx in -1..=1 {
            for dy in -1..=1 {
                for &j in grid
                    .get(&(cx + dx, cy + dy))
                    .map(Vec::as_slice)
                    .unwrap_or(&[])
                {
                    if j > i
                        && apart(i, j) > 2.0 * line
                        && (p[j][0] - q[0]).hypot(p[j][1] - q[1]) < line
                    {
                        pairs.push((i, j));
                    }
                }
            }
        }
        if pairs.len() > 50 * MAX_SAMPLES {
            return Err("the stroke runs along itself for too long: a thinner line".into());
        }
    }
    let index: HashMap<(usize, usize), usize> =
        pairs.iter().enumerate().map(|(k, &ij)| (ij, k)).collect();
    let mut parent: Vec<usize> = (0..pairs.len()).collect();
    for (k, &(i, j)) in pairs.iter().enumerate() {
        for di in -1i64..=1 {
            for dj in -1i64..=1 {
                let (a, b) = (i as i64 + di, j as i64 + dj);
                if a < 0 || b < 0 {
                    continue;
                }
                if let Some(&m) = index.get(&(a as usize, b as usize)) {
                    let (ra, rb) = (find(&mut parent, k), find(&mut parent, m));
                    if ra != rb {
                        parent[ra] = rb;
                    }
                }
            }
        }
    }
    let mut cluster: HashMap<usize, usize> = HashMap::new();
    let mut out: Vec<Crossing> = Vec::new();
    for (k, &(i, j)) in pairs.iter().enumerate() {
        let root = find(&mut parent, k);
        let c = *cluster.entry(root).or_insert_with(|| {
            out.push(([i, i], [j, j]));
            out.len() - 1
        });
        let x = &mut out[c];
        x.0 = [x.0[0].min(i), x.0[1].max(i)];
        x.1 = [x.1[0].min(j), x.1[1].max(j)];
    }
    Ok(out)
}

/// What's been laid, as a height map of square cells.
struct Laid {
    x0: f64,
    y0: f64,
    cell: f64,
    nx: usize,
    ny: usize,
    top: Vec<f64>,
}

impl Laid {
    /// Fills everything within `half` of the move a → b up to the nozzle (z from `za` to `zb`
    /// along it), and says how much plastic that took (mm³).
    fn fill(&mut self, a: [f64; 2], b: [f64; 2], za: f64, zb: f64, half: f64) -> f64 {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len2 = dx * dx + dy * dy;
        let ix = |x: f64| ((x - self.x0) / self.cell).floor().max(0.0) as usize;
        let iy = |y: f64| ((y - self.y0) / self.cell).floor().max(0.0) as usize;
        let i0 = ix(a[0].min(b[0]) - half);
        let i1 = ix(a[0].max(b[0]) + half).min(self.nx - 1);
        let j0 = iy(a[1].min(b[1]) - half);
        let j1 = iy(a[1].max(b[1]) + half).min(self.ny - 1);
        let mut volume = 0.0;
        for j in j0..=j1 {
            for i in i0..=i1 {
                let c = [
                    self.x0 + (i as f64 + 0.5) * self.cell,
                    self.y0 + (j as f64 + 0.5) * self.cell,
                ];
                let t = if len2 > 0.0 {
                    (((c[0] - a[0]) * dx + (c[1] - a[1]) * dy) / len2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                if (c[0] - a[0] - dx * t).hypot(c[1] - a[1] - dy * t) > half {
                    continue;
                }
                let z = za + (zb - za) * t;
                let k = j * self.nx + i;
                if z > self.top[k] {
                    volume += (z - self.top[k]) * self.cell * self.cell;
                    self.top[k] = z;
                }
            }
        }
        volume
    }
}

/// The bead height whose cross-section is `area` at width `w` (`bead_area` grows with height).
fn height_for(w: f64, area: f64, max: f64) -> f64 {
    let (mut lo, mut hi) = (0.0, max);
    for _ in 0..50 {
        let mid = (lo + hi) / 2.0;
        if bead_area(w, mid) < area {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    (lo + hi) / 2.0
}

pub fn weave(curve: &Curve, s: &Settings, max_points: usize) -> Result<Weave, String> {
    check("line", s.line, 0.05, 20.0, " mm")?;
    check("layer", s.layer, 0.02, 10.0, " mm")?;
    check("height", s.height, s.layer * 0.5, 2000.0, " mm")?;
    check("share", s.share, 0.25, 0.75, "")?;
    check("turn", s.turn, 0.0, 2000.0, " mm")?;
    if curve.points.len() < 2 {
        return Err("the stroke needs at least two points".into());
    }
    let length = curve.length();
    if !length.is_finite() || length < 4.0 * s.line {
        return Err("the stroke is shorter than four lines".into());
    }
    let passes = ((s.height / s.layer).round() as usize).max(1);
    let ds = (s.line / 6.0).max(length / MAX_SAMPLES as f64);
    let (p, along, total) = samples(curve, ds);
    let n = p.len();
    if passes.saturating_mul(n) > max_points {
        return Err(format!(
            "this stroke needs too many points ({}): a wider line, thicker layers or a lower wall",
            passes.saturating_mul(n)
        ));
    }
    let found = crossings(&p, &along, s.line, curve.closed)?;

    // ---- The height map, a little over the stroke's bounds.
    let (mut xa, mut ya, mut xb, mut yb) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for q in &p {
        xa = xa.min(q[0]);
        ya = ya.min(q[1]);
        xb = xb.max(q[0]);
        yb = yb.max(q[1]);
    }
    let margin = s.line;
    let (w, h) = (xb - xa + 2.0 * margin, yb - ya + 2.0 * margin);
    let cell = (s.line / 8.0).max((w * h / MAX_CELLS as f64).sqrt());
    let (nx, ny) = (
        (w / cell).ceil() as usize + 1,
        (h / cell).ceil() as usize + 1,
    );
    let mut laid = Laid {
        x0: xa - margin,
        y0: ya - margin,
        cell,
        nx,
        ny,
        top: vec![0.0; nx * ny],
    };

    // ---- Where each passage dips: where the other passage's bead covers it (its centre within
    // half a line of the other's), easing in over the last eighth of a line, so the dipped part
    // is what the other lays over. Going forward the earlier passage reaches each crossing
    // first, going back the later one.
    let dips = |later: bool| -> Vec<f64> {
        let mut out = vec![0.0f64; n];
        for c in &found {
            let (mine, other) = if later { (c.1, c.0) } else { (c.0, c.1) };
            for k in mine[0]..=mine[1] {
                let d = (other[0]..=other[1])
                    .map(|j| (p[j][0] - p[k][0]).hypot(p[j][1] - p[k][1]))
                    .fold(f64::MAX, f64::min);
                let t = ((s.line / 2.0 - d) / (s.line / 8.0)).clamp(0.0, 1.0);
                out[k] = out[k].max(t * t * (3.0 - 2.0 * t));
            }
        }
        out
    };
    let dip_forward = dips(false);
    let dip_backward = dips(true);

    // ---- The passes. The last one runs forward (from the stroke's start) to put the later
    // passage on top: its first passage over each crossing is the earlier one, which dips.
    let last_forward = s.top == Top::Later;
    let turn = if s.turn > 0.0 { s.turn } else { 2.0 * s.line };
    let turn = turn.min(total / 2.0);
    let full = bead_area(s.line, s.layer);
    let mut out = Vec::with_capacity(passes);
    let (mut thinnest, mut thickest) = (f64::MAX, 0.0f64);
    let mut prev: Option<([f64; 2], f64)> = None;
    for k in 0..passes {
        let forward = ((passes - 1 - k) % 2 == 0) == last_forward;
        let order: Vec<usize> = if forward {
            (0..n).collect()
        } else {
            (0..n).rev().collect()
        };
        let dip = if forward { &dip_forward } else { &dip_backward };
        let z0 = (k + 1) as f64 * s.layer;
        let mut pass = Pass {
            points: Vec::with_capacity(n),
            bead: Vec::with_capacity(n),
        };
        let mut shares: Vec<Option<(f64, f64)>> = Vec::with_capacity(n);
        for &i in &order {
            // The climb to the next layer before this pass's end (none on the last pass).
            let left = if forward { total - along[i] } else { along[i] };
            let climb = if k + 1 < passes && left < turn {
                (1.0 - left / turn) * s.layer
            } else {
                0.0
            };
            let z = z0 + climb - dip[i] * (1.0 - s.share) * s.layer;
            let share = match prev {
                None => {
                    // The very start: the bead's round end behind it.
                    laid.fill(p[i], p[i], z, z, s.line / 2.0);
                    None
                }
                Some((from, zf)) => {
                    let volume = laid.fill(from, p[i], zf, z, s.line / 2.0);
                    let len = (p[i][0] - from[0]).hypot(p[i][1] - from[1]);
                    // A pass's first point is where the last one ended: no move.
                    (len > 1e-9).then_some((volume / len / (s.line * s.layer), len))
                }
            };
            pass.points.push([p[i][0], p[i][1], z - s.layer]);
            shares.push(share);
            prev = Some((p[i], z));
        }
        // The height map's cells make each move's share jitter: averaged over five moves
        // (weighted by length, so the plastic stays the same), then kept within limits. After a
        // turn the line goes back over its own fresh bead, with nothing to fill: for a line's
        // length it lays at least `AFTER_TURN` of a layer, a little extra on the end.
        let reach = 2;
        for m in 0..shares.len() {
            let bead = match shares[m] {
                None => [s.line, s.layer],
                Some(_) => {
                    let (lo, hi) = (m.saturating_sub(reach), (m + reach).min(shares.len() - 1));
                    let (v, l) = shares[lo..=hi]
                        .iter()
                        .flatten()
                        .fold((0.0, 0.0), |(v, l), &(sh, len)| (v + sh * len, l + len));
                    let mut share = (v / l).clamp(MIN_SHARE, MAX_SHARE);
                    if (m as f64) * ds < s.line {
                        // The first line of the print, on the bed: a full bead.
                        share = share.max(if k == 0 { 1.0 } else { AFTER_TURN });
                    }
                    thinnest = thinnest.min(share);
                    thickest = thickest.max(share);
                    let hb = height_for(s.line, share * full, 4.0 * MAX_SHARE * s.layer);
                    [s.line, hb.clamp(0.02, 10.0)]
                }
            };
            pass.bead.push(bead);
        }
        out.push(pass);
    }

    // ---- The tightest bend: the circle through samples about half a line apart.
    let m = ((s.line / 2.0) / ds).ceil().max(1.0) as usize;
    let mut tightest = f64::INFINITY;
    for i in m..n.saturating_sub(m) {
        let (a, b, c) = (p[i - m], p[i], p[i + m]);
        let ab = (b[0] - a[0]).hypot(b[1] - a[1]);
        let bc = (c[0] - b[0]).hypot(c[1] - b[1]);
        let ca = (a[0] - c[0]).hypot(a[1] - c[1]);
        let cross = ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs();
        if cross > 1e-12 {
            tightest = tightest.min(ab * bc * ca / (2.0 * cross));
        }
    }
    Ok(Weave {
        passes: out,
        crossings: found.len(),
        tightest: if tightest.is_finite() { tightest } else { 0.0 },
        length,
        thinnest: if thinnest <= MAX_SHARE { thinnest } else { 1.0 },
        thickest: if thickest > 0.0 { thickest } else { 1.0 },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> Settings {
        Settings {
            line: 6.0,
            layer: 2.0,
            height: 8.0,
            share: 0.5,
            turn: 0.0,
            top: Top::Later,
        }
    }

    /// An X: one straight passage, then back round and across it at right angles.
    fn cross() -> Curve {
        Curve::new(
            vec![
                [-60.0, 0.0, 0.0],
                [60.0, 0.0, 0.0],
                [60.0, 60.0, 0.0],
                [0.0, 60.0, 0.0],
                [0.0, -60.0, 0.0],
            ],
            false,
        )
    }

    /// The nozzle's height and the bead's share of a full layer at the sample of `pass` nearest
    /// `at` on the passage running along `dir` (0: x, 1: y).
    fn at(w: &Weave, pass: usize, at: [f64; 2], dir: usize) -> (f64, f64) {
        let ps = &w.passes[pass];
        let along_dir = |k: usize| {
            let (q, r) = if k + 1 < ps.points.len() {
                (ps.points[k], ps.points[k + 1])
            } else {
                (ps.points[k - 1], ps.points[k])
            };
            (r[dir] - q[dir]).abs() > (r[1 - dir] - q[1 - dir]).abs()
        };
        let k = (0..ps.points.len())
            .filter(|&k| along_dir(k))
            .min_by(|&a, &b| {
                let d = |k: usize| (ps.points[k][0] - at[0]).hypot(ps.points[k][1] - at[1]);
                d(a).total_cmp(&d(b))
            })
            .unwrap();
        let b = ps.bead[k];
        (
            ps.points[k][2] + 2.0,
            bead_area(b[0], b[1]) / bead_area(6.0, 2.0),
        )
    }

    #[test]
    fn one_line_back_and_forth_each_pass_starting_where_the_last_ended() {
        let w = weave(&cross(), &settings(), 1_000_000).unwrap();
        assert_eq!(w.passes.len(), 4);
        assert_eq!(w.crossings, 1);
        for pair in w.passes.windows(2) {
            assert_eq!(*pair[0].points.last().unwrap(), pair[1].points[0]);
        }
        // The first pass starts on the bed (a layer under the nozzle) at the stroke's end (four
        // passes, the last forward), and climbs a layer before its turn.
        assert_eq!(w.passes[0].points[0], [0.0, -60.0, 0.0]);
        assert!((w.passes[0].points.last().unwrap()[2] - 2.0).abs() < 1e-9);
        // The last runs forward from the stroke's start, and nothing climbs after it.
        let last = &w.passes[3];
        assert_eq!(last.points[0], [-60.0, 0.0, 6.0]);
        assert!(last.points.iter().all(|q| q[2] <= 6.0 + 1e-9));
    }

    #[test]
    fn the_crossing_is_shared_and_the_roles_swap_every_pass() {
        let w = weave(&cross(), &settings(), 1_000_000).unwrap();
        // The last pass (forward): the earlier passage (along x) dips half a layer and lays half,
        // the later one (along y) runs across at full height and lays the other half.
        let (z_under, share_under) = at(&w, 3, [0.0, 0.0], 0);
        let (z_over, share_over) = at(&w, 3, [0.0, 0.0], 1);
        assert!((z_under - 7.0).abs() < 1e-6, "{z_under}");
        assert!((z_over - 8.0).abs() < 1e-6, "{z_over}");
        // Between them, about a layer (the under passage's bead also covers the corners of the
        // over passage's strip at full height, so the over passage has only the middle to fill).
        assert!(
            share_under > 0.3 && share_over < 0.6,
            "{share_under} {share_over}"
        );
        assert!(
            (share_under + share_over - 1.0).abs() < 0.3,
            "{share_under} {share_over}"
        );
        // The pass before runs backward: the later passage arrives first and dips.
        let (z_y, _) = at(&w, 2, [0.0, 0.0], 1);
        let (z_x, _) = at(&w, 2, [0.0, 0.0], 0);
        assert!(
            (z_y - 5.0).abs() < 1e-6 && (z_x - 6.0).abs() < 1e-6,
            "{z_y} {z_x}"
        );
        // Away from the crossing and the ends: full beads.
        let (_, plain) = at(&w, 3, [-30.0, 0.0], 0);
        assert!((plain - 1.0).abs() < 0.05, "{plain}");
    }

    #[test]
    fn the_wall_gets_its_plastic_once() {
        // Every move fills to the nozzle: the plastic laid is about the wall's volume, the
        // crossing counted once (the cells, the turns' limits and the round ends aside).
        let w = weave(&cross(), &settings(), 1_000_000).unwrap();
        let mut laid = 0.0;
        let mut prev: Option<P3> = None;
        for ps in &w.passes {
            for (q, b) in ps.points.iter().zip(&ps.bead) {
                if let Some(f) = prev {
                    laid += (q[0] - f[0]).hypot(q[1] - f[1]) * bead_area(b[0], b[1]);
                }
                prev = Some(*q);
            }
        }
        // A 6 mm sausage along 360 mm, the crossing's square once, 8 mm tall, in bead
        // cross-sections (rounded sides) rather than boxes.
        let round = bead_area(6.0, 2.0) / (6.0 * 2.0);
        let expected = (360.0 * 6.0 - 36.0) * 8.0 * round;
        assert!((laid / expected - 1.0).abs() < 0.08, "{laid} vs {expected}");
    }

    #[test]
    fn earlier_on_top_and_bad_input_is_an_error() {
        let earlier = Settings {
            top: Top::Earlier,
            ..settings()
        };
        let w = weave(&cross(), &earlier, 1_000_000).unwrap();
        let (z_x, _) = at(&w, 3, [0.0, 0.0], 0);
        assert!((z_x - 8.0).abs() < 1e-6, "{z_x}");
        // A ring: no crossings, its tightest bend its radius.
        let ring = Curve::new(
            (0..360)
                .map(|k| {
                    let a = k as f64 / 360.0 * std::f64::consts::TAU;
                    [40.0 * a.cos(), 40.0 * a.sin(), 0.0]
                })
                .collect(),
            true,
        );
        let r = weave(&ring, &settings(), 1_000_000).unwrap();
        assert_eq!(r.crossings, 0);
        assert!((r.tightest - 40.0).abs() < 1.0, "{}", r.tightest);
        // A hairpin, its legs a little over a line apart: a tight bend, no crossing.
        let mut pin = vec![[0.0, 0.0, 0.0], [50.0, 0.0, 0.0]];
        for k in 1..16 {
            let a = k as f64 / 16.0 * std::f64::consts::PI;
            pin.push([50.0 + 3.5 * a.sin(), 3.5 - 3.5 * a.cos(), 0.0]);
        }
        pin.extend([[50.0, 7.0, 0.0], [0.0, 7.0, 0.0]]);
        let w = weave(&Curve::new(pin, false), &settings(), 1_000_000).unwrap();
        assert_eq!(w.crossings, 0);
        let bad = Settings {
            share: 0.9,
            ..settings()
        };
        assert!(weave(&ring, &bad, 1_000_000).is_err());
        let short = Curve::new(vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]], false);
        assert!(weave(&short, &settings(), 1_000_000).is_err());
        assert!(weave(&ring, &settings(), 10).is_err());
    }
}
