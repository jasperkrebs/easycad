//! Fields: numbers that vary over space, the way Grasshopper's attractor patterns work.
//!
//! A field is evaluated at a point. `distance(circle(35))` is how far a point is from that
//! circle (negative inside it); `fade(…)` turns a distance into a smooth 0..1 weight; and
//! arithmetic and math steps combine fields point by point, so
//! `line * (1 + (open - 1) * near)` is a spacing that grows near the ring. Steps that take a
//! field (a spiral's spacing, a wave's size) evaluate it wherever they need a value.

use crate::curve::{Circle, Curve};
use crate::geom::P3;
use easycad_lang::BinOp;
use std::cell::OnceCell;
use std::collections::HashMap;
use std::rc::Rc;

/// The deepest fields may nest (each operation adds one level). Real recipes use a handful.
pub const MAX_FIELD_DEPTH: u16 = 64;
/// The most inputs a math step applied to fields may take.
const MAX_ARITY: usize = 4;

/// A pure math step: numbers in, a number (or a message) out.
pub type MathFn = fn(&[f64]) -> Result<f64, String>;

#[derive(Debug, Clone)]
pub struct Field {
    kind: Kind,
    depth: u16,
    /// The field as a list of steps, each shared input once (made the first time a deep field is
    /// read): a recipe's fields share their inputs (`r1` read in a dozen places), which reading
    /// the tree directly would work out again for every place, at every point.
    program: OnceCell<Rc<Program>>,
}

/// Fields are functions; two fields are equal only if they are the same one.
impl PartialEq for Field {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

#[derive(Debug, Clone)]
enum Kind {
    Const(f64),
    /// The x (0), y (1) or z (2) coordinate of the point.
    Coord(usize),
    /// Distance in the XY plane to a curve; negative inside a closed curve.
    Distance(Rc<CurveDistance>),
    /// Distance in the XY plane to the closest of several curves.
    Nearest(Rc<Nearest>),
    /// How far a wall leans out from vertical, in degrees, at the point.
    Lean(Rc<WallLean>),
    Binary(BinOp, Rc<Field>, Rc<Field>),
    Neg(Rc<Field>),
    /// A math step applied point by point.
    Map(MathFn, Vec<Rc<Field>>),
    /// A piecewise-linear graph applied to a field's value.
    Graph(Rc<Graph>, Rc<Field>),
}

impl Field {
    pub fn constant(v: f64) -> Field {
        Field {
            kind: Kind::Const(v),
            depth: 1,
            program: OnceCell::new(),
        }
    }

    /// The value when it's the same everywhere (a plain number given where a field may go).
    pub fn as_constant(&self) -> Option<f64> {
        match self.kind {
            Kind::Const(v) => Some(v),
            _ => None,
        }
    }

    /// The x (`axis` 0), y (1) or z (2) coordinate of each point: `move(z: 2 * x)` lifts
    /// points by twice their x.
    pub fn coordinate(axis: usize) -> Field {
        Field {
            kind: Kind::Coord(axis.min(2)),
            depth: 1,
            program: OnceCell::new(),
        }
    }

    pub fn distance(curve: &Curve) -> Field {
        Field {
            kind: Kind::Distance(Rc::new(CurveDistance::new(curve))),
            depth: 1,
            program: OnceCell::new(),
        }
    }

    /// Distance to the closest of several curves (none: very far everywhere).
    pub fn nearest(curves: &[&Curve]) -> Field {
        Field {
            kind: Kind::Nearest(Rc::new(Nearest::new(curves))),
            depth: 1,
            program: OnceCell::new(),
        }
    }

    /// The lean of a wall of stacked sections: at each point, the angle (degrees from
    /// vertical) between the wall there and the section above, positive leaning outward.
    pub fn lean(sections: &[Vec<P3>]) -> Result<Field, String> {
        Ok(Field {
            kind: Kind::Lean(Rc::new(WallLean::new(sections)?)),
            depth: 1,
            program: OnceCell::new(),
        })
    }

    pub fn binary(op: BinOp, a: Rc<Field>, b: Rc<Field>) -> Result<Field, String> {
        let depth = deeper(&[&a, &b])?;
        Ok(Field {
            kind: Kind::Binary(op, a, b),
            depth,
            program: OnceCell::new(),
        })
    }

    pub fn negated(a: Rc<Field>) -> Result<Field, String> {
        let depth = deeper(&[&a])?;
        Ok(Field {
            kind: Kind::Neg(a),
            depth,
            program: OnceCell::new(),
        })
    }

    pub fn map(f: MathFn, args: Vec<Rc<Field>>) -> Result<Field, String> {
        if args.len() > MAX_ARITY {
            return Err(format!(
                "this step can't take more than {MAX_ARITY} inputs on fields"
            ));
        }
        let depth = deeper(&args.iter().collect::<Vec<_>>())?;
        Ok(Field {
            kind: Kind::Map(f, args),
            depth,
            program: OnceCell::new(),
        })
    }

    /// A graph through points `(xs, ys)` read at the value of `input`: Grasshopper's Graph
    /// Mapper as a field (`graph(heights, angles, z)` is a table of z).
    pub fn graph(graph: Graph, input: Rc<Field>) -> Result<Field, String> {
        let depth = deeper(&[&input])?;
        Ok(Field {
            kind: Kind::Graph(Rc::new(graph), input),
            depth,
            program: OnceCell::new(),
        })
    }

    /// The field's value at `p`. A math step that fails there gives NaN, which the step using
    /// the field reports. A deep field runs as its program (each shared input worked out once),
    /// with exactly the same arithmetic as reading the tree.
    pub fn at(&self, p: P3) -> f64 {
        if self.depth <= 2 {
            return self.at_tree(p);
        }
        self.program
            .get_or_init(|| Rc::new(Program::of(self)))
            .run(p)
    }

    /// The field's value at `p`, read down the tree.
    fn at_tree(&self, p: P3) -> f64 {
        match &self.kind {
            Kind::Const(v) => *v,
            Kind::Coord(axis) => p.get(*axis).copied().unwrap_or(0.0),
            Kind::Distance(d) => d.at([p[0], p[1]]),
            Kind::Nearest(n) => n.at([p[0], p[1]]),
            Kind::Lean(w) => w.at(p),
            Kind::Binary(op, a, b) => binary(*op, a.at_tree(p), b.at_tree(p)),
            Kind::Neg(a) => -a.at_tree(p),
            Kind::Map(f, args) => {
                let mut values = [0.0; MAX_ARITY];
                for (slot, arg) in values.iter_mut().zip(args) {
                    *slot = arg.at_tree(p);
                }
                f(values.get(..args.len()).unwrap_or(&[])).unwrap_or(f64::NAN)
            }
            Kind::Graph(g, input) => g.at(input.at_tree(p)),
        }
    }
}

fn binary(op: BinOp, x: f64, y: f64) -> f64 {
    match op {
        BinOp::Add => x + y,
        BinOp::Sub => x - y,
        BinOp::Mul => x * y,
        BinOp::Div => x / y,
        BinOp::Pow => x.powf(y),
    }
}

/// A field flattened into steps in an order where each step's inputs come before it, every
/// shared input (the same `Rc`) a single step: run once per point into a row of values.
#[derive(Debug)]
struct Program {
    steps: Vec<Step>,
}

#[derive(Debug)]
enum Step {
    /// A field with no inputs (a constant, a coordinate, a distance, a lean): read as is.
    Leaf(Field),
    Binary(BinOp, usize, usize),
    Neg(usize),
    Map(MathFn, [usize; MAX_ARITY], usize),
    Graph(Rc<Graph>, usize),
}

impl Program {
    fn of(field: &Field) -> Program {
        let mut program = Program { steps: Vec::new() };
        let mut seen = HashMap::new();
        program.add(field, &mut seen);
        program
    }

    /// Adds `field` (after its inputs) unless it's already in; its step's index.
    fn add(&mut self, field: &Field, seen: &mut HashMap<*const Field, usize>) -> usize {
        let key: *const Field = field;
        if let Some(&i) = seen.get(&key) {
            return i;
        }
        let step = match &field.kind {
            Kind::Binary(op, a, b) => {
                let (a, b) = (self.add(a, seen), self.add(b, seen));
                Step::Binary(*op, a, b)
            }
            Kind::Neg(a) => Step::Neg(self.add(a, seen)),
            Kind::Map(f, args) => {
                let mut ins = [0; MAX_ARITY];
                for (slot, arg) in ins.iter_mut().zip(args) {
                    *slot = self.add(arg, seen);
                }
                Step::Map(*f, ins, args.len().min(MAX_ARITY))
            }
            Kind::Graph(g, input) => Step::Graph(g.clone(), self.add(input, seen)),
            leaf => Step::Leaf(Field {
                kind: leaf.clone(),
                depth: 1,
                program: OnceCell::new(),
            }),
        };
        self.steps.push(step);
        let i = self.steps.len() - 1;
        seen.insert(key, i);
        i
    }

    fn run(&self, p: P3) -> f64 {
        let mut v: Vec<f64> = Vec::with_capacity(self.steps.len());
        let get = |v: &[f64], i: usize| v.get(i).copied().unwrap_or(f64::NAN);
        for step in &self.steps {
            let x = match step {
                Step::Leaf(f) => f.at_tree(p),
                Step::Binary(op, a, b) => binary(*op, get(&v, *a), get(&v, *b)),
                Step::Neg(a) => -get(&v, *a),
                Step::Map(f, ins, n) => {
                    let mut values = [0.0; MAX_ARITY];
                    for (slot, i) in values.iter_mut().zip(ins) {
                        *slot = get(&v, *i);
                    }
                    f(values.get(..*n).unwrap_or(&[])).unwrap_or(f64::NAN)
                }
                Step::Graph(g, i) => g.at(get(&v, *i)),
            };
            v.push(x);
        }
        v.last().copied().unwrap_or(f64::NAN)
    }
}

/// A graph through points (x, y), read at any x and flat beyond its ends. Piecewise-linear by
/// default: the table lookup EasyGCode's lampshade does along its profile (`makeLampSampler` in
/// its geometry.js), whose arithmetic this follows. Or smooth: a monotone cubic (Fritsch and
/// Carlson's) that never overshoots its points and leaves both ends level, so a radius profile
/// starts and ends with a straight wall.
#[derive(Debug, Clone, PartialEq)]
pub struct Graph {
    xs: Vec<f64>,
    ys: Vec<f64>,
    /// The curve's slope at each point, for a smooth graph (arriving at it, when `handles` has
    /// its own slope leaving).
    slopes: Option<Vec<f64>>,
    /// A table graph's own handles (`Graph::table`): how the curve leaves each point and how
    /// long its arms are.
    handles: Option<Box<Handles>>,
}

/// A table graph's handles, point by point: the slope leaving it, and the arms, each a share
/// of the span to the neighbour on that side (1/3 is a plain smooth graph's cubic).
#[derive(Debug, Clone, PartialEq)]
struct Handles {
    out_slopes: Vec<f64>,
    arm_in: Vec<f64>,
    arm_out: Vec<f64>,
}

/// How a table graph passes one of its points (`Graph::table`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Handle {
    /// The smooth graph's own way: never past the point, level at the ends.
    Smooth,
    /// A sharp corner: each side heads straight for its neighbour.
    Corner,
    /// Along its own tangents: the slope arriving and leaving (y per x), and each arm's length
    /// as a share of the span to that side's neighbour (0 to 0.5; 1/3 is a smooth graph's).
    Tangent {
        slope_in: f64,
        slope_out: f64,
        arm_in: f64,
        arm_out: f64,
    },
}

/// A smooth graph's arm: a cubic between two points with 1/3 arms is the Hermite cubic.
const THIRD: f64 = 1.0 / 3.0;

impl Graph {
    /// At least one point, in any order (they're sorted by x; points with the same x keep their
    /// order, a step).
    pub fn new(xs: Vec<f64>, ys: Vec<f64>) -> Result<Graph, String> {
        if xs.is_empty() || xs.len() != ys.len() {
            return Err(format!(
                "needs as many y values as x values, at least one (got {} and {})",
                xs.len(),
                ys.len()
            ));
        }
        if xs.iter().chain(&ys).any(|v| !v.is_finite()) {
            return Err("the graph has a value that is not a number".into());
        }
        let mut pairs: Vec<(f64, f64)> = xs.into_iter().zip(ys).collect();
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (xs, ys) = pairs.into_iter().unzip();
        Ok(Graph {
            xs,
            ys,
            slopes: None,
            handles: None,
        })
    }

    /// The same points, joined by a smooth curve: each point's slope is the weighted harmonic
    /// mean of the slopes on either side (zero at a peak, a dip or a flat stretch, so the curve
    /// never overshoots), and both ends are level.
    pub fn smooth(xs: Vec<f64>, ys: Vec<f64>) -> Result<Graph, String> {
        let mut g = Graph::new(xs, ys)?;
        g.slopes = Some(g.smooth_slopes());
        Ok(g)
    }

    /// A smooth graph whose points each say how the curve passes them: smooth (exactly as
    /// `Graph::smooth`), a corner, or along their own tangents with arms of their own length.
    /// The curve stays a graph (one y for each x): arms are at most half the span, so the cubic
    /// between two points never turns back.
    pub fn table(points: Vec<(f64, f64, Handle)>) -> Result<Graph, String> {
        let mut points = points;
        points.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (xs, ys): (Vec<f64>, Vec<f64>) = points.iter().map(|p| (p.0, p.1)).unzip();
        let mut g = Graph::new(xs, ys)?;
        let n = g.xs.len();
        let secants: Vec<f64> = (0..n.saturating_sub(1))
            .map(|k| {
                let h = g.xs[k + 1] - g.xs[k];
                if h > 1e-12 {
                    (g.ys[k + 1] - g.ys[k]) / h
                } else {
                    0.0
                }
            })
            .collect();
        let mut slopes = g.smooth_slopes();
        let mut out_slopes = slopes.clone();
        let (mut arm_in, mut arm_out) = (vec![THIRD; n], vec![THIRD; n]);
        for (k, p) in points.iter().enumerate() {
            match p.2 {
                Handle::Smooth => {}
                Handle::Corner => {
                    slopes[k] = if k > 0 { secants[k - 1] } else { 0.0 };
                    out_slopes[k] = secants.get(k).copied().unwrap_or(0.0);
                }
                Handle::Tangent {
                    slope_in,
                    slope_out,
                    arm_in: a,
                    arm_out: b,
                } => {
                    if ![slope_in, slope_out, a, b].iter().all(|v| v.is_finite()) {
                        return Err("a handle has a value that is not a number".into());
                    }
                    slopes[k] = slope_in;
                    out_slopes[k] = slope_out;
                    arm_in[k] = a.clamp(0.0, 0.5);
                    arm_out[k] = b.clamp(0.0, 0.5);
                }
            }
        }
        g.slopes = Some(slopes);
        g.handles = Some(Box::new(Handles {
            out_slopes,
            arm_in,
            arm_out,
        }));
        Ok(g)
    }

    /// Each point's slope on a smooth graph: the weighted harmonic mean of the slopes on either
    /// side (zero at a peak, a dip or a flat stretch), both ends level.
    fn smooth_slopes(&self) -> Vec<f64> {
        let g = self;
        let n = g.xs.len();
        let h: Vec<f64> = g.xs.windows(2).map(|w| w[1] - w[0]).collect();
        let d: Vec<f64> = (0..n.saturating_sub(1))
            .map(|k| {
                if h[k] > 1e-12 {
                    (g.ys[k + 1] - g.ys[k]) / h[k]
                } else {
                    0.0
                }
            })
            .collect();
        let mut slopes = vec![0.0; n];
        for k in 1..n.saturating_sub(1) {
            let (a, b) = (d[k - 1], d[k]);
            if h[k - 1] > 1e-12 && h[k] > 1e-12 && a * b > 0.0 {
                let w1 = 2.0 * h[k] + h[k - 1];
                let w2 = h[k] + 2.0 * h[k - 1];
                slopes[k] = (w1 + w2) / (w1 / a + w2 / b);
            }
        }
        slopes
    }

    /// The same points, joined by the curve the app's graph editor draws (Fritsch–Carlson): each
    /// inner point's slope the mean of the slopes on either side (zero at a peak or a dip), the
    /// ends sloping straight at their neighbours, then every pair of slopes trimmed so the curve
    /// stays between its points. Two points give a straight line; the ends aren't level.
    pub fn drawn(xs: Vec<f64>, ys: Vec<f64>) -> Result<Graph, String> {
        let mut g = Graph::new(xs, ys)?;
        let n = g.xs.len();
        if n < 2 {
            return Ok(g);
        }
        let d: Vec<f64> = (0..n - 1)
            .map(|k| (g.ys[k + 1] - g.ys[k]) / (g.xs[k + 1] - g.xs[k]).max(1e-9))
            .collect();
        let mut m = vec![0.0; n];
        m[0] = d[0];
        m[n - 1] = d[n - 2];
        for k in 1..n - 1 {
            m[k] = if d[k - 1] * d[k] <= 0.0 {
                0.0
            } else {
                (d[k - 1] + d[k]) / 2.0
            };
        }
        for k in 0..n - 1 {
            if d[k] == 0.0 {
                m[k] = 0.0;
                m[k + 1] = 0.0;
                continue;
            }
            let (a, b) = (m[k] / d[k], m[k + 1] / d[k]);
            let s = a * a + b * b;
            if s > 9.0 {
                let t = 3.0 / s.sqrt();
                m[k] = t * a * d[k];
                m[k + 1] = t * b * d[k];
            }
        }
        g.slopes = Some(m);
        Ok(g)
    }

    pub fn at(&self, x: f64) -> f64 {
        let n = self.xs.len();
        let (first, last) = (self.xs[0], self.xs[n - 1]);
        if !x.is_finite() {
            return f64::NAN;
        }
        if x <= first {
            return self.ys[0];
        }
        if x >= last {
            return self.ys[n - 1];
        }
        // The last point at or below x, and the one after it.
        let (mut lo, mut hi) = (0, n - 1);
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if self.xs[mid] <= x {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let span = self.xs[hi] - self.xs[lo];
        if span < 1e-9 {
            return self.ys[hi];
        }
        let f = ((x - self.xs[lo]) / span).clamp(0.0, 1.0);
        match &self.slopes {
            None => self.ys[lo] + (self.ys[hi] - self.ys[lo]) * f,
            Some(m) => {
                let mut m0 = m.get(lo).copied().unwrap_or(0.0);
                let m1 = m.get(hi).copied().unwrap_or(0.0);
                if let Some(h) = &self.handles {
                    m0 = h.out_slopes.get(lo).copied().unwrap_or(m0);
                    let a0 = h.arm_out.get(lo).copied().unwrap_or(THIRD);
                    let a1 = h.arm_in.get(hi).copied().unwrap_or(THIRD);
                    if a0 != THIRD || a1 != THIRD {
                        return bezier_at(f, span, [self.ys[lo], self.ys[hi]], [m0, m1], [a0, a1]);
                    }
                }
                // Cubic Hermite between the two points, with their slopes.
                let (f2, f3) = (f * f, f * f * f);
                (2.0 * f3 - 3.0 * f2 + 1.0) * self.ys[lo]
                    + (f3 - 2.0 * f2 + f) * span * m0
                    + (-2.0 * f3 + 3.0 * f2) * self.ys[hi]
                    + (f3 - f2) * span * m1
            }
        }
    }
}

/// A table graph's cubic between two points with arms of their own length: a Bézier curve
/// from (0, y0) to (1, y1) (x as a share of the span), its inner control points `a0` along the
/// slope leaving the first and `a1` back along the slope arriving at the second, read at x = f.
/// Arms of at most half the span keep x rising along it, so x = f is found by halving.
fn bezier_at(f: f64, span: f64, y: [f64; 2], m: [f64; 2], a: [f64; 2]) -> f64 {
    let c1 = [a[0], y[0] + m[0] * a[0] * span];
    let c2 = [1.0 - a[1], y[1] - m[1] * a[1] * span];
    let point = |t: f64, k: usize, p0: f64, p3: f64| {
        let u = 1.0 - t;
        u * u * u * p0 + 3.0 * u * u * t * c1[k] + 3.0 * u * t * t * c2[k] + t * t * t * p3
    };
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if point(mid, 0, 0.0, 1.0) < f {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    point(0.5 * (lo + hi), 1, y[0], y[1])
}

fn deeper(args: &[&Rc<Field>]) -> Result<u16, String> {
    let depth = args.iter().map(|a| a.depth).max().unwrap_or(0) + 1;
    if depth > MAX_FIELD_DEPTH {
        return Err(format!(
            "fields are combined more than {MAX_FIELD_DEPTH} levels deep"
        ));
    }
    Ok(depth)
}

/// Distance from a point to a curve in the XY plane, signed for closed curves (negative
/// inside). Exact and constant-time for circles; otherwise from the curve's segments, with
/// groups of segments skipped when their bounding box is already farther than the best match.
#[derive(Debug, Clone, PartialEq)]
pub struct CurveDistance {
    circle: Option<Circle>,
    points: Vec<[f64; 2]>,
    closed: bool,
    /// Bounding boxes of consecutive groups of `CHUNK` segments: [min x, min y, max x, max y].
    boxes: Vec<[f64; 4]>,
}

const CHUNK: usize = 16;

/// Distance to the closest of several curves. A sheet's bend lines are read several times at
/// every point of a toolpath: the open curves' segments are compared by squared distance, with
/// one root at the end.
#[derive(Debug, Clone, PartialEq)]
pub struct Nearest {
    /// Start, direction, 1 / length² (0 for a point).
    segments: Vec<[f64; 5]>,
    /// Closed curves and circles, whose inside counts.
    closed: Vec<CurveDistance>,
}

impl Nearest {
    fn new(curves: &[&Curve]) -> Self {
        let mut segments = Vec::new();
        let mut closed = Vec::new();
        for c in curves {
            if c.closed || c.circle.is_some() {
                closed.push(CurveDistance::new(c));
                continue;
            }
            if let [only] = c.points.as_slice() {
                segments.push([only[0], only[1], 0.0, 0.0, 0.0]);
            }
            for s in c.points.windows(2) {
                let (dx, dy) = (s[1][0] - s[0][0], s[1][1] - s[0][1]);
                let len2 = dx * dx + dy * dy;
                let per = if len2 > 0.0 { 1.0 / len2 } else { 0.0 };
                segments.push([s[0][0], s[0][1], dx, dy, per]);
            }
        }
        Nearest { segments, closed }
    }

    fn at(&self, p: [f64; 2]) -> f64 {
        let mut best = 1e18_f64;
        for [ax, ay, dx, dy, per] in &self.segments {
            let (x, y) = (p[0] - ax, p[1] - ay);
            let t = ((x * dx + y * dy) * per).clamp(0.0, 1.0);
            let (x, y) = (x - t * dx, y - t * dy);
            best = best.min(x * x + y * y);
        }
        self.closed
            .iter()
            .map(|c| c.at(p))
            .fold(best.sqrt(), f64::min)
    }
}

impl CurveDistance {
    fn new(curve: &Curve) -> Self {
        let mut points: Vec<[f64; 2]> = curve.points.iter().map(|p| [p[0], p[1]]).collect();
        if curve.closed
            && let Some(first) = points.first().copied()
        {
            points.push(first);
        }
        let boxes = points
            .windows(2)
            .collect::<Vec<_>>()
            .chunks(CHUNK)
            .map(|segs| {
                let mut b = [
                    f64::INFINITY,
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                    f64::NEG_INFINITY,
                ];
                for s in segs {
                    for p in s.iter() {
                        b = [
                            b[0].min(p[0]),
                            b[1].min(p[1]),
                            b[2].max(p[0]),
                            b[3].max(p[1]),
                        ];
                    }
                }
                b
            })
            .collect();
        CurveDistance {
            circle: curve.circle,
            points,
            closed: curve.closed,
            boxes,
        }
    }

    fn at(&self, p: [f64; 2]) -> f64 {
        if let Some(c) = self.circle {
            return (p[0] - c.center[0]).hypot(p[1] - c.center[1]) - c.r;
        }
        if self.points.len() == 1 {
            return self
                .points
                .first()
                .map_or(f64::NAN, |q| (p[0] - q[0]).hypot(p[1] - q[1]));
        }
        let mut best = f64::INFINITY;
        let mut inside = false;
        for (k, b) in self.boxes.iter().enumerate() {
            let segs = self
                .points
                .get(k * CHUNK..((k + 1) * CHUNK + 1).min(self.points.len()))
                .unwrap_or(&[]);
            // Even-odd crossings of a ray towards +X: only boxes the ray can hit matter.
            let ray_hits = self.closed && b[1] <= p[1] && p[1] <= b[3] && b[2] >= p[0];
            let dx = (b[0] - p[0]).max(p[0] - b[2]).max(0.0);
            let dy = (b[1] - p[1]).max(p[1] - b[3]).max(0.0);
            let near = dx.hypot(dy) < best;
            if !ray_hits && !near {
                continue;
            }
            for s in segs.windows(2) {
                let (a, c) = (s[0], s[1]);
                if ray_hits && (a[1] > p[1]) != (c[1] > p[1]) {
                    let x = a[0] + (p[1] - a[1]) * (c[0] - a[0]) / (c[1] - a[1]);
                    if p[0] < x {
                        inside = !inside;
                    }
                }
                if near {
                    best = best.min(segment_distance(p, a, c));
                }
            }
        }
        if inside { -best } else { best }
    }
}

/// A wall of stacked closed sections (a loft), to read its lean anywhere.
#[derive(Debug, Clone, PartialEq)]
pub struct WallLean {
    sections: Vec<Vec<P3>>,
    levels: Vec<f64>,
    /// +1 for counter-clockwise sections (right of travel is outside), −1 for clockwise.
    outward: f64,
}

impl WallLean {
    fn new(sections: &[Vec<P3>]) -> Result<Self, String> {
        let m = sections.first().map_or(0, Vec::len);
        if sections.len() < 2 || m < 3 || sections.iter().any(|s| s.len() != m) {
            return Err(
                "needs a wall of 2 or more closed sections with the same number of points".into(),
            );
        }
        let levels: Vec<f64> = sections
            .iter()
            .map(|s| s.iter().map(|p| p[2]).sum::<f64>() / m as f64)
            .collect();
        if levels
            .windows(2)
            .any(|w| w[1].partial_cmp(&w[0]) != Some(std::cmp::Ordering::Greater))
        {
            return Err("the wall's sections must be stacked upward".into());
        }
        let outward = if crate::geom::signed_area_xy(&sections[0]) >= 0.0 {
            1.0
        } else {
            -1.0
        };
        Ok(WallLean {
            sections: sections.to_vec(),
            levels,
            outward,
        })
    }

    fn at(&self, p: P3) -> f64 {
        let n = self.levels.len();
        let k = self
            .levels
            .partition_point(|l| *l <= p[2])
            .saturating_sub(1)
            .min(n - 2);
        let (Some(here), Some(above)) = (self.sections.get(k), self.sections.get(k + 1)) else {
            return f64::NAN;
        };
        let m = here.len();
        let Some(j) = (0..m).min_by(|&a, &b| {
            let d = |q: &P3| (q[0] - p[0]).hypot(q[1] - p[1]);
            d(&here[a]).total_cmp(&d(&here[b]))
        }) else {
            return f64::NAN;
        };
        let (prev, next) = (here[(j + m - 1) % m], here[(j + 1) % m]);
        let (tx, ty) = (next[0] - prev[0], next[1] - prev[1]);
        let len = tx.hypot(ty);
        if len <= 0.0 {
            return f64::NAN;
        }
        let (nx, ny) = (self.outward * ty / len, -self.outward * tx / len);
        let (a, b) = (here[j], above[j]);
        let out = (b[0] - a[0]) * nx + (b[1] - a[1]) * ny;
        out.atan2(b[2] - a[2]).to_degrees()
    }
}

fn segment_distance(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
}

/// EasyGCode's spiral-disc falloff (`spiralDiscSpec` in its gcode.js): 1 within `band / 2` of
/// the curve, easing to 0 at `inside` mm inside it and `outside` mm outside it, with a
/// smoothstep (3t² − 2t³) so it never kinks. Arguments: distance, inside, outside, band.
pub fn fade(a: &[f64]) -> Result<f64, String> {
    let get = |i: usize| a.get(i).copied().unwrap_or(0.0);
    let (d, inside, outside, band) = (get(0), get(1), get(2), get(3));
    if !d.is_finite() {
        return Err("the distance is not a number".into());
    }
    if inside < 0.0 || outside < 0.0 || band < 0.0 {
        return Err("`inside`, `outside` and `band` must be 0 or more".into());
    }
    let half = band / 2.0;
    let d = if d < 0.0 {
        (d + half).min(0.0)
    } else {
        (d - half).max(0.0)
    };
    let t = if d < 0.0 {
        if inside > 0.0 { 1.0 + d / inside } else { 0.0 }
    } else if outside > 0.0 {
        1.0 - d / outside
    } else if d == 0.0 {
        1.0
    } else {
        0.0
    };
    let t = t.clamp(0.0, 1.0);
    Ok(t * t * (3.0 - 2.0 * t))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Xform;

    fn rc(f: Field) -> Rc<Field> {
        Rc::new(f)
    }

    #[test]
    fn the_nearest_of_several_is_the_smallest_distance() {
        let line = Curve::new(vec![[0.0; 3], [10.0, 0.0, 0.0], [10.0, 8.0, 0.0]], false);
        let far = Curve::new(vec![[30.0, 5.0, 0.0], [30.0, 5.0, 0.0]], false);
        let square = Curve::polygon(4, 5.0);
        let all = [&line, &far, &square];
        let field = Field::nearest(&all);
        for k in 0..400 {
            let a = f64::from(k);
            let p = [25.0 * (a * 0.7).sin() + 8.0, 20.0 * (a * 1.3).cos(), 3.0];
            let want = all
                .iter()
                .map(|c| Field::distance(c).at(p))
                .fold(f64::INFINITY, f64::min);
            assert!((field.at(p) - want).abs() < 1e-12, "{p:?}");
        }
        assert!(field.at([0.0; 3]) < 0.0);
        assert!(Field::nearest(&[]).at([0.0; 3]) > 1e8);
    }

    #[test]
    fn distance_to_a_circle_is_exact_and_signed() {
        let d = Field::distance(&Curve::circle(10.0, 8));
        assert_eq!(d.at([3.0, 4.0, 0.0]), -5.0);
        assert_eq!(d.at([0.0, 15.0, 7.0]), 5.0);
        let moved = Curve::circle(10.0, 8).transformed(&Xform::translate(100.0, 0.0, 0.0));
        assert_eq!(Field::distance(&moved).at([100.0, 0.0, 0.0]), -10.0);
    }

    #[test]
    fn distance_to_other_curves_comes_from_their_segments() {
        let square = Curve::polygon(4, 10.0).transformed(&Xform::rotate_z(45.0)); // sides at ±7.07
        let d = Field::distance(&square);
        let half = 10.0 / 2f64.sqrt();
        assert!((d.at([0.0, 0.0, 0.0]) + half).abs() < 1e-9);
        assert!((d.at([half + 3.0, 0.0, 0.0]) - 3.0).abs() < 1e-9);
        let open = Curve::new(vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]], false);
        assert_eq!(Field::distance(&open).at([5.0, -2.0, 0.0]), 2.0);
        // Many segments: the box skipping gives the same answer as the plain search.
        let star = Curve::star(40, 20.0, 12.0).transformed(&Xform::scale(1.0, 0.7, 1.0));
        let fast = Field::distance(&star);
        for p in [[0.0, 0.0], [25.0, 3.0], [-14.0, 6.0], [3.0, -13.0]] {
            let plain = star
                .segments()
                .map(|(a, b)| segment_distance(p, [a[0], a[1]], [b[0], b[1]]))
                .fold(f64::INFINITY, f64::min);
            assert!((fast.at([p[0], p[1], 0.0]).abs() - plain).abs() < 1e-12);
        }
    }

    #[test]
    fn fade_matches_easygcode() {
        let f = |d: f64| fade(&[d, 15.0, 10.0, 4.0]).unwrap();
        assert_eq!(f(0.0), 1.0);
        assert_eq!(f(-2.0), 1.0); // inside the band
        assert_eq!(f(2.0), 1.0);
        assert_eq!(f(-17.0), 0.0); // 2 (half band) + 15 inside
        assert_eq!(f(12.0), 0.0); // 2 + 10 outside
        let t: f64 = 1.0 - 5.0 / 10.0;
        assert_eq!(f(7.0), t * t * (3.0 - 2.0 * t));
        assert_eq!(fade(&[0.0, 0.0, 0.0, 0.0]).unwrap(), 1.0);
        assert_eq!(fade(&[0.1, 0.0, 0.0, 0.0]).unwrap(), 0.0);
        assert!(fade(&[f64::NAN, 1.0, 1.0, 0.0]).is_err());
        assert!(fade(&[1.0, -1.0, 1.0, 0.0]).is_err());
    }

    #[test]
    fn arithmetic_and_math_work_point_by_point() {
        let d = rc(Field::distance(&Curve::circle(10.0, 8)));
        let near = rc(Field::map(
            fade,
            vec![
                d,
                rc(Field::constant(5.0)),
                rc(Field::constant(5.0)),
                rc(Field::constant(0.0)),
            ],
        )
        .unwrap());
        let spacing = Field::binary(BinOp::Mul, rc(Field::constant(2.0)), near).unwrap();
        assert_eq!(spacing.at([10.0, 0.0, 0.0]), 2.0);
        assert_eq!(spacing.at([30.0, 0.0, 0.0]), 0.0);
        let bad = Field::map(|_| Err("no".into()), vec![]).unwrap();
        assert!(bad.at([0.0; 3]).is_nan());
    }

    /// A field that reads the same input in many places (as a recipe's do: `r1` in a dozen
    /// steps) works it out once per point: the same numbers as down the tree, bit for bit, and
    /// a deep chain of sharing stays quick (down the tree it would take 2^40 reads).
    #[test]
    fn a_shared_input_is_worked_out_once() {
        let x = rc(Field::coordinate(0));
        let z = rc(Field::coordinate(2));
        let g = rc(Field::graph(
            Graph::smooth(vec![0.0, 5.0, 10.0], vec![1.0, 3.0, 2.0]).unwrap(),
            z,
        )
        .unwrap());
        let sin = |a: &[f64]| Ok(a.first().copied().unwrap_or(0.0).sin());
        let s = rc(Field::map(sin, vec![x.clone()]).unwrap());
        let a = rc(Field::binary(BinOp::Mul, g.clone(), s.clone()).unwrap());
        let b = rc(Field::binary(BinOp::Div, a.clone(), g.clone()).unwrap());
        let c = Field::binary(BinOp::Pow, rc(Field::negated(b).unwrap()), a).unwrap();
        for p in [[0.3, 0.0, 2.0], [1.7, 4.0, 7.5], [-2.0, 1.0, 12.0]] {
            assert_eq!(c.at(p).to_bits(), c.at_tree(p).to_bits(), "{p:?}");
        }
        let mut f = x;
        for _ in 0..40 {
            f = rc(Field::binary(BinOp::Add, f.clone(), f).unwrap());
        }
        let t = std::time::Instant::now();
        assert_eq!(f.at([1.0, 0.0, 0.0]), 2f64.powi(40));
        assert!(t.elapsed().as_secs_f64() < 1.0);
    }

    #[test]
    fn nesting_is_limited() {
        let mut f = rc(Field::constant(1.0));
        for _ in 1..MAX_FIELD_DEPTH {
            f = rc(Field::negated(f).unwrap());
        }
        assert!(Field::negated(f).is_err());
    }

    /// As the app's graph editor draws it: two points a straight line; a point near the start
    /// makes it rise fast and flatten; between its points, never past them.
    #[test]
    fn a_drawn_graph_is_the_editors_curve() {
        let line = Graph::drawn(vec![0.0, 1.0], vec![0.0, 1.0]).unwrap();
        for x in [0.1, 0.25, 0.5, 0.9] {
            assert!((line.at(x) - x).abs() < 1e-12);
        }
        let fast = Graph::drawn(vec![0.0, 0.2, 1.0], vec![0.0, 0.7, 1.0]).unwrap();
        assert!(fast.at(0.05) > 0.15 && (fast.at(0.2) - 0.7).abs() < 1e-12);
        let mut prev = 0.0;
        for k in 0..=100 {
            let y = fast.at(k as f64 / 100.0);
            assert!(y >= prev - 1e-12 && y <= 1.0 + 1e-12);
            prev = y;
        }
        // The level one starts flat instead.
        let level = Graph::smooth(vec![0.0, 0.2, 1.0], vec![0.0, 0.7, 1.0]).unwrap();
        assert!(level.at(0.02) < fast.at(0.02));
    }
}
