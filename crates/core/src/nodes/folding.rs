//! Steps for folding sheets (`sheet.rs`, `fill.rs`, `docs/folding-sheets.md`): a flat base,
//! flanges on its sides past bends, the flat pattern with its bend lines, thinner stripes along
//! them, the sheet folded, and where its ends are joined. The table entries are in `nodes.rs`.

use super::{Args, arg, curves_of};
use crate::curve::Curve;
use crate::eval::Ctx;
use crate::field::Field;
use crate::fill::{self, Fill, Holes, Join};
use crate::geom::{P2, P3};
use crate::region;
use crate::sheet::{Align, Flange, Folded, Sheet, Side};
use crate::toolpath::{MAX_PATH_POINTS, Toolpath};
use crate::value::Value;
use easycad_lang::format_number;
use std::rc::Rc;

/// The text in input `i`, or `otherwise` when it's left out (its default is a number).
fn text_or<'a>(a: &'a Args, i: usize, otherwise: &'a str) -> Result<&'a str, String> {
    match a.get(i)? {
        Value::Number(_) => Ok(otherwise),
        _ => a.text(i),
    }
}

/// The numbers of a list input (one number: a list of one).
fn numbers(a: &Args, i: usize) -> Result<Vec<f64>, String> {
    a.items(i)?
        .iter()
        .map(|v| match v {
            Value::Number(n) if n.is_finite() => Ok(*n),
            other => Err(a.wrong(i, "numbers", other)),
        })
        .collect()
}

fn curve(points: &[P2], closed: bool) -> Value {
    Value::Curve(Rc::new(Curve::new(
        points.iter().map(|p| [p[0], p[1], 0.0]).collect(),
        closed,
    )))
}

pub(super) fn sheet(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    let c = a.curve(0)?;
    if !c.closed {
        return Err("needs a closed outline".into());
    }
    ctx.spend(c.points.len())?;
    let outline: Vec<P2> = c.points.iter().map(|p| [p[0], p[1]]).collect();
    Ok(Value::Sheet(Rc::new(Sheet::new(
        &outline,
        a.num(1)?,
        a.num(2)?,
        a.num(3)?,
        a.num(4)?,
        text_or(a, 5, "base")?,
    )?)))
}

pub(super) fn flange(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    let sheet = a.sheet(0)?;
    let sides = a
        .items(2)?
        .iter()
        .map(|v| match v {
            Value::Number(d) if d.is_finite() => Ok(Side::Toward(*d)),
            Value::Text(t) => Ok(Side::Named(t.to_string())),
            other => Err(a.wrong(
                2,
                "sides (\"end\", \"left\", … or directions in degrees)",
                other,
            )),
        })
        .collect::<Result<Vec<_>, String>>()?;
    let (angles, lengths) = (numbers(a, 3)?, numbers(a, 4)?);
    // A list of folds: as many as the longer list, the shorter one's last repeating; an empty
    // list adds nothing.
    let folds: Vec<(f64, f64)> = match (angles.last(), lengths.last()) {
        (Some(&angle), Some(&length)) => (0..angles.len().max(lengths.len()))
            .map(|k| {
                (
                    angles.get(k).copied().unwrap_or(angle),
                    lengths.get(k).copied().unwrap_or(length),
                )
            })
            .collect(),
        _ => return Ok(Value::Sheet(sheet.clone())),
    };
    let align = match text_or(a, 6, "middle")? {
        "start" => Align::Start,
        "middle" => Align::Middle,
        "end" => Align::End,
        other => {
            return Err(format!(
                "`align` must be \"start\", \"middle\" or \"end\", got \"{other}\""
            ));
        }
    };
    let round = match numbers(a, 9)?.as_slice() {
        [r] => [*r, *r],
        [l, r] => [*l, *r],
        _ => return Err("`round` must be one radius or two: [left, right]".into()),
    };
    if a.num(5)? < 0.0 {
        return Err(format!("`width` must be 0 or more, got {}", a.num(5)?));
    }
    let out = sheet.flange(&Flange {
        on: a.text(1)?.to_string(),
        sides,
        folds,
        width: a.num(5)?,
        align,
        at: a.num(7)?,
        before: a.num(8)?,
        round,
        name: text_or(a, 10, "flange")?.to_string(),
        joint: a.flag(11)?,
    })?;
    ctx.spend(200 * (out.face_count() - sheet.face_count()) + 1)?;
    Ok(Value::Sheet(Rc::new(out)))
}

pub(super) fn flat(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    let sheet = a.sheet(0)?;
    ctx.spend(100 * sheet.face_count())?;
    let loops = sheet.flat()?;
    match loops.as_slice() {
        [one] => Ok(curve(one, true)),
        _ => Value::list(loops.iter().map(|l| curve(l, true)).collect()),
    }
}

pub(super) fn bend_lines(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    let lines = a.sheet(0)?.bend_lines();
    ctx.spend(2 * lines.len())?;
    Value::list(lines.iter().map(|l| curve(l, false)).collect())
}

/// How thick a sheet is at a distance `d` from the nearest bend line, as a share of its full
/// thickness: `thin` up to `level` away, then easing to 1 at `reach`: a Bézier curve level at
/// both ends, its handles half the way across.
fn thickness_at(a: &[f64]) -> Result<f64, String> {
    let (d, thin, reach, level) = (arg(a, 0), arg(a, 1), arg(a, 2), arg(a, 3));
    let t = if reach > level {
        ((d.abs() - level) / (reach - level)).clamp(0.0, 1.0)
    } else {
        f64::from(u8::from(d.abs() >= reach))
    };
    // The curve's handles make x = 1.5 s (1 − s) + s³ and y = 3 s² − 2 s³; s for this x:
    let mut s = t;
    for _ in 0..30 {
        let step = (1.5 * s * (1.0 - s) + s * s * s - t) / (1.5 - 3.0 * s + 3.0 * s * s);
        s -= step;
        if step.abs() < 1e-14 {
            break;
        }
    }
    Ok(thin + (1.0 - thin) * (3.0 * s * s - 2.0 * s * s * s))
}

pub(super) fn hinge(_: &mut Ctx, a: &Args) -> Result<Value, String> {
    let lines = a.sheet(0)?.bend_lines();
    let (thin, reach, level) = (a.num(1)?, a.num(2)?, a.num(3)?);
    if !(thin > 0.0 && thin <= 1.0) {
        return Err(format!(
            "`thin` must be more than 0 and at most 1, got {thin}"
        ));
    }
    if reach < 0.0 || level < 0.0 {
        return Err("`reach` and `level` must be 0 or more".into());
    }
    let curves: Vec<Curve> = lines
        .iter()
        .map(|l| Curve::new(l.iter().map(|p| [p[0], p[1], 0.0]).collect(), false))
        .collect();
    let distance = Field::nearest(&curves.iter().collect::<Vec<_>>());
    let number = |v: f64| Rc::new(Field::constant(v));
    Ok(Value::Field(Rc::new(Field::map(
        thickness_at,
        vec![
            Rc::new(distance),
            number(thin),
            number(reach),
            number(level),
        ],
    )?)))
}

pub(super) fn nearest(_: &mut Ctx, a: &Args) -> Result<Value, String> {
    let curves = curves_of(a.items(0)?, "item")?;
    if curves.iter().any(|c| c.points.is_empty()) {
        return Err("a curve has no points".into());
    }
    Ok(Value::Field(Rc::new(Field::nearest(&curves))))
}

/// `fold`: a sheet folded, as solids; or, with `sheet`, something on its flat pattern carried
/// along. A toolpath keeps its points (it prints flat) and is only shown folded.
pub(super) fn fold(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    let amount = a.num(1)?.clamp(0.0, 1.0);
    if let Value::Sheet(s) = a.get(0)? {
        ctx.spend(300 * s.face_count())?;
        return Value::list(
            Folded::new(s, amount)
                .solids()
                .into_iter()
                .map(|s| Value::Surface(Rc::new(s)))
                .collect(),
        );
    }
    let sheet = match a.get(2)? {
        Value::Sheet(s) => s,
        _ => {
            return Err(
                "needs a sheet to fold, or something on one and the sheet: `fold(path, 1, sheet: …)`"
                    .into(),
            );
        }
    };
    let folded = Folded::new(sheet, amount);
    match a.get(0)? {
        Value::Toolpath(p) => {
            ctx.spend(p.points.len())?;
            Ok(Value::Toolpath(Rc::new(Toolpath {
                fold: Some(Rc::new(folded)),
                ..p.as_ref().clone()
            })))
        }
        Value::Curve(c) => {
            // Close enough together to follow the bends.
            let fine = subdivided(c, &|_| 1.5, ctx.remaining().min(MAX_PATH_POINTS))?;
            ctx.spend(fine.points.len())?;
            Ok(Value::Curve(Rc::new(Curve::new(
                fine.points.iter().map(|p| folded.apply(*p)).collect(),
                c.closed,
            ))))
        }
        Value::Point(p) => Ok(Value::Point(folded.apply(*p))),
        other => Err(format!(
            "folds sheets, and toolpaths, curves and points on one, got {}",
            other.kind()
        )),
    }
}

pub(super) fn joints(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    let sheet = a.sheet(0)?;
    let (amount, on_flat, size) = (a.num(1)?.clamp(0.0, 1.0), a.flag(2)?, a.num(3)?);
    if size < 0.0 {
        return Err(format!("`diameter` must be 0 or more, got {size}"));
    }
    ctx.spend(sheet.face_count() * 20)?;
    let found = Folded::new(sheet, 1.0).joints();
    let mm = |v: f64| format_number((v * 10.0).round() / 10.0);
    let t = sheet.thickness;
    // (On the flat pattern they're the same joints: said once, with the folded ones.)
    for j in found.iter().filter(|_| !on_flat) {
        match &j.on {
            None => ctx.warn(format!(
                "`{}` ends without a face to join: nothing lies alongside its end when it's folded",
                j.name
            )),
            Some(on) if j.gap > t.max(1.0) => ctx.warn(format!(
                "`{}` ends {} mm away from `{on}`, the face it joins",
                j.name,
                mm(j.gap)
            )),
            Some(on) if j.gap < -0.6 * t => ctx.warn(format!(
                "`{}` runs {} mm into `{on}`, the face it joins",
                j.name,
                mm(-j.gap)
            )),
            Some(_) => {}
        }
    }
    let circle = |c: P2, r: f64, z: f64| -> Vec<P3> {
        Curve::circle(r, 48)
            .points
            .iter()
            .map(|p| [c[0] + p[0], c[1] + p[1], z])
            .collect()
    };
    let radius = |j: &crate::sheet::Joint| {
        if size > 0.0 {
            size / 2.0
        } else {
            0.75 * j.radius
        }
    };
    let mut out: Vec<Vec<P3>> = Vec::new();
    let mut marked: Vec<P2> = Vec::new();
    let folded = Folded::new(sheet, amount);
    for j in &found {
        if on_flat {
            for c in [Some(j.tip), j.landing].into_iter().flatten() {
                // (Two ends on the same spot: one circle.)
                if marked
                    .iter()
                    .all(|m: &P2| (m[0] - c[0]).hypot(m[1] - c[1]) > 0.5)
                {
                    marked.push(c);
                    out.push(circle(c, radius(j), 0.0));
                }
            }
        } else {
            // On the flange's own face, the side that shows.
            let z = if j.beneath { t + 0.2 } else { -0.2 };
            let frame = folded.frame(j.tip);
            out.push(
                circle(j.tip, radius(j), z)
                    .into_iter()
                    .map(|p| frame.apply(p))
                    .collect(),
            );
        }
    }
    ctx.spend(out.iter().map(Vec::len).sum())?;
    Value::list(
        out.into_iter()
            .map(|p| Value::Curve(Rc::new(Curve::new(p, true))))
            .collect(),
    )
}

/// The region a list of closed curves encloses: a curve inside another is a hole in it.
fn region_of(curves: &[&Curve]) -> Result<Vec<Vec<P2>>, String> {
    let mut loops: Vec<Vec<P2>> = Vec::with_capacity(curves.len());
    for (i, c) in curves.iter().enumerate() {
        if !c.closed || c.points.len() < 3 {
            return Err(format!(
                "curve {} isn't a closed outline of 3 or more points",
                i + 1
            ));
        }
        loops.push(c.points.iter().map(|p| [p[0], p[1]]).collect());
    }
    let holes: Vec<bool> = loops
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let Some(p) = l.first() else { return false };
            let around = loops
                .iter()
                .enumerate()
                .filter(|(j, o)| *j != i && region::inside(*p, o))
                .count();
            around % 2 == 1
        })
        .collect();
    for (l, hole) in loops.iter_mut().zip(holes) {
        if (region::area(l) < 0.0) != hole {
            l.reverse();
        }
    }
    region::clean(&loops, 1)
}

/// The straight pieces of some curves, flat.
fn straights(curves: &[&Curve]) -> Vec<[P2; 2]> {
    curves
        .iter()
        .flat_map(|c| c.segments())
        .map(|(a, b)| [[a[0], a[1]], [b[0], b[1]]])
        .collect()
}

pub(super) fn fill(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    let curves = curves_of(a.items(0)?, "outline")?;
    let line = a.positive(1)?;
    let gap = a.num(3)?;
    let region = region_of(&curves)?;
    let sides: usize = region.iter().map(Vec::len).sum();
    let across = match a.items(8)? {
        [Value::Number(_)] => Vec::new(),
        bends => straights(&curves_of(bends, "bend line")?),
    };
    ctx.spend(4 * sides * (1 + across.len() / 8))?;
    let filled = fill::fill(
        &region,
        &Fill {
            line,
            join: Join::parse(text_or(a, 2, "zipper")?)?,
            gap: if gap > 0.0 { gap } else { line / 2.0 },
            seam: a.num(4)?,
            outward: a.flag(5)?,
            rings: a.count(6, 0, 2000)?,
            holes: Holes::parse(text_or(a, 7, "around")?)?,
            across,
            edge: a.count(9, 0, 100)?,
            max_points: ctx.remaining().min(MAX_PATH_POINTS),
        },
    )?;
    if filled.along > 0 {
        ctx.warn(format!(
            "no room to turn beside {}, so the lines run along {}",
            if filled.along == 1 {
                "a long bend".to_string()
            } else {
                format!("{} long bends", filled.along)
            },
            if filled.along == 1 { "it" } else { "them" }
        ));
    }
    ctx.spend(filled.lines.iter().map(|l| l.points.len()).sum())?;
    Value::list(
        filled
            .lines
            .into_iter()
            .map(|l| Value::Curve(Rc::new(l)))
            .collect(),
    )
}

/// The curve with points added on its sides, none further from the last than `length` says at
/// the last one.
fn subdivided(c: &Curve, length: &dyn Fn(P3) -> f64, max_points: usize) -> Result<Curve, String> {
    let mut out: Vec<P3> = c.points.first().copied().into_iter().collect();
    // A line that carries its own bead keeps it: a side's new points have its width.
    let n = c.points.len();
    let own = |i: usize| c.bead.as_ref().and_then(|b| b.get(i % n)).copied();
    let mut bead: Vec<[f64; 2]> = own(0).into_iter().collect();
    for (i, (a, b)) in c.segments().enumerate() {
        let d = crate::geom::dist3(a, b);
        if d <= 0.0 {
            continue;
        }
        let mut done = 0.0;
        loop {
            let here = crate::geom::lerp3(a, b, done / d);
            let step = length(here);
            if !(step.is_finite() && step > 0.0) {
                return Err(format!(
                    "`length` must be more than 0 everywhere, but it's {step} at ({:.2}, {:.2})",
                    here[0], here[1]
                ));
            }
            // The last two pieces of a side share what's left, so none is a sliver.
            let left = d - done;
            if left <= step * (1.0 + 1e-9) {
                break;
            }
            done += if left < 2.0 * step { left / 2.0 } else { step };
            out.push(crate::geom::lerp3(a, b, done / d));
            bead.extend(own(i + 1));
            if out.len() > max_points {
                return Err("this needs too many points; use a larger length".into());
            }
        }
        out.push(b);
        bead.extend(own(i + 1));
    }
    if c.closed {
        out.pop();
        // (The move back to the first point has that point's.)
        bead.pop();
    }
    Ok(Curve {
        bead: c.bead.as_ref().map(|_| bead),
        ..Curve::new(out, c.closed)
    })
}

pub(super) fn subdivide(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    let c = a.curve(0)?;
    let length = a.field(1)?;
    // Coarser while a slider is dragged.
    let coarser = if ctx.samples(0, 1) == 0 { 2.5 } else { 1.0 };
    let most = ctx.remaining().min(MAX_PATH_POINTS);
    let out = subdivided(c, &|p| coarser * length.at(p), most)?;
    ctx.spend(out.points.len())?;
    Ok(Value::Curve(Rc::new(out)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hinge_is_the_grasshopper_graph() {
        // Control points (0, 0), (0.5, 0), (0.5, 1), (1, 1): halfway up halfway across, and
        // steeper there than a smoothstep.
        let h = |d: f64| thickness_at(&[d, 0.4, 12.5, 0.0]).unwrap();
        assert!((h(0.0) - 0.4).abs() < 1e-12);
        assert!((h(6.25) - 0.7).abs() < 1e-12);
        assert!((h(12.5) - 1.0).abs() < 1e-12 && h(500.0) == 1.0);
        for k in 0..=100 {
            let s = f64::from(k) / 100.0;
            let (x, y) = (
                1.5 * s * (1.0 - s) + s * s * s,
                3.0 * s * s - 2.0 * s * s * s,
            );
            assert!((h(12.5 * x) - (0.4 + 0.6 * y)).abs() < 1e-9);
        }
        // Level first, and a step when there's no room to ease.
        assert_eq!(thickness_at(&[1.9, 0.5, 6.0, 2.0]).unwrap(), 0.5);
        assert_eq!(thickness_at(&[1.9, 0.5, 2.0, 2.0]).unwrap(), 0.5);
        assert_eq!(thickness_at(&[2.1, 0.5, 2.0, 2.0]).unwrap(), 1.0);
    }

    #[test]
    fn subdividing_keeps_corners_and_follows_the_length() {
        let c = Curve::new(vec![[0.0; 3], [10.0, 0.0, 0.0], [10.0, 7.0, 0.0]], false);
        let out = subdivided(&c, &|_| 3.0, 1000).unwrap();
        assert!(c.points.iter().all(|p| out.points.contains(p)));
        assert!(
            out.segments()
                .all(|(a, b)| crate::geom::dist3(a, b) <= 3.0 + 1e-9)
        );
        let closed = subdivided(&Curve::polygon(4, 10.0), &|p| 1.0 + p[0].abs(), 1000).unwrap();
        assert!(closed.closed && closed.points.len() > 8);
        assert!(subdivided(&c, &|_| 0.0, 1000).is_err());
        assert!(subdivided(&c, &|_| 1e-3, 1000).is_err());
        // Each new point has the bead of the move it's on.
        for closed in [false, true] {
            let own = Curve {
                bead: Some(vec![[1.0, 0.0], [2.0, 0.0], [3.0, 0.5]]),
                ..Curve::new(c.points.clone(), closed)
            };
            let out = subdivided(&own, &|_| 3.0, 1000).unwrap();
            let bead = out.bead.unwrap();
            assert_eq!(bead.len(), out.points.len());
            for (p, b) in out.points.iter().zip(&bead).skip(1) {
                let on = if p[1] == 0.0 {
                    [2.0, 0.0]
                } else if p[0] == 10.0 {
                    [3.0, 0.5]
                } else {
                    [1.0, 0.0]
                };
                assert_eq!(*b, on, "{p:?}");
            }
        }
    }
}
