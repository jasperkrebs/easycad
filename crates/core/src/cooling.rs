//! A minimum layer time: each layer gets at least so long to cool before the next one goes on
//! top. Where a print's turns get short (a vase's throat), its moves slow down, gradually: a
//! turn well under the minimum takes about the minimum, one just under it a little longer, and
//! from `ease` seconds up nothing changes. At a set flow the flow drops with the speed, so the
//! bead stays the same.
//!
//! It doesn't count layers: for every move it finds when the plastic right under it was laid
//! (a grid on the bed, each cell remembering the height and time of the last bead over it), so a
//! vase spiral, layer-by-layer parts, a weave or the Petal's wings are all measured alike.

use crate::geom::{P3, dist3};
use crate::toolpath::Toolpath;

/// The printer's cooling settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cooling {
    /// Seconds each layer gets at least (0: off).
    pub min: f64,
    /// From this many seconds up, a layer is left alone (at least `min`; equal: a hard minimum).
    pub ease: f64,
    /// Never slower than this share of the speed (0 to 1).
    pub slowest: f64,
    /// The printer's travel speed, mm/s (travels count toward the cooling time).
    pub travel_speed: f64,
}

/// The most grid cells (a finer grid is coarsened to fit).
const MAX_CELLS: usize = 4_000_000;

/// How long a layer that would take `t` seconds should take: `t` from `ease` up, at least `min`
/// everywhere, and a smooth curve between (a quadratic blend of `t` and `min` over
/// `ease - min` either side of `min`, so there's no kink where the slowing starts).
pub fn wanted(t: f64, min: f64, ease: f64) -> f64 {
    let k = (ease - min).max(0.0);
    if k <= 1e-9 {
        return t.max(min);
    }
    if t >= min + k {
        t
    } else if t <= min - k {
        min
    } else {
        (t + min) / 2.0 + (t - min).powi(2) / (4.0 * k) + k / 4.0
    }
}

/// The path with every printing move slowed where the plastic under it was laid less than the
/// wanted time before (see [`wanted`]). Off (`min` 0): the path as it is.
pub fn min_layer_time(path: &Toolpath, c: &Cooling) -> Result<Toolpath, String> {
    for (v, what) in [
        (c.min, "the minimum layer time"),
        (c.ease, "the layer time to ease from"),
        (c.travel_speed, "the travel speed"),
    ] {
        if !(v.is_finite() && v >= 0.0) {
            return Err(format!("{what} must be 0 or more, got {v}"));
        }
    }
    if !(c.slowest.is_finite() && c.slowest > 0.0 && c.slowest <= 1.0) {
        return Err(format!(
            "the slowest speed is more than 0 % and at most 100 %, got {} %",
            c.slowest * 100.0
        ));
    }
    let mut out = path.clone();
    if c.min <= 0.0 || path.points.len() < 2 {
        return Ok(out);
    }
    let n = path.points.len();
    // A straight lift that lays nothing (the slow one at a print's end) keeps its own speed, like
    // a travel.
    let dry_lift = |i: usize| {
        path.flow.get(i).is_some_and(|&f| f == 0.0)
            && dist_xy(path.points[i - 1], path.points[i]) < 1e-9
    };
    let travel = |i: usize| i == 0 || path.travel.get(i).copied().unwrap_or(true) || dry_lift(i);
    // The time each point is reached, at the path's own speeds.
    let travel_speed = if c.travel_speed > 0.0 {
        c.travel_speed
    } else {
        100.0
    };
    let mut clock = vec![0.0f64; n];
    for i in 1..n {
        let d = dist3(path.points[i - 1], path.points[i]);
        let v = if travel(i) {
            travel_speed
        } else {
            path.settings(i).speed_for(path.area(i)) * path.speed_factor(i)
        };
        clock[i] = clock[i - 1] + if v > 0.0 { d / v } else { 0.0 };
    }
    let Some(mut grid) = Grid::for_path(path) else {
        return Ok(out);
    };
    // Each printing move: how long ago the plastic under it was laid (the mean over its
    // samples that have plastic under them), then its bead laid on the grid.
    let mut factor = vec![1.0f64; n];
    for i in 1..n {
        if travel(i) {
            continue;
        }
        let (a, b) = (path.points[i - 1], path.points[i]);
        let (w, h) = path.bead_of(i);
        if !(w > 0.0 && h > 0.0) {
            continue;
        }
        let steps = ((dist_xy(a, b) / grid.cell).ceil() as usize).clamp(1, 100_000);
        let at = |t: f64| -> (P3, f64) {
            (
                [
                    a[0] + (b[0] - a[0]) * t,
                    a[1] + (b[1] - a[1]) * t,
                    a[2] + (b[2] - a[2]) * t,
                ],
                clock[i - 1] + (clock[i] - clock[i - 1]) * t,
            )
        };
        let (mut sum, mut count) = (0.0, 0usize);
        let probe = (0.25 * w).max(grid.cell * 0.5);
        for k in 0..steps {
            let (m, t) = at((k as f64 + 0.5) / steps as f64);
            if let Some(laid) = grid.below(m, probe, 0.5 * h) {
                sum += t - laid;
                count += 1;
            }
        }
        if count > 0 {
            let since = sum / count as f64;
            if since > 0.0 {
                factor[i] = (since / wanted(since, c.min, c.ease)).clamp(c.slowest, 1.0);
            }
        }
        for k in 0..steps {
            let (p, tp) = at(k as f64 / steps as f64);
            let (q, tq) = at((k + 1) as f64 / steps as f64);
            grid.lay(p, q, w / 2.0, (tp + tq) / 2.0, h);
        }
    }
    // Eased along the path over five line widths either side, so the speed never jumps from one
    // move to the next (the grid reads a little differently move by move).
    let smooth = smoothed(path, &factor, &travel);
    for (i, f) in smooth.into_iter().enumerate() {
        if travel(i) {
            continue;
        }
        if let Some(v) = out.speed.get_mut(i) {
            *v *= f;
        }
    }
    Ok(out)
}

/// The printing moves' factors averaged over five line widths of path either side (by length).
fn smoothed(path: &Toolpath, factor: &[f64], travel: &dyn Fn(usize) -> bool) -> Vec<f64> {
    let n = factor.len();
    // Distance along the printing moves, and the running sum of factor × length.
    let mut along = vec![0.0f64; n];
    let mut weighted = vec![0.0f64; n];
    for i in 1..n {
        let d = if travel(i) {
            0.0
        } else {
            dist3(path.points[i - 1], path.points[i])
        };
        along[i] = along[i - 1] + d;
        weighted[i] = weighted[i - 1] + d * factor[i];
    }
    let mut out = factor.to_vec();
    let (mut lo, mut hi) = (0usize, 0usize);
    for i in 1..n {
        if travel(i) {
            continue;
        }
        let reach = 5.0 * path.bead_of(i).0;
        let mid = (along[i - 1] + along[i]) / 2.0;
        while lo + 1 < n && along[lo] < mid - reach {
            lo += 1;
        }
        lo = lo.min(i - 1);
        if hi < i {
            hi = i;
        }
        while hi + 1 < n && along[hi] < mid + reach {
            hi += 1;
        }
        let span = along[hi] - along[lo];
        if span > 1e-9 {
            out[i] = (weighted[hi] - weighted[lo]) / span;
        }
    }
    out
}

fn dist_xy(a: P3, b: P3) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

/// The bed as a grid, each cell holding the top of the last bead over it and when it was laid,
/// and the same for the layer under that one: a bead overlaps the next moves of its own layer
/// (they'd see only it), and those read the layer below instead.
struct Grid {
    x0: f64,
    y0: f64,
    cell: f64,
    nx: usize,
    ny: usize,
    top: Vec<f32>,
    when: Vec<f64>,
    under: Vec<f32>,
    under_when: Vec<f64>,
}

impl Grid {
    fn for_path(path: &Toolpath) -> Option<Grid> {
        let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        let mut finest = f64::INFINITY;
        for i in 1..path.points.len() {
            if path.travel.get(i).copied().unwrap_or(true) {
                continue;
            }
            let w = path.bead_of(i).0;
            for p in [path.points[i - 1], path.points[i]] {
                for k in 0..2 {
                    lo[k] = lo[k].min(p[k] - w);
                    hi[k] = hi[k].max(p[k] + w);
                }
            }
            if w > 0.0 {
                finest = finest.min(w);
            }
        }
        if !(finest.is_finite() && lo[0].is_finite() && hi[0] > lo[0] && hi[1] > lo[1]) {
            return None;
        }
        let (sx, sy) = (hi[0] - lo[0], hi[1] - lo[1]);
        let cell = (finest / 2.0).max((sx * sy / MAX_CELLS as f64).sqrt());
        let nx = ((sx / cell).ceil() as usize).max(1);
        let ny = ((sy / cell).ceil() as usize).max(1);
        Some(Grid {
            x0: lo[0],
            y0: lo[1],
            cell,
            nx,
            ny,
            top: vec![f32::NEG_INFINITY; nx * ny],
            when: vec![0.0; nx * ny],
            under: vec![f32::NEG_INFINITY; nx * ny],
            under_when: vec![0.0; nx * ny],
        })
    }

    fn range(
        &self,
        lo: f64,
        hi: f64,
        origin: f64,
        count: usize,
    ) -> std::ops::RangeInclusive<usize> {
        let at = |v: f64| (((v - origin) / self.cell).floor().max(0.0) as usize).min(count - 1);
        at(lo)..=at(hi)
    }

    /// When the latest bead under `p` (within `r` of it, its top at least `gap` below `p`) was
    /// laid; none: nothing under it but the bed.
    fn below(&self, p: P3, r: f64, gap: f64) -> Option<f64> {
        let mut best: Option<f64> = None;
        let limit = (p[2] - gap) as f32;
        for j in self.range(p[1] - r, p[1] + r, self.y0, self.ny) {
            let cy = self.y0 + (j as f64 + 0.5) * self.cell;
            for i in self.range(p[0] - r, p[0] + r, self.x0, self.nx) {
                let cx = self.x0 + (i as f64 + 0.5) * self.cell;
                if (cx - p[0]).hypot(cy - p[1]) > r + self.cell * 0.5 {
                    continue;
                }
                let k = j * self.nx + i;
                let laid = if self.top[k] <= limit {
                    (self.top[k], self.when[k])
                } else {
                    (self.under[k], self.under_when[k])
                };
                if laid.0 <= limit && laid.0.is_finite() {
                    best = Some(best.map_or(laid.1, |b: f64| b.max(laid.1)));
                }
            }
        }
        best
    }

    /// A bead `half` wide either side of a to b, its top at their height, laid at `t`. A cell
    /// whose top is `layer` / 2 or more below keeps that as the layer under it; one in the same
    /// layer keeps the time it was first covered.
    fn lay(&mut self, a: P3, b: P3, half: f64, t: f64, layer: f64) {
        let step = (0.5 * layer) as f32;
        let z = ((a[2] + b[2]) / 2.0) as f32;
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len2 = dx * dx + dy * dy;
        let xs = self.range(
            a[0].min(b[0]) - half,
            a[0].max(b[0]) + half,
            self.x0,
            self.nx,
        );
        let ys = self.range(
            a[1].min(b[1]) - half,
            a[1].max(b[1]) + half,
            self.y0,
            self.ny,
        );
        for j in ys {
            let cy = self.y0 + (j as f64 + 0.5) * self.cell;
            for i in xs.clone() {
                let cx = self.x0 + (i as f64 + 0.5) * self.cell;
                let s = if len2 > 1e-12 {
                    (((cx - a[0]) * dx + (cy - a[1]) * dy) / len2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let d = (cx - (a[0] + s * dx)).hypot(cy - (a[1] + s * dy));
                if d <= half {
                    let k = j * self.nx + i;
                    if self.top[k] <= z - step {
                        self.under[k] = self.top[k];
                        self.under_when[k] = self.when[k];
                        self.when[k] = t;
                    } else if !self.top[k].is_finite() {
                        self.when[k] = t;
                    }
                    // Within a layer, when it was first covered: a ring's end overlapping its
                    // start doesn't make the start look freshly laid to the layer above.
                    self.top[k] = z;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::{Quality, evaluate};

    /// A cylinder of radius `r`, 40 mm tall in 2 mm layers, 4 mm beads at 20 mm³/s (2.8 mm/s):
    /// 22 s a turn at r 10, 90 s at r 40. `layered`: ring by ring instead of a spiral.
    fn cylinder(r: f64, layered: bool) -> Toolpath {
        let print = if layered {
            "toolpath(contour(wall, 2), width: 4, layer: 2, flow: 20)"
        } else {
            "spiralize(contour(wall, 2), width: 4, flow: 20)"
        };
        let src =
            format!("a = circle({r})\nwall = loft([a, a |> move(z: 40)])\np = {print}\nprint p\n");
        let e = evaluate(&src, Quality::Final);
        let errors: Vec<String> = e.errors().map(|d| d.message.clone()).collect();
        assert!(errors.is_empty(), "{errors:?}");
        e.prints[0].path.as_ref().clone()
    }

    fn cooling(min: f64, ease: f64, slowest: f64) -> Cooling {
        Cooling {
            min,
            ease,
            slowest,
            travel_speed: 100.0,
        }
    }

    /// Seconds a layer between 10 and 30 mm up (ten layers), from the moves' own speeds.
    fn per_layer(p: &Toolpath, _first: f64) -> f64 {
        let mut t = 0.0;
        for i in 1..p.points.len() {
            let z = p.points[i][2];
            if p.travel[i] || z <= 10.0 || z > 30.0 {
                continue;
            }
            let v = p.settings(i).speed_for(p.area(i)) * p.speed_factor(i);
            t += dist3(p.points[i - 1], p.points[i]) / v;
        }
        t / 10.0
    }

    #[test]
    fn short_layers_slow_to_the_minimum() {
        for layered in [false, true] {
            let thin = cylinder(10.0, layered);
            let before = thin.stats().time_s;
            let first = before / 20.0;
            assert!(
                (per_layer(&thin, first) - 22.4).abs() < 1.5,
                "{}",
                per_layer(&thin, first)
            );
            // A hard 45 s minimum: every layer but the first takes about 45 s.
            let slow = min_layer_time(&thin, &cooling(45.0, 45.0, 0.1)).unwrap();
            let t = per_layer(&slow, first);
            assert!((t - 45.0).abs() < 3.0, "layered {layered}: {t} s a layer");
            // The same moves, only slower: none faster, the first layer as it was.
            assert_eq!(slow.points, thin.points);
            for i in 1..thin.points.len() {
                assert!(slow.speed_factor(i) <= thin.speed_factor(i) + 1e-12);
                // The start of the first layer, on the bed (the slowing eases in towards its end).
                if i < 20 {
                    assert!(
                        (slow.speed_factor(i) - thin.speed_factor(i)).abs() < 0.02,
                        "{i}"
                    );
                }
            }
            // Never slower than the floor: at 80 % it can't reach 45 s.
            let floor = min_layer_time(&thin, &cooling(45.0, 45.0, 0.8)).unwrap();
            assert!(per_layer(&floor, first) < 22.4 / 0.8 + 1.0);
            assert!(slow.speed.iter().all(|f| *f >= 0.1 - 1e-12));
        }
    }

    #[test]
    fn the_recipe_step_and_the_printer_setting_agree() {
        let src = "a = circle(10)\nwall = loft([a, a |> move(z: 40)])\np = spiralize(contour(wall, 2), width: 4, flow: 20)\nslow = p |> min_layer_time(seconds: 45, ease: 60, slowest: 0.1)\nprint slow\n";
        let e = evaluate(src, Quality::Final);
        let errors: Vec<String> = e.errors().map(|d| d.message.clone()).collect();
        assert!(errors.is_empty(), "{errors:?}");
        let by_step = e.prints[0].path.as_ref().clone();
        let thin = cylinder(10.0, false);
        let profile = crate::gcode::Profile {
            min_layer_time: 45.0,
            layer_time_ease: 60.0,
            min_layer_slowest: 10.0,
            ..crate::gcode::Profile::default()
        };
        let by_printer = crate::files::printed(&thin, &profile).unwrap();
        assert_eq!(by_step.speed, by_printer.speed);
        // Off by default: the printer's path as it is.
        let plain = crate::files::printed(&thin, &crate::gcode::Profile::default()).unwrap();
        assert_eq!(plain.speed, thin.speed);
        // The evaluation counts it in the part's time.
        let mut e = evaluate(
            "a = circle(10)\nwall = loft([a, a |> move(z: 40)])\np = spiralize(contour(wall, 2), width: 4, flow: 20)\nprint p\n",
            Quality::Final,
        );
        let before = e.prints[0].stats.time_s;
        e.cool(&profile.cooling()).unwrap();
        assert!(
            e.prints[0].stats.time_s > before * 1.6,
            "{before} → {}",
            e.prints[0].stats.time_s
        );
        assert!(std::rc::Rc::ptr_eq(&e.prints[0].path, &e.drawing.paths[0]));
    }

    #[test]
    fn long_layers_and_off_keep_their_speed() {
        let wide = cylinder(40.0, false);
        let kept = min_layer_time(&wide, &cooling(45.0, 60.0, 0.5)).unwrap();
        assert_eq!(kept.speed, wide.speed);
        let thin = cylinder(10.0, false);
        let off = min_layer_time(&thin, &cooling(0.0, 0.0, 0.5)).unwrap();
        assert_eq!(off.speed, thin.speed);
        // Eased: a 22 s layer with the slowing from 60 s down takes 45 s (it's under 30 s).
        let eased = min_layer_time(&thin, &cooling(45.0, 60.0, 0.1)).unwrap();
        let t = per_layer(&eased, thin.stats().time_s / 20.0);
        assert!((t - 45.0).abs() < 3.0, "{t}");
        assert!(min_layer_time(&thin, &cooling(45.0, 60.0, 0.0)).is_err());
        assert!(min_layer_time(&thin, &cooling(-1.0, 60.0, 0.5)).is_err());
    }

    #[test]
    fn wanted_eases_into_the_minimum() {
        // A hard minimum when ease = min.
        assert_eq!(wanted(30.0, 45.0, 45.0), 45.0);
        assert_eq!(wanted(50.0, 45.0, 45.0), 50.0);
        // Eased: from 60 s up as it is, from 30 s down exactly the minimum, smooth between.
        assert_eq!(wanted(70.0, 45.0, 60.0), 70.0);
        assert_eq!(wanted(60.0, 45.0, 60.0), 60.0);
        assert_eq!(wanted(20.0, 45.0, 60.0), 45.0);
        assert!((wanted(30.0, 45.0, 60.0) - 45.0).abs() < 1e-9);
        let mut last = 0.0;
        for k in 0..=800 {
            let t = k as f64 / 10.0;
            let w = wanted(t, 45.0, 60.0);
            assert!(w >= t - 1e-9 && w >= 45.0 - 1e-9, "{t}: {w}");
            assert!(w >= last - 1e-9, "never shorter for a longer layer: {t}");
            last = w;
        }
    }

    #[test]
    fn a_slow_lift_that_lays_nothing_keeps_its_speed() {
        let e = crate::eval::evaluate(
            "a = circle(10)\nwall = loft([a, a |> move(z: 10)])\np = spiralize(contour(wall, 2), width: 4, flow: 20)\nprint p\n",
            crate::eval::Quality::Final,
        );
        let f = crate::finish::Finish {
            lift: 5.0,
            ..Default::default()
        };
        let path = crate::finish::finish(&e.prints[0].path, &f).unwrap();
        let c = Cooling {
            min: 600.0,
            ease: 600.0,
            slowest: 0.5,
            travel_speed: 100.0,
        };
        let slowed = min_layer_time(&path, &c).unwrap();
        let last = path.points.len() - 1;
        assert_eq!(slowed.speed[last], path.speed[last]);
        assert!(slowed.speed[last - 1] < path.speed[last - 1]);
    }
}
