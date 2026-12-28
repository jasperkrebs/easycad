//! Lines across a sheet's long bends (`fill.rs`, `docs/folding-sheets.md`).
//!
//! Offset lines follow the nearest edge. Along a strip they cross its bends, but where a long
//! bend has an edge beside it they run along the bend, and it folds along the joint between two
//! of them. Guides turn them: slits too thin to print, two lines apart, from the sheet's inside
//! over the bend to a spine along the edge. The lines round them go up and down between, over
//! the bend and back. One guide goes on to the edge, so the slits hang on the outline and leave
//! it in one piece: what fills it stays one line. (Where the edge is too near for lines along it
//! as well, all of them do.)

use crate::geom::P2;
use crate::region;

/// Half a guide's width: enough to be an edge, too little to see.
const HALF: f64 = 0.02;

/// Guides over one bend, or several in a row.
#[derive(Debug, Clone)]
pub struct Comb {
    /// Closed outlines to cut out of the region, clockwise.
    pub slits: Vec<Vec<P2>>,
    /// The inner ends of the guides.
    pub tips: Vec<P2>,
    /// The guide that goes on to the edge.
    pub anchor: usize,
    /// The way the guides run, towards the edge.
    pub out: P2,
}

/// A place seen from a bend: `t` along it, `v` over it towards the edge.
struct Frame {
    from: P2,
    along: P2,
    out: P2,
}

impl Frame {
    fn at(&self, t: f64, v: f64) -> P2 {
        [
            self.from[0] + self.along[0] * t + self.out[0] * v,
            self.from[1] + self.along[1] * t + self.out[1] * v,
        ]
    }

    fn of(&self, p: P2) -> [f64; 2] {
        let d = [p[0] - self.from[0], p[1] - self.from[1]];
        [dot(d, self.along), dot(d, self.out)]
    }
}

fn dot(a: P2, b: P2) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

/// Guides over the `bends` that lines would run along, `edge` lines left whole along the sheet's
/// edge; and how many such bends have no room for them.
pub fn combs(region: &[Vec<P2>], bends: &[[P2; 2]], line: f64, edge: usize) -> (Vec<Comb>, usize) {
    let mut seen: Vec<Seen> = bends
        .iter()
        .filter_map(|b| facing(region, b, line))
        .collect();
    // The innermost first: its guides go over the bends between it and the edge too.
    seen.sort_by(|a, b| b.near.total_cmp(&a.near));
    let runs: Vec<Vec<Vec<Guide>>> = seen
        .iter()
        .map(|s| runs(region, bends, &s.frame, s.long, line))
        .collect();
    let mut done: Vec<Comb> = Vec::new();
    let mut left = 0;
    for (s, own) in seen.iter().zip(&runs) {
        // Bends that get guides from the other way.
        let others: Vec<[P2; 2]> = seen
            .iter()
            .zip(&runs)
            .filter(|(o, r)| !r.is_empty() && dot(o.frame.out, s.frame.out) < -0.999)
            .map(|(o, _)| [o.frame.from, o.frame.at(o.long, 0.0)])
            .collect();
        for run in own {
            let crossed = |t: f64| done.iter().any(|c| crosses(c, s.frame.at(t, 0.0)));
            if run.iter().all(|g| crossed(g.t)) {
                continue;
            }
            // On over the bends further in, if there's room.
            let made = [true, false].iter().find_map(|&on| {
                comb(region, bends, &others, s, run, line, edge, on)
                    .filter(|c| done.iter().all(|o| apart(o, c, 1.9 * line)))
            });
            match made {
                Some(c) => done.push(c),
                None => left += 1,
            }
        }
    }
    (done, left)
}

/// Whether one of the comb's guides goes through `p`.
fn crosses(c: &Comb, p: P2) -> bool {
    c.slits
        .iter()
        .any(|l| region::inside(p, l) || region::closest(p, l).is_some_and(|q| q.0 < 0.1))
}

/// Whether no corner of one comes nearer the other than `d`.
fn apart(a: &Comb, b: &Comb, d: f64) -> bool {
    let near = |a: &Comb, b: &Comb| {
        a.slits.iter().flatten().any(|p| {
            b.slits
                .iter()
                .any(|l| region::closest(*p, l).is_some_and(|q| q.0 < d))
        })
    };
    !near(a, b) && !near(b, a)
}

/// A bend seen towards the edge nearest to it.
struct Seen {
    /// How far that edge is.
    near: f64,
    /// From where the sheet starts along the bend.
    frame: Frame,
    /// How far it goes on along it.
    long: f64,
}

fn facing(region: &[Vec<P2>], b: &[P2; 2], line: f64) -> Option<Seen> {
    let d = [b[1][0] - b[0][0], b[1][1] - b[0][1]];
    let length = d[0].hypot(d[1]);
    if !(length.is_finite() && length > 4.0 * line) {
        return None;
    }
    let along = [d[0] / length, d[1] / length];
    let mid = [(b[0][0] + b[1][0]) / 2.0, (b[0][1] + b[1][1]) / 2.0];
    let (after, before) = (
        ray(region, mid, along)?,
        ray(region, mid, [-along[0], -along[1]])?,
    );
    let mut best: Option<Seen> = None;
    for side in [1.0, -1.0] {
        // Always with the edge on the left of the way along, so four sides come out alike.
        let along = [along[0] * side, along[1] * side];
        let reach = if side > 0.0 { before } else { after };
        let frame = Frame {
            from: [mid[0] - along[0] * reach, mid[1] - along[1] * reach],
            along,
            out: [-along[1], along[0]],
        };
        let long = after + before;
        let n = (long / (2.0 * line)).floor().min(1000.0) as usize;
        let near = (1..n)
            .filter_map(|k| ray(region, frame.at(long * k as f64 / n as f64, 0.0), frame.out))
            .fold(f64::INFINITY, f64::min);
        if near.is_finite() && best.as_ref().is_none_or(|b| near < b.near) {
            best = Some(Seen { near, frame, long });
        }
    }
    best
}

/// How far from `p` along `d` the region ends.
fn ray(region: &[Vec<P2>], p: P2, d: P2) -> Option<f64> {
    let mut best: Option<f64> = None;
    for l in region {
        for (a, b) in l.iter().zip(l.iter().cycle().skip(1)) {
            let side = |q: &P2| (q[0] - p[0]) * d[1] - (q[1] - p[1]) * d[0];
            let (u, v) = (side(a), side(b));
            if (u > 0.0) == (v > 0.0) {
                continue;
            }
            let f = u / (u - v);
            let q = [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f];
            let t = dot([q[0] - p[0], q[1] - p[1]], d);
            if t > 1e-6 && best.is_none_or(|b| t < b) {
                best = Some(t);
            }
        }
    }
    best
}

/// A guide's place: how far along the bend, how far the edge is, and the last bend before it.
#[derive(Debug, Clone, Copy)]
struct Guide {
    t: f64,
    edge: f64,
    last: f64,
}

/// Where lines would run along the bend: stretches of places two lines apart, counted from the
/// bend's ends so the strips beside them are whole lines too.
fn runs(region: &[Vec<P2>], bends: &[[P2; 2]], f: &Frame, long: f64, line: f64) -> Vec<Vec<Guide>> {
    let step = 2.0 * line;
    let half = (long / 2.0 / step + 1e-6).floor().min(1000.0) as usize;
    let mut places: Vec<f64> = (1..=half).map(|k| k as f64 * step).collect();
    // From the other end too: what's left over goes to the finger in the middle.
    if long - 2.0 * half as f64 * step < step - 1e-3 {
        places.pop();
    }
    places.extend((1..=half).rev().map(|k| long - k as f64 * step));
    let edge = |t: f64| ray(region, f.at(t, 0.0), f.out);
    let mut out: Vec<Vec<Guide>> = Vec::new();
    let mut open: Vec<Guide> = Vec::new();
    let mut along = false;
    for t in places {
        let here = edge(t).and_then(|e| {
            // The same edge a line to the sides: not past the corner a leg starts at.
            let beside = [t - 0.9 * line, t + 0.9 * line]
                .iter()
                .try_fold(e, |m: f64, t| {
                    edge(*t).filter(|x| *x < e + line).map(|x| m.min(x))
                })?;
            let last = bends
                .iter()
                .filter_map(|b| over(f, b, t))
                .filter(|v| *v > 0.0 && *v < beside)
                .fold(0.0, f64::max);
            let side = t.min(long - t);
            (beside - last < side - 1e-6).then_some((
                Guide {
                    t,
                    edge: beside,
                    last,
                },
                beside < side - 1e-6,
            ))
        });
        match here {
            Some((g, own)) => {
                open.push(g);
                along |= own;
            }
            None => {
                if along {
                    out.push(std::mem::take(&mut open));
                }
                open.clear();
                along = false;
            }
        }
    }
    if along {
        out.push(open);
    }
    out
}

/// How far over the frame's bend the guide at `t` meets the bend `b`, if they're parallel.
fn over(f: &Frame, b: &[P2; 2], t: f64) -> Option<f64> {
    let (p, q) = (f.of(b[0]), f.of(b[1]));
    let on = p[0].min(q[0]) - 1e-6 <= t && t <= p[0].max(q[0]) + 1e-6;
    (on && (p[1] - q[1]).abs() < 0.01).then_some((p[1] + q[1]) / 2.0)
}

/// The guides of one stretch, as long inside the bend as outside, or as near as whole lines and
/// the room there allow. The lines round their inner ends run along the bend: with `on` they go
/// on over the next one in, if it's near enough for those lines to run along it too.
#[allow(clippy::too_many_arguments)]
fn comb(
    region: &[Vec<P2>],
    bends: &[[P2; 2]],
    others: &[[P2; 2]],
    seen: &Seen,
    run: &[Guide],
    line: f64,
    edge: usize,
    on: bool,
) -> Option<Comb> {
    let f = &seen.frame;
    let two = 2.0 * line;
    let first = run.first()?;
    let near = run.iter().map(|g| g.edge).fold(f64::INFINITY, f64::min);
    let last = run.iter().map(|g| g.last).fold(0.0, f64::max);
    // The spine: the lines asked for along the edge, fewer (by twos) when there's no room to
    // turn between them and the bend. Without any the lines turn at the edge itself.
    let spine = (0..=edge / 2)
        .rev()
        .map(|k| near - k as f64 * two)
        .find(|s| s - last >= if *s < near { two } else { 1.5 * line } - 1e-6)?;
    let whole = spine < near;
    // The inner ends as far from the bend as the lines turn outside it, or as near to that as
    // whole lines (from where the sheet's side past the bend's end stops) and the room allow.
    // Beside a narrow lip a little further: they'd turn on the bend's thin stripe.
    let wanted = (spine - last - line).max(1.5 * line);
    let back = |t: f64| ray(region, f.at(t, 0.0), [-f.out[0], -f.out[1]]);
    let from = side_end(region, f).or_else(|| back(first.t))?;
    let room = run
        .iter()
        .map(|g| {
            // (Halfway to a bend with guides of its own towards the other side.)
            let facing = others
                .iter()
                .filter_map(|b| over(f, b, g.t))
                .filter(|v| *v < -1e-3)
                .fold(f64::NEG_INFINITY, f64::max);
            (back(g.t).unwrap_or(0.0) - two).min((-facing - two) / 2.0)
        })
        .fold(f64::INFINITY, f64::min);
    let half = run
        .iter()
        .map(|g| g.t.min(seen.long - g.t))
        .fold(0.0, f64::max);
    let at = |b: &[P2; 2]| over(f, b, first.t);
    let mut inward: Vec<f64> = bends
        .iter()
        .filter_map(at)
        .filter(|v| {
            let theirs = |o: &[P2; 2]| at(o).is_some_and(|w| (w - v).abs() < 0.01);
            *v < -1e-3 && !others.iter().any(theirs)
        })
        .map(|v| -v)
        .collect();
    inward.sort_by(f64::total_cmp);
    let (mut reach, mut past) = (wanted, 0.0);
    for v in inward.into_iter().filter(|_| on) {
        if v - reach > half || v + two > room {
            break;
        }
        (reach, past) = (v + wanted, v);
    }
    let least = ((past + line / 2.0 - from) / two - 1e-6).ceil();
    let most = ((room - from) / two + 1e-6).floor();
    if least > most {
        return None;
    }
    let inner = from + ((reach - from) / two).round().clamp(least, most) * two;
    // None through a hole or too near an edge.
    let clear = |t: f64, a: f64, b: f64| {
        let n = ((b - a) / line).ceil().max(1.0) as usize;
        (0..=n).all(|k| {
            let p = f.at(t, a + (b - a) * k as f64 / n as f64);
            region
                .iter()
                .all(|l| region::closest(p, l).is_none_or(|c| c.0 > 0.9 * line))
        })
    };
    let kept: Vec<f64> = run
        .iter()
        .map(|g| g.t)
        .filter(|t| clear(*t, -inner, spine.min(near - line)))
        .collect();
    let (start, stop) = (*kept.first()?, *kept.last()?);
    let steps = ((stop - start) / line).ceil() as usize;
    if whole
        && (0..=steps).any(|k| {
            let p = f.at((start + k as f64 * line).min(stop), spine);
            region
                .iter()
                .any(|l| region::closest(p, l).is_some_and(|c| c.0 < 1.9 * line))
        })
    {
        return None;
    }
    // The one that goes on to the edge: in the middle (of two, the one further along).
    let middle = (first.t + run.last()?.t) / 2.0;
    let anchor = (0..kept.len()).min_by(|&a, &b| {
        let off = |i: usize| (kept[i] - middle).abs() - 1e-6 * i as f64;
        off(a).total_cmp(&off(b))
    })?;
    let past = |t: f64| Some(ray(region, f.at(t, 0.0), f.out)? + 0.1);
    let mut slits: Vec<Vec<P2>> = if whole {
        vec![comb_outline(
            f,
            &kept,
            anchor,
            inner,
            spine,
            past(kept[anchor])?,
        )]
    } else {
        kept.iter()
            .map(|t| Some(comb_outline(f, &[*t], 0, inner, spine, past(*t)?)))
            .collect::<Option<_>>()?
    };
    for l in &mut slits {
        if region::area(l) > 0.0 {
            l.reverse();
        }
    }
    Some(Comb {
        slits,
        tips: kept.iter().map(|t| f.at(*t, -inner)).collect(),
        anchor,
        out: f.out,
    })
}

/// Round the guides at `places` along the bend, joined by a spine, one of them going on to
/// `past`: down one side of each and up the other, then back along the spine.
fn comb_outline(
    f: &Frame,
    places: &[f64],
    anchor: usize,
    inner: f64,
    spine: f64,
    past: f64,
) -> Vec<P2> {
    let mut out = Vec::with_capacity(4 * places.len() + 8);
    let end = places.len().saturating_sub(1);
    for (i, t) in places.iter().enumerate() {
        if i > 0 {
            out.push(f.at(t - HALF, spine - HALF));
        }
        out.push(f.at(t - HALF, -inner));
        out.push(f.at(t + HALF, -inner));
        if i < end {
            out.push(f.at(t + HALF, spine - HALF));
        }
    }
    let t = places[anchor];
    if anchor < end {
        out.push(f.at(places[end] + HALF, spine + HALF));
        out.push(f.at(t + HALF, spine + HALF));
    }
    out.push(f.at(t + HALF, past));
    out.push(f.at(t - HALF, past));
    if anchor > 0 {
        out.push(f.at(t - HALF, spine + HALF));
        out.push(f.at(places[0] - HALF, spine + HALF));
    }
    out
}

/// How far inside the bend the sheet's side at its start goes on straight.
fn side_end(region: &[Vec<P2>], f: &Frame) -> Option<f64> {
    region
        .iter()
        .flat_map(|l| l.iter().zip(l.iter().cycle().skip(1)))
        .filter_map(|(a, b)| {
            let (p, q) = (f.of(*a), f.of(*b));
            let on = p[0].abs() < 0.01 && q[0].abs() < 0.01;
            let (low, high) = (p[1].min(q[1]), p[1].max(q[1]));
            (on && low <= 0.01 && high >= -0.01).then_some(-low)
        })
        .next()
}

#[cfg(test)]
mod tests {
    use crate::curve::Curve;
    use crate::fill::{Fill, Filled, Holes, Join, crosses_itself, fill};
    use crate::geom::P2;

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<P2> {
        vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
    }

    fn filled(shape: &[Vec<P2>], bends: &[[P2; 2]], line: f64, edge: usize) -> Filled {
        let f = Fill {
            line,
            join: Join::Zipper,
            gap: line / 2.0,
            seam: 90.0,
            outward: true,
            rings: 0,
            holes: Holes::Around,
            across: bends.to_vec(),
            edge,
            max_points: 1_000_000,
        };
        let out = fill(shape, &f).unwrap();
        assert_eq!(out.lines.len(), 1);
        assert!(!crosses_itself(&out.lines[0]));
        // As full as without guides (sizes that aren't whole lines leave a gap either way).
        let plain = fill(
            shape,
            &Fill {
                across: Vec::new(),
                ..f
            },
        )
        .unwrap();
        let share = out.lines[0].length() / plain.lines[0].length();
        assert!((share - 1.0).abs() < 0.03, "{share}");
        out
    }

    /// How much of the line beside a bend (a line to both sides) goes over it, not along.
    fn over(l: &Curve, b: &[P2; 2], line: f64) -> f64 {
        let d = [b[1][0] - b[0][0], b[1][1] - b[0][1]];
        let long = d[0].hypot(d[1]);
        let u = [d[0] / long, d[1] / long];
        let (mut across, mut along) = (0.0, 0.0);
        for (p, q) in l.segments() {
            let n = 20;
            for k in 0..n {
                let t = (f64::from(k) + 0.5) / f64::from(n);
                let m = [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t];
                let r = [m[0] - b[0][0], m[1] - b[0][1]];
                let (s, v) = (r[0] * u[0] + r[1] * u[1], r[1] * u[0] - r[0] * u[1]);
                if v.abs() < line && s > 0.0 && s < long {
                    let w = [q[0] - p[0], q[1] - p[1]];
                    let piece = w[0].hypot(w[1]) / f64::from(n);
                    if (w[0] * u[0] + w[1] * u[1]).abs() > 0.71 * w[0].hypot(w[1]) {
                        along += piece;
                    } else {
                        across += piece;
                    }
                }
            }
        }
        across / (across + along)
    }

    #[test]
    fn lines_go_over_a_long_bend_as_far_inside_as_outside() {
        // A sheet with an edge 60 past its bend.
        let sheet = [rect(0.0, 0.0, 240.0, 246.0)];
        let bend = [[0.0, 186.0], [240.0, 186.0]];
        let plain = filled(&sheet, &[], 6.0, 4);
        assert!(over(&plain.lines[0], &bend, 6.0) < 0.6);
        let out = filled(&sheet, &[bend], 6.0, 4);
        assert_eq!(out.along, 0);
        let l = &out.lines[0];
        assert!(over(l, &bend, 6.0) > 0.99);
        // The lines turn 33 past the bend and 33 before it (their middles): four lines along the
        // edge take the rest.
        let turns: Vec<f64> = l
            .segments()
            .filter(|(a, b)| (a[1] - b[1]).abs() < 1e-6 && (a[0] - b[0]).abs() < 6.5)
            .filter(|(a, _)| (a[0] - 120.0).abs() < 50.0 && a[1] < 230.0 && a[1] > 100.0)
            .map(|(a, _)| a[1] - 186.0)
            .collect();
        assert!(turns.len() > 12, "{turns:?}");
        assert!(
            turns.iter().all(|v| (v.abs() - 33.0).abs() < 0.1),
            "{turns:?}"
        );
        // The seam is straight: it starts and ends beside the same guide.
        let (a, b) = (l.points[0], l.points[l.points.len() - 1]);
        assert!((a[0] - 120.0).abs() < 1.6 && (b[0] - 120.0).abs() < 1.6);
        assert!((b[1] - 153.0).abs() < 0.1, "{b:?}");
    }

    #[test]
    fn every_way_up_and_every_width_of_line() {
        for (long, deep, past) in [
            (240.0, 200.0, 60.0),
            (300.0, 120.0, 40.0),
            (150.0, 300.0, 30.0),
        ] {
            for line in [2.0, 4.0, 6.0, 10.0] {
                for edge in [0, 2, 4, 6] {
                    let bend = [[0.0, deep], [long, deep]];
                    let shape = rect(0.0, 0.0, long, deep + past);
                    for turn in [0.0_f64, 45.0, 180.0, 251.0] {
                        let (sin, cos) = turn.to_radians().sin_cos();
                        let to = |p: &P2| [p[0] * cos - p[1] * sin, p[0] * sin + p[1] * cos];
                        let shape = [shape.iter().map(to).collect::<Vec<_>>()];
                        let bend = [to(&bend[0]), to(&bend[1])];
                        let out = filled(&shape, &[bend], line, edge);
                        let share = over(&out.lines[0], &bend, line);
                        assert!(
                            out.along == 0 && share > 0.95,
                            "{long} {deep} {past}, line {line}, edge {edge}, turn {turn}: {share}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn the_seam_is_straight_on_a_small_piece_too() {
        // The guides end past its middle.
        let bend = [[-90.0, 0.0], [90.0, 0.0]];
        let out = filled(&[rect(-90.0, -48.0, 90.0, 48.0)], &[bend], 6.0, 4);
        let p = &out.lines[0].points;
        let guide = (p[0][0] / 6.0).round() * 6.0;
        assert!(guide.abs() < 6.5 && (p[0][0] - guide).abs() < 1.6);
        assert!((p[p.len() - 1][0] - guide).abs() < 1.6);
    }

    #[test]
    fn folds_in_a_row_get_one_set_of_guides() {
        // A base with a wall and a lip on two sides: over the lip's bend, the wall's and into
        // the base.
        let sheet = [rect(-180.0, 0.0, 180.0, 160.0)];
        let bends = [-150.0, -90.0, 90.0, 150.0].map(|x| [[x, 0.0], [x, 160.0]]);
        let out = filled(&sheet, &bends, 5.0, 4);
        assert_eq!(out.along, 0);
        for b in &bends {
            let share = over(&out.lines[0], b, 5.0);
            assert!(share > 0.9, "{b:?}: {share}");
        }
    }

    #[test]
    fn a_strip_needs_no_guides_and_a_sliver_has_no_room() {
        let strip = [rect(0.0, 0.0, 48.0, 300.0)];
        let bend = [[0.0, 150.0], [48.0, 150.0]];
        let (plain, out) = (filled(&strip, &[], 6.0, 4), filled(&strip, &[bend], 6.0, 4));
        assert_eq!(out.along, 0);
        assert_eq!(plain.lines[0].points, out.lines[0].points);
        // An edge a line past the bend: nowhere to turn, and that's said.
        let sheet = [rect(0.0, 0.0, 240.0, 126.0)];
        let out = filled(&sheet, &[[[0.0, 120.0], [240.0, 120.0]]], 6.0, 4);
        assert_eq!(out.along, 1);
    }
}
