//! Tuning a finished toolpath, the way EasyGCode tunes its walls: speeds and extrusion that
//! change from zone to zone, speed that ramps up at a set acceleration, fan levels and dwells,
//! and spikes (EasyGCode's staples) pulled out of the wall. Each takes fields, so where things
//! happen is written in the recipe (a height, a band around the seam, a distance from a curve).

use crate::curve::Curve;
use crate::field::Field;
use crate::geom::{P3, dist3, lerp3, sub3, unit3};
use crate::surface::Surface;
use crate::toolpath::{Event, EventKind, MAX_PATH_POINTS, Settings, Toolpath};

/// A field's value at `p`, or a message naming it.
fn value(field: &Field, p: P3, what: &str) -> Result<f64, String> {
    let v = field.at(p);
    if v.is_finite() {
        Ok(v)
    } else {
        Err(format!(
            "`{what}` has no value at ({:.2}, {:.2}, {:.2})",
            p[0], p[1], p[2]
        ))
    }
}

/// The middle of the move that ends at point `i`.
fn middle(path: &Toolpath, i: usize) -> P3 {
    let p = path.points.get(i).copied().unwrap_or([0.0; 3]);
    match i.checked_sub(1).and_then(|k| path.points.get(k)) {
        Some(q) => lerp3(*q, p, 0.5),
        None => p,
    }
}

fn is_travel(path: &Toolpath, i: usize) -> bool {
    i == 0 || path.travel.get(i).copied().unwrap_or(true)
}

/// Every printing move's speed and extrusion multiplied by the fields' values at its middle:
/// slower bumps, a faster wall, a flow that ramps over a fillet, more plastic where a wall
/// leans out. Travels are left alone.
pub fn adjust(path: &Toolpath, speed: &Field, extrude: &Field) -> Result<Toolpath, String> {
    let mut out = path.clone();
    for i in 0..out.points.len() {
        if is_travel(path, i) {
            continue;
        }
        let m = middle(path, i);
        let (s, e) = (value(speed, m, "speed")?, value(extrude, m, "extrude")?);
        if s <= 0.0 {
            return Err(format!(
                "`speed` must be more than 0 everywhere, but it's {s} at ({:.2}, {:.2}, {:.2})",
                m[0], m[1], m[2]
            ));
        }
        if e < 0.0 {
            return Err(format!(
                "`extrude` can't be negative, but it's {e} at ({:.2}, {:.2}, {:.2})",
                m[0], m[1], m[2]
            ));
        }
        if let Some(v) = out.speed.get_mut(i) {
            *v *= s;
        }
        if let Some(f) = out.flow.get_mut(i) {
            *f *= e;
        }
    }
    Ok(out)
}

/// Slower where a squeezed overhang brings the layers closer: each printing move's speed × (1 −
/// `by` · (1 − rise / layer)), where rise is the gap under the nozzle (the deposit simulation's)
/// and layer the move's planned layer (its bead's height, at least its part's layer). A turn squeezed to 5 % of the layer runs at 5 % of
/// the speed with `by` 1, at 52.5 % with `by` 0.5; full layers keep their speed. Travels, moves on
/// the bed and moves easing the flow in or out (a spiral's start and closing turns) are left alone. `by` is 0 to 1.
pub fn slow_overhangs(path: &Toolpath, by: f64) -> Result<Toolpath, String> {
    if !(0.0..=1.0).contains(&by) {
        return Err(format!("`by` is 0 to 1 (0 % to 100 %), got {by}"));
    }
    let mut out = path.clone();
    if by == 0.0 {
        return Ok(out);
    }
    let (beads, _) = crate::deposit::simulate(&[path], &[None], 1.0)?;
    let Some(b) = beads.first() else {
        return Ok(out);
    };
    for i in 0..out.points.len() {
        // Not where the flow eases in or out with the gap (a spiral's start and closing turns: no
        // overhang), nor under half a bead.
        if is_travel(path, i) {
            continue;
        }
        let flow = |k: usize| path.flow.get(k).copied().unwrap_or(1.0);
        let eases = |k: usize| !is_travel(path, k) && (flow(k) - flow(k - 1)).abs() > 1e-9;
        if eases(i) || (i + 1 < path.points.len() && eases(i + 1)) || flow(i) < 0.5 {
            continue;
        }
        // The planned layer: the bead's own height, or the part's layer where the beads were
        // thinned with the layers (a squeeze extruded for its own rise).
        let layer = path.bead_of(i).1.max(path.settings(i).layer);
        let gap = f64::from(b.gaps.get(i).copied().unwrap_or(f32::NAN));
        // On the bed (the first turn rising off it) there's no overhang either.
        let on_bed = middle(path, i)[2] - gap < 1e-6;
        if on_bed || !(layer > 0.0 && gap.is_finite()) {
            continue;
        }
        // The simulation reads a full layer a percent or two short: a straight wall keeps its speed.
        let ratio = gap / layer;
        let ratio = if ratio > 0.97 { 1.0 } else { ratio.max(0.05) };
        if let Some(v) = out.speed.get_mut(i) {
            *v *= 1.0 - by * (1.0 - ratio);
        }
    }
    Ok(out)
}

/// Every point raised by the field's value there, in mm, with each move's extrusion left as it
/// was: the bead is laid as before, only from higher up, so it is squeezed less onto the layer
/// below and bonds more weakly. A coil lamp prints its released layers this way (weak adhesion
/// where it opens, `docs/coil.md`). The field is read at each point where it was before lifting,
/// so a band of `z` lifts exactly the points in it. A lift that grows by a set amount every layer
/// leaves every layer of a band that much further from the one below (the coil lamp's released
/// layers), the layers above carrying on at the raised height. Lifts are 0 to 500 mm: never down,
/// where the nozzle would dig into the layer below.
pub fn lift(path: &Toolpath, z: &Field) -> Result<Toolpath, String> {
    let mut out = path.clone();
    for (i, p) in out.points.iter_mut().enumerate() {
        let at = path.points.get(i).copied().unwrap_or(*p);
        let d = value(z, at, "z")?;
        if !(0.0..=500.0).contains(&d) {
            return Err(format!(
                "`z` must be 0 to 500 mm everywhere, but it's {d} at ({:.2}, {:.2}, {:.2})",
                at[0], at[1], at[2]
            ));
        }
        p[2] += d;
    }
    Ok(out)
}

/// Every point moved sideways by the fields' values there, in mm, its height and each move's plastic
/// per mm left as they were: a printed line swung out of its way at one place (the coil lamp's
/// bumps on one turn, `docs/coil.md`), where the curves it was made from can only change from
/// turn to turn. The fields are read at each point where it was. At most 100 mm either way.
pub fn nudge(path: &Toolpath, x: &Field, y: &Field) -> Result<Toolpath, String> {
    let mut out = path.clone();
    for (i, p) in out.points.iter_mut().enumerate() {
        let at = path.points.get(i).copied().unwrap_or(*p);
        let d = [value(x, at, "x")?, value(y, at, "y")?];
        for (axis, (c, d)) in p.iter_mut().zip(d).enumerate() {
            if d.abs() > 100.0 {
                return Err(format!(
                    "`{}` must be -100 to 100 mm everywhere, but it's {d} at ({:.2}, {:.2}, {:.2})",
                    if axis == 0 { "x" } else { "y" },
                    at[0],
                    at[1],
                    at[2]
                ));
            }
            *c += d;
        }
    }
    Ok(out)
}

/// What a brim is made of (`brim`): how many rings, their bead (0: the path's own first bead),
/// their flow (0: the path's own) and extrusion (1: as planned), and how high to travel between
/// the brim and the path (0: twice the brim's layer, EasyGCode's).
#[derive(Debug, Clone, Copy)]
pub struct BrimSpec {
    pub lines: usize,
    pub width: f64,
    pub layer: f64,
    pub flow: f64,
    pub extrusion: f64,
    pub clear: f64,
}

/// The outline of a toolpath's first turn on the bed, in XY: its printing points from the first
/// one until it comes back round to where it started (a ring closing, a spiral's first turn), or
/// to the end of its first layer. `None` when it has too few printing points to go round.
pub fn first_outline(path: &Toolpath) -> Option<(Vec<P3>, f64)> {
    let start = (1..path.points.len()).find(|&i| !path.travel.get(i).copied().unwrap_or(true))?;
    let width = path
        .parts
        .get(usize::from(path.part.get(start).copied().unwrap_or(0)))?
        .width;
    let end_layer = path
        .layer_starts
        .iter()
        .copied()
        .find(|&s| s > start)
        .unwrap_or(path.points.len());
    let first = path.points[start - 1];
    let mut out = vec![[first[0], first[1], 0.0]];
    let mut along = 0.0;
    for i in start..end_layer.min(path.points.len()) {
        if path.travel.get(i).copied().unwrap_or(true) {
            break;
        }
        let (a, b) = (path.points[i - 1], path.points[i]);
        along += (b[0] - a[0]).hypot(b[1] - a[1]);
        let home = (b[0] - first[0]).hypot(b[1] - first[1]);
        if along > 3.0 * width && home < 0.5 * width {
            break;
        }
        out.push([b[0], b[1], 0.0]);
    }
    (out.len() >= 3).then_some((out, width))
}

/// Rings round the first turn of `path`, outermost first, each starting beside the path's
/// start, printed before it as a print aid (`aid`) and joined to it (`join`): a brim for any
/// print. The innermost ring touches the path's first bead (half its width and half the brim's
/// out from its middle); each ring further out is one brim width more. The rings go the
/// EasyGCode way, each point along its corner's bisector, cutting out the small loops a notch
/// tighter than the offset makes.
pub fn brim(path: &Toolpath, spec: BrimSpec, max_points: usize) -> Result<Toolpath, String> {
    if spec.lines == 0 {
        return Ok(path.clone());
    }
    if spec.lines > 200 {
        return Err(format!("`lines` must be 1 to 200, got {}", spec.lines));
    }
    let Some((outline, path_width)) = first_outline(path) else {
        return Err("the toolpath has no first turn to put a brim round".into());
    };
    let first = path
        .parts
        .first()
        .ok_or("the toolpath has no bead to take the brim's from")?;
    let width = if spec.width > 0.0 {
        spec.width
    } else {
        first.width
    };
    let layer = if spec.layer > 0.0 {
        spec.layer
    } else {
        first.layer
    };
    if !(spec.extrusion.is_finite() && spec.extrusion > 0.0 && spec.extrusion <= 5.0) {
        return Err(format!(
            "`extrusion` must be more than 0 and at most 5 (500 %), got {}",
            spec.extrusion
        ));
    }
    let settings = if spec.flow > 0.0 {
        Settings::with_flow(width, layer, spec.flow)?
    } else {
        match first.flow {
            Some(q) => Settings::with_flow(width, layer, q)?,
            None => Settings::new(width, layer, first.speed)?,
        }
    };
    let outline = Curve::new(outline, true);
    let rings: Vec<Curve> = (0..spec.lines)
        .rev()
        .map(|k| outline.offset_bisector_trimmed(path_width / 2.0 + width / 2.0 + k as f64 * width))
        .collect();
    let refs: Vec<&Curve> = rings.iter().collect();
    let mut brim = crate::toolpath::from_curves(&refs, settings, max_points)?;
    for f in &mut brim.flow {
        *f *= spec.extrusion;
    }
    for s in &mut brim.parts {
        s.aid = true;
    }
    let clear = if spec.clear > 0.0 {
        spec.clear
    } else {
        2.0 * layer
    };
    crate::toolpath::join(&[&brim, path], clear, 0.0, false, max_points)
}

/// The same moves extruded for another bead: `width` × `layer` (0 keeps each). Nothing moves;
/// only how much plastic each move gets, and at a set flow its speed, change. The layer is a
/// height for extrusion only: stacking and hops still go by the toolpath's own layer height.
/// Plain numbers set every part's bead; fields are read at the middle of each move, so a bead
/// can blend from one size into another a little at every move (a flat bottom's into a wall's).
pub fn bead(path: &Toolpath, width: &Field, layer: &Field) -> Result<Toolpath, String> {
    if let (Some(w), Some(l)) = (width.as_constant(), layer.as_constant()) {
        if w < 0.0 || l < 0.0 {
            return Err("`width` and `layer` must be 0 (keep) or more".into());
        }
        let parts = path
            .parts
            .iter()
            .map(|s| {
                let width = if w > 0.0 { w } else { s.width };
                let layer = if l > 0.0 { l } else { s.layer };
                // Checks the new bead (and its speed at a set flow), but keeps the part's layer.
                Settings::from_inputs(width, layer, s.speed, s.flow.unwrap_or(0.0))?;
                Settings::from_inputs(width, s.layer, s.speed, s.flow.unwrap_or(0.0))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut out = Toolpath {
            parts,
            ..path.clone()
        };
        for i in 0..out.points.len() {
            let travel = is_travel(path, i);
            if let Some(slot) = out.width.get_mut(i).filter(|_| w > 0.0) {
                *slot = 0.0; // the part's new width
            }
            if let Some(slot) = out.height.get_mut(i).filter(|_| l > 0.0) {
                *slot = if travel { 0.0 } else { l };
            }
        }
        return Ok(out);
    }
    let mut out = path.clone();
    for i in 0..out.points.len() {
        if is_travel(path, i) {
            continue;
        }
        let m = middle(path, i);
        let (w, l) = (value(width, m, "width")?, value(layer, m, "layer")?);
        let at = format!("({:.2}, {:.2}, {:.2})", m[0], m[1], m[2]);
        if w < 0.0 || l < 0.0 {
            return Err(format!(
                "`width` and `layer` must be 0 (keep) or more, but they're {w} and {l} at {at}"
            ));
        }
        let (own_w, own_l) = path.bead_of(i);
        let (w, l) = (
            if w > 0.0 { w } else { own_w },
            if l > 0.0 { l } else { own_l },
        );
        // Checks the bead (and its speed at a set flow).
        let s = path.settings(i);
        Settings::from_inputs(w, l, s.speed, s.flow.unwrap_or(0.0))
            .map_err(|e| format!("{e} at {at}"))?;
        if let Some(slot) = out.width.get_mut(i) {
            *slot = w;
        }
        if let Some(slot) = out.height.get_mut(i) {
            *slot = l;
        }
    }
    Ok(out)
}

/// The speed (mm/s) of move `i`.
fn speed_of(path: &Toolpath, i: usize) -> f64 {
    path.settings(i).speed_for(path.area(i)) * path.speed_factor(i)
}

/// Speed that can only rise at `acceleration` (mm/s²), as EasyGCode ramps its spike and hanger
/// feeds: wherever a printing move is faster than the one before, the stretch that follows at
/// that speed (as far as it takes to get there: (v₁² − v₀²) / 2a) is cut into 8 equal pieces,
/// each as fast as the acceleration allows by its end. Slowing down is left to the printer.
pub fn accelerate(
    path: &Toolpath,
    acceleration: f64,
    max_points: usize,
) -> Result<Toolpath, String> {
    if !(acceleration.is_finite() && acceleration > 0.0) {
        return Err(format!(
            "`acceleration` must be more than 0 mm/s², got {acceleration}"
        ));
    }
    const PIECES: f64 = 8.0;
    let n = path.points.len();
    let mut out = path.emptied();
    let mut new_index = Vec::with_capacity(n);
    let mut starts = path.layer_starts.iter().peekable();
    // The ramp under way: the speed it starts from, the speed it heads for, how far it has come
    // and how far it needs.
    let mut ramp: Option<(f64, f64, f64, f64)> = None;
    let mut prev_speed: Option<f64> = None;
    let copy = |out: &mut Toolpath, i: usize, p: P3, factor: f64| {
        out.points.push(p);
        out.travel.push(path.travel.get(i).copied().unwrap_or(true));
        out.flow.push(path.flow.get(i).copied().unwrap_or(0.0));
        out.turn.push(path.turn.get(i).copied().unwrap_or(0.0));
        out.part.push(path.part.get(i).copied().unwrap_or(0));
        out.height.push(path.height.get(i).copied().unwrap_or(0.0));
        out.width.push(path.width.get(i).copied().unwrap_or(0.0));
        out.speed.push(factor);
    };
    for i in 0..n {
        if starts.peek() == Some(&&i) {
            out.layer_starts.push(out.points.len());
            starts.next();
        }
        let p = path.points[i];
        let factor = path.speed_factor(i);
        if is_travel(path, i) {
            ramp = None;
            copy(&mut out, i, p, factor);
            new_index.push(out.points.len() - 1);
            continue;
        }
        let v = speed_of(path, i);
        if let Some(v0) = prev_speed
            && v > v0 * (1.0 + 1e-9)
        {
            ramp = Some((v0, v, 0.0, (v * v - v0 * v0) / (2.0 * acceleration)));
        }
        prev_speed = Some(v);
        let Some((v0, v1, done, need)) = ramp.filter(|r| (v - r.1).abs() <= 1e-9 * r.1) else {
            ramp = None;
            copy(&mut out, i, p, factor);
            new_index.push(out.points.len() - 1);
            continue;
        };
        // The ramp is cut into 8 equal pieces; each runs at the speed reached by its end.
        let piece_end = |d: f64| (need * ((d / need * PIECES - 1e-9).ceil() / PIECES)).min(need);
        let speed_at = |d: f64| (v0 * v0 + 2.0 * acceleration * piece_end(d)).sqrt().min(v1);
        let q = path.points[i - 1];
        let len = dist3(q, p);
        let mut k = (done / need * PIECES + 1e-9).floor() + 1.0;
        while k < PIECES {
            let mark = need * k / PIECES - done;
            if mark >= len - 1e-9 {
                break;
            }
            if mark > 1e-9 {
                copy(
                    &mut out,
                    i,
                    lerp3(q, p, mark / len),
                    factor * speed_at(done + mark) / v1,
                );
            }
            k += 1.0;
        }
        let end = done + len;
        copy(&mut out, i, p, factor * speed_at(end.min(need)) / v1);
        new_index.push(out.points.len() - 1);
        ramp = (end < need - 1e-9).then_some((v0, v1, end, need));
        if out.points.len() > max_points.min(MAX_PATH_POINTS) {
            return Err("the ramps need too many points; use a higher acceleration".into());
        }
    }
    out.copy_events(path, &|i| new_index.get(i).copied());
    Ok(out)
}

/// Speed that rises no faster than `acceleration` and falls no faster than `deceleration`
/// (mm/s²; 0: at once): before a slower move the line eases down to it, after one it eases back
/// up, and where two slow moves are too close
/// for the full speed it only gets as fast as it can and eases down again. Within each unbroken
/// run of printing moves, the speed allowed at a place is the lowest of its move's own, what
/// it can reach from every slower place before it, and what it can still slow down from to
/// every slower place after it. That is printed in steps: 8 on each move between the slowest
/// it's allowed (at one of its ends) and its own speed, each piece at the step at or just above
/// what's allowed along it.
pub fn accelerate_both(
    path: &Toolpath,
    acceleration: f64,
    deceleration: f64,
    max_points: usize,
) -> Result<Toolpath, String> {
    for (name, v) in [("acceleration", acceleration), ("decelerate", deceleration)] {
        if !(v.is_finite() && v >= 0.0) {
            return Err(format!(
                "`{name}` must be 0 (at once) or more mm/s², got {v}"
            ));
        }
    }
    const STEPS: f64 = 8.0;
    // The fastest it can be `d` mm on from `v0` at `a` mm/s² (0: at once, any speed).
    let reach_from = |v0: f64, a: f64, d: f64| {
        if a <= 0.0 {
            f64::INFINITY
        } else {
            (v0 * v0 + 2.0 * a * d).sqrt()
        }
    };
    let (up, down) = (acceleration, deceleration);
    let n = path.points.len();
    let len: Vec<f64> = (0..n)
        .map(|i| {
            if i == 0 {
                0.0
            } else {
                dist3(path.points[i - 1], path.points[i])
            }
        })
        .collect();
    let v: Vec<f64> = (0..n)
        .map(|i| {
            if is_travel(path, i) {
                0.0
            } else {
                speed_of(path, i)
            }
        })
        .collect();
    // The fastest each point may be passed, from the moves before it (vf) and after it (vb).
    let mut vf = vec![0.0; n];
    let mut vb = vec![0.0; n];
    let printing = |i: usize| i < n && !is_travel(path, i);
    for i in 1..n {
        if !printing(i) {
            continue;
        }
        let into = if printing(i - 1) { vf[i - 1] } else { v[i] };
        let reach = reach_from(into, up, len[i]);
        let junction = if printing(i + 1) {
            v[i].min(v[i + 1])
        } else {
            v[i]
        };
        vf[i] = reach.min(junction);
    }
    for i in (1..n).rev() {
        if !printing(i) {
            continue;
        }
        vb[i] = if printing(i + 1) {
            let back = reach_from(vb[i + 1], down, len[i + 1]);
            back.min(v[i].min(v[i + 1]))
        } else {
            v[i]
        };
    }
    let mut out = path.emptied();
    let mut new_index = Vec::with_capacity(n);
    let mut starts = path.layer_starts.iter().peekable();
    let copy = |out: &mut Toolpath, i: usize, p: P3, factor: f64| {
        out.points.push(p);
        out.travel.push(path.travel.get(i).copied().unwrap_or(true));
        out.flow.push(path.flow.get(i).copied().unwrap_or(0.0));
        out.turn.push(path.turn.get(i).copied().unwrap_or(0.0));
        out.part.push(path.part.get(i).copied().unwrap_or(0));
        out.height.push(path.height.get(i).copied().unwrap_or(0.0));
        out.width.push(path.width.get(i).copied().unwrap_or(0.0));
        out.speed.push(factor);
    };
    for i in 0..n {
        if starts.peek() == Some(&&i) {
            out.layer_starts.push(out.points.len());
            starts.next();
        }
        let p = path.points[i];
        let factor = path.speed_factor(i);
        if !printing(i) || len[i] <= 0.0 {
            copy(&mut out, i, p, factor);
            new_index.push(out.points.len() - 1);
            continue;
        }
        let q = path.points[i - 1];
        let (vi, l) = (v[i], len[i]);
        let start_v = if printing(i - 1) { vf[i - 1] } else { vi };
        let end_v = vb[i];
        let allowed = |x: f64| {
            vi.min(reach_from(start_v, up, x))
                .min(reach_from(end_v, down, (l - x).max(0.0)))
        };
        // Along a move what's allowed is lowest at one of its ends: the steps run from there
        // to the move's own speed.
        let (lo, hi) = (allowed(0.0).min(allowed(l)), vi);
        if hi - lo <= 1e-9 * hi {
            copy(&mut out, i, p, factor);
            new_index.push(out.points.len() - 1);
            continue;
        }
        // The step at or just above a speed, never above the move's own.
        let step_of = |s: f64| {
            ((s - lo) / (hi - lo) * STEPS - 1e-9)
                .ceil()
                .clamp(0.0, STEPS)
        };
        let speed_of_step = |k: f64| (lo + (hi - lo) * k / STEPS).min(vi);
        // Read along the move every half millimetre (at least 16 times) for where the step
        // changes, each change found to 1e-6 of the move.
        let samples = ((l / 0.5).ceil() as usize).clamp(16, 100_000);
        let mut k_now = step_of(allowed(0.0));
        let mut from = 0.0;
        for j in 1..=samples {
            let t = j as f64 / samples as f64;
            let k = step_of(allowed(t * l));
            // Every step it passes between two readings (several, where the speed changes
            // fast), each where it changes.
            let mut lo_t = (j - 1) as f64 / samples as f64;
            while k != k_now {
                let mut hi_t = t;
                while hi_t - lo_t > 1e-6 {
                    let mid = (lo_t + hi_t) / 2.0;
                    if step_of(allowed(mid * l)) == k_now {
                        lo_t = mid;
                    } else {
                        hi_t = mid;
                    }
                }
                let cut = (lo_t + hi_t) / 2.0;
                if cut > from + 1e-9 {
                    copy(
                        &mut out,
                        i,
                        lerp3(q, p, cut),
                        factor * speed_of_step(k_now) / vi,
                    );
                    from = cut;
                }
                k_now = step_of(allowed(hi_t * l));
                lo_t = hi_t;
            }
        }
        copy(&mut out, i, p, factor * speed_of_step(k_now) / vi);
        new_index.push(out.points.len() - 1);
        if out.points.len() > max_points.min(MAX_PATH_POINTS) {
            return Err("the ramps need too many points; use a higher acceleration".into());
        }
    }
    out.copy_events(path, &|i| new_index.get(i).copied());
    Ok(out)
}

/// Slower where the path bends: every printing move whose plan-view bend at either end is
/// tighter than `radius` mm (the turn there over the moves' mean length, so a long straight
/// move meeting a curve at a slight angle stays straight) goes no faster than `speed` times
/// its part's speed (at a set flow, its flow too); a move already slower than that keeps its
/// own (a bridge). Rounded corners, curves and bulges go slower; straight stretches keep their
/// speed. Returns the toolpath and how many moves it slowed.
pub fn slow_bends(path: &Toolpath, speed: f64, radius: f64) -> Result<(Toolpath, usize), String> {
    if !(speed.is_finite() && speed > 0.0) {
        return Err(format!("`speed` must be more than 0, got {speed}"));
    }
    if !(radius.is_finite() && radius > 0.0) {
        return Err(format!("`radius` must be more than 0 mm, got {radius}"));
    }
    let n = path.points.len();
    let flat = |i: usize| -> Option<(P3, f64)> {
        if i == 0 || i >= n || is_travel(path, i) {
            return None;
        }
        let d = sub3(path.points[i], path.points[i - 1]);
        let l = (d[0] * d[0] + d[1] * d[1]).sqrt();
        unit3([d[0], d[1], 0.0]).map(|u| (u, l))
    };
    // How tightly it bends at point i (between move i and move i + 1), 1/mm.
    let bend = |i: usize| -> f64 {
        match (flat(i), flat(i + 1)) {
            (Some((a, la)), Some((b, lb))) => {
                let cross = a[0] * b[1] - a[1] * b[0];
                let dot = a[0] * b[0] + a[1] * b[1];
                cross.atan2(dot).abs() / ((la + lb) / 2.0).max(1e-9)
            }
            _ => 0.0,
        }
    };
    let mut out = path.clone();
    let mut slowed = 0;
    for i in 1..n {
        if is_travel(path, i) {
            continue;
        }
        if bend(i - 1).max(bend(i)) > 1.0 / radius {
            if let Some(v) = out.speed.get_mut(i) {
                *v = v.min(speed);
            }
            slowed += 1;
        }
    }
    Ok((out, slowed))
}

/// Where `inside` is more than 0.5 the path doesn't print: each printing move is read every
/// `step` mm, cut where it crosses in or out (found to 1e-6 of the move), and the pieces inside
/// become travels (no plastic, the printer's travel speed), so a hole through a wall is a clean
/// gap and the line starts again right at its edge. Travels are left alone.
pub fn skip(
    path: &Toolpath,
    inside: &Field,
    step: f64,
    max_points: usize,
) -> Result<Toolpath, String> {
    if !(step.is_finite() && step > 0.0) {
        return Err(format!("`step` must be more than 0 mm, got {step}"));
    }
    let n = path.points.len();
    let mut out = path.emptied();
    out.axis.clear();
    let mut new_index = Vec::with_capacity(n);
    let mut starts = path.layer_starts.iter().peekable();
    let is_in = |p: P3| -> Result<bool, String> { Ok(value(inside, p, "where")? > 0.5) };
    let copy = |out: &mut Toolpath, i: usize, p: P3, turn: f64, travel: bool| {
        out.points.push(p);
        out.travel.push(travel);
        out.flow.push(if travel {
            0.0
        } else {
            path.flow.get(i).copied().unwrap_or(0.0)
        });
        out.turn.push(turn);
        out.part.push(path.part.get(i).copied().unwrap_or(0));
        out.height.push(path.height.get(i).copied().unwrap_or(0.0));
        out.width.push(path.width.get(i).copied().unwrap_or(0.0));
        out.speed.push(path.speed_factor(i));
    };
    for i in 0..n {
        if starts.peek() == Some(&&i) {
            out.layer_starts.push(out.points.len());
            starts.next();
        }
        let p = path.points[i];
        let turn = path.turn.get(i).copied().unwrap_or(0.0);
        if is_travel(path, i) {
            copy(
                &mut out,
                i,
                p,
                turn,
                path.travel.get(i).copied().unwrap_or(true),
            );
            new_index.push(out.points.len() - 1);
            continue;
        }
        let q = path.points[i - 1];
        let t0 = path.turn.get(i - 1).copied().unwrap_or(0.0);
        let len = dist3(q, p);
        let pieces = ((len / step).ceil() as usize).clamp(1, 100_000);
        // The crossings along the move, as fractions of it, and whether it starts inside.
        let mut cuts: Vec<f64> = Vec::new();
        let mut was = is_in(q)?;
        let first = was;
        for k in 1..=pieces {
            let t = k as f64 / pieces as f64;
            let now = is_in(lerp3(q, p, t))?;
            if now != was {
                let (mut lo, mut hi) = ((k - 1) as f64 / pieces as f64, t);
                while hi - lo > 1e-6 {
                    let mid = (lo + hi) / 2.0;
                    if is_in(lerp3(q, p, mid))? == was {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                cuts.push((lo + hi) / 2.0);
                was = now;
            }
        }
        let mut inside_now = first;
        for &t in &cuts {
            copy(
                &mut out,
                i,
                lerp3(q, p, t),
                t0 + (turn - t0) * t,
                inside_now,
            );
            inside_now = !inside_now;
        }
        copy(&mut out, i, p, turn, inside_now);
        new_index.push(out.points.len() - 1);
        if out.points.len() > max_points.min(MAX_PATH_POINTS) {
            return Err("cutting the gaps needs too many points".into());
        }
    }
    out.copy_events(path, &|i| new_index.get(i).copied());
    Ok(out)
}

/// The printed beads as solids, for an export (STL, STEP) or a look: each unbroken run of
/// printing moves is one tube with flat ends, its cross-section the bead's (its width × its
/// layer height, rounded at the sides, its top at the nozzle), turned along the path and mitred
/// at corners. Where the toolpath is shown somewhere else (`place`, `fold`), the beads are put
/// there.
pub fn beads(path: &Toolpath, max_points: usize) -> Result<Vec<Surface>, String> {
    // The section: a rounded rectangle round its middle, `s` across, `u` up, corners as wide as
    // the bead allows (a stadium); always 12 points (two may meet), anticlockwise seen along
    // the path.
    let shape = |w: f64, h: f64| -> Vec<[f64; 2]> {
        let r = (w.min(h) / 2.0).max(1e-6);
        let (a, b) = ((w / 2.0 - r).max(0.0), (h / 2.0 - r).max(0.0));
        let mut out = Vec::with_capacity(12);
        for (cx, cy, from) in [(a, b, 0.0), (-a, b, 90.0), (-a, -b, 180.0), (a, -b, 270.0)] {
            for step in [0.0, 45.0, 90.0] {
                let t = f64::to_radians(from + step);
                out.push([cx + r * t.cos(), cy + r * t.sin()]);
            }
        }
        out
    };
    let n = path.points.len();
    let mut out = Vec::new();
    let mut total = 0usize;
    let mut i = 1;
    while i < n {
        if is_travel(path, i) {
            i += 1;
            continue;
        }
        // A run: points i-1 ..= j, every move between them printing and with a length.
        let mut pts: Vec<usize> = vec![i - 1];
        let mut j = i;
        while j < n && !is_travel(path, j) {
            if dist3(path.points[*pts.last().unwrap_or(&0)], path.points[j]) > 1e-6 {
                pts.push(j);
            }
            j += 1;
        }
        i = j;
        if pts.len() < 2 {
            continue;
        }
        let at = |k: usize| path.points[pts[k]];
        let dir = |a: P3, b: P3| unit3([b[0] - a[0], b[1] - a[1], 0.0]);
        let mut sections = Vec::with_capacity(pts.len());
        for k in 0..pts.len() {
            // The bead of the move into the point (the first point: the first move's).
            let (w, h) = path.bead_of(pts[k.max(1)]);
            let din = (k > 0).then(|| dir(at(k - 1), at(k))).flatten();
            let dout = (k + 1 < pts.len()).then(|| dir(at(k), at(k + 1))).flatten();
            let side_of = |d: P3| [-d[1], d[0], 0.0];
            let (side, stretch) = match (din, dout) {
                (Some(a), Some(b)) => {
                    let (sa, sb) = (side_of(a), side_of(b));
                    match unit3([sa[0] + sb[0], sa[1] + sb[1], 0.0]) {
                        // A mitre, at most twice as wide (a hairpin turns about on the spot).
                        Some(m) => {
                            let cos = m[0] * sa[0] + m[1] * sa[1];
                            (m, (1.0 / cos.max(0.5)).min(2.0))
                        }
                        None => (sa, 1.0),
                    }
                }
                (Some(a), None) | (None, Some(a)) => (side_of(a), 1.0),
                // Straight up or down: any side will do.
                (None, None) => ([1.0, 0.0, 0.0], 1.0),
            };
            let c = at(k);
            let frame = path.shown_frame(pts[k]);
            let section: Vec<P3> = shape(w, h)
                .iter()
                .map(|[sx, uy]| {
                    let p = [
                        c[0] + side[0] * sx * stretch,
                        c[1] + side[1] * sx * stretch,
                        // Never below the bed (the start ramp's first moves).
                        (c[2] - h / 2.0 + uy).max(0.0),
                    ];
                    frame.map_or(p, |x| x.apply(p))
                })
                .collect();
            sections.push(section);
        }
        total += sections.len();
        if total > max_points.min(MAX_PATH_POINTS) {
            return Err("too many beads to build".into());
        }
        out.push(Surface {
            sections,
            closed: true,
            capped: true,
            straight: true,
            looped: false,
            revolution: None,
        });
    }
    if out.is_empty() {
        return Err("the toolpath prints nothing".into());
    }
    Ok(out)
}

/// Part fan levels (0–100 %) from a field read at each printing move's middle: the fan
/// changes wherever the level does (EasyGCode's fan only on the bumps, or a stronger fan on
/// overhangs). The automatic "fan on after the first layer" is replaced by these.
pub fn fan(path: &Toolpath, level: &Field) -> Result<Toolpath, String> {
    let mut out = path.clone();
    out.events.retain(|e| !matches!(e.kind, EventKind::Fan(_)));
    let mut current: f64 = 0.0; // the start block leaves the fan off
    for i in 0..path.points.len() {
        if is_travel(path, i) {
            continue;
        }
        let m = middle(path, i);
        let l = value(level, m, "level")?;
        if !(0.0..=100.0).contains(&l) {
            return Err(format!(
                "`level` must be between 0 and 100 %, but it's {l} at ({:.2}, {:.2}, {:.2})",
                m[0], m[1], m[2]
            ));
        }
        // Only a change the printer would notice (its 0–255 steps).
        if (l * 2.55).round() != (current * 2.55).round() {
            out.events.push(Event {
                after: i - 1,
                kind: EventKind::Fan(l),
            });
            current = l;
        }
    }
    out.events.sort_by_key(|e| e.after);
    Ok(out)
}

/// A pause of `seconds` at the printing move that ends nearest each point (EasyGCode's dwell
/// at a spike's tip, `G4`).
pub fn dwell(path: &Toolpath, at: &[P3], seconds: f64) -> Result<Toolpath, String> {
    if !(seconds.is_finite() && (0.0..=600.0).contains(&seconds)) {
        return Err(format!(
            "`seconds` must be between 0 and 600, got {seconds}"
        ));
    }
    let mut out = path.clone();
    for p in at {
        let nearest = (0..path.points.len())
            .filter(|&i| !is_travel(path, i))
            .min_by(|&a, &b| dist3(path.points[a], *p).total_cmp(&dist3(path.points[b], *p)))
            .ok_or("the toolpath has no printing moves")?;
        out.events.push(Event {
            after: nearest,
            kind: EventKind::Dwell(seconds),
        });
    }
    out.events.sort_by_key(|e| e.after);
    Ok(out)
}

/// A machine event (new temperatures, a wait for them, the printer's speed or extrusion
/// override) right before the toolpath's first printing move (after the travel to its start),
/// or with `at_end` right after its last move. Events at one place happen in the order they
/// were added. An empty toolpath keeps the event, and `join` puts it where the toolpath would
/// have been.
pub fn machine_event(path: &Toolpath, kind: EventKind, at_end: bool) -> Result<Toolpath, String> {
    match kind {
        EventKind::Heat(t) | EventKind::WaitHeat { temps: t, .. } => {
            for v in t.zones.iter().chain(std::iter::once(&t.nozzle)).flatten() {
                if !(v.is_finite() && *v > 0.0 && *v <= 350.0) {
                    return Err(format!(
                        "a temperature must be more than 0 and at most 350 °C (0 is the printer's own), got {v}"
                    ));
                }
            }
        }
        EventKind::SpeedOverride(v) | EventKind::ExtrusionOverride(v) => {
            if !(v.is_finite() && (1.0..=1000.0).contains(&v)) {
                return Err(format!("`percent` must be between 1 and 1000, got {v}"));
            }
        }
        EventKind::Fan(_) | EventKind::Dwell(_) | EventKind::Retract { .. } => {}
    }
    // The printer takes whole percent (EasyGCode rounds its foaming speed the same way).
    let kind = match kind {
        EventKind::SpeedOverride(v) => EventKind::SpeedOverride((v + 0.5).floor()),
        EventKind::ExtrusionOverride(v) => EventKind::ExtrusionOverride((v + 0.5).floor()),
        other => other,
    };
    let mut out = path.clone();
    let after = if at_end {
        path.points.len().saturating_sub(1)
    } else {
        0
    };
    out.events.push(Event { after, kind });
    out.events.sort_by_key(|e| e.after);
    Ok(out)
}

/// Settings for [`spikes`].
#[derive(Debug, Clone, Copy)]
pub struct Spike {
    /// Distance between the way out and the way back, along the path.
    pub width: f64,
    /// How far the tip sticks out.
    pub length: f64,
    /// Upward tilt of the spike, degrees (0 is flat).
    pub angle: f64,
    /// Speed factors of the way out, along the tip and the way back.
    pub out_speed: f64,
    pub tip_speed: f64,
    pub in_speed: f64,
    /// Pause at the tip, seconds.
    pub dwell: f64,
    /// The bead the spike's three moves are extruded for (EasyGCode's spike line width and
    /// layer height): 0 is the path's own. The moves stay where they are.
    pub bead_width: f64,
    pub bead_layer: f64,
    /// Where the way back ends, from `width` further on (0, EasyGCode's staple) to where the
    /// spike left the wall (1: its end pressed onto its own start), in between for a part of
    /// it; the wall then carries on from there.
    pub close: f64,
    /// Fillet radius where the spike leaves the wall and comes back into it (0: a sharp turn),
    /// printed at the wall's speed.
    pub base_fillet: f64,
    /// Fillet radius at the tip's two corners (0: sharp; half the width: a round tip), printed
    /// at the tip's speed.
    pub tip_fillet: f64,
}

/// A corner at `v` (coming from `prev`, going to `next`) rounded with an arc of radius `r`: the
/// arc's start on the way in, its points, and its end on the way out, each set back from `v` by
/// as much as the radius needs, at most `room_in` and `room_out` (a smaller arc where there
/// isn't room). A sharp corner (r 0, or no turn) is `v` itself.
fn round_corner(prev: P3, v: P3, next: P3, r: f64, room_in: f64, room_out: f64) -> Vec<P3> {
    let (Some(u1), Some(u2)) = (unit3(sub3(v, prev)), unit3(sub3(next, v))) else {
        return vec![v];
    };
    let cos = (u1[0] * u2[0] + u1[1] * u2[1] + u1[2] * u2[2]).clamp(-1.0, 1.0);
    let turn = cos.acos();
    if r <= 0.0 || turn < 1e-6 {
        return vec![v];
    }
    let half = (turn / 2.0).tan();
    let set = (r * half).min(room_in).min(room_out).max(0.0);
    if set < 1e-6 {
        return vec![v];
    }
    let r = set / half.max(1e-9);
    // Towards the arc's middle, across the way in, in the corner's plane.
    let side = [
        u2[0] - u1[0] * cos,
        u2[1] - u1[1] * cos,
        u2[2] - u1[2] * cos,
    ];
    let n = unit3(side).unwrap_or([-u1[1], u1[0], 0.0]);
    let start = [v[0] - u1[0] * set, v[1] - u1[1] * set, v[2] - u1[2] * set];
    let center = [
        start[0] + n[0] * r,
        start[1] + n[1] * r,
        start[2] + n[2] * r,
    ];
    // A point every 15° of turn, at least 2 pieces.
    let pieces = ((turn.to_degrees() / 15.0).ceil() as usize).max(2);
    (0..=pieces)
        .map(|k| {
            let a = turn * k as f64 / pieces as f64;
            let (sa, ca) = a.sin_cos();
            [
                center[0] - n[0] * r * ca + u1[0] * r * sa,
                center[1] - n[1] * r * ca + u1[1] * r * sa,
                center[2] - n[2] * r * ca + u1[2] * r * sa,
            ]
        })
        .collect()
}

/// Spikes pulled out of a toolpath at the places nearest each point (EasyGCode's staples):
/// the path leaves the wall `width / 2` before the place, runs out `length` (tilted up by
/// `angle`), across the tip, pauses, and comes back in `width / 2` after it, to carry on. Out is
/// to the right of travel: outward on a counter-clockwise wall (a negative length goes in).
/// Spikes that would overlap one before them are left out.
pub fn spikes(
    path: &Toolpath,
    at: &[P3],
    s: Spike,
    max_points: usize,
) -> Result<(Toolpath, usize), String> {
    if !(s.width.is_finite() && s.width > 0.0) {
        return Err(format!("`width` must be more than 0, got {}", s.width));
    }
    if !s.length.is_finite() || !s.angle.is_finite() || s.angle.abs() > 89.0 {
        return Err("`length` must be a number and `angle` between -89 and 89°".into());
    }
    for (name, v) in [
        ("out_speed", s.out_speed),
        ("tip_speed", s.tip_speed),
        ("in_speed", s.in_speed),
    ] {
        if !(v.is_finite() && v > 0.0) {
            return Err(format!("`{name}` must be more than 0, got {v}"));
        }
    }
    if !(s.close.is_finite() && (0.0..=1.0).contains(&s.close)) {
        return Err(format!(
            "`close` must be from 0 (back in a width on) to 1 (back where it left), got {}",
            s.close
        ));
    }
    for (name, v) in [
        ("bead_width", s.bead_width),
        ("bead_layer", s.bead_layer),
        ("base_fillet", s.base_fillet),
        ("tip_fillet", s.tip_fillet),
    ] {
        if !(v.is_finite() && v >= 0.0) {
            return Err(format!("`{name}` must be 0 or more, got {v}"));
        }
    }
    // Distance along the path at each point (travels count too, they never hold a spike).
    let n = path.points.len();
    let mut along = vec![0.0; n];
    for i in 1..n {
        along[i] = along[i - 1] + dist3(path.points[i - 1], path.points[i]);
    }
    // Where each spike goes: (centre distance, its move).
    let mut places: Vec<(f64, usize)> = Vec::new();
    for p in at {
        let mut best: Option<(f64, f64, usize)> = None; // (distance to p, along, move)
        for i in 1..n {
            if is_travel(path, i) {
                continue;
            }
            let (a, b) = (path.points[i - 1], path.points[i]);
            let ab = sub3(b, a);
            let len2 = ab[0] * ab[0] + ab[1] * ab[1] + ab[2] * ab[2];
            let f = if len2 > 0.0 {
                (((p[0] - a[0]) * ab[0] + (p[1] - a[1]) * ab[1] + (p[2] - a[2]) * ab[2]) / len2)
                    .clamp(0.0, 1.0)
            } else {
                0.0
            };
            let d = dist3(*p, lerp3(a, b, f));
            if best.is_none_or(|b| d < b.0) {
                best = Some((d, along[i - 1] + f * len2.sqrt(), i));
            }
        }
        if let Some((_, s_at, i)) = best {
            places.push((s_at, i));
        }
    }
    places.sort_by(|a, b| a.0.total_cmp(&b.0));
    // Keep spikes whose legs stay on one printing stretch and clear of the one before.
    let half = s.width / 2.0;
    let stretch_of = |i: usize| -> (f64, f64) {
        let mut a = i;
        while a > 1 && !is_travel(path, a - 1) {
            a -= 1;
        }
        let mut b = i;
        while b + 1 < n && !is_travel(path, b + 1) {
            b += 1;
        }
        (along[a - 1], along[b])
    };
    let mut kept: Vec<f64> = Vec::new();
    for (c, i) in places {
        let (lo, hi) = stretch_of(i);
        if c - half < lo || c + half > hi {
            continue;
        }
        if kept.last().is_some_and(|k| c - half < k + half + 1e-6) {
            continue;
        }
        kept.push(c);
    }
    let count = kept.len();
    // Point on the path at a distance along it, with the move it falls on.
    let point_at = |d: f64| -> (P3, usize) {
        let i = along.partition_point(|a| *a < d).clamp(1, n - 1);
        let (a, b) = (path.points[i - 1], path.points[i]);
        let len = along[i] - along[i - 1];
        let f = if len > 0.0 {
            ((d - along[i - 1]) / len).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (lerp3(a, b, f), i)
    };
    let lean = s.angle.to_radians();
    let (out_xy, out_z) = (s.length * lean.cos(), s.length * lean.sin());

    let mut out = path.emptied();
    let mut new_index: Vec<Option<usize>> = vec![None; n];
    let mut starts = path.layer_starts.iter().peekable();
    let mut spikes_left = kept.iter().peekable();
    let push = |out: &mut Toolpath, i: usize, p: P3, travel: bool, flow: f64, speed: f64| {
        out.points.push(p);
        out.travel.push(travel);
        out.flow.push(if travel { 0.0 } else { flow });
        out.turn.push(path.turn.get(i).copied().unwrap_or(0.0));
        out.part.push(path.part.get(i).copied().unwrap_or(0));
        out.height.push(if travel {
            0.0
        } else {
            path.height.get(i).copied().unwrap_or(0.0)
        });
        out.width.push(if travel {
            0.0
        } else {
            path.width.get(i).copied().unwrap_or(0.0)
        });
        out.speed.push(speed);
    };
    for i in 0..n {
        if starts.peek() == Some(&&i) {
            out.layer_starts.push(out.points.len());
            starts.next();
        }
        // Spikes that start on this move.
        while let Some(&&c) = spikes_left.peek() {
            if i == 0 || c - half > along[i] {
                break;
            }
            spikes_left.next();
            let (a, ia) = point_at(c - half);
            let (b, _) = point_at(c + half);
            let (_, im) = point_at(c);
            // Out: the right-hand side of travel at the spike's centre.
            // (Level: on a rising spiral the spike still sticks out its full length.)
            let d = sub3(path.points[im], path.points[im - 1]);
            let dir = unit3([d[0], d[1], 0.0]).unwrap_or([1.0, 0.0, 0.0]);
            let normal = [dir[1], -dir[0], 0.0];
            let tip = |p: P3| {
                [
                    p[0] + normal[0] * out_xy,
                    p[1] + normal[1] * out_xy,
                    p[2] + out_z,
                ]
            };
            let base_speed = path.speed_factor(ia);
            let flow = path.flow.get(ia).copied().unwrap_or(1.0);
            let (back, _) = point_at(c + half - s.close * s.width);
            let (ta, tb) = (tip(a), tip(b));
            // The corners, rounded where asked: leaving the wall and coming back into it at the
            // wall's speed, the tip's two at the tip's. The way out, along and back share their
            // lengths between the corners at their ends.
            let before = out.points.last().copied().unwrap_or(a);
            let after = (i..n)
                .find(|&j| along[j] > c + half + 1e-9)
                .map(|j| path.points[j])
                .unwrap_or(b);
            let (leg_out, across, leg_in) = (dist3(a, ta), dist3(ta, tb), dist3(tb, back));
            let at_a = round_corner(
                before,
                a,
                ta,
                s.base_fillet,
                dist3(before, a),
                leg_out / 2.0,
            );
            let at_ta = round_corner(a, ta, tb, s.tip_fillet, leg_out / 2.0, across / 2.0);
            let at_tb = round_corner(ta, tb, back, s.tip_fillet, across / 2.0, leg_in / 2.0);
            let at_back = round_corner(
                tb,
                back,
                after,
                s.base_fillet,
                leg_in / 2.0,
                dist3(back, after) / 2.0,
            );
            let wall = |out: &mut Toolpath, pts: &[P3], first_flow: f64| {
                for (k, p) in pts.iter().enumerate() {
                    let f = if k == 0 { first_flow } else { 1.0 };
                    push(out, ia, *p, false, f, base_speed);
                }
            };
            // Into the first corner along the wall, round it, out to the tip.
            wall(&mut out, &at_a, flow);
            let own_from = out.points.len();
            for (k, p) in at_ta.iter().enumerate() {
                let speed = if k == 0 { s.out_speed } else { s.tip_speed };
                push(&mut out, ia, *p, false, 1.0, base_speed * speed);
            }
            for p in &at_tb {
                push(&mut out, ia, *p, false, 1.0, base_speed * s.tip_speed);
            }
            if s.dwell > 0.0 {
                out.events.push(Event {
                    after: out.points.len() - 1,
                    kind: EventKind::Dwell(s.dwell),
                });
            }
            // Back in, and round into the wall.
            push(
                &mut out,
                ia,
                at_back[0],
                false,
                1.0,
                base_speed * s.in_speed,
            );
            let own_to = out.points.len();
            for p in &at_back[1..] {
                push(&mut out, ia, *p, false, 1.0, base_speed);
            }
            // The spike's own bead, where it has one: the way out, the tip and the way back.
            for j in own_from..own_to {
                if s.bead_width > 0.0 {
                    out.width[j] = s.bead_width;
                }
                if s.bead_layer > 0.0 {
                    out.height[j] = s.bead_layer;
                }
            }
        }
        // The original point, unless a spike skipped over it.
        let inside = kept
            .iter()
            .any(|c| along[i] >= c - half - 1e-9 && along[i] <= c + half + 1e-9);
        if inside && !is_travel(path, i) {
            continue;
        }
        let travel = is_travel(path, i);
        push(
            &mut out,
            i,
            path.points[i],
            travel,
            path.flow.get(i).copied().unwrap_or(0.0),
            path.speed_factor(i),
        );
        new_index[i] = Some(out.points.len() - 1);
        if out.points.len() > max_points.min(MAX_PATH_POINTS) {
            return Err("the spikes need too many points".into());
        }
    }
    let spike_events = std::mem::take(&mut out.events);
    out.copy_events(path, &|i| new_index.get(i).copied().flatten());
    out.events.extend(spike_events);
    out.events.sort_by_key(|e| e.after);
    Ok((out, count))
}

/// Spokes into a toolpath around the Z axis, `count` of them, from where it first reaches
/// `height` (the first there, the rest spread evenly over the turn after): at each the line
/// leaves the wall, runs in to the middle half a line to one side, turns round a half circle
/// `inner` from the axis and runs back out half a line to the other side, back into the wall.
/// The legs lie flat at `height`; each move gets the bead of the wall move it starts from, and
/// the stretch of wall between the legs (a line width) is left out: the legs close it. A cross
/// that ties a vase's bottom to its wall. Returns the toolpath and how many spokes went in.
pub fn spokes(
    path: &Toolpath,
    height: f64,
    count: usize,
    width: f64,
    inner: f64,
    angle: Option<f64>,
    max_points: usize,
) -> Result<(Toolpath, usize), String> {
    if !(width.is_finite() && width > 0.0) {
        return Err(format!("`width` must be more than 0, got {width}"));
    }
    if !height.is_finite() || !inner.is_finite() {
        return Err("`height` and `inner` must be numbers".into());
    }
    // How far from the axis a spoke turns round (its half circle's middle), for a spoke from a
    // wall `r` from the axis. Each spoke is two legs a line apart, a bead each: a band two lines
    // wide, its end rounded (one line's radius round the turn's middle). Left to work out:
    // one spoke runs right across, turning a bead's width off the opposite wall; two meet
    // exactly at the axis; more, as close as keeps neighbours apart: two bands at the angle
    // between them touch where their middles are 2 lines apart, 2 × c × sin(180° / count).
    let asked = count;
    let inner_at = move |r: f64| -> f64 {
        if inner > 0.0 {
            inner.max(width / 2.0)
        } else if asked <= 1 {
            -(r - 1.5 * width)
        } else {
            width / (std::f64::consts::PI / asked as f64).sin()
        }
    };
    let n = path.points.len();
    let mut along = vec![0.0; n];
    for i in 1..n {
        along[i] = along[i - 1] + dist3(path.points[i - 1], path.points[i]);
    }
    // Where it first reaches the height, on a printing move.
    let Some(i0) = (1..n).find(|&i| !is_travel(path, i) && path.points[i][2] >= height - 1e-9)
    else {
        return Ok((path.clone(), 0));
    };
    if count == 0 {
        return Ok((path.clone(), 0));
    }
    let point_at = |d: f64| -> (P3, usize) {
        let i = along.partition_point(|a| *a < d).clamp(1, n - 1);
        let (a, b) = (path.points[i - 1], path.points[i]);
        let len = along[i] - along[i - 1];
        let f = if len > 0.0 {
            ((d - along[i - 1]) / len).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (lerp3(a, b, f), i)
    };
    let (a0, b0) = (path.points[i0 - 1], path.points[i0]);
    let f0 = if b0[2] > a0[2] {
        ((height - a0[2]) / (b0[2] - a0[2])).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let d0 = along[i0 - 1] + f0 * (along[i0] - along[i0 - 1]);
    // Walking on from there: the angle turned round the axis so far, unwrapped.
    let ang = |p: P3| p[1].atan2(p[0]);
    let step = std::f64::consts::TAU / count as f64;
    let wrap = |mut a: f64| {
        while a > std::f64::consts::PI {
            a -= std::f64::consts::TAU;
        }
        while a < -std::f64::consts::PI {
            a += std::f64::consts::TAU;
        }
        a
    };
    // With an angle, the first spoke goes where the path next passes it (or a spoke's turn on
    // from it), so spokes at several heights stack; without, where it reaches the height.
    let first = match angle {
        Some(deg) => {
            let p0 = point_at(d0).0;
            let way = (i0..n)
                .map(|k| wrap(ang(path.points[k]) - ang(p0)))
                .find(|d| d.abs() > 1e-9)
                .map_or(1.0, f64::signum);
            (way * wrap(deg.to_radians() - ang(p0))).rem_euclid(step)
        }
        None => 0.0,
    };
    let mut centres = if first < 1e-12 { vec![d0] } else { vec![] };
    let (mut prev, mut s_prev, mut turned) = (point_at(d0).0, d0, 0.0);
    let mut i = i0;
    while centres.len() < count && i < n {
        if is_travel(path, i) {
            break;
        }
        let p = path.points[i];
        let da = wrap(ang(p) - ang(prev)).abs();
        let want = first + step * centres.len() as f64;
        if da > 0.0 && turned + da >= want {
            let f = ((want - turned) / da).clamp(0.0, 1.0);
            let d = s_prev + f * (along[i] - s_prev);
            centres.push(d);
            prev = point_at(d).0;
            s_prev = d;
            turned = want;
            continue;
        }
        turned += da;
        prev = p;
        s_prev = along[i];
        i += 1;
    }
    // Keep spokes on one printing stretch, clear of each other, long enough to reach in.
    let half = width / 2.0;
    let kept: Vec<f64> = centres
        .into_iter()
        .filter(|&c| {
            let (m, im) = point_at(c);
            let r = m[0].hypot(m[1]);
            c - half > along[0]
                && c + half < along[n - 1]
                && !is_travel(path, im)
                && r > inner_at(r) + 1.5 * width
        })
        .collect();
    let count = kept.len();
    let mut out = path.emptied();
    let mut new_index: Vec<Option<usize>> = vec![None; n];
    let mut starts = path.layer_starts.iter().peekable();
    let mut left = kept.iter().peekable();
    let push = |out: &mut Toolpath, i: usize, p: P3, travel: bool, flow: f64, speed: f64| {
        out.points.push(p);
        out.travel.push(travel);
        out.flow.push(if travel { 0.0 } else { flow });
        out.turn.push(path.turn.get(i).copied().unwrap_or(0.0));
        out.part.push(path.part.get(i).copied().unwrap_or(0));
        out.height.push(if travel {
            0.0
        } else {
            path.height.get(i).copied().unwrap_or(0.0)
        });
        out.width.push(if travel {
            0.0
        } else {
            path.width.get(i).copied().unwrap_or(0.0)
        });
        out.speed.push(speed);
    };
    for i in 0..n {
        if starts.peek() == Some(&&i) {
            out.layer_starts.push(out.points.len());
            starts.next();
        }
        while let Some(&&c) = left.peek() {
            if i == 0 || c - half > along[i] {
                break;
            }
            left.next();
            let (a, ia) = point_at(c - half);
            let (b, _) = point_at(c + half);
            let (m, _) = point_at(c);
            let r = m[0].hypot(m[1]).max(1e-9);
            let u = [m[0] / r, m[1] / r];
            let inner = inner_at(r);
            // Along the wall, the way it goes.
            let tl = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-9);
            let t = [(b[0] - a[0]) / tl, (b[1] - a[1]) / tl];
            let side = |p: P3| (p[0] - m[0]) * t[0] + (p[1] - m[1]) * t[1];
            let (la, lb) = (side(a), side(b));
            let at = |radius: f64, lateral: f64| -> P3 {
                [
                    u[0] * radius + t[0] * lateral,
                    u[1] * radius + t[1] * lateral,
                    height,
                ]
            };
            let (c_in, c_out) = (at(inner, la), at(inner, lb));
            // A line width in from the wall, down at the height.
            let toward = |from: P3, to: P3| -> P3 {
                let d = (to[0] - from[0]).hypot(to[1] - from[1]);
                let f = (width / d.max(1e-9)).min(1.0);
                [
                    from[0] + (to[0] - from[0]) * f,
                    from[1] + (to[1] - from[1]) * f,
                    height,
                ]
            };
            let speed = path.speed_factor(ia);
            let flow = path.flow.get(ia).copied().unwrap_or(1.0);
            push(&mut out, ia, a, false, flow, speed);
            push(&mut out, ia, toward(a, c_in), false, 1.0, speed);
            push(&mut out, ia, c_in, false, 1.0, speed);
            let (mid, rr) = ((la + lb) / 2.0, (lb - la).abs() / 2.0);
            let sign = if lb >= la { 1.0 } else { -1.0 };
            for k in 1..8 {
                let ph = std::f64::consts::PI * k as f64 / 8.0;
                push(
                    &mut out,
                    ia,
                    at(inner - rr * ph.sin(), mid - sign * rr * ph.cos()),
                    false,
                    1.0,
                    speed,
                );
            }
            push(&mut out, ia, c_out, false, 1.0, speed);
            push(&mut out, ia, toward(b, c_out), false, 1.0, speed);
            push(&mut out, ia, b, false, 1.0, speed);
        }
        // The original point, unless a spoke left it out.
        let inside = kept
            .iter()
            .any(|c| along[i] >= c - half - 1e-9 && along[i] <= c + half + 1e-9);
        if inside && !is_travel(path, i) {
            continue;
        }
        let travel = is_travel(path, i);
        push(
            &mut out,
            i,
            path.points[i],
            travel,
            path.flow.get(i).copied().unwrap_or(0.0),
            path.speed_factor(i),
        );
        new_index[i] = Some(out.points.len() - 1);
        if out.points.len() > max_points.min(MAX_PATH_POINTS) {
            return Err("the spokes need too many points".into());
        }
    }
    out.copy_events(path, &|i| new_index.get(i).copied().flatten());
    Ok((out, count))
}

/// Flat double spirals into a path round the Z axis, `count` of them a `layer` apart from `height`
/// up, each on the one below. Each (a vase's bottom and wall): where the path
/// first reaches its height (the nozzle's), the line turns inside and spirals in to the middle two
/// lines apart, the other way round from a bottom spiralling out, turns round there and spirals
/// back out in the gap between, one line from the way in, out into the wall where it went in,
/// flat at `height`. A second bottom on the first, tied to the wall, in one line. Returns the new
/// path and how many went in (not where the path never reaches the height, or the wall is under
/// 3 lines from the axis).
pub fn spiral_ties(
    path: &Toolpath,
    height: f64,
    width: f64,
    count: usize,
    layer: f64,
    max_points: usize,
) -> Result<(Toolpath, usize), String> {
    let mut out = path.clone();
    let mut made = 0;
    for k in 0..count {
        let (next, ok) = spiral_tie(&out, height + k as f64 * layer, width, max_points)?;
        out = next;
        made += usize::from(ok);
    }
    Ok((out, made))
}

/// One spiral of `spiral_ties`.
pub fn spiral_tie(
    path: &Toolpath,
    height: f64,
    width: f64,
    max_points: usize,
) -> Result<(Toolpath, bool), String> {
    if !(width.is_finite() && width > 0.0) {
        return Err(format!("`width` must be more than 0, got {width}"));
    }
    if !height.is_finite() {
        return Err("`height` must be a number".into());
    }
    let n = path.points.len();
    let Some(i0) = (1..n).find(|&i| !is_travel(path, i) && path.points[i][2] >= height - 1e-9)
    else {
        return Ok((path.clone(), false));
    };
    let (a0, b0) = (path.points[i0 - 1], path.points[i0]);
    let f0 = if b0[2] > a0[2] {
        ((height - a0[2]) / (b0[2] - a0[2])).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let start = lerp3(a0, b0, f0);
    let r_wall = start[0].hypot(start[1]);
    let mut along = vec![0.0; n];
    for i in 1..n {
        along[i] = along[i - 1] + dist3(path.points[i - 1], path.points[i]);
    }
    let d0 = along[i0 - 1] + f0 * (along[i0] - along[i0 - 1]);
    if r_wall < 3.0 * width {
        return Ok((path.clone(), false));
    }
    let ang = |p: P3| p[1].atan2(p[0]);
    let theta = ang(start);
    // Which way round the path goes.
    let way = (i0..n)
        .map(|k| {
            let mut d = ang(path.points[k]) - theta;
            while d > std::f64::consts::PI {
                d -= std::f64::consts::TAU;
            }
            while d < -std::f64::consts::PI {
                d += std::f64::consts::TAU;
            }
            d
        })
        .find(|d| d.abs() > 1e-9)
        .map_or(1.0, f64::signum);
    let w = width;
    let at = |phi: f64, r: f64| -> P3 {
        let a = theta + way * phi;
        [r * a.cos(), r * a.sin(), height]
    };
    // Rings round the axis, the wall's own way (+) and against it (−) as `psi` grows: alternately
    // the way in's and the way out's, `sp` apart (a line, or a hair less so the last ring ends
    // half a line from the axis). Every step from ring to ring is in one window just on from where
    // it goes in (angle `alpha`): in, against the wall's way, down 2 rings across it; out, the
    // wall's way, up 2 rings across it, a ring from the way in's; the last climb lands on the wall
    // at the window's end and carries on along it. The way in starts with a turn back (a line
    // on from the wall, against it); in the middle it turns round, half a circle a ring across.
    let tau = std::f64::consts::TAU;
    let rings = ((r_wall - 0.5 * w) / (2.0 * w)).ceil().max(1.0) as usize;
    let sp = (r_wall - 0.5 * w) / (2.0 * rings as f64);
    let alpha = (4.0 * w / r_wall).min(60f64.to_radians());
    let delta = w / r_wall;
    // Points close enough that the chords stay within 5 % of a line of the circles, at most 10°
    // apart.
    let step = |r: f64| {
        let r = r.max(w / 2.0);
        (2.0 * (1.0 - (0.05 * w / r).min(1.0)).acos()).clamp(1f64.to_radians(), 10f64.to_radians())
    };
    let mut ins: Vec<P3> = Vec::new();
    // A stretch from (psi0, r0) to (psi1, r1), the radius changing evenly with the angle.
    let arc = |ins: &mut Vec<P3>, psi0: f64, r0: f64, psi1: f64, r1: f64| {
        let pieces = ((psi1 - psi0).abs() / step(r0.min(r1))).ceil().max(1.0) as usize;
        for k in 1..=pieces {
            let f = k as f64 / pieces as f64;
            ins.push(at(psi0 + (psi1 - psi0) * f, r0 + (r1 - r0) * f));
        }
    };
    let ring_in = |k: usize| r_wall - (2 * k + 1) as f64 * sp;
    ins.push(at(-delta, ring_in(0)));
    for k in 0..rings {
        let from = if k == 0 { -delta } else { -tau * k as f64 };
        let to = alpha - tau * (k + 1) as f64;
        arc(&mut ins, from, ring_in(k), to, ring_in(k));
        if k + 1 < rings {
            arc(
                &mut ins,
                to,
                ring_in(k),
                -tau * (k + 1) as f64,
                ring_in(k + 1),
            );
        }
    }
    // Round in the middle, onto the ring inside, bulging on against the wall's way.
    let psi_u = alpha - tau * rings as f64;
    let rho = ring_in(rings - 1);
    let a_u = theta + way * psi_u;
    let (u, t) = ([a_u.cos(), a_u.sin()], [-way * a_u.sin(), way * a_u.cos()]);
    for k in 1..8 {
        let ph = std::f64::consts::PI * k as f64 / 8.0;
        let (ru, rt) = (rho - 0.5 * sp + 0.5 * sp * ph.cos(), -0.5 * sp * ph.sin());
        ins.push([u[0] * ru + t[0] * rt, u[1] * ru + t[1] * rt, height]);
    }
    ins.push(at(psi_u, rho - sp));
    for j in (0..rings).rev() {
        let r = r_wall - (2 * j + 2) as f64 * sp;
        let from = alpha - tau * (j + 1) as f64;
        arc(&mut ins, from, r, -tau * j as f64, r);
        let up = if j == 0 { r_wall } else { r + 2.0 * sp };
        arc(&mut ins, -tau * j as f64, r, alpha - tau * j as f64, up);
    }
    let d_out = d0 + alpha * r_wall;
    let total = n + ins.len() + 2;
    if total > max_points.min(MAX_PATH_POINTS) {
        return Err("the spiral needs too many points".into());
    }
    let mut out = path.emptied();
    let mut new_index: Vec<Option<usize>> = vec![None; n];
    let mut starts = path.layer_starts.iter().peekable();
    let flow = path.flow.get(i0).copied().unwrap_or(1.0);
    let speed = path.speed_factor(i0);
    let push = |out: &mut Toolpath, i: usize, p: P3, travel: bool, flow: f64, speed: f64| {
        out.points.push(p);
        out.travel.push(travel);
        out.flow.push(if travel { 0.0 } else { flow });
        out.turn.push(path.turn.get(i).copied().unwrap_or(0.0));
        out.part.push(path.part.get(i).copied().unwrap_or(0));
        out.height.push(if travel {
            0.0
        } else {
            path.height.get(i).copied().unwrap_or(0.0)
        });
        out.width.push(if travel {
            0.0
        } else {
            path.width.get(i).copied().unwrap_or(0.0)
        });
        out.speed.push(speed);
    };
    for i in 0..n {
        if starts.peek() == Some(&&i) {
            out.layer_starts.push(out.points.len());
            starts.next();
        }
        if i == i0 {
            push(&mut out, i0, start, false, flow, speed);
            for p in &ins {
                push(&mut out, i0, *p, false, flow, speed);
            }
            // Back on the wall a line on, where the path is (at the height).
            let k = along.partition_point(|a| *a < d_out).clamp(1, n - 1);
            let len = along[k] - along[k - 1];
            let f = if len > 0.0 {
                ((d_out - along[k - 1]) / len).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let back = lerp3(path.points[k - 1], path.points[k], f);
            push(
                &mut out,
                i0,
                [back[0], back[1], back[2].max(height)],
                false,
                flow,
                speed,
            );
        }
        // The wall the spiral went round, left out.
        if i >= i0 && along[i] < d_out && !is_travel(path, i) {
            continue;
        }
        push(
            &mut out,
            i,
            path.points[i],
            is_travel(path, i),
            path.flow.get(i).copied().unwrap_or(0.0),
            path.speed_factor(i),
        );
        new_index[i] = Some(out.points.len() - 1);
    }
    out.copy_events(path, &|i| new_index.get(i).copied().flatten());
    Ok((out, true))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curve::Curve;
    use crate::toolpath::{Settings, from_curves};

    fn line_path(points: Vec<P3>, speed: f64) -> Toolpath {
        from_curves(
            &[&Curve::new(points, false)],
            Settings::new(1.0, 0.5, speed).unwrap(),
            MAX_PATH_POINTS,
        )
        .unwrap()
    }

    #[test]
    fn beads_are_the_printed_solid() {
        // One 20 mm line, 1 wide, 0.5 high (the part's), a travel, then another.
        let mut p = line_path(
            vec![
                [0.0, 0.0, 0.5],
                [20.0, 0.0, 0.5],
                [20.0, 5.0, 0.5],
                [30.0, 5.0, 0.5],
            ],
            20.0,
        );
        p.travel[2] = true;
        let tubes = beads(&p, 1000).unwrap();
        assert_eq!(tubes.len(), 2);
        let mesh = tubes[0].mesh(1);
        let v = crate::surface::signed_volume(&mesh);
        // A stadium 1 × 0.5: a 0.5 × 0.5 square and a 0.25 mm circle (its ends here two
        // flats each, a little less), 20 mm long; outward (positive).
        let exact = (0.25 + std::f64::consts::PI * 0.0625) * 20.0;
        assert!(v > 0.9 * exact && v <= exact + 1e-9, "{v} {exact}");
        let zs: Vec<f32> = mesh.positions.chunks_exact(3).map(|q| q[2]).collect();
        let (lo, hi) = zs
            .iter()
            .fold((f32::MAX, f32::MIN), |m, &z| (m.0.min(z), m.1.max(z)));
        // Its top at the nozzle, a layer deep.
        let nozzle = p.points[1][2] as f32;
        assert!(
            (hi - nozzle).abs() < 1e-6 && (hi - lo - 0.5).abs() < 1e-6,
            "{lo} {hi}"
        );
        // Shown elsewhere: the beads go there.
        let mut placed = p.clone();
        placed.view = Some(crate::geom::Xform::placed(100.0, true));
        let m = beads(&placed, 1000).unwrap()[0].mesh(1);
        let (top, low) = (100.0 - f64::from(lo), 100.0 - f64::from(hi));
        assert!(
            m.positions
                .chunks_exact(3)
                .all(|q| f64::from(q[2]) >= low - 1e-4 && f64::from(q[2]) <= top + 1e-4)
        );
    }

    #[test]
    fn accelerate_both_eases_in_and_out() {
        // 20 mm/s, a slow stretch at 5 mm/s from x 40 to 50, then 20 again; 10 mm/s².
        let mut p = line_path(
            vec![
                [0.0; 3],
                [40.0, 0.0, 0.0],
                [50.0, 0.0, 0.0],
                [100.0, 0.0, 0.0],
            ],
            20.0,
        );
        p.speed[2] = 0.25;
        let r = accelerate_both(&p, 10.0, 10.0, 10_000).unwrap();
        // Each piece's speed (mm/s) and the stretch it covers.
        let pieces: Vec<(f64, f64, f64)> = (1..r.points.len())
            .map(|i| (r.points[i - 1][0], r.points[i][0], 20.0 * r.speed_factor(i)))
            .collect();
        let allowed = |x: f64| {
            let up = if x >= 50.0 {
                (25.0 + 20.0 * (x - 50.0)).sqrt()
            } else {
                5.0
            };
            let down = if x <= 40.0 {
                (25.0 + 20.0 * (40.0 - x)).sqrt()
            } else {
                5.0
            };
            if x >= 50.0 {
                20f64.min(up)
            } else if x <= 40.0 {
                20f64.min(down)
            } else {
                5.0
            }
        };
        let step = 15.0 / 8.0;
        for &(a, b, v) in &pieces {
            // At or just above what's allowed anywhere along it, at most a step more.
            let most = allowed(a).max(allowed(b));
            assert!(
                v >= most - 1e-3 && v <= most + step + 1e-6,
                "{a}..{b}: {v} vs {most}"
            );
        }
        // Slowing down starts where what's allowed drops below the top step (18.125 mm/s:
        // (18.125² − 5²) / 2a = 15.18 mm before the slow stretch); speeding up gets back to
        // the full speed as far after it; the slow stretch itself is untouched.
        let slowing: Vec<&(f64, f64, f64)> = pieces
            .iter()
            .filter(|q| q.1 <= 40.0 && q.2 < 20.0)
            .collect();
        let begins = 40.0 - (18.125f64.powi(2) - 25.0) / 20.0;
        assert!((slowing[0].0 - begins).abs() < 1e-4, "{:?}", slowing[0]);
        assert!(
            pieces
                .iter()
                .any(|q| (q.0 - 40.0).abs() < 1e-9 && (q.2 - 5.0).abs() < 1e-9)
        );
        let last_up = pieces.iter().rfind(|q| q.0 >= 50.0 && q.2 < 20.0).unwrap();
        assert!(
            (last_up.1 - (50.0 + 40.0 - begins)).abs() < 1e-4,
            "{last_up:?}"
        );
        // Speeds only fall towards the slow stretch and only rise after it.
        for w in pieces.windows(2) {
            if w[1].0 < 40.0 {
                assert!(w[1].2 <= w[0].2 + 1e-9);
            } else if w[0].0 >= 50.0 {
                assert!(w[1].2 >= w[0].2 - 1e-9);
            }
        }
        // Its own rates: speeding up at once (0), slowing down at 40 mm/s² (a quarter of the
        // way: 4.7 mm for 20 → 5 mm/s).
        let r = accelerate_both(&p, 0.0, 40.0, 10_000).unwrap();
        let after: Vec<f64> = (1..r.points.len())
            .filter(|&i| r.points[i - 1][0] >= 50.0 - 1e-9)
            .map(|i| 20.0 * r.speed_factor(i))
            .collect();
        assert_eq!(after, [20.0]);
        let first_slow = (1..r.points.len())
            .find(|&i| 20.0 * r.speed_factor(i) < 20.0)
            .unwrap();
        let begins = 40.0 - (18.125f64.powi(2) - 25.0) / 80.0;
        assert!((r.points[first_slow - 1][0] - begins).abs() < 1e-4);
        assert!(accelerate_both(&p, 10.0, -1.0, 10_000).is_err());
        // Two slow stretches 10 mm apart: the line between them never gets past what it can
        // reach in 5 mm and still slow down in the next 5 (√(25 + 2·10·5) ≈ 11.2 mm/s).
        let mut p = line_path(
            vec![
                [0.0; 3],
                [10.0, 0.0, 0.0],
                [20.0, 0.0, 0.0],
                [30.0, 0.0, 0.0],
            ],
            20.0,
        );
        p.speed[1] = 0.25;
        p.speed[3] = 0.25;
        let r = accelerate_both(&p, 10.0, 10.0, 10_000).unwrap();
        let top = (1..r.points.len())
            .map(|i| 20.0 * r.speed_factor(i))
            .fold(0.0, f64::max);
        assert!(top <= 125f64.sqrt() + step && top < 20.0, "{top}");
    }

    #[test]
    fn slow_bends_slows_only_the_curves() {
        // 50 mm straight, a quarter circle of 10 mm (18 moves), 50 mm straight.
        let mut pts = vec![[-50.0, 0.0, 0.0]];
        for k in 0..=18 {
            let a = (k as f64 * 5.0).to_radians();
            pts.push([10.0 * a.sin(), 10.0 - 10.0 * a.cos(), 0.0]);
        }
        pts.push([10.0, 60.0, 0.0]);
        let p = line_path(pts, 20.0);
        let (s, slowed) = slow_bends(&p, 0.5, 100.0).unwrap();
        assert_eq!(slowed, 18);
        // The straights at full speed, every move round the bend at half.
        assert_eq!(s.points.len(), 21);
        assert_eq!(s.speed_factor(1), 1.0);
        assert!((2..=19).all(|i| s.speed_factor(i) == 0.5));
        assert_eq!(s.speed_factor(20), 1.0);
        // A radius under the bend's: nothing slows.
        assert_eq!(slow_bends(&p, 0.5, 5.0).unwrap().1, 0);
        assert!(slow_bends(&p, 0.0, 5.0).is_err());
        // A move already slower keeps its own speed.
        let mut q = p.clone();
        q.speed[5] = 0.1;
        let (s, _) = slow_bends(&q, 0.5, 100.0).unwrap();
        assert_eq!(s.speed_factor(5), 0.1);
    }

    #[test]
    fn skip_cuts_a_clean_gap() {
        let p = line_path(vec![[0.0; 3], [10.0, 0.0, 0.0], [20.0, 0.0, 0.0]], 20.0);
        // A hole from x 4 to 13: the first move cut at 4, the second at 13, travel between.
        let hole = Field::map(
            |v| Ok(if v[0] > 4.0 && v[0] < 13.0 { 1.0 } else { 0.0 }),
            vec![Rc::new(Field::coordinate(0))],
        )
        .unwrap();
        let s = skip(&p, &hole, 0.5, 1000).unwrap();
        let xs: Vec<f64> = s.points.iter().map(|q| q[0]).collect();
        assert_eq!(xs.len(), 5);
        assert!(
            (xs[1] - 4.0).abs() < 1e-4 && (xs[3] - 13.0).abs() < 1e-4,
            "{xs:?}"
        );
        assert_eq!(s.travel, vec![true, false, true, true, false]);
        assert_eq!(s.flow[2], 0.0);
        assert_eq!(s.flow[4], 1.0);
        assert!(skip(&p, &hole, 0.0, 1000).is_err());
    }

    #[test]
    fn adjust_scales_speed_and_extrusion_by_zone() {
        let p = line_path(vec![[0.0; 3], [10.0, 0.0, 0.0], [20.0, 0.0, 0.0]], 20.0);
        // Half speed and 1.5× extrusion where x > 10 (the second move's middle is at 15).
        let speed = Field::map(
            |v| Ok(if v[0] > 10.0 { 0.5 } else { 1.0 }),
            vec![Rc::new(Field::coordinate(0))],
        )
        .unwrap();
        let extrude = Field::map(
            |v| Ok(if v[0] > 10.0 { 1.5 } else { 1.0 }),
            vec![Rc::new(Field::coordinate(0))],
        )
        .unwrap();
        let a = adjust(&p, &speed, &extrude).unwrap();
        assert_eq!(a.speed, vec![1.0, 1.0, 0.5]);
        assert_eq!(a.flow, vec![0.0, 1.0, 1.5]);
        assert!(adjust(&p, &Field::constant(0.0), &Field::constant(1.0)).is_err());
        assert!(adjust(&p, &Field::constant(1.0), &Field::constant(-1.0)).is_err());
    }

    #[test]
    fn lift_raises_points_and_keeps_extrusion() {
        let p = line_path(
            vec![[0.0, 0.0, 0.5], [10.0, 0.0, 0.5], [20.0, 0.0, 0.5]],
            20.0,
        );
        // 0.3 mm up where x > 15: only the last point (the field is read where it was).
        let z = Field::map(
            |v| Ok(if v[0] > 15.0 { 0.3 } else { 0.0 }),
            vec![Rc::new(Field::coordinate(0))],
        )
        .unwrap();
        let l = lift(&p, &z).unwrap();
        assert_eq!(l.points[1][2], p.points[1][2]);
        assert!((l.points[2][2] - p.points[2][2] - 0.3).abs() < 1e-12);
        assert_eq!(l.flow, p.flow);
        assert!(lift(&p, &Field::constant(-0.1)).is_err());
        assert!(lift(&p, &Field::constant(500.5)).is_err());
    }

    #[test]
    fn nudge_moves_points_sideways_and_keeps_height_and_extrusion() {
        let p = line_path(
            vec![[0.0, 0.0, 0.5], [10.0, 0.0, 0.5], [20.0, 0.0, 0.5]],
            20.0,
        );
        // 2 mm to -y where x is between 5 and 15: only the middle point.
        let y = Field::map(
            |v| {
                Ok(if (5.0..15.0).contains(&v[0]) {
                    -2.0
                } else {
                    0.0
                })
            },
            vec![Rc::new(Field::coordinate(0))],
        )
        .unwrap();
        let q = nudge(&p, &Field::constant(0.0), &y).unwrap();
        assert_eq!(q.points[0], p.points[0]);
        assert_eq!(q.points[1], [10.0, -2.0, p.points[1][2]]);
        assert_eq!(q.points[2], p.points[2]);
        assert_eq!((q.flow, q.speed), (p.flow.clone(), p.speed.clone()));
        let zero = Field::constant(0.0);
        assert!(nudge(&p, &Field::constant(100.5), &zero).is_err());
        assert!(nudge(&p, &zero, &Field::constant(f64::NAN)).is_err());
    }

    #[test]
    fn a_lifted_band_prints_higher_with_the_same_extrusion_per_mm() {
        // A ring printed at 0.5 mm, then lifted 0.4 mm everywhere: the G-code's Z is 0.9 and
        // every extruding move gives the same E as before (the bead isn't changed, only its height).
        let ring: Vec<P3> = (0..=36)
            .map(|k| {
                let a = k as f64 / 36.0 * std::f64::consts::TAU;
                [20.0 * a.cos(), 20.0 * a.sin(), 0.5]
            })
            .collect();
        let p = line_path(ring, 20.0);
        let l = lift(&p, &Field::constant(0.4)).unwrap();
        let profile = crate::gcode::Profile::default();
        let es = |t: &Toolpath| -> Vec<String> {
            crate::gcode::write(t, &profile, "Ring")
                .unwrap()
                .text
                .lines()
                .filter(|l| l.starts_with("G1") && l.contains(" E"))
                .map(|l| l.split(" E").nth(1).unwrap_or("").to_string())
                .collect()
        };
        assert_eq!(es(&p), es(&l));
        // Every Z the G-code gives is the unlifted one plus 0.4.
        let zs = |t: &Toolpath| -> Vec<f64> {
            crate::gcode::write(t, &profile, "Ring")
                .unwrap()
                .text
                .lines()
                .filter(|l| l.starts_with("G0") || l.starts_with("G1"))
                .filter_map(|l| l.split_whitespace().find(|w| w.starts_with('Z')))
                .filter_map(|w| w[1..].parse::<f64>().ok())
                .collect()
        };
        let (before, after) = (zs(&p), zs(&l));
        assert!(!before.is_empty() && before.len() == after.len());
        let lifted: Vec<f64> = before.iter().map(|z| z + 0.4).collect();
        for (a, b) in after.iter().zip(&lifted) {
            assert!((a - b).abs() < 0.01, "{a} instead of {b}");
        }
    }

    use std::rc::Rc;

    #[test]
    fn speed_ramps_up_at_the_acceleration() {
        // 10 mm at 10 mm/s, then 40 mm at 30 mm/s: (30² − 10²) / (2 · 100) = 4 mm of ramp.
        let p = line_path(vec![[0.0; 3], [10.0, 0.0, 0.0], [50.0, 0.0, 0.0]], 10.0);
        let p = adjust(
            &p,
            &Field::map(
                |v| Ok(if v[0] > 10.0 { 3.0 } else { 1.0 }),
                vec![Rc::new(Field::coordinate(0))],
            )
            .unwrap(),
            &Field::constant(1.0),
        )
        .unwrap();
        let a = accelerate(&p, 100.0, MAX_PATH_POINTS).unwrap();
        // The second move is cut at 0.5, 1, …, 3.5 mm into the ramp, then runs to its end.
        assert_eq!(a.points.len(), 3 + 7);
        assert!((a.points[2][0] - 10.5).abs() < 1e-9);
        let v = |i: usize| speed_of(&a, i);
        assert!((v(2) - (100.0f64 + 2.0 * 100.0 * 0.5).sqrt()).abs() < 1e-9);
        assert!((v(a.points.len() - 1) - 30.0).abs() < 1e-9);
        assert!((1..a.points.len()).all(|i| v(i) <= 30.0 + 1e-9));
        assert!(accelerate(&p, 0.0, MAX_PATH_POINTS).is_err());
    }

    #[test]
    fn fan_changes_where_the_level_does() {
        let p = line_path(
            vec![
                [0.0; 3],
                [10.0, 0.0, 0.0],
                [20.0, 0.0, 0.0],
                [30.0, 0.0, 0.0],
            ],
            20.0,
        );
        let level = Field::map(
            |v| {
                Ok(if v[0] > 10.0 && v[0] < 20.0 {
                    100.0
                } else {
                    40.0
                })
            },
            vec![Rc::new(Field::coordinate(0))],
        )
        .unwrap();
        let f = fan(&p, &level).unwrap();
        let levels: Vec<(usize, f64)> = f
            .events
            .iter()
            .map(|e| match e.kind {
                EventKind::Fan(l) => (e.after, l),
                _ => (usize::MAX, 0.0),
            })
            .collect();
        assert_eq!(levels, vec![(0, 40.0), (1, 100.0), (2, 40.0)]);
        assert!(fan(&p, &Field::constant(120.0)).is_err());
    }

    #[test]
    fn machine_events_go_before_the_first_print_move_or_after_the_last() {
        use crate::toolpath::{Temperatures, join};
        let p = line_path(vec![[0.0; 3], [10.0, 0.0, 0.0], [20.0, 0.0, 0.0]], 20.0);
        let hot = Temperatures {
            nozzle: Some(230.0),
            zones: [None; 3],
        };
        let a = machine_event(&p, EventKind::Heat(hot), true).unwrap();
        let b = machine_event(
            &a,
            EventKind::WaitHeat {
                temps: hot,
                cool: false,
            },
            false,
        )
        .unwrap();
        let c = machine_event(&b, EventKind::SpeedOverride(150.0), true).unwrap();
        let places: Vec<(usize, &str)> = c
            .events
            .iter()
            .map(|e| {
                let what = match e.kind {
                    EventKind::Heat(_) => "heat",
                    EventKind::WaitHeat { .. } => "wait",
                    EventKind::SpeedOverride(_) => "speed",
                    _ => "?",
                };
                (e.after, what)
            })
            .collect();
        // The wait right after the travel to the start; at the end, in the order added.
        assert_eq!(places, vec![(0, "wait"), (2, "heat"), (2, "speed")]);
        // Out of range: refused, with a message.
        let bad = Temperatures {
            nozzle: Some(500.0),
            zones: [None; 3],
        };
        assert!(machine_event(&p, EventKind::Heat(bad), false).is_err());
        assert!(machine_event(&p, EventKind::ExtrusionOverride(0.0), false).is_err());
        // An empty toolpath keeps its event, and `join` puts it where it would have printed.
        let none =
            from_curves(&[], Settings::new(1.0, 0.5, 20.0).unwrap(), MAX_PATH_POINTS).unwrap();
        let marked = machine_event(&none, EventKind::SpeedOverride(100.0), true).unwrap();
        let q = line_path(vec![[30.0, 0.0, 0.0], [40.0, 0.0, 0.0]], 20.0);
        let j = join(&[&p, &marked, &q], 0.0, 0.0, false, MAX_PATH_POINTS).unwrap();
        assert_eq!(j.events.len(), 1);
        assert_eq!(j.events[0].after, 2);
    }

    #[test]
    fn dwells_go_after_the_nearest_move() {
        let p = line_path(vec![[0.0; 3], [10.0, 0.0, 0.0], [20.0, 0.0, 0.0]], 20.0);
        let d = dwell(&p, &[[9.0, 1.0, 0.0]], 0.5).unwrap();
        assert_eq!(
            d.events,
            vec![Event {
                after: 1,
                kind: EventKind::Dwell(0.5)
            }]
        );
        assert!(dwell(&p, &[[0.0; 3]], -1.0).is_err());
    }

    #[test]
    fn spikes_leave_the_wall_and_come_back() {
        // A square, counter-clockwise: out is outward.
        let sq = Curve::new(
            vec![
                [0.0, 0.0, 0.0],
                [40.0, 0.0, 0.0],
                [40.0, 40.0, 0.0],
                [0.0, 40.0, 0.0],
            ],
            true,
        );
        let p = from_curves(
            &[&sq],
            Settings::new(1.0, 0.5, 20.0).unwrap(),
            MAX_PATH_POINTS,
        )
        .unwrap();
        let s = Spike {
            width: 2.0,
            length: 5.0,
            angle: 0.0,
            out_speed: 0.5,
            tip_speed: 0.25,
            in_speed: 0.5,
            dwell: 1.0,
            bead_width: 0.0,
            bead_layer: 0.0,
            close: 0.0,
            base_fillet: 0.0,
            tip_fillet: 0.0,
        };
        let (out, made) = spikes(
            &p,
            &[[20.0, -3.0, 0.0], [20.5, 0.0, 0.0]],
            s,
            MAX_PATH_POINTS,
        )
        .unwrap();
        assert_eq!(made, 1, "the second overlaps the first");
        let near = |a: P3, b: P3| dist3(a, b) < 1e-9;
        let i = out
            .points
            .iter()
            .position(|q| near(*q, [19.0, 0.0, 0.5]))
            .unwrap();
        assert!(near(out.points[i + 1], [19.0, -5.0, 0.5]));
        assert!(near(out.points[i + 2], [21.0, -5.0, 0.5]));
        assert!(near(out.points[i + 3], [21.0, 0.0, 0.5]));
        assert_eq!(out.speed[i + 1..=i + 3], [0.5, 0.25, 0.5]);
        assert_eq!(
            out.events,
            vec![Event {
                after: i + 2,
                kind: EventKind::Dwell(1.0)
            }]
        );
        // The rest of the square is all there.
        assert!((out.stats().path_length_mm - (160.0 + 2.0 * 5.0)).abs() < 1e-9);
        assert!(out.width.iter().chain(&out.height).all(|v| *v == 0.0));

        // Its own bead: the same moves, extruded (and at a set flow, slowed) for 3 × 1.5 mm.
        let (own, _) = spikes(
            &p,
            &[[20.0, -3.0, 0.0]],
            Spike {
                bead_width: 3.0,
                bead_layer: 1.5,
                ..s
            },
            MAX_PATH_POINTS,
        )
        .unwrap();
        assert_eq!(own.points, out.points);
        assert_eq!(own.width[i + 1..=i + 3], [3.0; 3]);
        assert_eq!(own.height[i + 1..=i + 3], [1.5; 3]);
        assert_eq!(own.width[i], 0.0);
        assert!((own.area(i + 2) - crate::bead::bead_area(3.0, 1.5)).abs() < 1e-12);

        // Closed: back in to where it left (19, 0), then the wall on from there at its own
        // speed, over the 2 mm it had skipped.
        let (closed, _) = spikes(
            &p,
            &[[20.0, -3.0, 0.0]],
            Spike { close: 1.0, ..s },
            MAX_PATH_POINTS,
        )
        .unwrap();
        assert!(near(closed.points[i + 2], [21.0, -5.0, 0.5]));
        assert!(near(closed.points[i + 3], [19.0, 0.0, 0.5]));
        assert_eq!(closed.speed[i + 3], 0.5);
        assert_eq!(closed.speed[i + 4], 1.0);
        assert!(!closed.travel[i + 4]);
        let back_in = (5.0f64 * 5.0 + 2.0 * 2.0).sqrt();
        let expect = 160.0 + 5.0 + 2.0 + back_in;
        assert!((closed.stats().path_length_mm - expect).abs() < 1e-9);
        // A quarter of the way: back in at 20.5, half a millimetre after it left.
        let (part, _) = spikes(
            &p,
            &[[20.0, -3.0, 0.0]],
            Spike { close: 0.25, ..s },
            MAX_PATH_POINTS,
        )
        .unwrap();
        assert!(near(part.points[i + 3], [20.5, 0.0, 0.5]));
        assert!(
            spikes(
                &p,
                &[[20.0, -3.0, 0.0]],
                Spike { close: 1.5, ..s },
                MAX_PATH_POINTS
            )
            .is_err()
        );

        // Rounded: 1 mm fillets leaving and rejoining the wall, a round tip (half the width).
        // The tip is a half circle of radius 1 round (20, −4): every tip point 1 mm from its
        // middle, its farthest 5 mm out; the wall's corners at the wall's speed, the legs at
        // theirs, the tip at the tip's.
        let (round, made) = spikes(
            &p,
            &[[20.0, -3.0, 0.0]],
            Spike {
                base_fillet: 1.0,
                tip_fillet: 1.0,
                dwell: 0.0,
                ..s
            },
            MAX_PATH_POINTS,
        )
        .unwrap();
        assert_eq!(made, 1);
        let tip_pts: Vec<P3> = round
            .points
            .iter()
            .copied()
            .filter(|q| q[1] < -4.0 + 1e-9)
            .collect();
        assert!(tip_pts.len() >= 10, "{tip_pts:?}");
        for q in &tip_pts {
            assert!(
                ((q[0] - 20.0).hypot(q[1] + 4.0) - 1.0).abs() < 1e-9,
                "{q:?}"
            );
        }
        let far = round.points.iter().map(|q| -q[1]).fold(0.0, f64::max);
        assert!((far - 5.0).abs() < 1e-9);
        for k in 1..round.points.len() {
            let (a, b) = (round.points[k - 1], round.points[k]);
            let m = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
            let speed = round.speed_factor(k);
            if m[1] < -4.0 {
                assert_eq!(speed, 0.25, "tip {m:?}");
            } else if m[1] > -1.0 + 1e-9 {
                assert_eq!(speed, 1.0, "wall {m:?}");
            } else if (a[1] - b[1]).abs() > 1.0 {
                assert_eq!(speed, 0.5, "leg {m:?}");
            }
        }
        // Smooth: no two neighbouring moves near the spike turn more than 15°.
        for k in 1..round.points.len() - 1 {
            let (a, b, c) = (round.points[k - 1], round.points[k], round.points[k + 1]);
            if (b[0] - 20.0).abs() > 3.0 || b[1] > 0.0 {
                continue;
            }
            if let (Some(u), Some(v)) = (unit3(sub3(b, a)), unit3(sub3(c, b))) {
                let turn = (u[0] * v[0] + u[1] * v[1] + u[2] * v[2])
                    .clamp(-1.0, 1.0)
                    .acos();
                assert!(
                    turn.to_degrees() < 15.0 + 1e-6,
                    "{b:?}: {}",
                    turn.to_degrees()
                );
            }
        }
    }

    /// A cross into a helix: four spokes from where it reaches the height, a quarter turn apart,
    /// flat at the height, turning round near the axis, the helix carrying on unchanged.
    #[test]
    fn spokes_make_a_cross() {
        // Two turns of a 40 mm helix from z 1 to 5, a point every degree.
        let pts: Vec<P3> = (0..=720)
            .map(|d| {
                let a = (d as f64).to_radians();
                [40.0 * a.cos(), 40.0 * a.sin(), 1.0 + 2.0 * d as f64 / 360.0]
            })
            .collect();
        let path = line_path(pts.clone(), 20.0);
        let (out, made) = spokes(&path, 3.0, 4, 4.0, 0.0, None, MAX_PATH_POINTS).unwrap();
        assert_eq!(made, 4);
        // Inside the wall: only the spokes, flat at the height, as near the axis as their turns.
        let inside: Vec<&P3> = out
            .points
            .iter()
            .filter(|p| p[0].hypot(p[1]) < 39.0)
            .collect();
        assert!(
            inside.iter().all(|p| (p[2] - 3.0).abs() < 1e-9),
            "{inside:?}"
        );
        let nearest = inside
            .iter()
            .map(|p| p[0].hypot(p[1]))
            .fold(f64::INFINITY, f64::min);
        // Four: as close as keeps neighbours a bead apart, 4 / sin 45° from the axis, less the
        // turn's half a line.
        let c = 4.0 / std::f64::consts::FRAC_PI_4.sin();
        assert!((nearest - (c - 2.0)).abs() < 0.05, "{nearest}");
        // Spokes a quarter turn apart: their tips' directions.
        let tips: Vec<f64> = inside
            .iter()
            .filter(|p| (p[0].hypot(p[1]) - nearest).abs() < 0.05)
            .map(|p| p[1].atan2(p[0]).to_degrees().rem_euclid(360.0))
            .collect();
        assert_eq!(tips.len(), 4, "{tips:?}");
        for w in tips.windows(2) {
            assert!(
                ((w[1] - w[0]).rem_euclid(360.0) - 90.0).abs() < 1.0,
                "{tips:?}"
            );
        }
        // The first where the nozzle reaches the height (the toolpath prints its 0.5 mm layer
        // above the curve: z 3 three quarters round, at 270°).
        assert!((tips[0] - 270.0).abs() < 1.0, "{tips:?}");
        // The helix carries on to its end, and no spokes without the height, or with none asked.
        let (end, want) = (out.points[out.points.len() - 1], pts[pts.len() - 1]);
        assert!((0..3).all(|k| (end[k] - want[k] - if k == 2 { 0.5 } else { 0.0 }).abs() < 1e-9));
        assert_eq!(
            spokes(&path, 9.0, 4, 4.0, 0.0, None, MAX_PATH_POINTS)
                .unwrap()
                .1,
            0
        );
        assert_eq!(
            spokes(&path, 3.0, 0, 4.0, 0.0, None, MAX_PATH_POINTS)
                .unwrap()
                .0
                .points
                .len(),
            path.points.len()
        );
    }

    /// With an angle, the first spoke goes where the path next passes it: crosses at two heights
    /// with one angle stack, one over the other.
    #[test]
    fn spokes_at_an_angle_stack() {
        // Three turns of a 40 mm helix from z 1 to 7.
        let pts: Vec<P3> = (0..=1080)
            .map(|d| {
                let a = (d as f64).to_radians();
                [40.0 * a.cos(), 40.0 * a.sin(), 1.0 + 2.0 * d as f64 / 360.0]
            })
            .collect();
        let path = line_path(pts, 20.0);
        let tips = |p: &Toolpath, z: f64| -> Vec<f64> {
            let inside: Vec<&P3> = p
                .points
                .iter()
                .filter(|q| q[0].hypot(q[1]) < 39.0 && (q[2] - z).abs() < 1e-9)
                .collect();
            let nearest = inside
                .iter()
                .map(|q| q[0].hypot(q[1]))
                .fold(f64::INFINITY, f64::min);
            let mut t: Vec<f64> = inside
                .iter()
                .filter(|q| (q[0].hypot(q[1]) - nearest).abs() < 0.05)
                .map(|q| q[1].atan2(q[0]).to_degrees().rem_euclid(360.0))
                .collect();
            t.sort_by(f64::total_cmp);
            t
        };
        let (one, made) = spokes(&path, 3.0, 4, 4.0, 0.0, Some(45.0), MAX_PATH_POINTS).unwrap();
        assert_eq!(made, 4);
        let (two, made) = spokes(&one, 5.0, 4, 4.0, 0.0, Some(45.0), MAX_PATH_POINTS).unwrap();
        assert_eq!(made, 4);
        let (low, high) = (tips(&two, 3.0), tips(&two, 5.0));
        assert_eq!(low.len(), 4, "{low:?}");
        for (a, want) in low.iter().zip([45.0, 135.0, 225.0, 315.0]) {
            assert!((a - want).abs() < 1.0, "{low:?}");
        }
        assert!(
            low.iter().zip(&high).all(|(a, b)| (a - b).abs() < 1.0),
            "{low:?} {high:?}"
        );
    }

    /// A double spiral into a helix: flat at the height, rings no more than a line apart from a
    /// line inside the wall to the middle, back out onto the wall; the way in against the
    /// helix's way.
    #[test]
    fn a_spiral_ties_in_a_second_bottom() {
        let pts: Vec<P3> = (0..=1080)
            .map(|d| {
                let a = (d as f64).to_radians();
                [40.0 * a.cos(), 40.0 * a.sin(), 1.0 + 2.0 * d as f64 / 360.0]
            })
            .collect();
        let path = line_path(pts, 20.0);
        let (out, made) = spiral_ties(&path, 3.0, 4.0, 2, 2.0, MAX_PATH_POINTS).unwrap();
        assert_eq!(made, 2);
        for z in [3.0, 5.0] {
            let flat: Vec<&P3> = out.points.iter().filter(|p| p[2] == z).collect();
            let mut r: Vec<f64> = flat.iter().map(|p| p[0].hypot(p[1])).collect();
            r.sort_by(f64::total_cmp);
            assert!(
                r[0] < 2.5 && (r[r.len() - 1] - 40.0).abs() < 1e-6,
                "{z}: {r:?}"
            );
            assert!(r.windows(2).all(|w| w[1] - w[0] <= 4.0 + 1e-9), "{z}");
            // Counter-clockwise helix: in clockwise.
            let (a, b) = (flat[1], flat[5]);
            assert!(a[0] * b[1] - a[1] * b[0] < 0.0, "{z}");
        }
        assert_eq!(
            spiral_ties(&path, 9.0, 4.0, 1, 0.0, MAX_PATH_POINTS)
                .unwrap()
                .1,
            0
        );
    }
}
