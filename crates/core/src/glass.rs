//! A double wall in one line: a straight cylinder outside, and inside it a second wall of
//! revolution (a glass's bowl and stem) held to the cylinder by ribs, printed as one continuous
//! line a layer, the way the Petal prints its shade and wings (see docs/glass.md).
//!
//! Each layer: the outer wall, followed round as the layer rises (every point's height from its
//! angle, so the outside is a vase spiral with no seam); at each of `ribs` places the line turns
//! in along one side of a rib, runs out along the inner band one way to the sector's edge, back
//! the whole sector on the band's inner ring, and out along the band to the rib's other side,
//! back to the wall. The band is two rings (the glass's wall, two lines thick) or, where it has
//! to grow (under the rim, where the pockets between the walls close at the max overhang), an
//! even number of rings that serpentine across their sector, each as wide as their share of the
//! band. A wing prints flat at its rib's height, so each is exactly a layer above the one below;
//! neighbouring wings meet at the sector's edge a fraction of a layer apart.
//!
//! What the line can't do on its own is filled with flat spirals, joined by a travel: the foot
//! (the first layers, a disc from the centre out to the outer wall, ending where the line
//! starts), the bowl's floor and, if solid, the stem (a disc inside the band, printed inward
//! after the line, so the small middle has the whole layer to cool before the next).

use crate::geom::P3;
use crate::pendant::{Handle, Radius};
use std::f64::consts::{PI, TAU};

/// The glass's settings.
#[derive(Clone, Debug)]
pub struct Settings {
    /// The inner surface's radius (the liquid's, and the stem's outside) against height 0..1.
    pub profile: Vec<Handle>,
    /// Height of the whole block (the top: the nearest whole layer).
    pub height: f64,
    /// The cylinder's outside diameter.
    pub diameter: f64,
    /// Where the bowl starts (mm): below it is the stem, above its floor the cavity.
    pub bowl: f64,
    /// The bowl's floor (mm), above `bowl`.
    pub floor: f64,
    /// The solid foot (mm).
    pub foot: f64,
    /// Solid under the rim (mm): the pockets close over the max overhang below it.
    pub rim: f64,
    pub ribs: usize,
    /// The first rib's angle (degrees from +X).
    pub rotation: f64,
    /// The stem filled where it's thin (at most a quarter of the cylinder's radius), else a tube.
    pub solid_stem: bool,
    /// The steepest the pockets close (degrees from vertical).
    pub max_overhang: f64,
    pub line: f64,
    pub layer: f64,
    /// The longest step along an arc (mm).
    pub step: f64,
    /// How far a chord may stray from its arc (mm): small arcs get shorter steps than `step`.
    /// While a handle moves (`preview`) four times as far, and twice the step.
    pub tolerance: f64,
    /// Coarser arcs, for the view while a handle moves.
    pub preview: bool,
}

/// What came out, for the template's checks.
#[derive(Clone, Debug, Default)]
pub struct Info {
    pub layers: usize,
    /// The inner surface's steepest lean, from vertical (degrees), above the foot.
    pub max_lean: f64,
    /// Where it leans most (mm).
    pub max_lean_at: f64,
    /// The inner surface came closer to the outside than a band and the wall allow: pushed in.
    pub pushed: bool,
    /// The thinnest from the cavity to the outside (mm), in the bowl.
    pub thinnest: f64,
    /// The cavity's volume to the brim (ml).
    pub volume_ml: f64,
    /// Where the layers become solid under the rim (mm).
    pub solid_from: f64,
    /// The widest pocket between the band and the wall (mm).
    pub widest_pocket: f64,
    /// The narrowest a sector gets on the inner ring (mm of arc): under two lines its wings
    /// crowd.
    pub tightest_sector: f64,
    /// The block's outline for show, (radius, height) from the axis round to the cavity's floor.
    pub outline: Vec<(f64, f64)>,
}

/// One piece of line: its points (a layer below the nozzle) and each move's bead [width, layer].
#[derive(Clone, Debug, Default)]
pub struct Piece {
    pub points: Vec<P3>,
    pub bead: Vec<[f64; 2]>,
}

impl Piece {
    fn push(&mut self, x: f64, y: f64, z: f64, w: f64, h: f64) {
        if let Some(l) = self.points.last()
            && (l[0] - x).abs() < 1e-9
            && (l[1] - y).abs() < 1e-9
            && (l[2] - z).abs() < 1e-9
        {
            return;
        }
        self.points.push([x, y, z]);
        self.bead.push([w, h]);
    }
}

fn check(s: &Settings) -> Result<(), String> {
    let pos = |name: &str, v: f64| -> Result<(), String> {
        if v.is_finite() && v > 0.0 {
            Ok(())
        } else {
            Err(format!("`{name}` must be more than 0, got {v}"))
        }
    };
    pos("height", s.height)?;
    pos("diameter", s.diameter)?;
    pos("line", s.line)?;
    pos("layer", s.layer)?;
    pos("step", s.step)?;
    pos("tolerance", s.tolerance)?;
    for (name, v) in [
        ("bowl", s.bowl),
        ("floor", s.floor),
        ("foot", s.foot),
        ("rim", s.rim),
    ] {
        if !(v.is_finite() && v >= 0.0) {
            return Err(format!("`{name}` must be 0 or more, got {v}"));
        }
    }
    if !(s.max_overhang.is_finite() && (1.0..=85.0).contains(&s.max_overhang)) {
        return Err(format!(
            "`max_overhang` must be within 1..85°, got {}",
            s.max_overhang
        ));
    }
    if !(1..=12).contains(&s.ribs) {
        return Err(format!("`ribs` must be 1 to 12, got {}", s.ribs));
    }
    if s.profile.len() < 2 {
        return Err("the profile needs at least 2 points".into());
    }
    if s.profile
        .iter()
        .any(|h| !(h.u.is_finite() && h.v.is_finite()))
    {
        return Err("the profile's points must be numbers".into());
    }
    if s.diameter < 6.0 * s.line {
        return Err(format!(
            "the diameter ({} mm) needs to be at least 6 line widths",
            s.diameter
        ));
    }
    let layers = (s.height / s.layer).round();
    if layers > 20_000.0 {
        return Err("too many layers: use a thicker layer".into());
    }
    Ok(())
}

fn too_many(max: usize) -> String {
    format!(
        "the glass needs more than {max} points: a thicker layer or line, a coarser resolution, or a narrower stem"
    )
}

/// How finely arcs are stepped.
#[derive(Clone, Copy)]
struct Res {
    step: f64,
    sag: f64,
}

/// Points along a circle of radius `r` from angle `a0` to `a1` (radians, either way), at most
/// `step` apart and straying at most the tolerance from the circle, the first left out.
fn arc(r: f64, a0: f64, a1: f64, res: Res) -> Vec<(f64, f64)> {
    let (step, sag) = (res.step, res.sag);
    let by_sag = if r > sag {
        2.0 * (1.0 - sag / r).acos()
    } else {
        PI
    };
    let by_step = step / r.max(1e-9);
    let da = by_sag.min(by_step);
    let n = ((a1 - a0).abs() / da).ceil().clamp(1.0, 4000.0) as usize;
    (1..=n)
        .map(|i| {
            let a = a0 + (a1 - a0) * i as f64 / n as f64;
            (r * a.cos(), r * a.sin())
        })
        .collect()
}

/// A half circle of diameter `s` turning from radius `from` to `to` at angle `a`, bulging
/// towards growing angle (`dir` 1) or shrinking (`dir` -1). The first point left out.
fn hairpin(from: f64, to: f64, a: f64, dir: f64) -> Vec<(f64, f64)> {
    let rm = (from + to) / 2.0;
    let half = (from - to).abs() / 2.0;
    let e = if from > to { 1.0 } else { -1.0 };
    let (u, t) = ([a.cos(), a.sin()], [-a.sin(), a.cos()]);
    let c = [rm * u[0], rm * u[1]];
    (1..=4)
        .map(|i| {
            let th = PI * i as f64 / 4.0;
            let (k1, k2) = (e * th.cos() * half, dir * th.sin() * half);
            (c[0] + k1 * u[0] + k2 * t[0], c[1] + k1 * u[1] + k2 * t[1])
        })
        .collect()
}

/// A point on the side line of the rib at angle `a`, offset `side` × half a line (side -1: the
/// clockwise side), where it crosses the circle of radius `rho`.
fn rib_point(a: f64, side: f64, half: f64, rho: f64) -> (f64, f64) {
    let d = (rho * rho - half * half).max(0.0).sqrt();
    let (u, n) = ([a.cos(), a.sin()], [-a.sin(), a.cos()]);
    (d * u[0] + side * half * n[0], d * u[1] + side * half * n[1])
}

/// A flat spiral filling a disc of radius `r` (the outermost bead's middle), `w` apart, at
/// height `z`: outward from the centre ending at angle `end` (or, `inward`, from there to the
/// centre).
fn disc(r: f64, w: f64, z: f64, end: f64, inward: bool, res: Res) -> Piece {
    let (step, sag) = (res.step, res.sag);
    let mut p = Piece::default();
    if r < w * 0.3 {
        return p;
    }
    // From half a line out (the bead covers the middle), a line further each turn, stepping
    // round as the arcs do (by the chord's sag, at most `step`).
    let r0 = (w / 2.0).min(r);
    let turns = ((r - r0) / w).ceil().max(1.0);
    let total = TAU * turns;
    let mut pts: Vec<(f64, f64)> = Vec::new();
    let mut a = 0.0_f64;
    while pts.len() < 400_000 {
        let rr = r0 + (r - r0) * (a / total).min(1.0);
        let th = end - total + a;
        pts.push((rr * th.cos(), rr * th.sin()));
        if a >= total {
            break;
        }
        let by_sag = if rr > sag {
            2.0 * (1.0 - sag / rr).acos()
        } else {
            PI
        };
        a = (a + by_sag.min(step / rr.max(1e-9)).min(PI / 3.0)).min(total);
    }
    // The last turn, at the full radius, closes the edge.
    pts.extend(arc(r, end, end + TAU, res));
    if inward {
        pts.reverse();
    }
    for (x, y) in pts {
        p.push(x, y, z, w, 0.0);
    }
    p
}

/// The layers of one glass, as pieces of line in print order (none unless `lines`: the numbers
/// and the outline alone are quick), and what came out. Stops with an error as soon as the lines
/// pass `max_points`.
pub fn glass(s: &Settings, lines: bool, max_points: usize) -> Result<(Vec<Piece>, Info), String> {
    check(s)?;
    let (w, h) = (s.line, s.layer);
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
    let ro = s.diameter / 2.0 - w / 2.0; // the outer wall's bead middle
    let wall_in = ro - w / 2.0; // the outer wall's inside
    let tan_oh = s.max_overhang.to_radians().tan();
    let ribs = s.ribs;
    let rot = s.rotation.to_radians();
    let sector = TAU / ribs as f64;
    let d_o = (w / 2.0 / ro).asin();
    let start = rot + d_o; // the layer starts on the wall just past rib 0
    let cavity_from = s.bowl + s.floor;
    let mut info = Info {
        layers: n,
        thinnest: f64::INFINITY,
        solid_from: top,
        tightest_sector: f64::INFINITY,
        ..Info::default()
    };
    // The inner surface at a height: never closer to the axis than a line, never so close to the
    // wall that the band (a line at least) and the wall don't fit.
    let inner = |z: f64, info: &mut Info| -> f64 {
        let r = radius.at(z);
        let r = if r.is_finite() { r } else { 0.0 };
        let max = wall_in - w;
        if r > max + 1e-9 {
            info.pushed = true;
        }
        r.clamp(w, max.max(w))
    };

    // The cavity: volume to the brim, the thinnest wall, the outline shown.
    let dz = 0.25_f64;
    let mut z = cavity_from;
    let mut outline = vec![(0.0, 0.0), (s.diameter / 2.0, 0.0), (s.diameter / 2.0, top)];
    let mut cav: Vec<(f64, f64)> = Vec::new();
    while z < top {
        let (a, b) = (inner(z, &mut info), inner((z + dz).min(top), &mut info));
        info.volume_ml += PI * ((a + b) / 2.0).powi(2) * ((z + dz).min(top) - z) / 1000.0;
        info.thinnest = info.thinnest.min(s.diameter / 2.0 - a);
        cav.push((a, z));
        z += dz;
    }
    if cavity_from < top {
        cav.push((inner(top, &mut info), top));
        cav.reverse();
        outline.extend(cav);
        outline.push((0.0, cavity_from.min(top)));
    } else {
        outline.push((0.0, top));
        info.thinnest = 0.0;
    }
    info.outline = outline;

    let mut pieces: Vec<Piece> = Vec::new();
    let mut total = 0usize;
    let mut prev_r: Option<f64> = None;
    for i in 0..n {
        let z = i as f64 * h;
        let zc = z + h / 2.0;
        // ---- The foot: a solid disc, from the middle out.
        if zc < s.foot {
            let d = disc(ro, w, z, start, false, res);
            total += d.points.len();
            pieces.push(d);
            if total > max_points {
                return Err(too_many(max_points));
            }
            continue;
        }
        let rin = inner(zc, &mut info);
        if let Some(p) = prev_r {
            let lean = ((rin - p).abs() / h).atan().to_degrees();
            if lean > info.max_lean {
                info.max_lean = lean;
                info.max_lean_at = zc;
            }
        }
        prev_r = Some(rin);
        // ---- The band: two rings, more where the pockets close under the rim.
        let room = wall_in - rin;
        let closing = s.height - s.rim - zc;
        let edge = if closing <= 0.0 {
            wall_in
        } else {
            wall_in - closing * tan_oh
        };
        let t = (edge - rin).max(2.0 * w).min(room).max(w);
        if t >= room - 1e-9 {
            info.solid_from = info.solid_from.min(z);
        }
        info.widest_pocket = info.widest_pocket.max(room - t);
        let k = (2.0 * (t / (2.0 * w)).ceil()).max(2.0) as usize;
        let sw = t / k as f64;
        info.tightest_sector = info.tightest_sector.min((rin + sw / 2.0) * sector);
        if !lines {
            continue;
        }
        let rings: Vec<f64> = (0..k).map(|j| rin + t - sw / 2.0 - j as f64 * sw).collect();

        // ---- The disc inside the band: the bowl's floor, and the stem if it's solid and thin (at
        // most a quarter of the cylinder's radius: a wider one is a tube, as the bowl is).
        let in_floor = zc < cavity_from && (zc >= s.bowl || (s.solid_stem && rin <= ro / 4.0));
        let disc_r = rin - w / 2.0;
        let fill = in_floor && disc_r >= w * 0.3;
        // Flat at the layer's start (the wings rise from it by up to a layer round the turn).
        let disc_z = z;

        // ---- The frame: the wall round, a wing at each rib.
        let mut f = Piece::default();
        let z_at = |a: f64| z + h * (a - start) / TAU;
        let first = (ro * start.cos(), ro * start.sin());
        f.push(first.0, first.1, z, w, h);
        for kk in 1..=ribs {
            let ak = rot + kk as f64 * sector; // rib kk (the last one is rib 0, a turn on)
            let entry = ak - d_o;
            let from = if kk == 1 { start } else { ak - sector + d_o };
            for (x, y) in arc(ro, from, entry, res) {
                let a = y.atan2(x);
                let a = a + TAU * ((from - a) / TAU).round();
                let a = a.clamp(from.min(entry), from.max(entry));
                f.push(x, y, z_at(a), w, h);
            }
            let zw = z_at(ak).min(z + h);
            let half = w / 2.0;
            let r0 = rings[0];
            // In along the rib's clockwise side.
            let (x, y) = rib_point(ak, -1.0, half, r0);
            f.push(x, y, zw, w, h);
            let a_r0 = ak - (half / r0).min(0.99).asin();
            let a_left = |j: usize| -> f64 {
                let rm = if j + 1 < k {
                    (rings[j] + rings[j + 1]) / 2.0
                } else {
                    rings[j]
                };
                ak - sector / 2.0 + (sw / 2.0) / rm
            };
            let a_right = |j: usize| -> f64 {
                let rm = if j + 1 < k {
                    (rings[j] + rings[j + 1]) / 2.0
                } else {
                    rings[j]
                };
                ak + sector / 2.0 - (sw / 2.0) / rm
            };
            let near = |j: usize, side: f64| -> f64 {
                let rm = (rings[j] + rings[j + 1]) / 2.0;
                ak + side * (sw / 2.0) / rm
            };
            let put = |f: &mut Piece, pts: Vec<(f64, f64)>, bw: f64| {
                for (x, y) in pts {
                    f.push(x, y, zw, bw, h);
                }
            };
            // Left half: ring 0 clockwise to the tip, then the inner rings back and forth.
            let mut a_cur = a_r0;
            let lt0 = a_left(0).min(a_cur);
            put(&mut f, arc(rings[0], a_cur, lt0, res), sw);
            put(&mut f, hairpin(rings[0], rings[1], lt0, -1.0), sw);
            a_cur = lt0;
            let mut j = 1;
            while j + 1 < k {
                // ring j counter-clockwise to near the rib, over to j + 1, back to the tip.
                let m = near(j, -1.0).max(a_cur);
                put(&mut f, arc(rings[j], a_cur, m, res), sw);
                put(&mut f, hairpin(rings[j], rings[j + 1], m, 1.0), sw);
                let lt = a_left(j + 1).min(m);
                put(&mut f, arc(rings[j + 1], m, lt, res), sw);
                put(&mut f, hairpin(rings[j + 1], rings[j + 2], lt, -1.0), sw);
                a_cur = lt;
                j += 2;
            }
            // The innermost ring across the whole sector.
            let rt = a_right(k - 1).max(a_cur);
            put(&mut f, arc(rings[k - 1], a_cur, rt, res), sw);
            // Right half, back out: the mirror of the left.
            let mut j = k - 1;
            a_cur = rt;
            while j >= 3 {
                put(&mut f, hairpin(rings[j], rings[j - 1], a_cur, 1.0), sw);
                let m = near(j - 2, 1.0).min(a_cur);
                put(&mut f, arc(rings[j - 1], a_cur, m, res), sw);
                put(&mut f, hairpin(rings[j - 1], rings[j - 2], m, -1.0), sw);
                let rtn = a_right(j - 2).max(m);
                put(&mut f, arc(rings[j - 2], m, rtn, res), sw);
                a_cur = rtn;
                j -= 2;
            }
            put(&mut f, hairpin(rings[1], rings[0], a_cur, 1.0), sw);
            let a_out = ak + (half / r0).min(0.99).asin();
            put(&mut f, arc(rings[0], a_cur, a_out.min(a_cur), res), sw);
            // Out along the rib's counter-clockwise side, to the wall.
            let (x, y) = rib_point(ak, 1.0, half, r0);
            f.push(x, y, zw, w, h);
            let exit = ak + d_o;
            f.push(
                ro * exit.cos(),
                ro * exit.sin(),
                z_at(exit).min(z + h),
                w,
                h,
            );
        }
        total += f.points.len();
        pieces.push(f);
        if fill {
            let d = disc(disc_r, w, disc_z, rot, true, res);
            total += d.points.len();
            pieces.push(d);
        }
        if total > max_points {
            return Err(too_many(max_points));
        }
    }
    // Frames that end where the next starts are one line.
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
    if !info.thinnest.is_finite() {
        info.thinnest = 0.0;
    }
    if !info.tightest_sector.is_finite() {
        info.tightest_sector = 0.0;
    }
    Ok((joined, info))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flute() -> Settings {
        let rows = [
            (0.0, 3.5),
            (0.44, 3.5),
            (0.5, 9.0),
            (0.6, 17.0),
            (0.75, 24.0),
            (0.9, 26.5),
            (1.0, 26.0),
        ];
        Settings {
            profile: rows
                .iter()
                .map(|&(u, v)| Handle { u, v, sharp: false })
                .collect(),
            height: 220.0,
            diameter: 70.0,
            bowl: 100.0,
            floor: 1.2,
            foot: 1.2,
            rim: 2.0,
            ribs: 4,
            rotation: 0.0,
            solid_stem: true,
            max_overhang: 45.0,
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
    fn the_flute_prints_in_few_pieces_under_the_point_limit() {
        let (pieces, info) = glass(&flute(), true, 1_000_000).unwrap();
        let points: usize = pieces.iter().map(|p| p.points.len()).sum();
        assert!(points < 1_000_000, "{points} points");
        assert_eq!(info.layers, 1100);
        // The foot, then the stem's frames and discs: two travels a layer at most.
        assert!(pieces.len() < 3 * 1100, "{} pieces", pieces.len());
        assert!(
            (info.volume_ml - 200.0).abs() < 80.0,
            "{} ml",
            info.volume_ml
        );
        assert!(!info.pushed);
        for p in &pieces {
            assert_eq!(p.points.len(), p.bead.len());
            assert!(p.points.iter().all(|q| r(q) <= 35.0 - 0.45 / 2.0 + 1e-6));
        }
    }

    #[test]
    fn every_frame_layer_rises_one_layer_a_turn_and_keeps_the_wall_round() {
        let s = flute();
        let (pieces, _) = glass(&s, true, 1_000_000).unwrap();
        let ro = 35.0 - 0.225;
        // Above the stem's discs (the bowl), frames are joined into one long line.
        let long = pieces.iter().max_by_key(|p| p.points.len()).unwrap();
        let wall: Vec<&P3> = long
            .points
            .iter()
            .filter(|p| (r(p) - ro).abs() < 1e-6)
            .collect();
        assert!(wall.len() > 1000);
        // Along the outer wall the height never falls and never jumps more than a layer.
        for pair in wall.windows(2) {
            let dz = pair[1][2] - pair[0][2];
            assert!(dz > -1e-9 && dz < 0.2 + 1e-9, "{dz}");
        }
    }

    #[test]
    fn the_band_is_two_lines_and_closes_solid_under_the_rim() {
        let s = flute();
        let (pieces, info) = glass(&s, true, 1_000_000).unwrap();
        assert!(
            info.solid_from > 200.0 && info.solid_from <= 218.0 + 1e-9,
            "{}",
            info.solid_from
        );
        // Mid-bowl (z 180): the rings are the inner surface + half a line and one line further.
        let rin = Radius::new(&s.profile, s.height, 1.0).at(180.1);
        let at: Vec<f64> = pieces
            .iter()
            .flat_map(|p| p.points.iter())
            .filter(|p| p[2] >= 180.0 && p[2] < 180.2 - 1e-9)
            .map(r)
            .collect();
        let near = |x: f64| at.iter().any(|&q| (q - x).abs() < 0.01);
        assert!(near(rin + 0.225), "inner ring");
        assert!(near(rin + 0.675), "middle ring");
    }

    #[test]
    fn the_foot_is_a_disc_to_the_wall() {
        let (pieces, _) = glass(&flute(), true, 1_000_000).unwrap();
        let foot = &pieces[0];
        assert!(foot.points.iter().any(|p| r(p) < 0.3));
        assert!(foot.points.iter().any(|p| (r(p) - 34.775).abs() < 1e-6));
        assert!(foot.points.iter().all(|p| p[2] < 1.2));
    }

    #[test]
    fn a_cavity_too_wide_is_pushed_in_and_bad_input_is_refused() {
        let mut s = flute();
        for h in &mut s.profile {
            h.v = 40.0;
        }
        let (_, info) = glass(&s, false, 1_000_000).unwrap();
        assert!(info.pushed);
        let mut s = flute();
        s.ribs = 0;
        assert!(glass(&s, true, 1_000_000).is_err());
        let mut s = flute();
        s.layer = f64::NAN;
        assert!(glass(&s, true, 1_000_000).is_err());
        let mut s = flute();
        s.profile.truncate(1);
        assert!(glass(&s, true, 1_000_000).is_err());
    }

    #[test]
    fn a_stem_as_wide_as_the_cylinder_stops_at_the_point_limit_quickly() {
        let mut s = flute();
        s.profile[0].v = 100.0;
        let started = std::time::Instant::now();
        let e = glass(&s, true, 200_000).unwrap_err();
        assert!(e.contains("200000 points"), "{e}");
        assert!(started.elapsed().as_secs_f64() < 5.0);
        // The numbers alone are quick and fine.
        assert!(glass(&s, false, 200_000).unwrap().1.pushed);
    }

    #[test]
    fn four_rings_and_more_when_the_band_grows() {
        let mut s = flute();
        s.rim = 30.0;
        let (pieces, _) = glass(&s, true, 1_000_000).unwrap();
        // Near the rim the band is wider: rings narrower than a line, none wider.
        let widths: Vec<f64> = pieces
            .iter()
            .flat_map(|p| p.points.iter().zip(&p.bead))
            .filter(|(p, _)| p[2] > 200.0)
            .map(|(_, b)| b[0])
            .collect();
        assert!(widths.iter().all(|&b| b <= 0.45 + 1e-9));
        assert!(widths.iter().any(|&b| b < 0.449));
    }
}
