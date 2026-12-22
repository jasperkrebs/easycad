//! How a print ends (the printer settings' `finish`), for a laggy extruder that keeps pushing
//! after the G-code stops asking: a pellet screw. A straight lift off the last bead pulls the
//! ooze up into a point, and a ramp down to nothing ploughs the extra plastic along the rim.
//! Instead, like a slicer:
//!
//! - **coast**: the last `coast` mm of the print laid without extruding, at its speed, so the
//!   pressure left in the screw lays the end of the bead;
//! - **retract**: optionally `retract` mm³ pulled back where the coast ends, pushed out again
//!   before the next extruding move (the next copy);
//! - **wipe**: `wipe` mm back along the bead just laid, at its height, smoothing its end;
//! - **exit**: on back along it for `exit` mm, rising `rise` mm on the way and drifting
//!   `inward` mm towards the middle of the last layer (negative: outward), so what's left of
//!   the string breaks sideways onto the rim (or inside a vase), not up into a point.
//!
//! - **lift**: straight up `lift` mm at `lift_speed`, slowly, drawing the plastic between nozzle
//!   and bead out into a thin neck;
//! - **wait**: `wait` s there with the fan on: the thin neck sets long before the bead does;
//! - **snap**: `snap` mm level at the travel speed, straight on the way the line was going, so
//!   the neck breaks and what's left of it points along the line.
//!
//! The wipe, the exit and the snap are travel moves. Each copy on the bed ends this way, then travels on.

use crate::geom::dist3;
use crate::toolpath::{Event, EventKind, Toolpath};
use serde::Deserialize;

/// The end of a print (all 0: as the recipe ends it).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Finish {
    /// The print's last this many mm laid without extruding.
    pub coast: f64,
    /// Then this many mm back along the last bead, at its height, mm.
    pub wipe: f64,
    /// Then this many mm on back along it, rising `rise` mm.
    pub exit: f64,
    pub rise: f64,
    /// Drifting this far towards the middle of the last layer over the exit, mm (negative: out).
    pub inward: f64,
    /// Pulled back where the coast ends, mm³ (0: none), at `retract_speed` mm³/s.
    pub retract: f64,
    pub retract_speed: f64,
    /// Then straight up this many mm, at `lift_speed` mm/s, drawing out a thin neck.
    pub lift: f64,
    pub lift_speed: f64,
    /// Then this many seconds with the nozzle still, the neck setting.
    pub wait: f64,
    /// Then this many mm level at the travel speed, on the way the line was going.
    pub snap: f64,
}

impl Default for Finish {
    fn default() -> Self {
        Finish {
            coast: 0.0,
            wipe: 0.0,
            exit: 0.0,
            rise: 0.0,
            inward: 0.0,
            retract: 0.0,
            retract_speed: 50.0,
            lift: 0.0,
            lift_speed: 2.0,
            wait: 0.0,
            snap: 0.0,
        }
    }
}

/// The most any of the lengths may be, mm.
const MAX_LENGTH: f64 = 1000.0;
/// The longest wait, s (as long as a dwell may be).
const MAX_WAIT: f64 = 600.0;

impl Finish {
    /// Whether it changes anything.
    pub fn active(&self) -> bool {
        [
            self.coast,
            self.wipe,
            self.exit,
            self.retract,
            self.lift,
            self.wait,
            self.snap,
        ]
        .iter()
        .any(|&v| v > 0.0)
    }

    fn check(&self) -> Result<(), String> {
        for (v, what) in [
            (self.coast, "coast"),
            (self.wipe, "wipe"),
            (self.exit, "exit"),
            (self.rise, "exit's rise"),
            (self.retract, "retract"),
            (self.lift, "lift"),
            (self.snap, "snap"),
        ] {
            if !(v.is_finite() && (0.0..=MAX_LENGTH).contains(&v)) {
                return Err(format!(
                    "the end of the print's {what} must be between 0 and {MAX_LENGTH}, got {v}"
                ));
            }
        }
        if !(self.inward.is_finite() && self.inward.abs() <= MAX_LENGTH) {
            return Err(format!(
                "the end of the print's drift inward must be between −{MAX_LENGTH} and {MAX_LENGTH}, got {}",
                self.inward
            ));
        }
        if self.retract > 0.0 && !(self.retract_speed.is_finite() && self.retract_speed > 0.0) {
            return Err(format!(
                "the retract speed must be more than 0 mm³/s, got {}",
                self.retract_speed
            ));
        }
        if !(self.wait.is_finite() && (0.0..=MAX_WAIT).contains(&self.wait)) {
            return Err(format!(
                "the end of the print's wait must be between 0 and {MAX_WAIT} s, got {}",
                self.wait
            ));
        }
        if self.lift > 0.0 && !(self.lift_speed.is_finite() && self.lift_speed >= 0.1) {
            return Err(format!(
                "the end's lift speed must be at least 0.1 mm/s, got {}",
                self.lift_speed
            ));
        }
        Ok(())
    }

    /// The header line describing it, when it's on.
    pub fn describe(&self) -> Option<String> {
        self.active().then(|| {
            let mut s = format!(
                "the end: coast {} mm, wipe {} mm, exit {} mm rising {} mm, {} mm inward",
                crate::gcode::num(self.coast),
                crate::gcode::num(self.wipe),
                crate::gcode::num(self.exit),
                crate::gcode::num(self.rise),
                crate::gcode::num(self.inward)
            );
            if self.retract > 0.0 {
                s.push_str(&format!(
                    ", retract {} mm³",
                    crate::gcode::num(self.retract)
                ));
            }
            if self.lift > 0.0 || self.wait > 0.0 || self.snap > 0.0 {
                s.push_str(&format!(
                    ", lift {} mm, wait {} s, snap {} mm",
                    crate::gcode::num(self.lift),
                    crate::gcode::num(self.wait),
                    crate::gcode::num(self.snap)
                ));
            }
            s
        })
    }
}

/// `path` ending as `f` says. Travels after its last extruding move (none in a recipe's print, as
/// a rule) are dropped: the exit replaces them; events there come after it.
pub fn finish(path: &Toolpath, f: &Finish) -> Result<Toolpath, String> {
    f.check()?;
    if !f.active() {
        return Ok(path.clone());
    }
    let extrudes = |i: usize| i > 0 && !path.travel.get(i).copied().unwrap_or(true);
    let Some(last) = (1..path.points.len()).rev().find(|&i| extrudes(i)) else {
        return Ok(path.clone());
    };
    let mut out = path.clone();
    out.truncate(last + 1);
    let own_events = out.events.len();
    // The coast: the moves ending within `coast` of the end, laid without extruding. Whole
    // moves (a print's are a few mm at most), so the coast is at least as long as asked.
    if f.coast > 0.0 {
        let mut left = f.coast;
        let mut i = last;
        while i > 0 && extrudes(i) && left > 0.0 {
            left -= dist3(path.points[i - 1], path.points[i]);
            if let Some(flow) = out.flow.get_mut(i) {
                *flow = 0.0;
            }
            i -= 1;
        }
    }
    if f.retract > 0.0 {
        out.events.push(Event {
            after: last,
            kind: EventKind::Retract {
                volume: f.retract,
                speed: f.retract_speed,
            },
        });
    }
    // Back along the bead: the points of the moves before the end, as far as they're printed.
    let mut back = vec![path.points[last]];
    let mut i = last;
    let mut along = 0.0;
    while i > 0 && extrudes(i) && along < f.wipe + f.exit {
        along += dist3(path.points[i], path.points[i - 1]);
        back.push(path.points[i - 1]);
        i -= 1;
    }
    let end = path.points[last];
    let z = end[2];
    // The middle of the last layer, for the drift inward.
    let from = path.layer_starts.last().copied().unwrap_or(0).min(last);
    let layer: Vec<usize> = (from.max(1)..=last).filter(|&k| extrudes(k)).collect();
    let n = layer.len().max(1) as f64;
    let mid = layer.iter().fold([0.0, 0.0], |m, &k| {
        [m[0] + path.points[k][0] / n, m[1] + path.points[k][1] / n]
    });
    let part = path.part.get(last).copied().unwrap_or(0);
    let total = f.wipe + f.exit;
    let mut walked = 0.0;
    let mut prev = end;
    // Each point back along the bead up to `total`, the last one cut where `total` ends.
    let mut stops: Vec<([f64; 3], f64)> = Vec::new();
    for p in back.iter().skip(1) {
        let d = dist3([prev[0], prev[1], 0.0], [p[0], p[1], 0.0]);
        if walked + d >= total {
            let t = if d > 1e-12 { (total - walked) / d } else { 0.0 };
            let q = [
                prev[0] + (p[0] - prev[0]) * t,
                prev[1] + (p[1] - prev[1]) * t,
                0.0,
            ];
            stops.push((q, total));
            break;
        }
        walked += d;
        stops.push((*p, walked));
        prev = *p;
    }
    // A bead shorter than the wipe and the exit: what there is of them.
    let ramp = |s: f64| {
        if f.exit > 0.0 {
            ((s - f.wipe) / f.exit).clamp(0.0, 1.0)
        } else {
            0.0
        }
    };
    let mut wipe_end_added = false;
    let mut last_s = 0.0;
    for (p, s) in stops {
        // A point where the wipe turns into the exit, so the climb starts there.
        if !wipe_end_added && f.exit > 0.0 && s > f.wipe && last_s < f.wipe && f.wipe > 0.0 {
            // Interpolated between the previous stop and this one.
            let prev_pt = out.points.last().copied().unwrap_or(end);
            let t = (f.wipe - last_s) / (s - last_s).max(1e-12);
            out.push_travel(
                [
                    prev_pt[0] + (p[0] - prev_pt[0]) * t,
                    prev_pt[1] + (p[1] - prev_pt[1]) * t,
                    z,
                ],
                part,
            );
            wipe_end_added = true;
        }
        let r = ramp(s);
        let mut q = [p[0], p[1], z + f.rise * r];
        let (dx, dy) = (mid[0] - p[0], mid[1] - p[1]);
        let d = (dx * dx + dy * dy).sqrt();
        if d > 1e-9 && f.inward != 0.0 {
            // Never past the middle.
            let m = (f.inward * r).min(d);
            q[0] += dx / d * m;
            q[1] += dy / d * m;
        }
        out.push_travel(q, part);
        last_s = s;
    }
    // Straight up, slowly: a move at a set speed that extrudes nothing (a travel move has only
    // the travel speed).
    if f.lift > 0.0 {
        let from = out.points.last().copied().unwrap_or(end);
        out.push_travel([from[0], from[1], from[2] + f.lift], part);
        let i = out.points.len() - 1;
        let feed = out.settings(i).feed_for(out.area(i));
        if feed.is_finite() && feed > 0.0 {
            out.travel[i] = false;
            out.flow[i] = 0.0;
            out.speed[i] = f.lift_speed * 60.0 / feed;
        }
    }
    if f.wait > 0.0 {
        out.events.push(Event {
            after: out.points.len() - 1,
            kind: EventKind::Dwell(f.wait),
        });
    }
    if f.snap > 0.0
        && let Some(d) = heading(path, last)
    {
        let from = out.points.last().copied().unwrap_or(end);
        out.push_travel(
            [from[0] + d[0] * f.snap, from[1] + d[1] * f.snap, from[2]],
            part,
        );
    }
    // Events after the print's end (a recipe's last fan change) come after the exit.
    let end_index = out.points.len().saturating_sub(1);
    for e in out.events.iter_mut().take(own_events) {
        if e.after > last {
            e.after = end_index;
        }
    }
    Ok(out)
}

/// The way the line is going, level, where it ends at point `last` (a unit vector): over its
/// last few millimetres, so one tiny move doesn't set it. `None` when it only goes up or down.
fn heading(path: &Toolpath, last: usize) -> Option<[f64; 2]> {
    let end = path.points[last];
    let mut i = last;
    while i > 0 && !path.travel.get(i).copied().unwrap_or(true) {
        i -= 1;
        let (dx, dy) = (end[0] - path.points[i][0], end[1] - path.points[i][1]);
        let d = dx.hypot(dy);
        if d >= 0.5 {
            return Some([dx / d, dy / d]);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::{Quality, evaluate};

    /// A 20 mm cylinder (63 mm round), 10 mm tall in 2 mm layers, centred on the origin.
    fn vase() -> Toolpath {
        let e = evaluate(
            "a = circle(10)\nwall = loft([a, a |> move(z: 10)])\np = spiralize(contour(wall, 2), width: 4, flow: 20)\nprint p\n",
            Quality::Final,
        );
        e.prints[0].path.as_ref().clone()
    }

    fn last_extruding(p: &Toolpath) -> usize {
        (1..p.points.len()).rev().find(|&i| !p.travel[i]).unwrap()
    }

    #[test]
    fn off_changes_nothing() {
        let one = vase();
        assert_eq!(finish(&one, &Finish::default()).unwrap(), one);
    }

    #[test]
    fn the_coast_lays_the_last_millimetres_without_extruding() {
        let one = vase();
        let f = Finish {
            coast: 10.0,
            ..Finish::default()
        };
        let out = finish(&one, &f).unwrap();
        let last = last_extruding(&out);
        let (mut dry, mut wet_before) = (0.0, false);
        for i in (1..=last).rev() {
            let d = dist3(out.points[i - 1], out.points[i]);
            if out.flow[i] == 0.0 {
                assert!(!wet_before, "the coast is one stretch at the end");
                dry += d;
            } else {
                wet_before = true;
            }
        }
        assert!((10.0..13.0).contains(&dry), "{dry}");
        // At the print's speed: still printing moves, no travel added.
        assert_eq!(out.points.len(), one.points.len());
        assert!(out.stats().volume_mm3 < one.stats().volume_mm3);
    }

    #[test]
    fn the_wipe_and_exit_go_back_along_the_rim_rising_and_inward() {
        let one = vase();
        let f = Finish {
            wipe: 10.0,
            exit: 20.0,
            rise: 5.0,
            inward: 3.0,
            ..Finish::default()
        };
        let out = finish(&one, &f).unwrap();
        let last = last_extruding(&out);
        let end = out.points[last];
        let tail = &out.points[last + 1..];
        assert!(!tail.is_empty() && out.travel[last + 1..].iter().all(|&t| t));
        // The wipe at the bead's height, on the rim (radius ~10).
        let r = |p: &[f64; 3]| (p[0] * p[0] + p[1] * p[1]).sqrt();
        let mut walked = 0.0;
        let mut prev = end;
        for p in tail {
            walked += ((p[0] - prev[0]).powi(2) + (p[1] - prev[1]).powi(2)).sqrt();
            prev = *p;
            if walked <= 10.0 + 1e-9 {
                assert!((p[2] - end[2]).abs() < 1e-9, "{p:?}");
                assert!((r(p) - r(&end)).abs() < 0.2, "{p:?}");
            }
        }
        // 10 + 20 mm back along the rim, less where the exit drifts in (a smaller circle).
        assert!((25.0..30.5).contains(&walked), "{walked}");
        // The exit ends 5 up and 3 in, never lower than the bead.
        let fin = *tail.last().unwrap();
        assert!((fin[2] - end[2] - 5.0).abs() < 1e-9, "{fin:?}");
        assert!((r(&end) - r(&fin) - 3.0).abs() < 0.2, "{fin:?}");
        assert!(tail.iter().all(|p| p[2] >= end[2] - 1e-9));
        // It goes back the way it came: the first move of the wipe heads to the point before.
        let before = out.points[last - 1];
        let (a, b) = (
            [tail[0][0] - end[0], tail[0][1] - end[1]],
            [before[0] - end[0], before[1] - end[1]],
        );
        assert!(a[0] * b[0] + a[1] * b[1] > 0.0);
    }

    #[test]
    fn the_retract_comes_where_the_coast_ends() {
        let one = vase();
        let f = Finish {
            coast: 5.0,
            retract: 2.0,
            ..Finish::default()
        };
        let out = finish(&one, &f).unwrap();
        let last = last_extruding(&out);
        assert!(out.events.iter().any(|e| e.after == last
            && e.kind
                == EventKind::Retract {
                    volume: 2.0,
                    speed: 50.0
                }));
    }

    #[test]
    fn the_snap_lifts_slowly_waits_then_goes_on_the_way_the_line_went() {
        let one = vase();
        let f = Finish {
            coast: 5.0,
            retract: 2.0,
            lift: 5.0,
            lift_speed: 2.0,
            wait: 12.0,
            snap: 80.0,
            ..Finish::default()
        };
        let out = finish(&one, &f).unwrap();
        let last = last_extruding(&one);
        let end = one.points[last];
        assert_eq!(out.points.len(), last + 3);
        let (up, away) = (out.points[last + 1], out.points[last + 2]);
        assert_eq!(up, [end[0], end[1], end[2] + 5.0]);
        assert!(out.flow[last + 1] == 0.0 && !out.travel[last + 1] && out.travel[last + 2]);
        // Level, 80 mm, onwards: the same way as the line's last move.
        assert_eq!(away[2], up[2]);
        let d = [away[0] - up[0], away[1] - up[1]];
        assert!((d[0].hypot(d[1]) - 80.0).abs() < 1e-9);
        let b = one.points[last - 1];
        let m = [end[0] - b[0], end[1] - b[1]];
        let cos = (d[0] * m[0] + d[1] * m[1]) / (80.0 * m[0].hypot(m[1]));
        assert!(cos > 0.99, "{cos}");
        // In the G-code: retract, up at 2 mm/s, wait, then off at the travel speed.
        let g = crate::gcode::write(&out, &crate::gcode::Profile::default(), "test")
            .unwrap()
            .text;
        let at = |s: &str| g.rfind(s).unwrap_or_else(|| panic!("no {s}"));
        let lift = g
            .lines()
            .find(|l| l.contains("E0.00000 F120") && l.starts_with("G1"))
            .expect("a lift at 2 mm/s");
        assert!(at("; retract") < at(lift));
        assert!(at(lift) < at("G4 P12000 ; dwell"));
        assert!(at("G4 P12000 ; dwell") < at("G0 X"));
        assert!(!g[at("; retract")..].contains("unretract"));
    }

    #[test]
    fn bad_settings_are_refused() {
        let one = vase();
        for f in [
            Finish {
                wipe: -1.0,
                ..Finish::default()
            },
            Finish {
                exit: f64::NAN,
                ..Finish::default()
            },
            Finish {
                retract: 1.0,
                retract_speed: 0.0,
                ..Finish::default()
            },
            Finish {
                lift: 5.0,
                lift_speed: 0.0,
                ..Finish::default()
            },
            Finish {
                wait: 601.0,
                ..Finish::default()
            },
        ] {
            assert!(finish(&one, &f).is_err());
        }
    }
}
