//! Lines that part round a small hole and carry on, like wood grain round a knot, so a filled
//! sheet with bolt holes stays one line (`fill`, `docs/folding-sheets.md`).
//!
//! The sheet is filled as if the hole weren't there. Then the plane round the hole is stretched:
//! first a little sideways, so the hole's middle lies midway between two lines, then outward from
//! that middle, opening it to the hole's edge. Everything in a disc round the hole moves up a
//! little and nothing beyond it moves, so no line is cut, crosses another or leaves the sheet.
//! Each move is extruded for the width it has left, so the plastic still fills the sheet once.

use crate::curve::Curve;
use crate::geom::{P2, P3};
use crate::region;

/// The least a line may be squeezed to, as a share of its width.
const THINNEST: f64 = 0.55;
/// Squeezed no more than this, there's no need to look for a better way.
const EASY: f64 = 0.75;
/// The most a line is spread. Only the short moves at a seam that run at a hole would need more;
/// they leave a small gap beside it.
const WIDEST: f64 = 1.4;
/// The widest line a toolpath takes (mm).
const MOST: f64 = 20.0;
/// How much of the way out the sideways shift is rounded, in the middle.
const ROUND: f64 = 0.15;
/// How far the bent line may stray from the true curve (mm).
const STRAY: f64 = 0.01;

/// A round hole and the sheet round it that makes room.
#[derive(Debug, Clone, PartialEq)]
pub struct Hole {
    center: P2,
    r: f64,
    /// Discs to try, the best first: one that leaves the lines along the sheet's edge where they
    /// are, then one up to the edge.
    rooms: Vec<Disc>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Disc {
    center: P2,
    r: f64,
}

/// Which of the region's holes lines can part round, by their place in it: round ones, with room
/// for the lines beside them to move up.
pub fn round_holes(region: &[Vec<P2>], line: f64) -> Vec<(usize, Hole)> {
    let circles: Vec<Option<(P2, f64)>> = region
        .iter()
        .map(|l| round(l).filter(|_| region::area(l) < 0.0))
        .collect();
    circles
        .iter()
        .enumerate()
        .filter_map(|(i, c)| c.map(|(center, r)| (i, center, r)))
        .filter_map(|(i, center, r)| {
            // The sheet round a point that's this hole's: to the nearest edge, and to its share of
            // what's between it and the next round hole.
            let free = |p: P2, keep: f64| {
                let mut free = f64::INFINITY;
                for (j, (l, other)) in region.iter().zip(&circles).enumerate() {
                    if j == i {
                        continue;
                    }
                    let d = match other {
                        Some((c, far)) => {
                            let (x, y) = (c[0] - center[0], c[1] - center[1]);
                            let apart = x.hypot(y).max(1e-9);
                            let mine = r + (apart - r - far) * r / (r + far);
                            mine - ((p[0] - center[0]) * x + (p[1] - center[1]) * y) / apart
                        }
                        None => region::closest(p, l).map_or(f64::INFINITY, |c| c.0) - keep,
                    };
                    free = free.min(d);
                }
                free
            };
            // The way the room grows fastest: away from what's nearest.
            let e = 0.01 * line;
            let [x, y] = [[e, 0.0], [0.0, e]].map(|d| {
                free([center[0] + d[0], center[1] + d[1]], 0.0)
                    - free([center[0] - d[0], center[1] - d[1]], 0.0)
            });
            let away = if x.hypot(y) > 0.0 {
                [x / x.hypot(y), y / x.hypot(y)]
            } else {
                [0.0; 2]
            };
            let rooms = [line, 0.0]
                .into_iter()
                .filter_map(|keep| {
                    let most = r + 5.0 * line;
                    let here = free(center, keep).min(most);
                    let mut room = Disc { center, r: here };
                    // Close to an edge: a bigger disc, that still touches it there.
                    for k in 1..=20 {
                        let by = f64::from(k) * line / 4.0;
                        let c = [center[0] + by * away[0], center[1] + by * away[1]];
                        if here + by > most || free(c, keep) < here + by - 1e-3 * line {
                            break;
                        }
                        room = Disc {
                            center: c,
                            r: here + by,
                        };
                    }
                    (here >= r + 0.8 * line && here - r >= THINNEST * here).then_some(room)
                })
                .collect::<Vec<_>>();
            (!rooms.is_empty()).then_some((i, Hole { center, r, rooms }))
        })
        .collect()
}

/// The middle and radius of a loop that is a circle.
fn round(l: &[P2]) -> Option<(P2, f64)> {
    let n = l.len();
    if n < 12 {
        return None;
    }
    let sum = l.iter().fold([0.0; 2], |s, p| [s[0] + p[0], s[1] + p[1]]);
    let c = [sum[0] / n as f64, sum[1] / n as f64];
    let (mut low, mut high) = (f64::INFINITY, 0.0_f64);
    for p in l {
        let d = (p[0] - c[0]).hypot(p[1] - c[1]);
        low = low.min(d);
        high = high.max(d);
    }
    (low > 0.98 * high).then_some((c, high))
}

/// How the plane moves to open one hole.
struct Opening {
    center: P2,
    r: f64,
    room: Disc,
    /// Sideways at the hole's middle, less further out.
    shift: P2,
}

impl Opening {
    /// From `place`, midway between two lines, to the hole's middle; nothing when it's too far
    /// off.
    fn new(hole: &Hole, room: Disc, place: P2) -> Option<Opening> {
        let mut o = Opening {
            center: hole.center,
            r: hole.r,
            room,
            shift: [0.0; 2],
        };
        let off = [hole.center[0] - place[0], hole.center[1] - place[1]];
        let f = o.eased([-off[0], -off[1]]);
        o.shift = [off[0] / f, off[1] / f];
        (f > 0.2).then_some(o)
    }

    /// How far it is from the hole's middle to the edge of its room, going along a direction.
    fn reach(&self, along: P2) -> f64 {
        let off = [
            self.center[0] - self.room.center[0],
            self.center[1] - self.room.center[1],
        ];
        let b = off[0] * along[0] + off[1] * along[1];
        let c = off[0] * off[0] + off[1] * off[1] - self.room.r * self.room.r;
        (b * b - c).max(0.0).sqrt() - b
    }

    /// Where a point goes.
    fn moved(&self, p: P2) -> P2 {
        let (c, r) = (self.center, self.r);
        if (p[0] - self.room.center[0]).hypot(p[1] - self.room.center[1]) >= self.room.r {
            return p;
        }
        let f = self.eased([p[0] - c[0], p[1] - c[1]]);
        let (x, y) = (
            p[0] + self.shift[0] * f - c[0],
            p[1] + self.shift[1] * f - c[1],
        );
        let d = x.hypot(y);
        if d < 1e-9 {
            return [c[0] + r, c[1]];
        }
        // From the middle out: the hole's edge, then evenly closer together up to the room's.
        let along = [x / d, y / d];
        let out = d.max(r + d * (1.0 - r / self.reach(along)));
        [c[0] + along[0] * out, c[1] + along[1] * out]
    }

    /// 1 at the hole's middle, evenly less up to 0 at the edge of its room (rounded in the middle,
    /// so a line there doesn't kink).
    fn eased(&self, from: P2) -> f64 {
        let d = from[0].hypot(from[1]);
        if d < 1e-9 {
            return 1.0;
        }
        let t = d / self.reach([from[0] / d, from[1] / d]);
        let (top, edge) = (ROUND, 1.0_f64.hypot(ROUND));
        ((edge - t.hypot(ROUND)) / (edge - top)).max(0.0)
    }

    /// How wide a line running from `a` to `b` is once moved, as a share of what it was: as much
    /// of the sheet as it covered, over its new length.
    fn width(&self, a: P2, b: P2, line: f64) -> f64 {
        let m = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
        let len = (b[0] - a[0]).hypot(b[1] - a[1]);
        if len <= 0.0 {
            return 1.0;
        }
        let e = 1e-3 * line;
        let t = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
        let across = |d: P2| {
            let (p, q) = (
                self.moved([m[0] - e * d[0], m[1] - e * d[1]]),
                self.moved([m[0] + e * d[0], m[1] + e * d[1]]),
            );
            [(q[0] - p[0]) / (2.0 * e), (q[1] - p[1]) / (2.0 * e)]
        };
        let (u, v) = (across(t), across([-t[1], t[0]]));
        (u[0] * v[1] - u[1] * v[0]).abs() / u[0].hypot(u[1]).max(1e-9)
    }
}

/// The lines parted round the holes, each point with the width of the move to it where that
/// changed; and which of the holes didn't work out (no gap between lines near, or a line
/// squeezed too far), left as they were.
pub fn part(lines: Vec<Curve>, holes: &[Hole], line: f64) -> (Vec<Curve>, Vec<usize>) {
    let mut lines = lines;
    let mut failed = Vec::new();
    for (k, hole) in holes.iter().enumerate() {
        let places = places(&lines, hole, line);
        let mut best: Option<(Vec<Curve>, f64)> = None;
        for room in &hole.rooms {
            for o in places.iter().filter_map(|p| Opening::new(hole, *room, *p)) {
                let done = opened(&lines, &o, line);
                if done.1 >= THINNEST && best.as_ref().is_none_or(|b| done.1 > b.1) {
                    best = Some(done);
                }
                if best.as_ref().is_some_and(|b| b.1 >= EASY) {
                    break;
                }
            }
            if best.is_some() {
                break;
            }
        }
        match best {
            Some((done, _)) => lines = done,
            None => failed.push(k),
        }
    }
    (lines, failed)
}

/// The sides of the lines within `far` of a point.
fn near(lines: &[Curve], c: P2, far: f64) -> Vec<(P2, P2)> {
    lines
        .iter()
        .flat_map(Curve::segments)
        .map(|(a, b)| ([a[0], a[1]], [b[0], b[1]]))
        .filter(|(a, b)| from_side(c, *a, *b) < far)
        .collect()
}

/// How far a point is from a side.
fn from_side(p: P2, a: P2, b: P2) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
}

/// The places near a hole's middle that lie midway between lines, the nearest first.
fn places(lines: &[Curve], hole: &Hole, line: f64) -> Vec<P2> {
    let sides = near(lines, hole.center, 3.0 * line);
    let clear = |p: P2| {
        sides
            .iter()
            .map(|(a, b)| from_side(p, *a, *b))
            .fold(f64::INFINITY, f64::min)
    };
    // Looked for from the middle outward, ring by ring; one on each side of a line.
    let step = line / 24.0;
    let mut places: Vec<P2> = Vec::new();
    for ring in 0..=26 {
        let r = f64::from(ring) * step;
        let around = if ring == 0 { 1 } else { 6 * ring };
        for i in 0..around {
            let (s, c) = (f64::from(i) / f64::from(around) * std::f64::consts::TAU).sin_cos();
            let p = [hole.center[0] + r * c, hole.center[1] + r * s];
            let new = |q: &P2| (p[0] - q[0]).hypot(p[1] - q[1]) > 0.75 * line;
            if places.len() < 4 && clear(p) >= 0.46 * line && places.iter().all(new) {
                places.push(p);
            }
        }
    }
    places
        .into_iter()
        .map(|p| clearest(p, line, step, &clear))
        .collect()
}

/// The place close to `p` that's furthest from the lines (half a line, between two).
fn clearest(p: P2, line: f64, step: f64, clear: &dyn Fn(P2) -> f64) -> P2 {
    let (mut p, mut d, mut step) = (p, clear(p), step);
    for _ in 0..200 {
        if step < 1e-4 * line {
            break;
        }
        let better = [[1.0, 0.0], [0.0, 1.0], [-1.0, 0.0], [0.0, -1.0]]
            .map(|w| [p[0] + w[0] * step, p[1] + w[1] * step])
            .into_iter()
            .map(|q| (clear(q), q))
            .filter(|(e, _)| *e > d + 1e-9 && *e <= 0.5 * line + 1e-6)
            .max_by(|a, b| a.0.total_cmp(&b.0));
        match better {
            Some((e, q)) => (d, p) = (e, q),
            None => step /= 2.0,
        }
    }
    p
}

/// The lines with the plane moved to open the hole, and the narrowest one's share of its width.
fn opened(lines: &[Curve], o: &Opening, line: f64) -> (Vec<Curve>, f64) {
    let Disc { center, r: reach } = o.room;
    let mut narrowest = f64::INFINITY;
    let mut out = Vec::with_capacity(lines.len());
    for c in lines {
        if !c
            .segments()
            .any(|(a, b)| from_side(center, [a[0], a[1]], [b[0], b[1]]) < reach)
        {
            out.push(c.clone());
            continue;
        }
        let n = c.points.len();
        let had = |i: usize| c.bead.as_ref().and_then(|b| b.get(i)).map_or(0.0, |b| b[0]);
        let mut points: Vec<P3> = Vec::with_capacity(n);
        let mut bead = Vec::with_capacity(n);
        if let Some(first) = c.points.first() {
            let start = o.moved([first[0], first[1]]);
            points.push([start[0], start[1], first[2]]);
            bead.push([had(0), 0.0]);
        }
        for (i, (a, b)) in c.segments().enumerate() {
            let was = had((i + 1) % n);
            let (p, q) = ([a[0], a[1]], [b[0], b[1]]);
            if from_side(center, p, q) >= reach {
                points.push(b);
                bead.push([was, 0.0]);
                continue;
            }
            let len = (q[0] - p[0]).hypot(q[1] - p[1]);
            let pieces = (len / line).ceil().clamp(1.0, 1e5) as usize;
            let at = |t: f64| [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t];
            for k in 0..pieces {
                let (t0, t1) = (k as f64 / pieces as f64, (k + 1) as f64 / pieces as f64);
                bend(o, &at, (t0, t1), line, 6, &mut |t, width| {
                    let m = o.moved(at(t));
                    let from = points.last().map_or(m, |p| [p[0], p[1]]);
                    points.push([m[0], m[1], b[2]]);
                    let own = if was > 0.0 { was } else { line };
                    // Never into the hole (a short move at a seam may run at it).
                    let clear = 2.0 * (from_side(o.center, from, m) - o.r);
                    let wide = (own * width).min(WIDEST * line).min(MOST).min(clear);
                    bead.push([wide, 0.0]);
                    narrowest = narrowest.min(wide / line);
                });
            }
        }
        if c.closed {
            // The last move comes back to the first point: its width is the first point's.
            points.pop();
            if let (Some(last), Some(slot)) = (bead.pop(), bead.first_mut()) {
                *slot = last;
            }
        }
        out.push(Curve {
            bead: Some(bead),
            ..Curve::new(points, c.closed)
        });
    }
    (out, narrowest)
}

/// Splits a piece of a side until each part is as good as straight and evenly wide once moved,
/// and hands on the end of each and its width.
fn bend(
    o: &Opening,
    at: &dyn Fn(f64) -> P2,
    (t0, t1): (f64, f64),
    line: f64,
    left: u32,
    put: &mut dyn FnMut(f64, f64),
) {
    let tm = f64::midpoint(t0, t1);
    let (a, m, b) = (at(t0), at(tm), at(t1));
    if left > 0 {
        let off = from_side(o.moved(m), o.moved(a), o.moved(b));
        let (w0, w1) = (o.width(a, m, line), o.width(m, b, line));
        if off > STRAY || (w0 - w1).abs() > 0.04 {
            bend(o, at, (t0, tm), line, left - 1, put);
            bend(o, at, (tm, t1), line, left - 1, put);
            return;
        }
    }
    put(t1, o.width(a, b, line))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fill::{Fill, Holes, Join, fill};

    fn circle(c: P2, r: f64) -> Vec<P2> {
        (0..48)
            .map(|i| {
                let (s, k) = (-std::f64::consts::TAU * f64::from(i) / 48.0).sin_cos();
                [c[0] + r * k, c[1] + r * s]
            })
            .collect()
    }

    fn spec(join: Join) -> Fill {
        Fill {
            line: 6.0,
            join,
            gap: 3.0,
            seam: 90.0,
            outward: true,
            rings: 0,
            holes: Holes::Around,
            across: Vec::new(),
            edge: 4,
            max_points: 1_000_000,
        }
    }

    /// Plan length times the width of each move, and the narrowest and widest.
    fn covered(lines: &[Curve]) -> (f64, f64, f64) {
        let (mut sum, mut low, mut high) = (0.0, f64::INFINITY, 0.0_f64);
        for c in lines {
            let n = c.points.len();
            for (i, (a, b)) in c.segments().enumerate() {
                let w = c.bead.as_ref().map_or(0.0, |b| b[(i + 1) % n][0]);
                let w = if w > 0.0 { w } else { 6.0 };
                sum += (b[0] - a[0]).hypot(b[1] - a[1]) * w;
                low = low.min(w);
                high = high.max(w);
            }
        }
        (sum, low, high)
    }

    #[test]
    fn a_sheet_with_holes_anywhere_is_still_one_line() {
        let sheet = vec![[0.0, 0.0], [240.0, 0.0], [240.0, 96.0], [0.0, 96.0]];
        let plain = fill(std::slice::from_ref(&sheet), &spec(Join::Zipper))
            .unwrap()
            .lines;
        let (full, ..) = covered(&plain);
        for k in 0..60 {
            // All over: on a line, between two, on a corner of the rings, on the seam.
            let a = f64::from(k);
            let c = [
                120.0 + 100.0 * (a * 0.73).sin(),
                48.0 + 33.0 * (a * 1.31).cos(),
            ];
            let r = 3.25;
            let region = vec![sheet.clone(), circle(c, r)];
            let lines = fill(&region, &spec(Join::Zipper)).unwrap().lines;
            assert_eq!(lines.len(), 1, "{c:?}");
            // The hole stays open: no bead runs over it (by more than a hair).
            let l = &lines[0];
            let beads = l.bead.as_ref().unwrap();
            for (i, (p, q)) in l.segments().enumerate() {
                let w = if beads[i + 1][0] > 0.0 {
                    beads[i + 1][0]
                } else {
                    6.0
                };
                let d = from_side(c, [p[0], p[1]], [q[0], q[1]]);
                assert!(d - w / 2.0 > r - 1e-6, "{c:?}: {d} {w}");
            }
            // The rest is covered as before, less the hole and its pointed ends.
            let (sum, low, high) = covered(&lines);
            let want = full - std::f64::consts::PI * r * r;
            assert!(
                (0.0..2.0 * std::f64::consts::PI * r * r).contains(&(want - sum)),
                "{c:?}: {sum} {want}"
            );
            assert!(low >= 3.3 && high <= 8.4 + 1e-9, "{low} {high}");
            // Nothing leaves the sheet, and its edge is as it was.
            let edge = |c: &Curve| {
                c.segments()
                    .filter(|(a, b)| a[1] == 3.0 && b[1] == 3.0)
                    .count()
            };
            if c[1] > 18.0 {
                assert_eq!(edge(l), edge(&plain[0]), "{c:?}");
            }
            assert!(
                l.points
                    .iter()
                    .all(|p| p[0] > 2.9 && p[0] < 237.1 && p[1] > 2.9 && p[1] < 93.1)
            );
        }
    }

    #[test]
    fn a_hole_with_no_room_gets_rings_of_its_own() {
        let sheet = vec![[0.0, 0.0], [120.0, 0.0], [120.0, 48.0], [0.0, 48.0]];
        // Too big for the strip; not round.
        for hole in [
            circle([60.0, 24.0], 14.0),
            vec![[50.0, 20.0], [50.0, 28.0], [70.0, 28.0], [70.0, 20.0]],
        ] {
            let lines = fill(&[sheet.clone(), hole], &spec(Join::Zipper))
                .unwrap()
                .lines;
            // (Rings, on the same line: nothing is squeezed.)
            assert!(lines.len() == 1 && lines[0].bead.is_none());
        }
        // Asked for: the same small hole both ways.
        let region = vec![sheet, circle([60.0, 24.0], 3.25)];
        let rings = Fill {
            holes: Holes::Rings,
            ..spec(Join::Zipper)
        };
        let (rings, parted) = (
            fill(&region, &rings).unwrap().lines,
            fill(&region, &spec(Join::Zipper)).unwrap().lines,
        );
        assert!(rings.len() == 1 && rings[0].bead.is_none());
        assert!(parted.len() == 1 && parted[0].bead.is_some());
        // Every ring closed: they stay closed.
        let closed = fill(&region, &spec(Join::Closed)).unwrap().lines;
        assert!(closed.len() == 4 && closed.iter().all(|c| c.closed));
    }
}
