//! Flat regions: polygons, with holes, joined into one outline and inset ring by ring.
//!
//! A region is a set of loops: outlines counter-clockwise, holes clockwise, so its inside is
//! always on the left. [`clean`] takes any loops, overlapping or crossing themselves, and keeps
//! the area they wind round at least `level` times: level 1 joins pieces into one outline, level 2
//! is where they overlap. [`inset`] moves every side inward and cleans up what crosses, so strips
//! close up and disappear, an outline falls into several, and a hole grows until it meets an edge.

use crate::geom::P2;
use std::collections::{BTreeMap, HashMap};

/// Points closer than this are the same point (mm).
const TOL: f64 = 1e-6;
/// The most sides one clean-up may work on.
const MAX_SIDES: usize = 200_000;

/// The area of a loop: positive counter-clockwise.
pub fn area(loop_: &[P2]) -> f64 {
    let mut sum = 0.0;
    for (a, b) in loop_.iter().zip(loop_.iter().cycle().skip(1)) {
        sum += a[0] * b[1] - b[0] * a[1];
    }
    sum / 2.0
}

/// The length round a loop.
pub fn perimeter(loop_: &[P2]) -> f64 {
    loop_
        .iter()
        .zip(loop_.iter().cycle().skip(1))
        .map(|(a, b)| (b[0] - a[0]).hypot(b[1] - a[1]))
        .sum()
}

/// Whether `p` is inside the loop (points on its edge may go either way).
pub fn inside(p: P2, loop_: &[P2]) -> bool {
    let mut odd = false;
    for (a, b) in loop_.iter().zip(loop_.iter().cycle().skip(1)) {
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < a[0] + (p[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1])
        {
            odd = !odd;
        }
    }
    odd
}

/// The closest place on a loop to `p`: its distance, the side it's on and how far along that
/// side (0..1).
pub fn closest(p: P2, loop_: &[P2]) -> Option<(f64, usize, f64)> {
    let mut best: Option<(f64, usize, f64)> = None;
    for (i, (a, b)) in loop_.iter().zip(loop_.iter().cycle().skip(1)).enumerate() {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len2 = dx * dx + dy * dy;
        let t = if len2 > 0.0 {
            (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let d = (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy);
        if best.is_none_or(|b| d < b.0) {
            best = Some((d, i, t));
        }
    }
    best
}

/// The points of the plan, each once: a point within [`TOL`] of one there already is that one.
#[derive(Default)]
struct Nodes {
    at: Vec<P2>,
    cells: HashMap<(i64, i64), Vec<usize>>,
}

impl Nodes {
    fn cell(p: P2) -> (i64, i64) {
        let k = 1.0 / (4.0 * TOL);
        ((p[0] * k).floor() as i64, (p[1] * k).floor() as i64)
    }

    fn add(&mut self, p: P2) -> usize {
        let (cx, cy) = Nodes::cell(p);
        for x in cx - 1..=cx + 1 {
            for y in cy - 1..=cy + 1 {
                for &i in self.cells.get(&(x, y)).into_iter().flatten() {
                    let q = self.at[i];
                    if (q[0] - p[0]).hypot(q[1] - p[1]) <= TOL {
                        return i;
                    }
                }
            }
        }
        self.at.push(p);
        let i = self.at.len() - 1;
        self.cells.entry((cx, cy)).or_default().push(i);
        i
    }
}

/// A side between two nodes and the nodes along it where others meet or cross it.
struct Side {
    a: usize,
    b: usize,
    cuts: Vec<(f64, usize)>,
}

/// Cuts every side where another crosses it or ends on it.
fn cut(nodes: &mut Nodes, sides: &mut [Side]) {
    let mut order: Vec<usize> = (0..sides.len()).collect();
    let low = |nodes: &Nodes, s: &Side| nodes.at[s.a][0].min(nodes.at[s.b][0]);
    order.sort_by(|&i, &j| low(nodes, &sides[i]).total_cmp(&low(nodes, &sides[j])));
    for (k, &i) in order.iter().enumerate() {
        let (a, b) = (nodes.at[sides[i].a], nodes.at[sides[i].b]);
        let right = a[0].max(b[0]) + TOL;
        let (y0, y1) = (a[1].min(b[1]) - TOL, a[1].max(b[1]) + TOL);
        for &j in &order[k + 1..] {
            let (c, d) = (nodes.at[sides[j].a], nodes.at[sides[j].b]);
            if c[0].min(d[0]) > right {
                break;
            }
            if c[1].min(d[1]) > y1 || c[1].max(d[1]) < y0 {
                continue;
            }
            meet(nodes, sides, i, j);
        }
    }
}

/// Where sides `i` and `j` meet, cut into both.
fn meet(nodes: &mut Nodes, sides: &mut [Side], i: usize, j: usize) {
    let ends = |s: &Side| (s.a, s.b);
    let ((ia, ib), (ja, jb)) = (ends(&sides[i]), ends(&sides[j]));
    // An end of one along the other.
    let mut touching = false;
    for (s, t0, t1, ends) in [(i, ia, ib, [ja, jb]), (j, ja, jb, [ia, ib])] {
        let (p, q) = (nodes.at[t0], nodes.at[t1]);
        let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
        let len2 = dx * dx + dy * dy;
        for e in ends {
            if e == t0 || e == t1 {
                touching = true;
                continue;
            }
            let v = nodes.at[e];
            let t = ((v[0] - p[0]) * dx + (v[1] - p[1]) * dy) / len2;
            if t > 0.0 && t < 1.0 && (v[0] - p[0] - t * dx).hypot(v[1] - p[1] - t * dy) <= TOL {
                sides[s].cuts.push((t, e));
                touching = true;
            }
        }
    }
    if touching {
        return;
    }
    let (a, b, c, d) = (nodes.at[ia], nodes.at[ib], nodes.at[ja], nodes.at[jb]);
    let (r, s) = ([b[0] - a[0], b[1] - a[1]], [d[0] - c[0], d[1] - c[1]]);
    let cross = r[0] * s[1] - r[1] * s[0];
    if cross == 0.0 {
        return;
    }
    let ac = [c[0] - a[0], c[1] - a[1]];
    let t = (ac[0] * s[1] - ac[1] * s[0]) / cross;
    let u = (ac[0] * r[1] - ac[1] * r[0]) / cross;
    if t > 0.0 && t < 1.0 && u > 0.0 && u < 1.0 {
        let n = nodes.add([a[0] + r[0] * t, a[1] + r[1] * t]);
        sides[i].cuts.push((t, n));
        sides[j].cuts.push((u, n));
    }
}

/// The region that `loops` wind round at least `level` times (counter-clockwise adds a turn,
/// clockwise takes one away): outlines counter-clockwise, holes clockwise.
pub fn clean(loops: &[Vec<P2>], level: i32) -> Result<Vec<Vec<P2>>, String> {
    if loops.iter().map(Vec::len).sum::<usize>() > MAX_SIDES {
        return Err("this outline has too many points".into());
    }
    if loops.iter().flatten().flatten().any(|v| !v.is_finite()) {
        return Err("this outline has a point that isn't a number".into());
    }
    // Sides that lie on one another to within rounding (a strip closing up exactly) can come out
    // wrong at one angle. A boundary that's right goes on from every point it comes to: when it
    // doesn't, the same loops are looked at turned.
    let mut best: Option<(usize, Vec<Vec<P2>>)> = None;
    for angle in [0.0, 0.37, 1.13, 1.91, 2.57, 0.71] {
        let (sin, cos) = f64::sin_cos(angle);
        let (loose, found) = outlined(loops, level, [cos, sin]);
        if loose == 0 {
            return Ok(found);
        }
        if best.as_ref().is_none_or(|b| loose < b.0) {
            best = Some((loose, found));
        }
    }
    Ok(best.map(|b| b.1).unwrap_or_default())
}

/// [`clean`], looked at turned by the angle with this cosine and sine; and how many points its
/// boundary doesn't go on from.
fn outlined(loops: &[Vec<P2>], level: i32, [cos, sin]: P2) -> (usize, Vec<Vec<P2>>) {
    let mut nodes = Nodes::default();
    let mut sides = Vec::new();
    for l in loops {
        let ids: Vec<usize> = l
            .iter()
            .map(|p| nodes.add([p[0] * cos - p[1] * sin, p[0] * sin + p[1] * cos]))
            .collect();
        for (a, b) in ids.iter().zip(ids.iter().cycle().skip(1)) {
            if a != b {
                sides.push(Side {
                    a: *a,
                    b: *b,
                    cuts: Vec::new(),
                });
            }
        }
    }
    cut(&mut nodes, &mut sides);
    // Every piece once, however many sides run along it: how many more run its way (from the
    // lower node to the higher, then to the right) than back.
    let up = |a: usize, b: usize| {
        let (p, q) = (nodes.at[a], nodes.at[b]);
        q[1] > p[1] || (q[1] == p[1] && q[0] > p[0])
    };
    let mut pieces: BTreeMap<(usize, usize), i32> = BTreeMap::new();
    for s in &mut sides {
        s.cuts.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut from = s.a;
        for n in s.cuts.iter().map(|c| c.1).chain([s.b]) {
            if n == from {
                continue;
            }
            if up(from, n) {
                *pieces.entry((from, n)).or_default() += 1;
            } else {
                *pieces.entry((n, from)).or_default() -= 1;
            }
            from = n;
        }
    }
    let pieces: Vec<(usize, usize, i32)> = pieces
        .into_iter()
        .filter(|(_, net)| *net != 0)
        .map(|((a, b), net)| (a, b, net))
        .collect();
    let kept = boundary(&nodes.at, &pieces, level);
    let mut flow = vec![0_i32; nodes.at.len()];
    for &(a, b) in &kept {
        flow[a] += 1;
        flow[b] -= 1;
    }
    let loose = flow.iter().filter(|f| **f != 0).count();
    let mut found = trace(&nodes.at, &kept);
    if sin != 0.0 {
        for p in found.iter_mut().flatten() {
            *p = [p[0] * cos + p[1] * sin, p[1] * cos - p[0] * sin];
        }
    }
    (loose, found)
}

/// The pieces with the region on one side only, each running with the region on its left.
fn boundary(at: &[P2], pieces: &[(usize, usize, i32)], level: i32) -> Vec<(usize, usize)> {
    // The pieces filed by height, so a ray only meets those at its own: rows with as many ends in
    // each, since a round end closing up is a tangle of tiny pieces at one height.
    let mut ends: Vec<f64> = pieces
        .iter()
        .flat_map(|&(a, b, _)| [at[a][1], at[b][1]])
        .collect();
    if ends.is_empty() {
        return Vec::new();
    }
    ends.sort_by(f64::total_cmp);
    ends.dedup();
    let every = ends.len().div_ceil(4096);
    let starts: Vec<f64> = ends.into_iter().step_by(every).collect();
    let row = |y: f64| starts.partition_point(|s| *s <= y).saturating_sub(1);
    let mut filed: Vec<Vec<usize>> = vec![Vec::new(); starts.len()];
    for (k, &(a, b, _)) in pieces.iter().enumerate() {
        if at[a][1] < at[b][1] {
            for list in &mut filed[row(at[a][1])..=row(at[b][1])] {
                list.push(k);
            }
        }
    }
    let mut kept = Vec::new();
    for (k, &(a, b, net)) in pieces.iter().enumerate() {
        let (p, q) = (at[a], at[b]);
        let (x, y) = ((p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0);
        // How often the loops wind round just beside the middle of the piece: a ray to the right.
        let mut winding = 0;
        for &j in &filed[row(y)] {
            let (c, d, n) = pieces[j];
            let (c, d) = (at[c], at[d]);
            if j != k && c[1] <= y && y < d[1] {
                let cross = c[0] + (y - c[1]) * (d[0] - c[0]) / (d[1] - c[1]);
                if cross > x {
                    winding += n;
                }
            }
        }
        // Rising: the ray starts on its right. Level: just above it, which is its left.
        let (left, right) = if p[1] < q[1] {
            (winding + net, winding)
        } else {
            (winding, winding - net)
        };
        if (left >= level) != (right >= level) {
            kept.push(if left >= level { (a, b) } else { (b, a) });
        }
    }
    kept
}

/// Joins boundary pieces into loops, taking the sharpest left turn where several meet, so
/// parts that only touch at a corner stay loops of their own.
fn trace(at: &[P2], pieces: &[(usize, usize)]) -> Vec<Vec<P2>> {
    let mut leaving: HashMap<usize, Vec<usize>> = HashMap::new();
    for (k, &(a, _)) in pieces.iter().enumerate() {
        leaving.entry(a).or_default().push(k);
    }
    let mut used = vec![false; pieces.len()];
    let mut out = Vec::new();
    for first in 0..pieces.len() {
        if used[first] {
            continue;
        }
        used[first] = true;
        let start = pieces[first].0;
        let mut ids = vec![start];
        let mut here = first;
        let closed = loop {
            let (a, b) = pieces[here];
            if b == start {
                break true;
            }
            ids.push(b);
            let into = [at[b][0] - at[a][0], at[b][1] - at[a][1]];
            let turn = |k: usize| {
                let (p, q) = (at[pieces[k].0], at[pieces[k].1]);
                let v = [q[0] - p[0], q[1] - p[1]];
                (into[0] * v[1] - into[1] * v[0]).atan2(into[0] * v[0] + into[1] * v[1])
            };
            let next = leaving
                .get(&b)
                .into_iter()
                .flatten()
                .copied()
                .filter(|&k| !used[k])
                .max_by(|&i, &j| turn(i).total_cmp(&turn(j)));
            match next {
                Some(k) => {
                    used[k] = true;
                    here = k;
                }
                None => break false,
            }
        };
        if closed {
            let l = straightened(ids.iter().map(|&i| at[i]).collect());
            if l.len() >= 3 && area(&l).abs() > 1e-5 {
                out.push(l);
            }
        }
    }
    out
}

/// The loop without the points in the middle of a straight side.
fn straightened(points: Vec<P2>) -> Vec<P2> {
    let n = points.len();
    let mut out: Vec<P2> = Vec::with_capacity(n);
    for i in 0..n {
        let b = points[i];
        let a = out.last().copied().unwrap_or(points[(i + n - 1) % n]);
        let c = points[(i + 1) % n];
        let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
        let (lu, lv) = (u[0].hypot(u[1]), v[0].hypot(v[1]));
        let off = (u[0] * v[1] - u[1] * v[0]).abs();
        let on = u[0] * v[0] + u[1] * v[1] > 0.0 && off <= 2.0 * TOL * lu.max(lv);
        if !on {
            out.push(b);
        }
    }
    out
}

/// The region with every side moved `d` inward (outlines shrink, holes grow; negative: outward),
/// corners mitred.
pub fn inset(region: &[Vec<P2>], d: f64) -> Result<Vec<Vec<P2>>, String> {
    let moved: Vec<Vec<P2>> = region.iter().map(|l| moved_sides(l, d)).collect();
    clean(&moved, 1)
}

/// A loop's sides moved `d` to the left. Where the moved sides cross, the loop goes back over
/// the corner itself in between, so what turns inside out winds the other way and is dropped.
fn moved_sides(points: &[P2], d: f64) -> Vec<P2> {
    let mut pts: Vec<P2> = Vec::with_capacity(points.len());
    for p in points {
        if pts
            .last()
            .is_none_or(|q| (q[0] - p[0]).hypot(q[1] - p[1]) > TOL)
        {
            pts.push(*p);
        }
    }
    while pts.len() > 1
        && let (Some(a), Some(b)) = (pts.first(), pts.last())
        && (a[0] - b[0]).hypot(a[1] - b[1]) <= TOL
    {
        pts.pop();
    }
    let n = pts.len();
    if n < 3 {
        return Vec::new();
    }
    let normal = |i: usize| {
        let (a, b) = (pts[i % n], pts[(i + 1) % n]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = dx.hypot(dy);
        [-dy / len, dx / len]
    };
    let mut out = Vec::with_capacity(3 * n);
    for (i, &p) in pts.iter().enumerate() {
        let (m, k) = (normal(i + n - 1), normal(i));
        let turn = m[0] * k[1] - m[1] * k[0];
        let along = m[0] * k[0] + m[1] * k[1];
        if turn * d > 1e-12 || (turn.abs() <= 1e-12 && along < 0.0) {
            out.push([p[0] + m[0] * d, p[1] + m[1] * d]);
            out.push(p);
            out.push([p[0] + k[0] * d, p[1] + k[1] * d]);
        } else if along < -0.9 {
            // Too sharp for a mitre: cut off square.
            out.push([p[0] + m[0] * d, p[1] + m[1] * d]);
            out.push([p[0] + k[0] * d, p[1] + k[1] * d]);
        } else {
            let f = d / (1.0 + along);
            out.push([p[0] + (m[0] + k[0]) * f, p[1] + (m[1] + k[1]) * f]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<P2> {
        vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
    }

    fn total(loops: &[Vec<P2>]) -> f64 {
        loops.iter().map(|l| area(l)).sum()
    }

    #[test]
    fn pieces_side_by_side_join_into_one_outline() {
        // A tee: a bar on top of a post, sharing part of an edge.
        let out = clean(
            &[rect(-10.0, 0.0, 10.0, 5.0), rect(-2.0, -20.0, 2.0, 0.0)],
            1,
        )
        .unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].len(), 8);
        assert!((total(&out) - 180.0).abs() < 1e-9);
        // Nothing overlaps.
        let twice = clean(
            &[rect(-10.0, 0.0, 10.0, 5.0), rect(-2.0, -20.0, 2.0, 0.0)],
            2,
        )
        .unwrap();
        assert!(twice.is_empty());
    }

    #[test]
    fn overlaps_and_holes() {
        let two = [rect(0.0, 0.0, 10.0, 10.0), rect(5.0, 5.0, 15.0, 15.0)];
        assert!((total(&clean(&two, 1).unwrap()) - 175.0).abs() < 1e-9);
        assert!((total(&clean(&two, 2).unwrap()) - 25.0).abs() < 1e-9);
        // Four bars round a gap: an outline and a hole.
        let frame = [
            rect(0.0, 0.0, 30.0, 5.0),
            rect(0.0, 25.0, 30.0, 30.0),
            rect(0.0, 5.0, 5.0, 25.0),
            rect(25.0, 5.0, 30.0, 25.0),
        ];
        let out = clean(&frame, 1).unwrap();
        assert_eq!(out.len(), 2);
        assert!((total(&out) - 500.0).abs() < 1e-9);
        assert!(out.iter().any(|l| area(l) < 0.0));
    }

    #[test]
    fn strips_close_up_and_what_is_left_carries_on() {
        // A 60 mm square with a 12 mm wide strip on it: at 6 mm in the strip is gone.
        let shape = clean(
            &[rect(0.0, 0.0, 60.0, 60.0), rect(60.0, 20.0, 160.0, 32.0)],
            1,
        )
        .unwrap();
        let ring = inset(&shape, 3.0).unwrap();
        assert_eq!(ring.len(), 1);
        assert!(ring[0].iter().any(|p| (p[0] - 157.0).abs() < 1e-9));
        let ring = inset(&shape, 9.0).unwrap();
        assert_eq!(ring.len(), 1);
        assert!((total(&ring) - 42.0 * 42.0).abs() < 1e-6, "{ring:?}");
        assert!(inset(&shape, 31.0).unwrap().is_empty());
    }

    #[test]
    fn a_waist_splits_and_a_hole_grows_into_the_edge() {
        // Two squares joined by a thin neck come apart.
        let bell = clean(
            &[
                rect(0.0, 0.0, 30.0, 30.0),
                rect(30.0, 10.0, 50.0, 20.0),
                rect(50.0, 0.0, 80.0, 30.0),
            ],
            1,
        )
        .unwrap();
        assert_eq!(inset(&bell, 4.0).unwrap().len(), 1);
        assert_eq!(inset(&bell, 6.0).unwrap().len(), 2);
        // A square with a square hole near one side.
        let mut hole = rect(4.0, 12.0, 20.0, 28.0);
        hole.reverse();
        let holed = vec![rect(0.0, 0.0, 40.0, 40.0), hole];
        assert_eq!(inset(&holed, 1.0).unwrap().len(), 2);
        assert_eq!(inset(&holed, 3.0).unwrap().len(), 1);
    }

    #[test]
    fn a_round_end_shrinks_to_smaller_round_ends() {
        let mut stadium = vec![[0.0, -24.0], [100.0, -24.0]];
        for k in 1..60 {
            let a = (-90.0 + 180.0 * f64::from(k) / 60.0f64).to_radians();
            stadium.push([100.0 + 24.0 * a.cos(), 24.0 * a.sin()]);
        }
        stadium.extend([[100.0, 24.0], [0.0, 24.0]]);
        for d in [3.0, 9.0, 15.0, 21.0] {
            let ring = inset(std::slice::from_ref(&stadium), d).unwrap();
            assert_eq!(ring.len(), 1);
            let tip = ring[0].iter().map(|p| p[0]).fold(0.0, f64::max);
            assert!((tip - (124.0 - d)).abs() < 0.02, "{d}: {tip}");
        }
        assert!(inset(&[stadium], 24.5).unwrap().is_empty());
    }

    #[test]
    fn bad_input_is_a_message_or_nothing() {
        assert!(clean(&[], 1).unwrap().is_empty());
        assert!(
            clean(&[vec![[0.0, 0.0], [1.0, 0.0]]], 1)
                .unwrap()
                .is_empty()
        );
        assert!(clean(&[vec![[0.0, 0.0], [f64::NAN, 0.0], [1.0, 1.0]]], 1).is_err());
        assert!(inset(&[vec![[0.0, 0.0]; 5]], 1.0).unwrap().is_empty());
    }
}
