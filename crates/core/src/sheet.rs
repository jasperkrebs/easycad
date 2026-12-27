//! Folding sheets: a flat sheet with flanges on it, each past a bend, like sheet metal in a CAD
//! program (`docs/folding-sheets.md`).
//!
//! A [`Sheet`] is kept as its flat pattern, on the bed: a base face and strips on its sides, each
//! strip carried by the one before it, past a bend of its own angle. The pattern is what prints;
//! [`Folded`] is where every place of it goes once the bends are bent, all the way or part of it.
//!
//! The bed side is the outside of a bend with a positive angle: the sheet folds up, towards the
//! top of the print, where the thinner stripe along the bend is. A bend of angle A takes
//! `(radius + k · thickness) · A` of the flat sheet (its bend allowance): the length of the fibre
//! that neither stretches nor shrinks, `k` of the way through from the inside.

use crate::geom::{P2, P3, Xform, cross3, dot3, sub3};
use crate::region;
use crate::surface::Surface;
use std::rc::Rc;

/// The most faces a sheet may have.
const MAX_FACES: usize = 4000;
/// How far apart lengths may be and still count as the same (mm).
const SAME: f64 = 1e-6;
/// How closely round corners follow a circle (mm).
const ROUND: f64 = 0.01;

/// A sheet with its flanges, flat.
#[derive(Debug, Clone, PartialEq)]
pub struct Sheet {
    /// How thick it is where the folds are worked out (mm).
    pub thickness: f64,
    /// Inside radius of the bends (mm).
    pub radius: f64,
    /// Where the sheet neither stretches nor shrinks in a bend, from the inside: 0.5 halfway.
    pub k: f64,
    /// The line it prints with (mm): strips are a whole, even number of them wide, so rings fill
    /// them. 0: any width.
    pub line: f64,
    faces: Vec<Face>,
    /// The base's own +X in the plan (it turns with the sheet).
    turn: P2,
}

/// One flat piece of the sheet.
#[derive(Debug, Clone, PartialEq)]
struct Face {
    name: Rc<str>,
    /// Counter-clockwise, in the flat pattern.
    outline: Vec<P2>,
    /// The face it's on and the bend between them (none: straight on).
    parent: Option<(usize, Option<Bend>)>,
    /// A strip's frame, to put more on its sides. The base goes by its outline.
    strip: Option<Strip>,
    joint: Join,
}

/// Whether a face is joined to the one it lies on once folded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Join {
    No,
    /// Its middle, where it happens to lie on one: a piece on the way to a joined end, like a
    /// wrap's passing over the leg beside it.
    Passing,
    /// Its end, always.
    End,
}

/// A strip running `length` along `out` from the edge that starts at `left`, `width` wide.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Strip {
    /// The left end of the edge it starts at, looking along `out`.
    left: P2,
    out: P2,
    width: f64,
    length: f64,
    /// Radius of its far corners, left and right.
    round: [f64; 2],
}

/// A bend across the sheet: it starts at the edge from `left` (`width` long, looking along
/// `out`) and takes `allowance` of the flat sheet.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Bend {
    left: P2,
    out: P2,
    width: f64,
    /// In radians; positive folds up.
    angle: f64,
    allowance: f64,
}

/// To the right of `out`.
fn right(out: P2) -> P2 {
    [out[1], -out[0]]
}

fn along(p: P2, d: P2, t: f64) -> P2 {
    [p[0] + d[0] * t, p[1] + d[1] * t]
}

impl Strip {
    fn outline(&self) -> Vec<P2> {
        let r = right(self.out);
        let at = |u: f64, v: f64| along(along(self.left, self.out, u), r, v);
        let (w, l) = (self.width, self.length);
        // Counter-clockwise: along the near edge to the right, out, back along the end.
        let mut out = vec![at(0.0, 0.0), at(0.0, w)];
        // The far right corner, then the far left one, each a quarter round.
        for (k, radius) in [(1, self.round[1]), (0, self.round[0])] {
            if radius <= SAME {
                out.push(at(l, if k == 1 { w } else { 0.0 }));
                continue;
            }
            let v = if k == 1 { w - radius } else { radius };
            let n = quarter_steps(radius);
            for s in 0..=n {
                let a = std::f64::consts::FRAC_PI_2 * s as f64 / n as f64;
                let (sin, cos) = a.sin_cos();
                // Right corner: from the right side round to the end; left: from the end on.
                let (du, dv) = if k == 1 { (sin, cos) } else { (cos, -sin) };
                out.push(at(l - radius + radius * du, v + radius * dv));
            }
        }
        // Without repeats (a full round end's quarters meet, corners may reach the near edge).
        out.dedup_by(|a, b| (a[0] - b[0]).hypot(a[1] - b[1]) <= SAME);
        out
    }

    /// The middle of the round end (or, square, half a width back from the end): where it's
    /// joined.
    fn tip(&self) -> P2 {
        let back = (self.width / 2.0).min(self.length);
        along(
            along(self.left, self.out, self.length - back),
            right(self.out),
            self.width / 2.0,
        )
    }
}

/// Steps in a quarter circle of this radius, to stay within [`ROUND`] of it.
fn quarter_steps(radius: f64) -> usize {
    let a = 2.0 * (1.0 - (ROUND / radius).min(1.0)).acos();
    ((std::f64::consts::FRAC_PI_2 / a.max(0.01)).ceil() as usize).clamp(2, 180)
}

impl Bend {
    fn outline(&self) -> Vec<P2> {
        let r = right(self.out);
        let far = along(self.left, self.out, self.allowance);
        vec![
            self.left,
            along(self.left, r, self.width),
            along(far, r, self.width),
            far,
        ]
    }

    /// Its middle line across the sheet.
    fn line(&self) -> [P2; 2] {
        let a = along(self.left, self.out, self.allowance / 2.0);
        [a, along(a, right(self.out), self.width)]
    }

    /// How places move once it's bent by `amount` of its angle, `u` into it (at most its whole
    /// allowance): round the bend's axis, after sliding back the length already used up.
    fn bent(&self, sheet: &Sheet, amount: f64, u: f64) -> Option<Xform> {
        let angle = self.angle * amount;
        if angle.abs() < 1e-9 {
            return None;
        }
        let u = u.clamp(0.0, self.allowance);
        // The fibre that keeps its length: its height above the bed, and how far from the axis.
        let inside = sheet.k * sheet.thickness;
        let fibre = if angle > 0.0 {
            sheet.thickness - inside
        } else {
            inside
        };
        let reach = self.allowance / angle.abs();
        let axis_z = fibre + reach * angle.signum();
        let out = [self.out[0], self.out[1], 0.0];
        let back = Xform::translate(-out[0] * u, -out[1] * u, 0.0);
        let turn = Xform::rotate_axis(
            (angle * u / self.allowance).to_degrees(),
            cross3(out, [0.0, 0.0, 1.0]),
            [self.left[0], self.left[1], axis_z],
        )?;
        Some(turn.after(&back))
    }
}

/// Which side of a face, as a recipe names it.
#[derive(Debug, Clone, PartialEq)]
pub enum Side {
    /// "end", "left", "right"; on the base also "front" and "back".
    Named(String),
    /// A direction in degrees: on the base 0 is +X and 90 +Y; on a strip 0 is its end.
    Toward(f64),
}

/// Where along its side a flange goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Start,
    Middle,
    End,
}

/// What [`Sheet::flange`] adds.
#[derive(Debug, Clone)]
pub struct Flange {
    /// The name of the faces it goes on: every face with that name gets one.
    pub on: String,
    pub sides: Vec<Side>,
    /// The fold before each piece (degrees, positive up, 0 straight on) and the piece's length:
    /// several make a chain, each on the end of the one before.
    pub folds: Vec<(f64, f64)>,
    /// 0: the whole side.
    pub width: f64,
    pub align: Align,
    pub at: f64,
    /// Flat sheet before the first bend.
    pub before: f64,
    /// Corner radius at the far end, left and right.
    pub round: [f64; 2],
    pub name: String,
    pub joint: bool,
}

/// A side to put something on: from its left end to its right (looking outward), which way is
/// out, and whether places along it count from the right end (a strip's right side: from the
/// strip's own bend outward, like its left).
struct Edge {
    left: P2,
    out: P2,
    length: f64,
    from_right: bool,
    /// Lengths at both ends that are rounded off, left and right.
    lost: [f64; 2],
}

impl Sheet {
    /// A flat base face.
    pub fn new(
        outline: &[P2],
        thickness: f64,
        radius: f64,
        k: f64,
        line: f64,
        name: &str,
    ) -> Result<Sheet, String> {
        for (what, v, low, high) in [
            ("thickness", thickness, 1e-3, 1000.0),
            ("radius", radius, 0.0, 10_000.0),
            ("k", k, 0.0, 1.0),
            ("line", line, 0.0, 1000.0),
        ] {
            if !(v.is_finite() && (low..=high).contains(&v)) {
                return Err(format!("`{what}` must be {low} to {high}, got {v}"));
            }
        }
        let mut loops = region::clean(&[outline.to_vec()], 1)?;
        if loops.is_empty() {
            let mut back = outline.to_vec();
            back.reverse();
            loops = region::clean(&[back], 1)?;
        }
        if loops.len() != 1 {
            return Err("the outline crosses itself or encloses nothing".into());
        }
        let outline = loops.pop().unwrap_or_default();
        Ok(Sheet {
            thickness,
            radius,
            k,
            line,
            faces: vec![Face {
                name: name.into(),
                outline,
                parent: None,
                strip: None,
                joint: Join::No,
            }],
            turn: [1.0, 0.0],
        })
    }

    /// Whether every place on it is a real number.
    pub fn is_finite(&self) -> bool {
        self.faces
            .iter()
            .flat_map(|f| &f.outline)
            .flatten()
            .all(|v| v.is_finite())
    }

    pub fn face_count(&self) -> usize {
        self.faces.len()
    }

    pub fn bend_count(&self) -> usize {
        self.bends().count()
    }

    fn bends(&self) -> impl Iterator<Item = &Bend> {
        self.faces
            .iter()
            .filter_map(|f| f.parent.as_ref().and_then(|p| p.1.as_ref()))
    }

    /// The width a strip prints at: the nearest even number of lines, at least two.
    pub fn snapped(&self, width: f64) -> f64 {
        if self.line > 0.0 {
            2.0 * self.line * (width / (2.0 * self.line)).round().max(1.0)
        } else {
            width
        }
    }

    /// The names faces go by, each once.
    fn names(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for f in &self.faces {
            if !f.name.is_empty() && !out.contains(&&*f.name) {
                out.push(&f.name);
            }
        }
        out
    }

    /// A flange on every face called `f.on`, on each of its sides `f.sides`.
    pub fn flange(&self, f: &Flange) -> Result<Sheet, String> {
        let on: Vec<usize> = (0..self.faces.len())
            .filter(|&i| *self.faces[i].name == *f.on)
            .collect();
        if on.is_empty() {
            return Err(format!(
                "there's no face \"{}\" to put it on; the sheet has {}",
                f.on,
                self.names()
                    .iter()
                    .map(|n| format!("\"{n}\""))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        for &(angle, length) in &f.folds {
            if !(angle.is_finite() && angle.abs() <= 180.0) {
                return Err(format!("`angle` must be -180 to 180 degrees, got {angle}"));
            }
            if !(length.is_finite() && length > SAME) {
                return Err(format!("`{}` has no length left ({length:.2} mm)", f.name));
            }
        }
        if f.before < -SAME || !f.before.is_finite() {
            return Err(format!(
                "`before` must be 0 or more, got {:.3}: there's no room for the bend",
                f.before
            ));
        }
        let mut out = self.clone();
        for &i in &on {
            for side in &f.sides {
                out.add(i, side, f)?;
            }
        }
        Ok(out)
    }

    fn add(&mut self, on: usize, side: &Side, f: &Flange) -> Result<(), String> {
        if self.faces.len() + f.folds.len() + 1 > MAX_FACES {
            return Err(format!("a sheet can have {MAX_FACES} faces at most"));
        }
        let edge = self.edge(on, side)?;
        let width = if f.width > 0.0 {
            self.snapped(f.width)
        } else {
            edge.length
        };
        let mm = |v: f64| easycad_lang::format_number((v * 100.0).round() / 100.0);
        if width > edge.length + 1e-3 {
            return Err(format!(
                "`{}` is {} mm wide, but the side of `{}` it goes on is only {} mm",
                f.name,
                mm(width),
                f.on,
                mm(edge.length)
            ));
        }
        let start = match f.align {
            Align::Start => f.at,
            Align::Middle => (edge.length - width) / 2.0 + f.at,
            Align::End => edge.length - width - f.at,
        };
        let start = if edge.from_right {
            edge.length - width - start
        } else {
            start
        };
        let (low, high) = (edge.lost[0], edge.length - edge.lost[1] - width);
        if start < low - 1e-3 || start > high + 1e-3 {
            return Err(format!(
                "`{}` runs past the straight part of the side of `{}` it goes on ({} mm wide, {} mm along a side of {} mm)",
                f.name,
                f.on,
                mm(width),
                mm(if edge.from_right {
                    edge.length - width - start
                } else {
                    start
                }),
                mm(edge.length)
            ));
        }
        let mut left = along(edge.left, right(edge.out), start);
        let mut parent = on;
        let strip = |left: P2, length: f64, round: [f64; 2]| Strip {
            left,
            out: edge.out,
            width,
            length,
            round,
        };
        // Flat sheet before the first bend: part of the face it's on.
        if f.before > SAME {
            let s = strip(left, f.before, [0.0; 2]);
            self.faces.push(Face {
                name: "".into(),
                outline: s.outline(),
                parent: Some((parent, None)),
                strip: Some(s),
                joint: Join::No,
            });
            parent = self.faces.len() - 1;
            left = along(left, edge.out, f.before);
        }
        for (k, &(angle, length)) in f.folds.iter().enumerate() {
            let last = k + 1 == f.folds.len();
            let bend = (angle.abs() > 1e-9).then(|| {
                let angle = angle.to_radians();
                Bend {
                    left,
                    out: edge.out,
                    width,
                    angle,
                    allowance: ((self.radius + self.k * self.thickness) * angle.abs()).max(1e-4),
                }
            });
            left = along(left, edge.out, bend.map_or(0.0, |b| b.allowance));
            let round = if last {
                corners(f.round, width, length)
            } else {
                [0.0; 2]
            };
            let s = strip(left, length, round);
            self.faces.push(Face {
                name: if k == 0 {
                    f.name.as_str().into()
                } else {
                    format!("{} {}", f.name, k + 1).into()
                },
                outline: s.outline(),
                parent: Some((parent, bend)),
                strip: Some(s),
                joint: match (f.joint, last) {
                    (false, _) => Join::No,
                    (true, false) => Join::Passing,
                    (true, true) => Join::End,
                },
            });
            parent = self.faces.len() - 1;
            left = along(left, edge.out, length);
        }
        Ok(())
    }

    /// The side of face `on` that `side` names.
    fn edge(&self, on: usize, side: &Side) -> Result<Edge, String> {
        let face = &self.faces[on];
        let Some(s) = face.strip else {
            let degrees = match side {
                Side::Toward(d) => *d,
                Side::Named(n) => match n.as_str() {
                    "right" => 0.0,
                    "back" => 90.0,
                    "left" => 180.0,
                    "front" => 270.0,
                    _ => {
                        return Err(format!(
                            "`{}` has no side \"{n}\": use \"right\", \"back\", \"left\", \"front\" or a direction in degrees (0 is +X)",
                            face.name
                        ));
                    }
                },
            };
            let (sin, cos) = degrees.to_radians().sin_cos();
            let toward = [
                cos * self.turn[0] - sin * self.turn[1],
                cos * self.turn[1] + sin * self.turn[0],
            ];
            // The side facing that way most squarely; of several, the longest.
            let n = face.outline.len();
            let best = (0..n)
                .map(|i| {
                    let (a, b) = (face.outline[i], face.outline[(i + 1) % n]);
                    let len = (b[0] - a[0]).hypot(b[1] - a[1]);
                    let out = [(b[1] - a[1]) / len, (a[0] - b[0]) / len];
                    // Counter-clockwise, so looking outward it runs from right to left… the
                    // left end is where it ends.
                    (out[0] * toward[0] + out[1] * toward[1], len, b, out)
                })
                .max_by(|x, y| {
                    if (x.0 - y.0).abs() > 1e-6 {
                        x.0.total_cmp(&y.0)
                    } else {
                        x.1.total_cmp(&y.1)
                    }
                });
            return match best {
                Some((facing, length, left, out)) if facing > 0.7 => Ok(Edge {
                    left,
                    out,
                    length,
                    from_right: false,
                    lost: [0.0; 2],
                }),
                _ => Err(format!(
                    "`{}` has no straight side facing {degrees}°",
                    face.name
                )),
            };
        };
        let turned = |d: f64| ((d + 180.0).rem_euclid(360.0) - 180.0).round();
        let which = match side {
            Side::Named(n) => n.as_str(),
            Side::Toward(d) if turned(*d) == 0.0 => "end",
            Side::Toward(d) if turned(*d) == 90.0 => "left",
            Side::Toward(d) if turned(*d) == -90.0 => "right",
            Side::Toward(d) => {
                return Err(format!(
                    "`{}` is a strip: its sides are \"end\" (0), \"left\" (90) and \"right\" (-90), not {d}",
                    face.name
                ));
            }
        };
        let r = right(s.out);
        match which {
            "end" => Ok(Edge {
                left: along(s.left, s.out, s.length),
                out: s.out,
                length: s.width,
                from_right: false,
                lost: s.round,
            }),
            "left" => Ok(Edge {
                left: s.left,
                out: [-r[0], -r[1]],
                length: s.length,
                from_right: false,
                lost: [0.0, s.round[0]],
            }),
            "right" => Ok(Edge {
                left: along(along(s.left, s.out, s.length), r, s.width),
                out: r,
                length: s.length,
                from_right: true,
                lost: [s.round[1], 0.0],
            }),
            other => Err(format!(
                "`{}` is a strip: its sides are \"end\", \"left\" and \"right\", not \"{other}\"",
                face.name
            )),
        }
    }

    /// Every flat piece and bend of the pattern, with the name of the face it belongs to.
    fn pieces(&self) -> Vec<(&str, Vec<P2>)> {
        let mut out = Vec::new();
        for f in &self.faces {
            if let Some((_, Some(b))) = &f.parent {
                out.push((&*f.name, b.outline()));
            }
            out.push((&*f.name, f.outline.clone()));
        }
        out
    }

    /// The flat pattern's outline (and holes, clockwise): what prints. An error says which
    /// pieces lie over each other.
    pub fn flat(&self) -> Result<Vec<Vec<P2>>, String> {
        let pieces = self.pieces();
        let loops: Vec<Vec<P2>> = pieces.iter().map(|p| p.1.clone()).collect();
        let twice: Vec<Vec<P2>> = region::clean(&loops, 2)?
            .into_iter()
            .filter(|l| region::area(l) > 0.01)
            .collect();
        if let Some(l) = twice.first() {
            // Which two: the pieces round the middle of the overlap.
            let n = l.len() as f64;
            let c = l
                .iter()
                .fold([0.0; 2], |c, p| [c[0] + p[0] / n, c[1] + p[1] / n]);
            let mut names: Vec<&str> = pieces
                .iter()
                .filter(|(_, o)| region::inside(c, o))
                .map(|(n, _)| if n.is_empty() { "a flange" } else { n })
                .collect();
            names.dedup();
            return Err(match names.as_slice() {
                [a, b, ..] => {
                    format!(
                        "`{a}` and `{b}` lie over each other in the flat pattern: move or shorten one"
                    )
                }
                [a] => format!(
                    "two `{a}` lie over each other in the flat pattern: move or shorten them"
                ),
                _ => "pieces lie over each other in the flat pattern: move or shorten one".into(),
            });
        }
        region::clean(&loops, 1)
    }

    /// The bends' middle lines on the flat pattern.
    pub fn bend_lines(&self) -> Vec<[P2; 2]> {
        self.bends().map(Bend::line).collect()
    }

    /// The sheet moved or turned on the bed.
    pub fn transformed(&self, x: &Xform) -> Result<Sheet, String> {
        let (i, j, up) = (
            x.apply_vector([1.0, 0.0, 0.0]),
            x.apply_vector([0.0, 1.0, 0.0]),
            x.apply_vector([0.0, 0.0, 1.0]),
        );
        let near = |a: P3, b: P3| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-9);
        let flat = near(up, [0.0, 0.0, 1.0])
            && near(j, [-i[1], i[0], 0.0])
            && (i[0].hypot(i[1]) - 1.0).abs() < 1e-9
            && x.apply([0.0; 3])[2].abs() < 1e-9;
        if !flat {
            return Err(
                "a sheet lies flat on the bed: it can only be moved in x and y and turned about Z (`place` puts the folded one anywhere)"
                    .into(),
            );
        }
        let p = |q: P2| {
            let r = x.apply([q[0], q[1], 0.0]);
            [r[0], r[1]]
        };
        let v = |q: P2| {
            let r = x.apply_vector([q[0], q[1], 0.0]);
            [r[0], r[1]]
        };
        let faces = self
            .faces
            .iter()
            .map(|f| Face {
                name: f.name.clone(),
                outline: f.outline.iter().map(|q| p(*q)).collect(),
                parent: f.parent.map(|(on, b)| {
                    (
                        on,
                        b.map(|b| Bend {
                            left: p(b.left),
                            out: v(b.out),
                            ..b
                        }),
                    )
                }),
                strip: f.strip.map(|s| Strip {
                    left: p(s.left),
                    out: v(s.out),
                    ..s
                }),
                joint: f.joint,
            })
            .collect();
        Ok(Sheet {
            faces,
            turn: v(self.turn),
            ..self.clone()
        })
    }
}

/// Far corner radii that fit a strip this wide and long.
fn corners(round: [f64; 2], width: f64, length: f64) -> [f64; 2] {
    let [mut l, mut r] = round.map(|v| if v.is_finite() { v.max(0.0) } else { 0.0 });
    // Each alone at most the width; together no more than it.
    l = l.min(width).min(length);
    r = r.min(width).min(length);
    if l + r > width {
        if l >= width / 2.0 && r >= width / 2.0 {
            (l, r) = (width / 2.0, width / 2.0);
        } else if l > r {
            l = width - r;
        } else {
            r = width - l;
        }
    }
    [l, r]
}

/// Where a joined flange's end lies once folded.
#[derive(Debug, Clone, PartialEq)]
pub struct Joint {
    /// The flange, and the face its end lies on (none: it doesn't reach one).
    pub name: String,
    pub on: Option<String>,
    /// Space between the two (negative: they run into each other), mm.
    pub gap: f64,
    /// The middle of the joint on the flat flange, and on the flat face it lies on.
    pub tip: P2,
    pub landing: Option<P2>,
    /// The face is on the flange's bed side.
    pub beneath: bool,
    /// Half the flange's width.
    pub radius: f64,
}

/// One flat or bent piece of a folded sheet.
#[derive(Debug, Clone, PartialEq)]
struct Piece {
    outline: Vec<P2>,
    low: P2,
    high: P2,
    /// Where a flat piece goes; for a bend, where the face before it goes.
    place: Xform,
    bend: Option<Bend>,
}

/// A sheet folded, all the way or part of it: where every place on the flat pattern goes.
#[derive(Debug, Clone, PartialEq)]
pub struct Folded {
    sheet: Sheet,
    amount: f64,
    pieces: Vec<Piece>,
    /// Where each face goes.
    faces: Vec<Xform>,
}

impl Folded {
    /// `amount` 0 is flat, 1 folded.
    pub fn new(sheet: &Sheet, amount: f64) -> Folded {
        let mut faces: Vec<Xform> = Vec::with_capacity(sheet.faces.len());
        let mut pieces = Vec::new();
        for f in &sheet.faces {
            let mut place = Xform::translate(0.0, 0.0, 0.0);
            if let Some((on, bend)) = &f.parent {
                place = faces.get(*on).copied().unwrap_or(place);
                if let Some(b) = bend {
                    pieces.push(Piece::new(b.outline(), place, Some(*b)));
                    if let Some(x) = b.bent(sheet, amount, b.allowance) {
                        place = place.after(&x);
                    }
                }
            }
            pieces.push(Piece::new(f.outline.clone(), place, None));
            faces.push(place);
        }
        Folded {
            sheet: sheet.clone(),
            amount,
            pieces,
            faces,
        }
    }

    /// How the sheet round the place `p` on the flat pattern moves (a turn and a move).
    pub fn frame(&self, p: P2) -> Xform {
        let near = |q: &&Piece| {
            p[0] >= q.low[0] - SAME
                && p[0] <= q.high[0] + SAME
                && p[1] >= q.low[1] - SAME
                && p[1] <= q.high[1] + SAME
        };
        let piece = self
            .pieces
            .iter()
            .filter(near)
            .find(|q| region::inside(p, &q.outline))
            .or_else(|| {
                // On an edge, or just off the sheet: the closest piece.
                let far = |q: &Piece| region::closest(p, &q.outline).map_or(f64::MAX, |c| c.0);
                self.pieces.iter().min_by(|a, b| far(a).total_cmp(&far(b)))
            });
        let Some(piece) = piece else {
            return Xform::translate(0.0, 0.0, 0.0);
        };
        match &piece.bend {
            Some(b) => {
                let u = (p[0] - b.left[0]) * b.out[0] + (p[1] - b.left[1]) * b.out[1];
                match b.bent(&self.sheet, self.amount, u) {
                    Some(x) => piece.place.after(&x),
                    None => piece.place,
                }
            }
            None => piece.place,
        }
    }

    pub fn apply(&self, p: P3) -> P3 {
        self.frame([p[0], p[1]]).apply(p)
    }

    /// The folded sheet as solids: a slab per face, a bent strip per bend.
    pub fn solids(&self) -> Vec<Surface> {
        let t = self.sheet.thickness;
        let solid = |sections: Vec<Vec<P3>>| Surface {
            sections,
            closed: true,
            capped: true,
            straight: true,
            looped: false,
            revolution: None,
        };
        self.pieces
            .iter()
            .map(|q| match &q.bend {
                None => solid(
                    [0.0, t]
                        .iter()
                        .map(|&z| {
                            q.outline
                                .iter()
                                .map(|p| q.place.apply([p[0], p[1], z]))
                                .collect()
                        })
                        .collect(),
                ),
                Some(b) => {
                    let steps = ((b.angle * self.amount).to_degrees().abs() / 6.0).ceil();
                    let steps = (steps as usize).clamp(1, 60);
                    let r = right(b.out);
                    solid(
                        (0..=steps)
                            .map(|s| {
                                let u = b.allowance * s as f64 / steps as f64;
                                let x = b
                                    .bent(&self.sheet, self.amount, u)
                                    .map_or(q.place, |x| q.place.after(&x));
                                let (l, r) = (
                                    along(b.left, b.out, u),
                                    along(along(b.left, b.out, u), r, b.width),
                                );
                                [
                                    [l[0], l[1], 0.0],
                                    [r[0], r[1], 0.0],
                                    [r[0], r[1], t],
                                    [l[0], l[1], t],
                                ]
                                .iter()
                                .map(|p| x.apply(*p))
                                .collect()
                            })
                            .collect(),
                    )
                }
            })
            .collect()
    }

    /// Where every flange marked as a joint ends up, and what it lies on. Best read fully
    /// folded.
    pub fn joints(&self) -> Vec<Joint> {
        let t = self.sheet.thickness;
        let mut out = Vec::new();
        for (i, f) in self.sheet.faces.iter().enumerate() {
            let Some(s) = f.strip.filter(|_| f.joint != Join::No) else {
                continue;
            };
            let tip = match f.joint {
                Join::End => s.tip(),
                _ => along(
                    along(s.left, s.out, s.length / 2.0),
                    right(s.out),
                    s.width / 2.0,
                ),
            };
            let mine = self.faces[i];
            let normal = mine.apply_vector([0.0, 0.0, 1.0]);
            let middle = mine.apply([tip[0], tip[1], t / 2.0]);
            // The closest face lying alongside, right under or over the joint.
            let mut best: Option<(f64, usize, P2, f64)> = None;
            for (j, g) in self.sheet.faces.iter().enumerate() {
                if i == j || f.parent.as_ref().is_some_and(|p| p.0 == j) {
                    continue;
                }
                let theirs = self.faces[j];
                let up = theirs.apply_vector([0.0, 0.0, 1.0]);
                if dot3(up, normal).abs() < 0.995 {
                    continue;
                }
                // The joint in their own flat frame: back through a turn and a move.
                let d = sub3(middle, theirs.apply([0.0; 3]));
                let (x, y) = (
                    theirs.apply_vector([1.0, 0.0, 0.0]),
                    theirs.apply_vector([0.0, 1.0, 0.0]),
                );
                let q = [dot3(d, x), dot3(d, y)];
                let over = dot3(d, up) - t / 2.0;
                let gap = over.abs() - t;
                if region::inside(q, &g.outline)
                    && gap < 4.0 * t + 2.0
                    && best.is_none_or(|b| gap.abs() < b.0)
                {
                    best = Some((gap.abs(), j, q, over));
                }
            }
            if f.joint == Join::Passing && best.is_none_or(|b| b.0 > t) {
                continue;
            }
            let radius = s.width.min(s.length) / 2.0;
            out.push(Joint {
                name: f.name.to_string(),
                on: best.map(|b| self.sheet.faces[b.1].name.to_string()),
                gap: best.map_or(0.0, |b| b.3.abs() - t),
                tip,
                landing: best.map(|b| b.2),
                beneath: best.is_some_and(|(_, j, _, over)| {
                    let up = self.faces[j].apply_vector([0.0, 0.0, 1.0]);
                    over * dot3(up, normal) > 0.0
                }),
                radius,
            });
        }
        out
    }
}

impl Piece {
    fn new(outline: Vec<P2>, place: Xform, bend: Option<Bend>) -> Piece {
        let mut low = [f64::INFINITY; 2];
        let mut high = [f64::NEG_INFINITY; 2];
        for p in &outline {
            for k in 0..2 {
                low[k] = low[k].min(p[k]);
                high[k] = high[k].max(p[k]);
            }
        }
        Piece {
            outline,
            low,
            high,
            place,
            bend,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::dist3;

    fn square(half: f64) -> Vec<P2> {
        vec![[-half, -half], [half, -half], [half, half], [-half, half]]
    }

    fn plain(on: &str, side: &str, angle: f64, length: f64, name: &str) -> Flange {
        Flange {
            on: on.into(),
            sides: vec![Side::Named(side.into())],
            folds: vec![(angle, length)],
            width: 0.0,
            align: Align::Middle,
            at: 0.0,
            before: 0.0,
            round: [0.0; 2],
            name: name.into(),
            joint: false,
        }
    }

    #[test]
    fn a_right_angle_takes_its_bend_allowance() {
        let s = Sheet::new(&square(50.0), 3.0, 1.0, 0.5, 0.0, "base")
            .unwrap()
            .flange(&plain("base", "right", 90.0, 40.0, "wall"))
            .unwrap();
        // π/2 · (1 + 0.5 · 3) = 3.927 mm.
        let allowance = std::f64::consts::FRAC_PI_2 * 2.5;
        let flat = s.flat().unwrap();
        assert_eq!(flat.len(), 1);
        let reach = flat[0].iter().map(|p| p[0]).fold(0.0, f64::max);
        assert!((reach - (90.0 + allowance)).abs() < 1e-9);
        let line = s.bend_lines()[0];
        assert!((line[0][0] - (50.0 + allowance / 2.0)).abs() < 1e-9);
        // Folded: the wall's outside is the bend's outside radius out, and as high again.
        let f = Folded::new(&s, 1.0);
        let top = f.apply([90.0 + allowance, 0.0, 0.0]);
        assert!(dist3(top, [54.0, 0.0, 44.0]) < 1e-9, "{top:?}");
        let inner = f.apply([90.0 + allowance, 0.0, 3.0]);
        assert!(dist3(inner, [51.0, 0.0, 44.0]) < 1e-9, "{inner:?}");
        // Flat: everything where it was.
        let flat = Folded::new(&s, 0.0);
        assert_eq!(flat.apply([90.0, 1.0, 2.0]), [90.0, 1.0, 2.0]);
    }

    #[test]
    fn folding_keeps_every_place_in_one_piece() {
        // Either way round, all the way and part of it: neighbouring places stay neighbours, and
        // the fibre that keeps its length does.
        for (angle, amount) in [(90.0, 1.0), (-135.0, 1.0), (170.0, 0.4), (45.0, 0.01)] {
            let s = Sheet::new(&square(20.0), 4.0, 2.0, 0.4, 0.0, "base")
                .unwrap()
                .flange(&plain("base", "back", angle, 30.0, "up"))
                .unwrap();
            let f = Folded::new(&s, amount);
            let fibre = if angle > 0.0 { 4.0 - 1.6 } else { 1.6 };
            let mut last = f.apply([3.0, 0.0, fibre]);
            let mut length = 0.0;
            for k in 1..=5000 {
                let p = f.apply([3.0, 0.01 * f64::from(k), fibre]);
                let step = dist3(p, last);
                assert!(step < 0.0101, "{angle}: a jump of {step} at {k}");
                length += step;
                last = p;
            }
            assert!((length - 50.0).abs() < 0.01, "{angle}: {length}");
        }
    }

    #[test]
    fn chains_wrap_and_strips_snap_to_lines() {
        // Three folds of 90° bring a strip back to where it started: a square tube.
        let side = 40.0;
        let s = Sheet::new(&square(side / 2.0), 2.0, 1.0, 0.5, 5.0, "base").unwrap();
        let s = s
            .flange(&Flange {
                folds: vec![(90.0, side), (90.0, side), (90.0, side)],
                width: 22.0,
                ..plain("base", "right", 0.0, 0.0, "tube")
            })
            .unwrap();
        assert_eq!((s.face_count(), s.bend_count()), (4, 3));
        // 22 mm is nearest to 4 lines of 5.
        let bend = s.bend_lines()[0];
        assert!(((bend[0][1] - bend[1][1]).abs() - 20.0).abs() < 1e-9);
        let allowance = std::f64::consts::FRAC_PI_2 * 2.0;
        let end = 20.0 + 3.0 * (allowance + side);
        let f = Folded::new(&s, 1.0);
        let p = f.apply([end, 0.0, 0.0]);
        assert!(dist3(p, [-23.0, 0.0, 3.0]) < 1e-9, "{p:?}");
    }

    #[test]
    fn every_face_of_a_name_gets_its_flange() {
        let s = Sheet::new(&square(30.0), 2.0, 1.0, 0.5, 0.0, "base").unwrap();
        let all = Flange {
            sides: [0.0, 90.0, 180.0, 270.0].map(Side::Toward).to_vec(),
            ..plain("base", "", 90.0, 20.0, "wall")
        };
        let s = s.flange(&all).unwrap();
        let tab = Flange {
            width: 8.0,
            align: Align::Start,
            at: 5.0,
            ..plain("wall", "right", 90.0, 6.0, "tab")
        };
        let s = s.flange(&tab).unwrap();
        assert_eq!((s.face_count(), s.bend_count()), (9, 8));
        assert_eq!(s.flat().unwrap().len(), 1);
        // On a strip's side, places count from its own bend outward, left and right alike.
        let near = 30.0 + std::f64::consts::FRAC_PI_2 * 2.0 + 5.0;
        for side in ["left", "right"] {
            let s = Sheet::new(&square(30.0), 2.0, 1.0, 0.5, 0.0, "base")
                .unwrap()
                .flange(&plain("base", "back", 90.0, 20.0, "wall"))
                .unwrap()
                .flange(&Flange {
                    sides: vec![Side::Named(side.into())],
                    ..tab.clone()
                })
                .unwrap();
            let l = s.bend_lines()[1];
            let (lo, hi) = (l[0][1].min(l[1][1]), l[0][1].max(l[1][1]));
            assert!((lo - near).abs() < 1e-9 && (hi - near - 8.0).abs() < 1e-9);
        }
    }

    #[test]
    fn joints_find_the_face_they_lie_on() {
        // A box whose walls hold on to each other with tabs round the corners, outside.
        let (t, r) = (2.0, 1.0);
        let s = Sheet::new(&square(30.0), t, r, 0.5, 0.0, "base").unwrap();
        let s = s
            .flange(&Flange {
                sides: [0.0, 90.0, 180.0, 270.0].map(Side::Toward).to_vec(),
                ..plain("base", "", 90.0, 30.0, "wall")
            })
            .unwrap();
        // The wall's edge is at 30, the next wall's outside at 30 + r + t.
        let tab = Flange {
            before: t,
            round: [5.0; 2],
            joint: true,
            width: 10.0,
            ..plain("wall", "right", 90.0, 15.0, "tab")
        };
        let joined = s.flange(&tab).unwrap();
        let joints = Folded::new(&joined, 1.0).joints();
        assert_eq!(joints.len(), 4);
        for j in &joints {
            assert_eq!(j.on.as_deref(), Some("wall"));
            assert!(j.gap.abs() < 1e-9, "{}", j.gap);
            assert!(j.landing.is_some());
            // The tab folds inward round the corner: the wall is on its inside.
            assert!(!j.beneath);
        }
        // Folded the other way it meets nothing.
        let away = s
            .flange(&Flange {
                folds: vec![(-90.0, 15.0)],
                ..tab
            })
            .unwrap();
        assert!(
            Folded::new(&away, 1.0)
                .joints()
                .iter()
                .all(|j| j.on.is_none())
        );
    }

    #[test]
    fn what_cannot_be_is_said() {
        let s = Sheet::new(&square(30.0), 2.0, 1.0, 0.5, 0.0, "base").unwrap();
        let err = |f: Flange| s.flange(&f).unwrap_err();
        assert!(err(plain("lid", "end", 90.0, 5.0, "x")).contains("the sheet has \"base\""));
        assert!(err(plain("base", "end", 90.0, 5.0, "x")).contains("no side \"end\""));
        assert!(err(plain("base", "right", 200.0, 5.0, "x")).contains("-180 to 180"));
        assert!(err(plain("base", "right", 90.0, 0.0, "x")).contains("no length left"));
        let wide = Flange {
            width: 80.0,
            ..plain("base", "right", 90.0, 5.0, "x")
        };
        assert!(err(wide).contains("only 60 mm"));
        let off = Flange {
            width: 10.0,
            at: 28.0,
            ..plain("base", "right", 90.0, 5.0, "x")
        };
        assert!(err(off).contains("runs past"));
        // Two wide strips next to each other's corner run over each other when flat.
        let both = s
            .flange(&plain("base", "right", 0.0, 40.0, "a"))
            .unwrap()
            .flange(&plain("base", "back", 0.0, 40.0, "b"))
            .unwrap()
            .flange(&plain("a", "left", 0.0, 30.0, "c"))
            .unwrap()
            .flange(&plain("b", "right", 0.0, 30.0, "d"))
            .unwrap();
        assert!(both.flat().unwrap_err().contains("lie over each other"));
        assert!(Sheet::new(&square(30.0), 0.0, 1.0, 0.5, 0.0, "base").is_err());
        assert!(Sheet::new(&[[0.0, 0.0], [1.0, 0.0]], 1.0, 1.0, 0.5, 0.0, "base").is_err());
    }

    #[test]
    fn turned_on_the_bed_it_folds_the_same() {
        let s = Sheet::new(&square(30.0), 2.0, 1.0, 0.5, 0.0, "base")
            .unwrap()
            .flange(&plain("base", "right", 90.0, 20.0, "wall"))
            .unwrap();
        let x = Xform::rotate_z(45.0);
        let t = s
            .transformed(&x)
            .unwrap()
            .flange(&plain("base", "left", 90.0, 20.0, "other"))
            .unwrap();
        // "left" still is the base's own left: opposite the first wall.
        let [a, b] = [t.bend_lines()[0][0], t.bend_lines()[1][0]];
        assert!((a[0] + b[0]).abs() < 1e-9 && (a[1] + b[1]).abs() < 1e-9);
        let p = [45.0, 3.0, 1.0];
        let want = x.apply(Folded::new(&s, 0.7).apply(p));
        let got = Folded::new(&t, 0.7).apply(x.apply(p));
        assert!(dist3(want, got) < 1e-9);
        assert!(s.transformed(&Xform::scale(2.0, 2.0, 1.0)).is_err());
        assert!(s.transformed(&Xform::translate(0.0, 0.0, 5.0)).is_err());
    }
}
