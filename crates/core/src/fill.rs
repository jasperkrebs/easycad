//! Filling a flat outline with its own offset lines: rings one line apart from the edge inward,
//! joined into as few continuous lines as the outline allows (the folding sheets' fill,
//! `docs/folding-sheets.md`).
//!
//! Unlike `rings` and `link_rings`, which work on one ring shape shrinking to its middle, this
//! takes any outline, with holes: strips close up and disappear, an outline falls into several,
//! and rings round a hole run into those from the edge. Rings that follow one another make one
//! line; where they part, the line that goes on takes the longest, and hooks on the others: it
//! steps over to each beside it, goes round it and comes back. So a sheet in one piece is one
//! line, without a travel.

use crate::across::{self, Comb};
use crate::around;
use crate::curve::Curve;
use crate::geom::{P2, P3};
use crate::region;

/// The most rings from the edge inward.
const MAX_RINGS: usize = 2000;

/// How the rings of one line are joined.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Join {
    /// Each ring is cut open at the seam and runs the other way from the ring before, the steps
    /// between them along the cut's sides.
    Zipper,
    /// Each ring stops short of a full turn and steps across to the next.
    Staircase,
    /// Every ring closed, on its own.
    Closed,
}

impl Join {
    pub fn parse(name: &str) -> Result<Join, String> {
        match name {
            "zipper" => Ok(Join::Zipper),
            "staircase" => Ok(Join::Staircase),
            "closed" => Ok(Join::Closed),
            other => Err(format!(
                "`style` must be \"zipper\", \"staircase\" or \"closed\", got \"{other}\""
            )),
        }
    }
}

/// What the lines do at a hole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Holes {
    /// They part round a small round one and carry on ([`around`]); others get rings.
    Around,
    /// Rings of its own round every hole.
    Rings,
}

impl Holes {
    pub fn parse(name: &str) -> Result<Holes, String> {
        match name {
            "around" => Ok(Holes::Around),
            "rings" => Ok(Holes::Rings),
            other => Err(format!(
                "`holes` must be \"around\" or \"rings\", got \"{other}\""
            )),
        }
    }
}

/// What [`fill`] needs to know.
#[derive(Debug, Clone)]
pub struct Fill {
    /// The line width: the first ring is half of it in from the edge, each next one a whole.
    pub line: f64,
    pub join: Join,
    /// The opening at the seam, between the middles of the lines on its sides.
    pub gap: f64,
    /// Which way the seam is from the middle (degrees, 0 is +X).
    pub seam: f64,
    /// From the middle out (else from the edge in).
    pub outward: bool,
    /// At most this many rings from the edge (0: all).
    pub rings: usize,
    pub holes: Holes,
    /// Bends the lines go over instead of along ([`across`]).
    pub across: Vec<[P2; 2]>,
    /// How many lines stay whole along the edge beside those.
    pub edge: usize,
    pub max_points: usize,
}

/// What came of it.
#[derive(Debug, Clone)]
pub struct Filled {
    /// In print order.
    pub lines: Vec<Curve>,
    /// Bends the lines still run along: no room to turn beside them.
    pub along: usize,
}

/// The lines that fill `region` (outlines counter-clockwise, holes clockwise).
pub fn fill(region: &[Vec<P2>], f: &Fill) -> Result<Filled, String> {
    let mut small = match f.holes {
        Holes::Around if f.line.is_finite() && f.line > 0.0 => around::round_holes(region, f.line),
        _ => Vec::new(),
    };
    // Without the small holes, then parted round them. One that doesn't work out gets rings.
    while !small.is_empty() {
        let rest: Vec<Vec<P2>> = region
            .iter()
            .enumerate()
            .filter(|(i, _)| small.iter().all(|(j, _)| i != j))
            .map(|(_, l)| l.clone())
            .collect();
        let holes: Vec<around::Hole> = small.iter().map(|(_, h)| h.clone()).collect();
        let filled = guided(&rest, f)?;
        let (lines, failed) = around::part(filled.lines, &holes, f.line);
        if failed.is_empty() {
            return Ok(Filled { lines, ..filled });
        }
        let mut k = 0;
        small.retain(|_| {
            k += 1;
            !failed.contains(&(k - 1))
        });
    }
    guided(region, f)
}

/// Filled round guides over the bends to go across, unless that takes more lines than without.
fn guided(region: &[Vec<P2>], f: &Fill) -> Result<Filled, String> {
    let sound = f.line.is_finite() && f.line > 0.0;
    let (combs, along) = if sound && !f.across.is_empty() {
        across::combs(region, &f.across, f.line, f.edge)
    } else {
        (Vec::new(), 0)
    };
    if !combs.is_empty() {
        let mut slit = region.to_vec();
        slit.extend(combs.iter().flat_map(|c| c.slits.iter().cloned()));
        let lines = ringed(&region::clean(&slit, 1)?, f, &combs)?;
        if lines.len() <= 1 {
            return Ok(Filled { lines, along });
        }
        let plain = ringed(region, f, &[])?;
        return Ok(if lines.len() <= plain.len() {
            Filled { lines, along }
        } else {
            Filled {
                lines: plain,
                along: along + combs.len(),
            }
        });
    }
    let lines = ringed(region, f, &[])?;
    Ok(Filled { lines, along })
}

/// Rings from every edge, the holes' and the guides' too, joined.
fn ringed(region: &[Vec<P2>], f: &Fill, combs: &[Comb]) -> Result<Vec<Curve>, String> {
    if !(f.line.is_finite() && f.line > 0.0) {
        return Err(format!("`line` must be more than 0, got {}", f.line));
    }
    if !(f.gap.is_finite() && f.gap >= 0.0) {
        return Err(format!("`gap` must be 0 or more, got {}", f.gap));
    }
    let most = if f.rings > 0 {
        f.rings.min(MAX_RINGS)
    } else {
        MAX_RINGS
    };
    let mut levels: Vec<Vec<Vec<P2>>> = Vec::new();
    let mut points = 0;
    // Each ring from the one before: a line is a small step, so few sides cross. (All the way
    // from the edge every side would run over most of the others.) Thinned first: a round end's
    // hundreds of sides would all cross each other where it closes up.
    let mut inner = region.to_vec();
    for k in 0..most {
        inner = region::inset(&inner, if k == 0 { 0.5 } else { 1.0 } * f.line)?
            .iter()
            .map(|r| thinned(r))
            .filter(|r| r.len() >= 3)
            .collect();
        let rings: Vec<Vec<P2>> = inner
            .iter()
            .filter(|r| region::perimeter(r) > 0.5 * f.line)
            .cloned()
            .collect();
        if rings.is_empty() {
            break;
        }
        points += rings.iter().map(Vec::len).sum::<usize>();
        if points > f.max_points {
            return Err("this fill needs too many points; use a wider line".into());
        }
        levels.push(rings);
    }
    if levels.is_empty() {
        return Err("there's no room for a line inside this outline".into());
    }
    if f.join == Join::Closed {
        let mut out: Vec<Curve> = levels
            .into_iter()
            .flatten()
            .map(|r| Curve::new(r.iter().map(|p| [p[0], p[1], 0.0]).collect(), true))
            .collect();
        if f.outward {
            out.reverse();
        }
        return Ok(out);
    }
    let mut lines = lines(levels, f, combs);
    if !f.outward {
        lines.reverse();
        for l in &mut lines {
            l.points.reverse();
        }
    }
    Ok(lines)
}

/// The rings as few lines: a chain of them, with every ring hooked on that the line can reach on
/// its way; then the same with those left, the longest chain first.
fn lines(levels: Vec<Vec<Vec<P2>>>, f: &Fill, combs: &[Comb]) -> Vec<Curve> {
    let c = levels.first().map_or([0.0; 2], |rings| centre(rings));
    let (first, levels) = straight(levels, f, combs, c);
    let mut left = chains(&levels);
    // (Where each came, to print them in that order.)
    let mut out: Vec<(usize, Curve)> = Vec::new();
    if let Some(mut line) = first {
        hook_on(&mut line, &mut left, f, c);
        out.push((0, Curve::new(line, false)));
    }
    let long = |c: &[&Vec<P2>]| c.iter().map(|r| region::perimeter(r)).sum::<f64>();
    loop {
        let next = (0..left.len())
            .filter(|&i| !left[i].is_empty())
            .max_by(|&i, &j| long(&left[i]).total_cmp(&long(&left[j])));
        let Some(at) = next else { break };
        let mut line = joined(&std::mem::take(&mut left[at]), f);
        hook_on(&mut line, &mut left, f, c);
        out.push((at, Curve::new(line, false)));
    }
    out.sort_by_key(|(at, _)| *at);
    out.retain(|(_, l)| l.points.len() >= 2);
    out.into_iter().map(|(_, l)| l).collect()
}

/// The ring without points closer together than a line can show (round ends shrunk small keep
/// their hundreds of tiny sides otherwise). Corners stay where they are.
fn thinned(ring: &[P2]) -> Vec<P2> {
    let mut open: Vec<P3> = ring.iter().map(|p| [p[0], p[1], 0.0]).collect();
    if let Some(first) = open.first().copied() {
        open.push(first);
    }
    let mut out: Vec<P2> = Curve::new(open, false)
        .simplified(0.005)
        .points
        .iter()
        .map(|p| [p[0], p[1]])
        .collect();
    out.pop();
    out
}

/// Rings that follow one another, one line in from the last: lists from the innermost ring to
/// the outermost, those that end inside first.
fn chains(levels: &[Vec<Vec<P2>>]) -> Vec<Vec<&Vec<P2>>> {
    let mut done: Vec<Vec<&Vec<P2>>> = Vec::new();
    let mut open: Vec<Vec<&Vec<P2>>> = Vec::new();
    for rings in levels.iter().rev() {
        // Which open line each ring can take over: the ring at its end lies just inside it (or,
        // round a hole, just outside).
        let mut pairs: Vec<(f64, usize, usize)> = Vec::new();
        for (i, line) in open.iter().enumerate() {
            let Some(last) = line.last() else { continue };
            for (j, ring) in rings.iter().enumerate() {
                if follows(last, ring) {
                    pairs.push((region::perimeter(last), i, j));
                }
            }
        }
        pairs.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut next: Vec<Option<usize>> = vec![None; rings.len()];
        let mut taken = vec![false; open.len()];
        for (_, i, j) in pairs {
            if !taken[i] && next[j].is_none() {
                next[j] = Some(i);
                taken[i] = true;
            }
        }
        let mut carried: Vec<Option<Vec<&Vec<P2>>>> = open.into_iter().map(Some).collect();
        let grown: Vec<Vec<&Vec<P2>>> = rings
            .iter()
            .zip(&next)
            .map(|(ring, from)| {
                let mut line = from
                    .and_then(|i| carried.get_mut(i).and_then(Option::take))
                    .unwrap_or_default();
                line.push(ring);
                line
            })
            .collect();
        done.extend(carried.into_iter().flatten());
        open = grown;
    }
    done.extend(open);
    done
}

/// Whether `outer` is the ring just outside `inner`: both outlines, one in the other; or both
/// round a hole, the other way about.
fn follows(inner: &[P2], outer: &[P2]) -> bool {
    let (a, b) = (region::area(inner) > 0.0, region::area(outer) > 0.0);
    match (inner.first(), outer.first()) {
        (Some(p), Some(q)) => {
            a == b
                && if a {
                    region::inside(*p, outer)
                } else {
                    region::inside(*q, inner)
                }
        }
        _ => false,
    }
}

/// One line through a list of rings, innermost first.
fn joined(rings: &[&Vec<P2>], f: &Fill) -> Vec<P3> {
    let Some(first) = rings.first() else {
        return Vec::new();
    };
    // The seam on the first ring: the farthest place a ray from its middle reaches.
    let c = middle(first);
    let (sin, cos) = f.seam.to_radians().sin_cos();
    let mut seam = ray_end(first, c, [cos, sin]).unwrap_or(c);
    let mut out: Vec<P3> = Vec::new();
    for (k, ring) in rings.iter().enumerate() {
        let Some((_, side, t)) = region::closest(seam, ring) else {
            continue;
        };
        // Clockwise first, so the seam's steps start on its right.
        let ccw = f.join == Join::Zipper && k % 2 == 1;
        let round = opened(ring, side, t, f.gap, f.join, ccw);
        // The next ring's seam is beside this one's (a staircase's: beside where it stopped).
        let (a, b) = (ring[side], ring[(side + 1) % ring.len()]);
        seam = match (f.join, round.last()) {
            (Join::Staircase, Some(p)) => *p,
            _ => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t],
        };
        out.extend(round.iter().map(|p| [p[0], p[1], 0.0]));
    }
    out.dedup_by(|a, b| (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-9);
    out
}

/// A line with its seam straight along the guide that stands nearest to it, from the guide's end to
/// the middle; and the rings it leaves. (Beside a guide the seam ends where the lines step round
/// it; anywhere else it would swerve to the line nearest to it.)
fn straight(
    mut levels: Vec<Vec<Vec<P2>>>,
    f: &Fill,
    combs: &[Comb],
    c: P2,
) -> (Option<Vec<P3>>, Vec<Vec<Vec<P2>>>) {
    if f.join != Join::Zipper || combs.is_empty() {
        return (None, levels);
    }
    let (sin, cos) = f.seam.to_radians().sin_cos();
    let d = [cos, sin];
    let aside = |p: &P2| ((p[0] - c[0]) * d[1] - (p[1] - c[1]) * d[0]).abs();
    let tip = combs
        .iter()
        .filter(|c| c.out[0] * d[0] + c.out[1] * d[1] > 0.999)
        .flat_map(|c| {
            c.tips
                .iter()
                .enumerate()
                .map(|(i, p)| (aside(p) - if i == c.anchor { 0.01 } else { 0.0 }, *p))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    let Some((_, tip)) = tip else {
        return (None, levels);
    };
    // The ring of each level that passes the guide's end that many lines away.
    let mut chain: Vec<(Vec<P2>, usize, f64)> = Vec::new();
    for (k, rings) in levels.iter_mut().enumerate() {
        let s = (k as f64 + 0.5) * f.line;
        let p = [tip[0] - d[0] * s, tip[1] - d[1] * s];
        let next = rings
            .iter()
            .enumerate()
            .filter_map(|(i, r)| region::closest(p, r).map(|(off, side, t)| (off, i, side, t)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .filter(|n| n.0 < 0.2 * f.line);
        let Some((_, i, side, t)) = next else { break };
        chain.push((rings.remove(i), side, t));
    }
    if chain.is_empty() {
        return (None, levels);
    }
    let mut out: Vec<P3> = Vec::new();
    for (k, (ring, side, t)) in chain.iter().rev().enumerate() {
        let round = opened(ring, *side, *t, f.gap, f.join, k % 2 == 1);
        out.extend(round.iter().map(|p| [p[0], p[1], 0.0]));
    }
    out.dedup_by(|a, b| (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-9);
    (Some(out), levels)
}

/// The middle of the area some loops enclose.
fn centre(loops: &[Vec<P2>]) -> P2 {
    let mut sum = [0.0; 3];
    for l in loops {
        for (a, b) in l.iter().zip(l.iter().cycle().skip(1)) {
            let w = a[0] * b[1] - b[0] * a[1];
            sum[0] += w * (a[0] + b[0]) / 3.0;
            sum[1] += w * (a[1] + b[1]) / 3.0;
            sum[2] += w;
        }
    }
    if sum[2].abs() < 1e-9 {
        return [0.0; 2];
    }
    [sum[0] / sum[2], sum[1] / sum[2]]
}

fn middle(ring: &[P2]) -> P2 {
    let n = ring.len().max(1) as f64;
    ring.iter()
        .fold([0.0; 2], |c, p| [c[0] + p[0] / n, c[1] + p[1] / n])
}

/// Takes the rings left on to the line, each once it's beside it: both are opened a line wide where
/// they run side by side, and joined across. A ring within a line or so first, then those where
/// two sets of rings met with a wider space between.
fn hook_on(line: &mut Vec<P3>, left: &mut Vec<Vec<&Vec<P2>>>, f: &Fill, c: P2) {
    for far in [1.3, 2.05] {
        let mut more = true;
        while more {
            more = false;
            let mut i = 0;
            while i < left.len() {
                let mut j = left[i].len();
                while j > 0 {
                    j -= 1;
                    let Some(done) = hooked(line, left[i][j], left, f, c, far * f.line) else {
                        continue;
                    };
                    *line = done;
                    more = true;
                    // (What's left of a chain is lists of rings that still follow each other.)
                    let inner = left[i].split_off(j + 1);
                    left[i].pop();
                    if !inner.is_empty() {
                        left.push(inner);
                    }
                }
                i += 1;
            }
        }
    }
}

/// The line gone round `ring` on its way, or none when they're nowhere side by side.
fn hooked(
    line: &[P3],
    ring: &[P2],
    left: &[Vec<&Vec<P2>>],
    f: &Fill,
    c: P2,
    far: f64,
) -> Option<Vec<P3>> {
    // The line's sides anywhere near the ring.
    let mut low = [f64::INFINITY; 2];
    let mut high = [f64::NEG_INFINITY; 2];
    for p in ring {
        for k in 0..2 {
            low[k] = low[k].min(p[k] - 2.0 * far);
            high[k] = high[k].max(p[k] + 2.0 * far);
        }
    }
    let sides: Vec<(usize, P2, P2)> = line
        .windows(2)
        .enumerate()
        .map(|(i, w)| (i, [w[0][0], w[0][1]], [w[1][0], w[1][1]]))
        .filter(|(_, a, b)| (0..2).all(|k| a[k].max(b[k]) >= low[k] && a[k].min(b[k]) <= high[k]))
        .collect();
    let round = region::perimeter(ring);
    let mut best: Option<(f64, Vec<P2>, Spot, Spot)> = None;
    for (side, t, room) in places(ring, f.line.max(round / 400.0)) {
        let (a, b) = (ring[side], ring[(side + 1) % ring.len()]);
        let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        let Some((d, i, u)) = nearest(&sides, p).filter(|n| n.0 <= far && n.0 > 0.1 * f.line)
        else {
            continue;
        };
        let clear = f
            .across
            .iter()
            .map(|b| off(p, b[0], b[1]).0)
            .fold(4.0 * f.line, f64::min);
        for share in [1.0, 0.75, 0.5] {
            // How good a place: lines a line apart, both opened a whole one, away from the
            // bends and off the corners; of those the nearest to the middle, so parts that are
            // alike come out alike.
            let score = clear / f.line - 6.0 * (d / f.line - 1.0).abs() - 8.0 * (1.0 - share)
                + 0.2 * (room / f.line).min(3.0)
                - 0.01 * (p[0] - c[0]).hypot(p[1] - c[1]) / f.line;
            if best.as_ref().is_some_and(|b| b.0 >= score) {
                break;
            }
            let wide = share * f.line;
            let small = wide.min(round / 4.0);
            let open = opened(ring, side, t, small, Join::Zipper, true);
            let (Some(first), Some(last)) = (open.first(), open.last()) else {
                continue;
            };
            let (Some(from), Some(to)) = (
                along(line, i, u, -wide / 2.0),
                along(line, i, u, wide / 2.0),
            ) else {
                continue;
            };
            let apart = |a: P2, b: P2| (a[0] - b[0]).hypot(a[1] - b[1]);
            // Straight enough there, both of them.
            if apart(from.2, to.2) < 0.9 * wide || apart(*first, *last) < 0.9 * small {
                continue;
            }
            let ahead = apart(from.2, *first) + apart(to.2, *last);
            let back = apart(from.2, *last) + apart(to.2, *first);
            let mut open = open;
            if back < ahead {
                open.reverse();
            }
            let (Some(first), Some(last)) = (open.first().copied(), open.last().copied()) else {
                continue;
            };
            let steps = [(from.2, first), (last, to.2)];
            let free = steps.iter().all(|(a, b)| {
                apart(*a, *b) < 1.2 * far
                    && sides.iter().all(|(_, c, e)| !cross(*a, *b, *c, *e))
                    && left.iter().flatten().all(|r| {
                        r.iter()
                            .zip(r.iter().cycle().skip(1))
                            .all(|(c, e)| !cross(*a, *b, *c, *e))
                    })
            });
            if free {
                best = Some((score, open, from, to));
                break;
            }
        }
    }
    let (_, round, from, to) = best?;
    let mut out: Vec<P3> = Vec::with_capacity(line.len() + round.len() + 2);
    out.extend_from_slice(&line[..=from.0]);
    out.push([from.2[0], from.2[1], 0.0]);
    out.extend(round.iter().map(|p| [p[0], p[1], 0.0]));
    out.push([to.2[0], to.2[1], 0.0]);
    out.extend_from_slice(&line[to.0 + 1..]);
    out.dedup_by(|a, b| (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-9);
    Some(out)
}

/// A place on a line: its side, how far along that, and where it is.
type Spot = (usize, f64, P2);

/// Places to try along a ring: its side, how far along that, and how far to the nearer end of it.
/// The middle of each side, and every `step` from there.
fn places(ring: &[P2], step: f64) -> Vec<(usize, f64, f64)> {
    let mut out = Vec::new();
    let mut since = step;
    for (i, (a, b)) in ring.iter().zip(ring.iter().cycle().skip(1)).enumerate() {
        let d = (b[0] - a[0]).hypot(b[1] - a[1]);
        since += d;
        // (Of a round piece's many small sides, one now and then.)
        if d <= 0.0 || since < step {
            continue;
        }
        since = 0.0;
        let n = (0.5 * d / step - 0.5).max(0.0).floor() as i64;
        for k in -n..=n {
            let t = 0.5 + k as f64 * step / d;
            out.push((i, t, d * t.min(1.0 - t)));
        }
    }
    out
}

/// How far `p` is from the side `a`-`b`, and how far along it that is (0..1).
fn off(p: P2, a: P2, b: P2) -> (f64, f64) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    ((p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy), t)
}

fn nearest(sides: &[(usize, P2, P2)], p: P2) -> Option<(f64, usize, f64)> {
    sides
        .iter()
        .map(|(i, a, b)| {
            let (d, t) = off(p, *a, *b);
            (d, *i, t)
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

/// The place `by` further along the line (back, when it's less than 0), if the line goes that far.
fn along(line: &[P3], side: usize, t: f64, by: f64) -> Option<Spot> {
    let (mut i, mut left) = (side, by);
    let mut t = t;
    loop {
        let (a, b) = (line.get(i)?, line.get(i + 1)?);
        let d = (b[0] - a[0]).hypot(b[1] - a[1]);
        let to = t * d + left;
        if (0.0..=d).contains(&to) && d > 0.0 {
            let t = to / d;
            return Some((i, t, [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]));
        }
        if by < 0.0 {
            i = i.checked_sub(1)?;
            left = to;
            t = 1.0;
        } else {
            i += 1;
            left = to - d;
            t = 0.0;
        }
    }
}

/// Whether a line runs over itself anywhere.
#[cfg(test)]
pub(crate) fn crosses_itself(line: &Curve) -> bool {
    let flat = |p: &P3| [p[0], p[1]];
    let mut sides: Vec<[P2; 2]> = line
        .simplified(0.01)
        .points
        .windows(2)
        .map(|w| [flat(&w[0]), flat(&w[1])])
        .collect();
    let low = |s: &[P2; 2]| s[0][0].min(s[1][0]);
    sides.sort_by(|a, b| low(a).total_cmp(&low(b)));
    sides.iter().enumerate().any(|(i, s)| {
        sides[i + 1..]
            .iter()
            .take_while(|t| low(t) <= s[0][0].max(s[1][0]))
            .any(|t| cross(s[0], s[1], t[0], t[1]))
    })
}

/// Whether two pieces of line cross.
fn cross(a: P2, b: P2, c: P2, d: P2) -> bool {
    let side = |p: P2, q: P2, r: P2| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
    // (Ends that lie on the other don't count: that's where they're joined.)
    let tiny = 1e-6;
    let opposite = |u: f64, v: f64| (u > tiny && v < -tiny) || (u < -tiny && v > tiny);
    opposite(side(a, b, c), side(a, b, d)) && opposite(side(c, d, a), side(c, d, b))
}

/// Where a ray from `c` along `d` leaves the loop for the last time.
fn ray_end(ring: &[P2], c: P2, d: P2) -> Option<P2> {
    let mut best: Option<f64> = None;
    for (a, b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
        let across = |p: &P2| (p[0] - c[0]) * d[1] - (p[1] - c[1]) * d[0];
        let (u, v) = (across(a), across(b));
        if (u > 0.0) == (v > 0.0) {
            continue;
        }
        let f = u / (u - v);
        let p = [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f];
        let t = (p[0] - c[0]) * d[0] + (p[1] - c[1]) * d[1];
        if t > 0.0 && best.is_none_or(|b| t > b) {
            best = Some(t);
        }
    }
    best.map(|t| [c[0] + d[0] * t, c[1] + d[1] * t])
}

/// A ring cut open round the place `t` along side `side`: a zipper's `gap` is shared by both
/// sides of the seam; a staircase starts on it and stops a gap short.
fn opened(ring: &[P2], side: usize, t: f64, gap: f64, join: Join, ccw: bool) -> Vec<P2> {
    let n = ring.len();
    let at = |i: usize| ring[i % n];
    let (a, b) = (at(side), at(side + 1));
    let start = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
    // The ring from the seam all the way round to it, the way it goes.
    let mut pts = vec![start];
    if ccw {
        pts.extend((1..=n).map(|k| at(side + k)));
    } else {
        pts.extend((0..n).map(|k| at(side + n - k)));
    }
    pts.push(start);
    pts.dedup_by(|a, b| (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-9);
    // Never cut away more than half of a small ring.
    let gap = gap.min(region::perimeter(ring) / 2.0);
    let (head, tail) = match join {
        Join::Staircase => (0.0, gap),
        _ => (gap / 2.0, gap / 2.0),
    };
    let pts = cut_back(pts, tail);
    let mut pts = cut_back(pts.into_iter().rev().collect(), head);
    pts.reverse();
    pts
}

/// The line without its last `length`.
fn cut_back(mut pts: Vec<P2>, length: f64) -> Vec<P2> {
    let mut left = length;
    while left > 0.0 && pts.len() >= 2 {
        let (a, b) = (pts[pts.len() - 2], pts[pts.len() - 1]);
        let d = (b[0] - a[0]).hypot(b[1] - a[1]);
        pts.pop();
        if d > left {
            let f = 1.0 - left / d;
            pts.push([a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f]);
            break;
        }
        left -= d;
    }
    pts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<P2> {
        vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
    }

    fn spec(line: f64, join: Join) -> Fill {
        Fill {
            line,
            join,
            gap: line / 2.0,
            seam: 90.0,
            outward: true,
            rings: 0,
            holes: Holes::Around,
            across: Vec::new(),
            edge: 4,
            max_points: 1_000_000,
        }
    }

    #[test]
    fn a_cross_fills_with_one_zipped_line() {
        // A plus whose arms are 8 lines wide.
        let plus = region::clean(
            &[
                rect(-100.0, -24.0, 100.0, 24.0),
                rect(-24.0, -100.0, 24.0, 100.0),
            ],
            1,
        )
        .unwrap();
        let lines = fill(&plus, &spec(6.0, Join::Zipper)).unwrap().lines;
        assert_eq!(lines.len(), 1);
        let p = &lines[0].points;
        // Four rings: the arms' 24 mm at 3, 9, 15 and 21 from the edge.
        assert_eq!(
            p.iter().filter(|q| (q[1] - 97.0).abs() < 0.01).count(),
            4,
            "{p:?}"
        );
        // It starts and ends beside the seam, one ring step apart in between: 1.5 mm to the side.
        assert!((p[0][0].abs() - 1.5).abs() < 1e-3 && (p[0][1] - 79.0).abs() < 0.01);
        let end = p[p.len() - 1];
        assert!((end[0].abs() - 1.5).abs() < 1e-3 && (end[1] - 97.0).abs() < 0.01);
        // The whole area, but for the seam's cut and the corners' rounding: line × length.
        let covered = lines[0].length() * 6.0;
        let area: f64 = plus.iter().map(|l| region::area(l)).sum();
        assert!((covered / area - 1.0).abs() < 0.02, "{covered} {area}");
    }

    #[test]
    fn both_ways_and_every_style_step_no_further_than_a_line() {
        let sheet = region::clean(
            &[rect(0.0, 0.0, 120.0, 90.0), rect(120.0, 20.0, 200.0, 44.0)],
            1,
        )
        .unwrap();
        for join in [Join::Zipper, Join::Staircase] {
            let out = fill(&sheet, &spec(4.0, join)).unwrap().lines;
            assert_eq!(out.len(), 1);
            let back = fill(
                &sheet,
                &Fill {
                    outward: false,
                    ..spec(4.0, join)
                },
            )
            .unwrap()
            .lines;
            let mut rev = back[0].points.clone();
            rev.reverse();
            assert_eq!(rev, out[0].points);
        }
        let closed = fill(&sheet, &spec(4.0, Join::Closed)).unwrap().lines;
        assert!(closed.iter().all(|c| c.closed));
        assert_eq!(closed.len(), 11);
    }

    #[test]
    fn parts_and_holes_are_hooked_on_to_one_line() {
        // Two squares with a thin neck: the line fills one, goes on round both and takes the
        // other's rings on its way.
        let bell = region::clean(
            &[
                rect(0.0, 0.0, 40.0, 40.0),
                rect(40.0, 16.0, 60.0, 24.0),
                rect(60.0, 0.0, 100.0, 40.0),
            ],
            1,
        )
        .unwrap();
        // A sheet with a square hole: rings from both edges, meeting halfway.
        let mut hole = rect(30.0, 30.0, 70.0, 70.0);
        hole.reverse();
        let frame = vec![rect(0.0, 0.0, 100.0, 100.0), hole];
        // The same with a round one, too big to part round.
        let round: Vec<P2> = (0..64)
            .map(|k| f64::from(-k) * std::f64::consts::TAU / 64.0)
            .map(|a| [50.0 + 22.0 * a.cos(), 50.0 + 22.0 * a.sin()])
            .collect();
        let ring = vec![rect(0.0, 0.0, 100.0, 100.0), round];
        for (shape, line) in [(&bell, 4.0), (&frame, 5.0), (&ring, 5.0), (&ring, 3.0)] {
            for join in [Join::Zipper, Join::Staircase] {
                let lines = fill(shape, &spec(line, join)).unwrap().lines;
                assert_eq!(lines.len(), 1, "{line} {join:?}");
                assert!(!crosses_itself(&lines[0]), "{line} {join:?}");
                let area: f64 = shape.iter().map(|l| region::area(l)).sum();
                let covered = lines[0].length() * line / area;
                assert!((covered - 1.0).abs() < 0.05, "{line} {join:?}: {covered}");
            }
        }
        // Two pieces are two lines.
        let two = vec![rect(0.0, 0.0, 40.0, 40.0), rect(60.0, 0.0, 100.0, 40.0)];
        assert_eq!(fill(&two, &spec(4.0, Join::Zipper)).unwrap().lines.len(), 2);
    }

    #[test]
    fn nothing_to_fill_is_said() {
        assert!(fill(&[rect(0.0, 0.0, 2.0, 2.0)], &spec(6.0, Join::Zipper)).is_err());
        assert!(fill(&[], &spec(6.0, Join::Zipper)).is_err());
        assert!(fill(&[rect(0.0, 0.0, 9.0, 9.0)], &spec(0.0, Join::Zipper)).is_err());
        assert!(Join::parse("spiral").is_err());
    }
}
