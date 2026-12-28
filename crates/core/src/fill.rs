//! Filling a flat outline with its own offset lines: rings one line apart from the edge inward,
//! joined into as few continuous lines as the outline allows (the folding sheets' fill,
//! `docs/folding-sheets.md`).
//!
//! Unlike `rings` and `link_rings`, which work on one ring shape shrinking to its middle, this
//! takes any outline, with holes: strips close up and disappear, an outline falls into several,
//! and rings round a hole run into those from the edge. Rings that follow one another make one
//! line; where they part, the line that goes on takes the longest.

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
#[derive(Debug, Clone, Copy)]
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
    pub max_points: usize,
}

/// The lines that fill `region` (outlines counter-clockwise, holes clockwise), in print order.
pub fn fill(region: &[Vec<P2>], f: &Fill) -> Result<Vec<Curve>, String> {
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
        let (lines, failed) = around::part(ringed(&rest, f)?, &holes, f.line);
        if failed.is_empty() {
            return Ok(lines);
        }
        let mut k = 0;
        small.retain(|_| {
            k += 1;
            !failed.contains(&(k - 1))
        });
    }
    ringed(region, f)
}

/// [`fill`] with rings from every edge, the holes' too.
fn ringed(region: &[Vec<P2>], f: &Fill) -> Result<Vec<Curve>, String> {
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
    let mut lines: Vec<Curve> = chains(&levels)
        .iter()
        .map(|c| Curve::new(joined(c, f), false))
        .filter(|c| c.points.len() >= 2)
        .collect();
    if !f.outward {
        lines.reverse();
        for l in &mut lines {
            l.points.reverse();
        }
    }
    Ok(lines)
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
    let n = first.len() as f64;
    let c = first
        .iter()
        .fold([0.0; 2], |c, p| [c[0] + p[0] / n, c[1] + p[1] / n]);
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
        let lines = fill(&plus, &spec(6.0, Join::Zipper)).unwrap();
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
            let out = fill(&sheet, &spec(4.0, join)).unwrap();
            assert_eq!(out.len(), 1);
            let back = fill(
                &sheet,
                &Fill {
                    outward: false,
                    ..spec(4.0, join)
                },
            )
            .unwrap();
            let mut rev = back[0].points.clone();
            rev.reverse();
            assert_eq!(rev, out[0].points);
        }
        let closed = fill(&sheet, &spec(4.0, Join::Closed)).unwrap();
        assert!(closed.iter().all(|c| c.closed));
        assert_eq!(closed.len(), 11);
    }

    #[test]
    fn parts_and_holes_get_lines_of_their_own() {
        // Two squares with a thin neck: one line fills one square and goes on round both.
        let bell = region::clean(
            &[
                rect(0.0, 0.0, 40.0, 40.0),
                rect(40.0, 16.0, 60.0, 24.0),
                rect(60.0, 0.0, 100.0, 40.0),
            ],
            1,
        )
        .unwrap();
        let lines = fill(&bell, &spec(4.0, Join::Zipper)).unwrap();
        assert_eq!(lines.len(), 2);
        assert!(lines[1].length() > lines[0].length());
        // A ring of sheet: lines from the outer edge and round the hole, meeting halfway.
        let mut hole = rect(30.0, 30.0, 70.0, 70.0);
        hole.reverse();
        let frame = vec![rect(0.0, 0.0, 100.0, 100.0), hole];
        let lines = fill(&frame, &spec(5.0, Join::Zipper)).unwrap();
        assert_eq!(lines.len(), 2);
        let covered: f64 = lines.iter().map(|l| l.length() * 5.0).sum();
        assert!((covered / 8400.0 - 1.0).abs() < 0.04, "{covered}");
    }

    #[test]
    fn nothing_to_fill_is_said() {
        assert!(fill(&[rect(0.0, 0.0, 2.0, 2.0)], &spec(6.0, Join::Zipper)).is_err());
        assert!(fill(&[], &spec(6.0, Join::Zipper)).is_err());
        assert!(fill(&[rect(0.0, 0.0, 9.0, 9.0)], &spec(0.0, Join::Zipper)).is_err());
        assert!(Join::parse("spiral").is_err());
    }
}
