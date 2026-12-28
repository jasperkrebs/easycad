//! The node library: every step a recipe can call, with its inputs and docs.
//!
//! The catalog the app shows (and the agent will read) is generated from this table, so the
//! docs can't drift from the code. Units: lengths in mm, angles in degrees, speeds in mm/s.

use crate::curve::Curve;
use crate::eval::Ctx;
use crate::field::{self, Field, MathFn};
use crate::geom::{P3, Plane};
use crate::sheet::Sheet;
use crate::surface::Surface;
use crate::toolpath::Toolpath;
use crate::value::Value;
use std::rc::Rc;

mod curve_tools;
mod folding;
mod ops;
mod printing;
mod toolbox;

use ops::*;

/// How an input takes a list. An *item* input that receives a list runs the node once per item
/// (Grasshopper's list matching); a *list* input takes the whole list. A *point* input is an
/// item input that also reads a list of 2 or 3 numbers as one point (`[0, 0, 1]`). A list input
/// given a list of lists runs once per inner list, like a Grasshopper component once per branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Item,
    List,
    Point,
    /// The whole value as it comes, nested lists and all (never run once per item).
    Tree,
}

#[derive(Debug)]
pub struct Input {
    pub name: &'static str,
    /// For the docs: `Number`, `Curve`, `Geometry`, …
    pub kind: &'static str,
    pub access: Access,
    /// The default when it's a number. Neither this nor `point`: the input is required.
    pub default: Option<f64>,
    /// The default when it's a point or vector.
    pub point: Option<P3>,
    pub doc: &'static str,
}

impl Input {
    pub fn required(&self) -> bool {
        self.default.is_none() && self.point.is_none()
    }

    /// The value an input takes when the recipe leaves it out.
    pub fn default_value(&self) -> Value {
        match (self.point, self.default) {
            (Some(p), _) => Value::Point(p),
            (None, d) => Value::Number(d.unwrap_or(0.0)),
        }
    }
}

/// What a node does with its inputs.
pub enum Run {
    /// Works on whole values.
    Op(fn(&mut Ctx, &Args) -> Result<Value, String>),
    /// Pure math on numbers. Given a field anywhere, it returns a field that applies the math
    /// point by point.
    Math(MathFn),
}

pub struct Node {
    pub name: &'static str,
    pub group: &'static str,
    pub inputs: &'static [Input],
    pub output: &'static str,
    pub doc: &'static str,
    pub run: Run,
}

const fn req(name: &'static str, kind: &'static str, doc: &'static str) -> Input {
    Input {
        name,
        kind,
        access: Access::Item,
        default: None,
        point: None,
        doc,
    }
}

const fn opt(name: &'static str, kind: &'static str, default: f64, doc: &'static str) -> Input {
    Input {
        name,
        kind,
        access: Access::Item,
        default: Some(default),
        point: None,
        doc,
    }
}

const fn all(name: &'static str, kind: &'static str, doc: &'static str) -> Input {
    Input {
        name,
        kind,
        access: Access::List,
        default: None,
        point: None,
        doc,
    }
}

/// A list input with a number as its default.
const fn all_opt(name: &'static str, kind: &'static str, default: f64, doc: &'static str) -> Input {
    Input {
        name,
        kind,
        access: Access::List,
        default: Some(default),
        point: None,
        doc,
    }
}

/// A required input that takes a nested list whole.
const fn tree(name: &'static str, kind: &'static str, doc: &'static str) -> Input {
    Input {
        name,
        kind,
        access: Access::Tree,
        default: None,
        point: None,
        doc,
    }
}

/// A required point or vector input.
const fn pt(name: &'static str, kind: &'static str, doc: &'static str) -> Input {
    Input {
        name,
        kind,
        access: Access::Point,
        default: None,
        point: None,
        doc,
    }
}

/// An optional point or vector input.
const fn opt_pt(name: &'static str, kind: &'static str, default: P3, doc: &'static str) -> Input {
    Input {
        name,
        kind,
        access: Access::Point,
        default: None,
        point: Some(default),
        doc,
    }
}

const GEOMETRY: &str = "Geometry";
const NUM: &str = "Number | Field";

/// Every node, in catalog order.
pub static NODES: &[Node] = &[
    // ------------------------------------------------------------------ numbers & lists
    Node {
        name: "range",
        group: "Numbers & lists",
        inputs: &[
            req("start", "Number", "first number"),
            req("end", "Number", "last number"),
            req("count", "Count", "how many numbers (rounded)"),
        ],
        output: "List<Number>",
        doc: "`count` evenly spaced numbers from `start` to `end`, both included. `range(0, 1, count: 5)` is [0, 0.25, 0.5, 0.75, 1].",
        run: Run::Op(range),
    },
    Node {
        name: "series",
        group: "Numbers & lists",
        inputs: &[
            req("start", "Number", "first number"),
            req("step", "Number", "added each time"),
            req("count", "Count", "how many numbers"),
        ],
        output: "List<Number>",
        doc: "`count` numbers from `start`, `step` apart. (Grasshopper: Series)",
        run: Run::Op(toolbox::series),
    },
    Node {
        name: "random",
        group: "Numbers & lists",
        inputs: &[
            req("count", "Count", "how many numbers"),
            opt("low", "Number", 0.0, ""),
            opt("high", "Number", 1.0, ""),
            opt("seed", "Number", 1.0, "another seed gives other numbers"),
        ],
        output: "List<Number>",
        doc: "Random numbers between `low` and `high`, the same every time for the same seed. (Grasshopper: Random)",
        run: Run::Op(toolbox::random),
    },
    Node {
        name: "count",
        group: "Numbers & lists",
        inputs: &[all("list", "List", "any list")],
        output: "Number",
        doc: "How many items a list has. (Grasshopper: List Length)",
        run: Run::Op(count),
    },
    Node {
        name: "item",
        group: "Numbers & lists",
        inputs: &[
            all("list", "List", "any list"),
            req(
                "index",
                "Number",
                "0 is the first; it wraps around, so -1 is the last",
            ),
        ],
        output: "Value",
        doc: "One item of a list; a list of indices gives a list of items. (Grasshopper: List Item, with wrap)",
        run: Run::Op(toolbox::item),
    },
    Node {
        name: "reverse",
        group: "Numbers & lists",
        inputs: &[all("list", "List", "any list")],
        output: "List",
        doc: "The list in reverse order. (Grasshopper: Reverse List)",
        run: Run::Op(toolbox::reverse),
    },
    Node {
        name: "shift",
        group: "Numbers & lists",
        inputs: &[
            all("list", "List", "any list"),
            req("offset", "Number", "how many places; items wrap around"),
        ],
        output: "List",
        doc: "The list rotated: `shift(list, 1)` starts at the second item. (Grasshopper: Shift List, with wrap)",
        run: Run::Op(toolbox::shift),
    },
    Node {
        name: "flatten",
        group: "Numbers & lists",
        inputs: &[tree("list", "List", "a list of lists (of lists…)")],
        output: "List",
        doc: "All items of all nested lists in one plain list. (Grasshopper: Flatten)",
        run: Run::Op(toolbox::flatten),
    },
    Node {
        name: "graft",
        group: "Numbers & lists",
        inputs: &[all("list", "List", "any list")],
        output: "List",
        doc: "Each item in a list of its own, so a step that takes a whole list runs once per item: `toolpath(graft(rings), …)` makes a toolpath per ring, for `join` to hop between. (Grasshopper: Graft Tree)",
        run: Run::Op(toolbox::graft),
    },
    Node {
        name: "pick",
        group: "Numbers & lists",
        inputs: &[
            req("test", "Bool | Number | Field", "true, or any number but 0"),
            tree("yes", "Any", "the result when `test` is true"),
            tree("no", "Any", "the result otherwise"),
        ],
        output: "Any",
        doc: "`yes` when `test` is true (or a number other than 0), `no` otherwise: `pick(line, line, 2.4 * pitch)` is the line width, or 2.4 × pitch when it's 0 (auto). With a field as test it picks point by point. (Grasshopper: Pick'n'Choose)",
        run: Run::Op(curve_tools::pick),
    },
    Node {
        name: "require",
        group: "Numbers & lists",
        inputs: &[
            tree(
                "value",
                "Any",
                "passed through unchanged when the test holds",
            ),
            tree(
                "test",
                "Bool | Number | List",
                "true, or any number but 0; a list: every item must hold",
            ),
            req("message", "Text", "what to tell the user when it doesn't"),
            opt("warn", "Bool", 0.0, "true: only warn, and carry on"),
        ],
        output: "Any",
        doc: "Lets a recipe explain itself. Passes `value` through when `test` holds; when it doesn't, the line is an error whose message is exactly your `message` (with `warn: true`, a warning, and the recipe carries on). Steps that read a failed `require` are skipped, so your message is the only complaint: `profile = polyline(...) |> require(greater(h, dr), \"Too wide for its height: raise the height or lower the opening\")` guards what would fail further on. A list test needs every item to hold; a field has no single value and is refused. Write the message as how to fix it.",
        run: Run::Op(curve_tools::require),
    },
    Node {
        name: "index_of",
        group: "Numbers & lists",
        inputs: &[
            all("list", "List", "numbers, texts or true/false"),
            tree("value", "Any", "what to look for"),
        ],
        output: "Number",
        doc: "Where `value` first appears in the list, counting from 0 like `item`: `item(pitches, index_of(sizes, size))` looks a dropdown's choice up in a table. (Grasshopper: Member Index)",
        run: Run::Op(curve_tools::index_of),
    },
    Node {
        name: "sum",
        group: "Numbers & lists",
        inputs: &[all("list", "List<Number>", "")],
        output: "Number",
        doc: "All the numbers added up. (Grasshopper: Mass Addition)",
        run: Run::Op(curve_tools::sum),
    },
    Node {
        name: "bounds",
        group: "Numbers & lists",
        inputs: &[all("list", "List<Number>", "")],
        output: "List<Number>",
        doc: "The smallest and the largest number of a list, as [smallest, largest]: `item(bounds(xs), 1)` is the largest. (Grasshopper: Bounds)",
        run: Run::Op(curve_tools::bounds),
    },
    Node {
        name: "graph",
        group: "Numbers & lists",
        inputs: &[
            all("xs", "List<Number>", "the graph's x values, in any order"),
            all("ys", "List<Number>", "its y values, one for each x"),
            req(
                "x",
                "Number | Field",
                "where to read it; a field gives a field",
            ),
            opt(
                "smooth",
                "Bool",
                0.0,
                "false: straight between the points; true: a smooth curve that never overshoots them and is level at both ends",
            ),
            opt(
                "level",
                "Bool",
                1.0,
                "with `smooth`: false reads the curve as the app's graph editor draws it (the ends sloping at their neighbours, two points a straight line)",
            ),
        ],
        output: "Number | Field",
        doc: "A graph through the points (x, y), read at `x`, and flat beyond its ends: a table that blends between its rows. `graph(heights, angles, z)` is a field of height. With `smooth: true` the curve is smooth through every point, never past them, and level at both ends: a radius profile through a few points that starts and ends with a straight wall. `level: false` (with `smooth`) reads it exactly as a list setting's graph editor draws it, the ends free: two points a straight line, a point near the start a curve that rises fast and flattens. (Grasshopper: Graph Mapper)",
        run: Run::Op(curve_tools::graph),
    },
    Node {
        name: "table_graph",
        group: "Numbers & lists",
        inputs: &[
            tree(
                "rows",
                "List<List<Number>>",
                "the points as rows [x, y], each with how the curve passes it",
            ),
            req(
                "x",
                "Number | Field",
                "where to read it; a field gives a field",
            ),
        ],
        output: "Number | Field",
        doc: "A smooth graph through a table's rows, read at `x`, flat beyond its ends, each row saying how the curve passes its point: `[x, y]` (or `[x, y, 0]`) smooth, exactly as `graph(…, smooth: true)`; `[x, y, 1]` a sharp corner, each side heading straight for its neighbour; `[x, y, 2, slope_in, slope_out, arm_in, arm_out]` along its own tangents (y per x arriving and leaving; equal for a smooth point) with arms as a share of the span to each neighbour (0 to 0.5, 1/3 by default: longer arms hold the tangent further, a fuller curve). A profile drawn with handles: the Coil's sides. (Grasshopper: Graph Mapper, Bezier)",
        run: Run::Op(curve_tools::table_graph),
    },
    Node {
        name: "accumulate",
        group: "Numbers & lists",
        inputs: &[all("list", "List<Number>", "")],
        output: "List<Number>",
        doc: "Running totals: [a, a + b, a + b + c, …]. Layer heights in, layer positions out. (Grasshopper: Mass Addition, partial results)",
        run: Run::Op(curve_tools::accumulate),
    },
    Node {
        name: "lerp",
        group: "Numbers & lists",
        inputs: &[
            req("a", NUM, "value at t = 0"),
            req("b", NUM, "value at t = 1"),
            req("t", NUM, "fraction"),
        ],
        output: NUM,
        doc: "Blends from `a` to `b`: a + (b − a)·t.",
        run: Run::Math(|a| Ok(arg(a, 0) + (arg(a, 1) - arg(a, 0)) * arg(a, 2))),
    },
    Node {
        name: "remap",
        group: "Numbers & lists",
        inputs: &[
            req("value", NUM, ""),
            req("from_low", NUM, ""),
            req("from_high", NUM, ""),
            opt("to_low", NUM, 0.0, ""),
            opt("to_high", NUM, 1.0, ""),
        ],
        output: NUM,
        doc: "Maps `value` from the range from_low..from_high onto to_low..to_high (not clamped). (Grasshopper: Remap Numbers)",
        run: Run::Math(toolbox::remap),
    },
    Node {
        name: "min",
        group: "Numbers & lists",
        inputs: &[req("a", NUM, ""), req("b", NUM, "")],
        output: NUM,
        doc: "The smaller of two values.",
        run: Run::Math(|a| Ok(arg(a, 0).min(arg(a, 1)))),
    },
    Node {
        name: "max",
        group: "Numbers & lists",
        inputs: &[req("a", NUM, ""), req("b", NUM, "")],
        output: NUM,
        doc: "The larger of two values.",
        run: Run::Math(|a| Ok(arg(a, 0).max(arg(a, 1)))),
    },
    Node {
        name: "clamp",
        group: "Numbers & lists",
        inputs: &[
            req("value", NUM, ""),
            req("low", NUM, ""),
            req("high", NUM, ""),
        ],
        output: NUM,
        doc: "Keeps `value` between `low` and `high`.",
        run: Run::Math(clamp),
    },
    Node {
        name: "mod",
        group: "Numbers & lists",
        inputs: &[req("a", NUM, ""), req("b", NUM, "")],
        output: NUM,
        doc: "Remainder of a ÷ b, always between 0 and b (for b > 0).",
        run: Run::Math(modulo),
    },
    Node {
        name: "abs",
        group: "Numbers & lists",
        inputs: &[req("x", NUM, "")],
        output: NUM,
        doc: "The value without its sign.",
        run: Run::Math(|a| Ok(arg(a, 0).abs())),
    },
    Node {
        name: "sqrt",
        group: "Numbers & lists",
        inputs: &[req("x", NUM, "0 or more")],
        output: NUM,
        doc: "Square root.",
        run: Run::Math(sqrt),
    },
    Node {
        name: "round",
        group: "Numbers & lists",
        inputs: &[req("x", NUM, "")],
        output: NUM,
        doc: "Nearest whole number.",
        run: Run::Math(|a| Ok(arg(a, 0).round())),
    },
    Node {
        name: "snap",
        group: "Numbers & lists",
        inputs: &[
            req("x", NUM, ""),
            req("to", NUM, "the size of one (0: leaves `x` as it is)"),
            opt("least", NUM, 1.0, "at least this many"),
        ],
        output: NUM,
        doc: "The nearest whole number of `to`s: `snap(width, 2 * line)` is a width that an even number of lines fills, `snap(height, layer)` a height of whole layers.",
        run: Run::Math(|a| {
            let (x, to) = (arg(a, 0), arg(a, 1));
            Ok(if to > 0.0 {
                to * (x / to).round().max(arg(a, 2))
            } else {
                x
            })
        }),
    },
    Node {
        name: "floor",
        group: "Numbers & lists",
        inputs: &[req("x", NUM, "")],
        output: NUM,
        doc: "Whole number at or below x.",
        run: Run::Math(|a| Ok(arg(a, 0).floor())),
    },
    Node {
        name: "ceil",
        group: "Numbers & lists",
        inputs: &[req("x", NUM, "")],
        output: NUM,
        doc: "Whole number at or above x.",
        run: Run::Math(|a| Ok(arg(a, 0).ceil())),
    },
    Node {
        name: "sin",
        group: "Numbers & lists",
        inputs: &[req("angle", NUM, "degrees")],
        output: NUM,
        doc: "Sine of an angle in degrees: sin(90) is 1.",
        run: Run::Math(|a| Ok(arg(a, 0).to_radians().sin())),
    },
    Node {
        name: "cos",
        group: "Numbers & lists",
        inputs: &[req("angle", NUM, "degrees")],
        output: NUM,
        doc: "Cosine of an angle in degrees.",
        run: Run::Math(|a| Ok(arg(a, 0).to_radians().cos())),
    },
    Node {
        name: "tan",
        group: "Numbers & lists",
        inputs: &[req("angle", NUM, "degrees")],
        output: NUM,
        doc: "Tangent of an angle in degrees.",
        run: Run::Math(|a| Ok(arg(a, 0).to_radians().tan())),
    },
    Node {
        name: "asin",
        group: "Numbers & lists",
        inputs: &[req("x", NUM, "-1..1")],
        output: NUM,
        doc: "The angle (degrees) whose sine is x.",
        run: Run::Math(|a| inverse_trig(arg(a, 0), f64::asin)),
    },
    Node {
        name: "acos",
        group: "Numbers & lists",
        inputs: &[req("x", NUM, "-1..1")],
        output: NUM,
        doc: "The angle (degrees) whose cosine is x.",
        run: Run::Math(|a| inverse_trig(arg(a, 0), f64::acos)),
    },
    Node {
        name: "atan",
        group: "Numbers & lists",
        inputs: &[req("x", NUM, "")],
        output: NUM,
        doc: "The angle (degrees) whose tangent is x.",
        run: Run::Math(|a| Ok(arg(a, 0).atan().to_degrees())),
    },
    Node {
        name: "atan2",
        group: "Numbers & lists",
        inputs: &[req("y", NUM, ""), req("x", NUM, "")],
        output: NUM,
        doc: "The angle (degrees, -180..180) of the direction (x, y) from +X; `atan2(y, x)` is each point's angle around the Z axis.",
        run: Run::Math(|a| Ok(arg(a, 0).atan2(arg(a, 1)).to_degrees())),
    },
    Node {
        name: "exp",
        group: "Numbers & lists",
        inputs: &[req("x", NUM, "")],
        output: NUM,
        doc: "e to the power x.",
        run: Run::Math(|a| Ok(arg(a, 0).exp())),
    },
    Node {
        name: "ln",
        group: "Numbers & lists",
        inputs: &[req("x", NUM, "more than 0")],
        output: NUM,
        doc: "The natural logarithm.",
        run: Run::Math(|a| {
            let x = arg(a, 0);
            if x > 0.0 {
                Ok(x.ln())
            } else {
                Err(format!("can't take the logarithm of {x}"))
            }
        }),
    },
    Node {
        name: "sign",
        group: "Numbers & lists",
        inputs: &[req("x", NUM, "")],
        output: NUM,
        doc: "-1, 0 or 1.",
        run: Run::Math(|a| {
            let x = arg(a, 0);
            Ok(if x > 0.0 {
                1.0
            } else if x < 0.0 {
                -1.0
            } else {
                0.0
            })
        }),
    },
    Node {
        name: "smoothstep",
        group: "Numbers & lists",
        inputs: &[req("t", NUM, "0..1 (clamped)")],
        output: NUM,
        doc: "An S-curve from 0 to 1: 3t² − 2t³. Eases in and out instead of kinking.",
        run: Run::Math(|a| {
            let t = arg(a, 0).clamp(0.0, 1.0);
            Ok(t * t * (3.0 - 2.0 * t))
        }),
    },
    Node {
        name: "greater",
        group: "Numbers & lists",
        inputs: &[req("a", NUM, ""), req("b", NUM, "")],
        output: "Number | Field",
        doc: "1 where `a` is more than `b`, else 0: a mask to multiply by, or a test for `pick`. `greater(z, 2)` is 1 above 2 mm. (Grasshopper: Larger Than)",
        run: Run::Math(|a| Ok(if arg(a, 0) > arg(a, 1) { 1.0 } else { 0.0 })),
    },
    Node {
        name: "less",
        group: "Numbers & lists",
        inputs: &[req("a", NUM, ""), req("b", NUM, "")],
        output: "Number | Field",
        doc: "1 where `a` is less than `b`, else 0. (Grasshopper: Smaller Than)",
        run: Run::Math(|a| Ok(if arg(a, 0) < arg(a, 1) { 1.0 } else { 0.0 })),
    },
    // ------------------------------------------------------------------ fields
    Node {
        name: "distance",
        group: "Fields",
        inputs: &[pt(
            "to",
            "Curve | Point",
            "a curve or a point to measure from",
        )],
        output: "Field",
        doc: "A field: how far each point is from the curve, in mm (in plan view; negative inside a closed curve), or from a point. Exact for circles.",
        run: Run::Op(distance),
    },
    Node {
        name: "nearest",
        group: "Fields",
        inputs: &[all("curves", "List<Curve>", "")],
        output: "Field",
        doc: "A field: how far each point is from the closest of several curves, in mm (in plan view; negative inside a closed one). `distance` measures from one.",
        run: Run::Op(folding::nearest),
    },
    Node {
        name: "fade",
        group: "Fields",
        inputs: &[
            req("distance", NUM, "a distance, usually a `distance(…)` field"),
            req("inside", NUM, "mm inside the curve where it reaches 0"),
            req("outside", NUM, "mm outside the curve where it reaches 0"),
            opt("band", NUM, 0.0, "width held at 1, centred on the curve"),
        ],
        output: NUM,
        doc: "1 on the curve, easing smoothly to 0 `inside` mm inside and `outside` mm outside it (EasyGCode's spiral-disc falloff). Turns a distance into a 0..1 weight.",
        run: Run::Math(field::fade),
    },
    Node {
        name: "lean",
        group: "Fields",
        inputs: &[req(
            "wall",
            "Surface",
            "a loft of closed sections stacked upward",
        )],
        output: "Field",
        doc: "How far the wall leans from vertical at each point, in degrees (positive leaning out, an overhang): `adjust(path, extrude: 1 / max(0.05, cos(lean(wall))))` prints wider beads where it overhangs (EasyGCode's lampshade compensation).",
        run: Run::Op(printing::lean),
    },
    // ------------------------------------------------------------------ points & planes
    Node {
        name: "point",
        group: "Points & planes",
        inputs: &[
            opt("x", "Length", 0.0, ""),
            opt("y", "Length", 0.0, ""),
            opt("z", "Length", 0.0, ""),
        ],
        output: "Point",
        doc: "A point. Lists of coordinates make lists of points. `[x, y, z]` also works wherever a point is asked for. (Grasshopper: Construct Point)",
        run: Run::Op(toolbox::point),
    },
    Node {
        name: "vector",
        group: "Points & planes",
        inputs: &[
            opt("x", "Length", 0.0, ""),
            opt("y", "Length", 0.0, ""),
            opt("z", "Length", 0.0, ""),
        ],
        output: "Vector",
        doc: "A direction and length (an arrow from the origin), for axes and moves; the same value as a point, so + - and * work on both. (Grasshopper: Vector XYZ)",
        run: Run::Op(toolbox::point),
    },
    Node {
        name: "plane",
        group: "Points & planes",
        inputs: &[
            opt_pt("origin", "Point", [0.0, 0.0, 0.0], ""),
            opt_pt(
                "normal",
                "Vector",
                [0.0, 0.0, 1.0],
                "the direction it faces",
            ),
        ],
        output: "Plane",
        doc: "A plane through `origin` facing `normal`. Move, rotate and mirror it like geometry. (Grasshopper: Plane Normal)",
        run: Run::Op(toolbox::plane),
    },
    Node {
        name: "sample",
        group: "Points & planes",
        inputs: &[
            req("field", NUM, "a field, or x, y or z"),
            pt("at", "Point", ""),
        ],
        output: "Number",
        doc: "A field's value at a point: `sample(z, p)` is the height of point p, `sample(distance(c), p)` its distance to curve c. (Grasshopper: Deconstruct Point)",
        run: Run::Op(toolbox::sample),
    },
    Node {
        name: "scatter",
        group: "Points & planes",
        inputs: &[
            req("width", "Length", "x from −width/2 to width/2"),
            req("height", "Length", "y from 0 to height"),
            req("count", "Count", "how many points"),
            opt("seed", "Number", 1.0, "another seed gives other points"),
            opt("relax", "Bool", 1.0, "push points that are too close apart"),
        ],
        output: "List<Point>",
        doc: "Points spread evenly but irregularly over a rectangle (blue noise), the same every time for the same seed: EasyGCode's spike placement. Map them onto a wall with `evaluate` and `move`. (Grasshopper: Populate 2D)",
        run: Run::Op(printing::scatter),
    },
    // ------------------------------------------------------------------ curves
    Node {
        name: "circle",
        group: "Curves",
        inputs: &[
            req("r", "Length", "radius"),
            opt(
                "tolerance",
                "Length",
                0.0,
                "0: points by quality; otherwise enough points that no flat strays more than this from the true circle (at least 24, as EasyGCode)",
            ),
        ],
        output: "Curve",
        doc: "A circle around the origin, flat on the bed, starting on +X and running counter-clockwise. Stays an exact circle through moves, turns and even scaling, which `helix` and `distance` use. (Grasshopper: Circle)",
        run: Run::Op(curve_tools::circle),
    },
    Node {
        name: "ellipse",
        group: "Curves",
        inputs: &[
            req("rx", "Length", "radius along X"),
            req("ry", "Length", "radius along Y"),
        ],
        output: "Curve",
        doc: "An ellipse around the origin, counter-clockwise from +X. (Grasshopper: Ellipse)",
        run: Run::Op(toolbox::ellipse),
    },
    Node {
        name: "superellipse",
        group: "Curves",
        inputs: &[
            req("rx", "Length", "radius along X"),
            req("ry", "Length", "radius along Y"),
            opt(
                "exponent",
                "Number",
                4.0,
                "2 is an ellipse, about 4 a squircle, more squarer, 1 a diamond",
            ),
        ],
        output: "Curve",
        doc: "|x/rx|ⁿ + |y/ry|ⁿ = 1 around the origin, counter-clockwise from +X: EasyGCode's squircle. (Grasshopper: no direct equivalent)",
        run: Run::Op(curve_tools::superellipse),
    },
    Node {
        name: "rectangle",
        group: "Curves",
        inputs: &[
            req("width", "Length", "along X"),
            req("height", "Length", "along Y"),
            opt("radius", "Length", 0.0, "corner rounding"),
        ],
        output: "Curve",
        doc: "A rectangle around the origin, counter-clockwise from the middle of its +X side, with rounded corners if `radius` > 0. (Grasshopper: Rectangle)",
        run: Run::Op(toolbox::rectangle),
    },
    Node {
        name: "arc",
        group: "Curves",
        inputs: &[
            req("r", "Length", "radius"),
            opt("start", "Angle", 0.0, "degrees from +X"),
            opt("end", "Angle", 180.0, "degrees from +X"),
            opt(
                "tolerance",
                "Length",
                0.0,
                "0: points by quality; otherwise enough points that no chord strays more than this from the true arc (at least 12 segments, as EasyGCode)",
            ),
        ],
        output: "Curve",
        doc: "An open arc around the origin, from `start` to `end` (counter-clockwise when `end` is larger). (Grasshopper: Arc)",
        run: Run::Op(toolbox::arc),
    },
    Node {
        name: "vertices",
        group: "Curves",
        inputs: &[req("curve", "Curve", "")],
        output: "List<Point>",
        doc: "The curve's own points, in order (a closed curve's first point isn't repeated): to reorder, drop or add points, then `polyline` them again. `flatten(vertices(rings))` strings rings together point by point. (Grasshopper: Control Points)",
        run: Run::Op(toolbox::vertices),
    },
    Node {
        name: "line",
        group: "Curves",
        inputs: &[pt("start", "Point", ""), pt("end", "Point", "")],
        output: "Curve",
        doc: "A straight line. (Grasshopper: Line)",
        run: Run::Op(toolbox::line),
    },
    Node {
        name: "polyline",
        group: "Curves",
        inputs: &[
            all("points", "List<Point>", "in order"),
            opt(
                "closed",
                "Bool",
                0.0,
                "true joins the last point back to the first",
            ),
        ],
        output: "Curve",
        doc: "Straight segments through the points. (Grasshopper: Polyline)",
        run: Run::Op(toolbox::polyline),
    },
    Node {
        name: "interpolate",
        group: "Curves",
        inputs: &[
            all("points", "List<Point>", "in order"),
            opt("closed", "Bool", 0.0, ""),
        ],
        output: "Curve",
        doc: "A smooth curve through the points (a cubic NURBS). (Grasshopper: Interpolate)",
        run: Run::Op(toolbox::interpolate),
    },
    Node {
        name: "catmull_rom",
        group: "Curves",
        inputs: &[
            all("points", "List<Point>", "in order"),
            opt("closed", "Bool", 0.0, ""),
            opt(
                "samples",
                "Count",
                16.0,
                "points per span between two points",
            ),
        ],
        output: "Curve",
        doc: "A Catmull-Rom spline through the points, the spline EasyGCode draws rounded stars and vessel profiles with (an open one starts heading straight for the second point). Unlike `interpolate`, each span depends only on its four nearest points.",
        run: Run::Op(curve_tools::catmull_rom),
    },
    Node {
        name: "polygon",
        group: "Curves",
        inputs: &[
            req("sides", "Count", "3 or more"),
            req("r", "Length", "corner radius"),
        ],
        output: "Curve",
        doc: "A regular polygon around the origin with a corner on +X.",
        run: Run::Op(polygon),
    },
    Node {
        name: "star",
        group: "Curves",
        inputs: &[
            req("points", "Count", "number of tips"),
            req("outer", "Length", "tip radius"),
            req("inner", "Length", "inner corner radius"),
        ],
        output: "Curve",
        doc: "A star's corners around the origin, alternating tips and inner corners, first tip on +X. Sharp; add `|> smooth` to round it.",
        run: Run::Op(star),
    },
    Node {
        name: "smooth",
        group: "Curves",
        inputs: &[req("curve", "Curve", "a curve with corners")],
        output: "Curve",
        doc: "A smooth curve through every point of `curve` (a cubic NURBS, closed if the curve is closed).",
        run: Run::Op(smooth),
    },
    Node {
        name: "spiral",
        group: "Curves",
        inputs: &[
            opt(
                "outer",
                "Length",
                0.0,
                "radius to end near (on a whole turn); or give `turns`",
            ),
            req(
                "spacing",
                "Length | Field",
                "distance from one turn to the next; a field makes it vary",
            ),
            opt(
                "tolerance",
                "Length",
                0.05,
                "how closely the points follow the true curve",
            ),
            opt(
                "min_samples",
                "Count",
                0.0,
                "at least this many points per turn",
            ),
            opt("start", "Length", 0.0, "radius it starts at, with `turns`"),
            opt(
                "turns",
                "Number",
                0.0,
                "exactly this many turns (fractions too) instead of ending near `outer`",
            ),
        ],
        output: "Curve",
        doc: "A flat spiral around the origin, starting on +X and turning counter-clockwise, each turn one `spacing` outside the last. From the centre out to the whole turn nearest `outer`; with a field as spacing, turns spread apart where the field is larger (EasyGCode's spiral disc). Or exactly `turns` turns from radius `start`, points spread evenly over the whole spiral (EasyGCode's spoon).",
        run: Run::Op(spiral),
    },
    Node {
        name: "interlock",
        group: "Curves",
        inputs: &[
            req("spiral", "Curve", "a spiral (from `spiral`)"),
            req(
                "bumps",
                "Count",
                "bumps per turn, counting outward and inward ones; odd",
            ),
            req("width", "Length", "line width"),
            opt(
                "stretch",
                "Length",
                0.0,
                "after the wiggles, stretch the whole spiral a little (every turn alike) to end exactly this far from its centre, to run straight into a wall that starts there; 0 leaves it",
            ),
            opt(
                "smooth",
                "Bool",
                0.0,
                "solve the wiggles evenly along the spiral: they ease in and out where the turns spread and close, and run through the seam without a step (off: EasyGCode's per-angle solve, line for line)",
            ),
            opt(
                "touch",
                "Number",
                1.0,
                "with `smooth`: how far apart the turns are where their bumps meet, as a fraction of `width` (1: one line width; 0.5: half, the beads pushed into each other for a stronger join)",
            ),
        ],
        output: "Curve",
        doc: "Wiggles a spiral's turns so that wherever they are spread wider than `width`, each outward bump meets the next turn's inward bump with one line width between them (`touch` less: closer): the turns stay joined at those points and leave holes in between. Turns that touch stay straight. With `smooth: true` the wiggles grow and fade gradually and continue through the seam without a kink. A spiral snapped to whole turns ends near the radius you asked for, not on it; `stretch` fits it on exactly. It is done after the wiggles are solved, never to the spiral before: stretching first opens a sliver of gap between touching turns and the wiggles then alternate big and small from one turn to the next.",
        run: Run::Op(interlock),
    },
    Node {
        name: "tween",
        group: "Curves",
        inputs: &[
            req("a", "Curve", "at t = 0"),
            req("b", "Curve", "at t = 1"),
            req("t", "Number", "0..1; a list gives a list of curves"),
        ],
        output: "Curve",
        doc: "A curve between `a` and `b`, point by point; `tween(bottom, top, range(0, 1, count: n))` makes n layers that change gradually from one to the other. Both closed or both open; different point counts are resampled to match. (Grasshopper: Tween Curve)",
        run: Run::Op(toolbox::tween),
    },
    Node {
        name: "offset",
        group: "Curves",
        inputs: &[
            req("curve", "Curve", ""),
            req(
                "distance",
                "Length",
                "outward for a closed curve, to the right of travel for an open one; negative goes the other way",
            ),
            opt(
                "mitre",
                "Bool",
                1.0,
                "true: corners mitred (both sides stay at the distance); false: each point along its corner's bisector, as EasyGCode's brims",
            ),
            opt(
                "trim",
                "Bool",
                0.0,
                "with `mitre: false`: cut out the small loops it makes at notches tighter than the distance (EasyGCode's brim from a stool's top layer)",
            ),
        ],
        output: "Curve",
        doc: "The curve moved sideways in plan, corners mitred; good for smooth curves and distances smaller than their tightest bend. `mitre: false` moves each point straight along its corner's bisector instead, as EasyGCode offsets its brims; add `trim: true` to cut out the loops that makes at tight notches. (Grasshopper: Offset Curve)",
        run: Run::Op(toolbox::offset),
    },
    Node {
        name: "divide",
        group: "Curves",
        inputs: &[
            req("curve", "Curve", ""),
            req("count", "Count", "number of equal pieces"),
        ],
        output: "List<Point>",
        doc: "Points dividing the curve into `count` pieces of equal length: count + 1 points on an open curve, count on a closed one. (Grasshopper: Divide Curve)",
        run: Run::Op(toolbox::divide),
    },
    Node {
        name: "evaluate",
        group: "Curves",
        inputs: &[
            req("curve", "Curve", ""),
            req("t", "Number", "0..1 along the length"),
        ],
        output: "Point",
        doc: "The point a fraction `t` of the way along the curve. (Grasshopper: Evaluate Length, normalized)",
        run: Run::Op(toolbox::evaluate),
    },
    Node {
        name: "length",
        group: "Curves",
        inputs: &[req("curve", "Curve", "")],
        output: "Number",
        doc: "The curve's length in mm. (Grasshopper: Length)",
        run: Run::Op(toolbox::length),
    },
    Node {
        name: "flip",
        group: "Curves",
        inputs: &[req("curve", "Curve", "")],
        output: "Curve",
        doc: "The curve run the other way (a closed curve keeps its start point). (Grasshopper: Flip Curve)",
        run: Run::Op(toolbox::flip),
    },
    Node {
        name: "seam",
        group: "Curves",
        inputs: &[
            req("curve", "Curve", "a closed curve"),
            req("t", "Number", "0..1 along the length"),
        ],
        output: "Curve",
        doc: "A closed curve starting at another point, a fraction `t` of the way along it: where a vase spiral starts and its layers change. (Grasshopper: Seam)",
        run: Run::Op(toolbox::seam),
    },
    Node {
        name: "resample",
        group: "Curves",
        inputs: &[
            req("curve", "Curve", ""),
            req("count", "Count", "number of points"),
        ],
        output: "Curve",
        doc: "The same curve with `count` points spaced evenly along it. (Grasshopper: Rebuild)",
        run: Run::Op(toolbox::resample),
    },
    Node {
        name: "subdivide",
        group: "Curves",
        inputs: &[
            req("curve", "Curve", ""),
            req(
                "length",
                "Length | Field",
                "the most between one point and the next; a field is read along the way",
            ),
        ],
        output: "Curve",
        doc: "The same curve with points added along its straight sides, its corners kept (`resample` spaces points evenly and cuts them): so what moves or prints it by a field can follow. `subdivide(c, clamp(nearest(lines) / 4, 0.8, 6))` is fine near some lines and coarse away from them. (Grasshopper: Divide Length, with the corners)",
        run: Run::Op(folding::subdivide),
    },
    Node {
        name: "fillet",
        group: "Curves",
        inputs: &[
            req("curve", "Curve", "with corners (a polyline, a polygon)"),
            req("radius", "Length", "arc radius"),
        ],
        output: "Curve",
        doc: "Every corner rounded with an arc of `radius` tangent to both sides; where a side is too short, the arc gets smaller (it uses at most half of each side). (Grasshopper: Fillet)",
        run: Run::Op(curve_tools::fillet),
    },
    Node {
        name: "simplify",
        group: "Curves",
        inputs: &[
            req("curve", "Curve", ""),
            req("tolerance", "Length", "how far the result may stray"),
        ],
        output: "Curve",
        doc: "The same curve with fewer points: every point it drops is within `tolerance` of the result (Douglas–Peucker). EasyGCode simplifies its dense outlines this way. (Grasshopper: Reduce)",
        run: Run::Op(curve_tools::simplify),
    },
    Node {
        name: "subcurve",
        group: "Curves",
        inputs: &[
            req("curve", "Curve", ""),
            req("start", "Number", "0..1 along the length"),
            req("end", "Number", "0..1 along the length"),
        ],
        output: "Curve",
        doc: "The piece between two places along the curve, as an open curve (from `start` to `end`, backwards if `end` comes first). On a closed curve, an `end` before `start` goes on through the seam. (Grasshopper: Sub Curve)",
        run: Run::Op(curve_tools::subcurve),
    },
    Node {
        name: "join_curves",
        group: "Curves",
        inputs: &[
            all(
                "curves",
                "List<Curve>",
                "pieces that meet end to end, in order",
            ),
            opt(
                "tolerance",
                "Length",
                0.001,
                "how close two ends must be to count as meeting",
            ),
        ],
        output: "Curve",
        doc: "One curve from pieces: each piece is turned round if needed to carry on from the one before; closed if the last piece ends where the first began. (Grasshopper: Join Curves)",
        run: Run::Op(curve_tools::join_curves),
    },
    Node {
        name: "tangent",
        group: "Curves",
        inputs: &[
            req("curve", "Curve", ""),
            req("t", "Number", "0..1 along the length"),
        ],
        output: "Vector",
        doc: "The direction of travel at a place along the curve, as a vector 1 long. (Grasshopper: Evaluate Curve, tangent)",
        run: Run::Op(curve_tools::tangent),
    },
    Node {
        name: "normal",
        group: "Curves",
        inputs: &[
            req("curve", "Curve", ""),
            req("t", "Number", "0..1 along the length"),
        ],
        output: "Vector",
        doc: "The sideways direction in plan at a place along the curve, 1 long: outward for a closed curve (either way round), to the right of travel for an open one. `move(evaluate(c, t), x: d * …)` places points along it; with `offset` it agrees.",
        run: Run::Op(curve_tools::normal),
    },
    Node {
        name: "closest",
        group: "Curves",
        inputs: &[req("curve", "Curve", ""), pt("point", "Point", "")],
        output: "Number",
        doc: "Where along the curve (0..1 by length) it comes closest to the point; `evaluate(c, closest(c, p))` is that closest point. (Grasshopper: Curve Closest Point)",
        run: Run::Op(curve_tools::closest),
    },
    Node {
        name: "centroid",
        group: "Curves",
        inputs: &[req("curve", "Curve", "")],
        output: "Point",
        doc: "The centre of the area a closed curve encloses (in plan, at its mean height); for an open curve, the middle of its length. (Grasshopper: Area, centroid)",
        run: Run::Op(curve_tools::centroid),
    },
    Node {
        name: "rings",
        group: "Curves",
        inputs: &[
            req("curve", "Curve", "a closed outline"),
            req(
                "spacing",
                "Length",
                "from one ring to the next: the line width",
            ),
            opt(
                "inset",
                "Bool",
                0.0,
                "false: scaled toward the centre (exact for circles); true: true insets, every side one spacing in",
            ),
        ],
        output: "List<Curve>",
        doc: "Rings inside an outline, from the outline itself inward, one spacing apart, until there's no room: EasyGCode's ring fill for bottoms and seats. Link them into one line with `link_rings`.",
        run: Run::Op(printing::rings),
    },
    Node {
        name: "link_rings",
        group: "Curves",
        inputs: &[
            all(
                "rings",
                "List<Curve>",
                "closed rings in print order (`reverse` them to go from the centre out)",
            ),
            req("style", "Text", "\"staircase\", \"zipper\" or \"spiral\""),
            req("width", "Length", "line width"),
        ],
        output: "Curve",
        doc: "The rings joined into one continuous line, as EasyGCode joins them: a staircase (each ring stops a line width short and steps across), a zipper (each ring cut open at a slot and run the other way) or a spiral (each ring blending into the next, opening out of the middle). The seam is on the ray from the centre through the largest ring's first point.",
        run: Run::Op(printing::link_rings),
    },
    // ------------------------------------------------------------------ folding sheets
    Node {
        name: "sheet",
        group: "Folding sheets",
        inputs: &[
            req("outline", "Curve", "the base: a closed curve on the bed"),
            req(
                "thickness",
                "Length",
                "how thick the sheet is where the folds are worked out",
            ),
            opt("radius", "Length", 1.0, "inside radius of the bends"),
            opt(
                "k",
                "Number",
                0.5,
                "where a bend neither stretches nor shrinks, from its inside (0) to its outside (1): sheet metal's K-factor",
            ),
            opt(
                "line",
                "Length",
                0.0,
                "the line width it prints with: every flange's `width` snaps to an even number of them (at least 2), so rings fill it with no gap; 0: any width",
            ),
            opt(
                "name",
                "Text",
                0.0,
                "the base's name for `flange` (\"base\")",
            ),
        ],
        output: "Sheet",
        doc: "A folding sheet, as sheet metal in CAD: a flat base to put flanges on (`flange`), designed folded and printed flat. It lies on the bed as its flat pattern: `flat` is its outline, `bend_lines` where it folds, `fold` shows it folded. The bed side is the outside of a bend: positive angles fold up. `move` (x, y) and `rotate` place it on the bed.",
        run: Run::Op(folding::sheet),
    },
    Node {
        name: "flange",
        group: "Folding sheets",
        inputs: &[
            req("sheet", "Sheet", ""),
            req(
                "on",
                "Text",
                "the name of the face it goes on; every face with that name gets one",
            ),
            all(
                "side",
                "List",
                "which sides: on a flange \"end\", \"left\", \"right\" (seen from its bend, top side up); on the base \"right\", \"back\", \"left\", \"front\" or directions in degrees (0 is +X)",
            ),
            all(
                "angle",
                "Angle",
                "how far it folds, -180 to 180: positive up, 0 straight on without a bend; a list folds again and again, each piece on the end of the last",
            ),
            all(
                "length",
                "Length",
                "flat length after the bend; a list with a list of angles; an empty list adds nothing",
            ),
            opt("width", "Length", 0.0, "0: the whole side"),
            opt(
                "align",
                "Text",
                0.0,
                "where along the side: \"middle\" (default), \"start\" or \"end\" (left to right looking outward; on a flange's left and right sides from its bend outward)",
            ),
            opt(
                "at",
                "Length",
                0.0,
                "moved along the side from there (from \"end\": back from it)",
            ),
            opt(
                "before",
                "Length",
                0.0,
                "flat sheet between the side and the first bend",
            ),
            all_opt(
                "round",
                "Length | [left, right]",
                0.0,
                "corner radius at its end; half the width is a round end",
            ),
            opt(
                "name",
                "Text",
                0.0,
                "to put more on it (a list's second piece is \"name 2\", …)",
            ),
            opt(
                "joint",
                "Bool",
                0.0,
                "its end is joined to the face it lies on when folded: `joints` finds and checks it (and any piece of a chain that lies on a face on the way)",
            ),
        ],
        output: "Sheet",
        doc: "Puts a flange on a side of a sheet: a bend, then a flat piece. Each bend takes (radius + k · thickness) · angle of the flat sheet. To lie flush against a face whose near side is D beyond the edge, bend 90° with `before: D - radius`. Faces with the same name are handled together, so four legs are one line: `|> flange(\"seat\", [0, 90, 180, 270], 90, 200, name: \"leg\")`, and what goes on \"leg\" goes on all four.",
        run: Run::Op(folding::flange),
    },
    Node {
        name: "flat",
        group: "Folding sheets",
        inputs: &[req("sheet", "Sheet", "")],
        output: "Curve",
        doc: "The sheet's flat pattern: the outline to print (a list with its holes, if it has any). Says which pieces lie over each other when they do.",
        run: Run::Op(folding::flat),
    },
    Node {
        name: "bend_lines",
        group: "Folding sheets",
        inputs: &[req("sheet", "Sheet", "")],
        output: "List<Curve>",
        doc: "The middle line of every bend, on the flat pattern.",
        run: Run::Op(folding::bend_lines),
    },
    Node {
        name: "hinge",
        group: "Folding sheets",
        inputs: &[
            req("sheet", "Sheet", ""),
            opt(
                "thin",
                "Number",
                0.4,
                "thickness on the bend line, as a share of the full thickness",
            ),
            opt(
                "reach",
                "Length",
                12.5,
                "how far from the bend line it's back to full thickness",
            ),
            opt(
                "level",
                "Length",
                0.0,
                "evenly thin up to this far from the bend line, before it rises",
            ),
        ],
        output: "Field",
        doc: "How thick to print a sheet at each place, 0..1 of its full thickness: thin along the bends, where it folds when heated, easing back to 1 (level at both ends). `t = layer * hinge(s)`, then `move(lines, z: t)` and `bead(path, layer: t)`.",
        run: Run::Op(folding::hinge),
    },
    Node {
        name: "fill",
        group: "Folding sheets",
        inputs: &[
            all(
                "outline",
                "List<Curve>",
                "closed curves; one inside another is a hole",
            ),
            req("line", "Length", "the line width"),
            opt(
                "style",
                "Text",
                0.0,
                "\"zipper\" (default: each ring cut open at the seam, every other one run backwards), \"staircase\" (each stops short and steps across) or \"closed\" (every ring on its own)",
            ),
            opt(
                "gap",
                "Length",
                0.0,
                "the opening at the seam, between line middles (0: half a line)",
            ),
            opt(
                "seam",
                "Angle",
                90.0,
                "which way the seam runs from the middle (0 is +X)",
            ),
            opt(
                "outward",
                "Bool",
                1.0,
                "from the middle out, or from the edge in",
            ),
            opt(
                "rings",
                "Count",
                0.0,
                "only this many from the edge (0: all)",
            ),
            opt(
                "holes",
                "Text",
                0.0,
                "\"around\" (default: the lines part round a small round hole, a bolt's, and carry on, squeezed a little) or \"rings\" (rings round every hole)",
            ),
            all_opt(
                "across",
                "List<Curve>",
                0.0,
                "bend lines the lines go over at a right angle instead of along, up and down in fingers two lines wide: `bend_lines(s)`",
            ),
            opt(
                "edge",
                "Count",
                4.0,
                "with `across`: the lines left whole along the edge beside a long bend",
            ),
        ],
        output: "List<Curve>",
        doc: "Fills any flat outline with its own offset lines, half a line in from the edge and one apart, joined into one line for every separate outline: rings the line can't take in turn (in a shape with a waist, round a big hole) it steps over to on its way, goes round and comes back from. Lines part round a bolt hole. Corners stay sharp. For a folding sheet, `across: bend_lines(s)` turns the lines that would run along a long bend. (`rings` and `link_rings` do one round shape, spirals included.)",
        run: Run::Op(folding::fill),
    },
    Node {
        name: "fold",
        group: "Folding sheets",
        inputs: &[
            req(
                "what",
                "Sheet | Geometry",
                "a sheet; or, with `sheet`, a toolpath, curve or point on its flat pattern",
            ),
            opt(
                "amount",
                "Number",
                1.0,
                "0 flat, 1 folded, between: part of the way",
            ),
            opt("sheet", "Sheet", 0.0, "the sheet that `what` lies on"),
        ],
        output: "Surfaces | Geometry",
        doc: "A sheet folded up, as solids (`show`, `export … as \"x.step\"`). `fold(path, 1, sheet: s)`: its toolpath folded with it; it's only shown that way and still prints flat, so fold it last. Then `place(z:, flip: true)` stands it on its legs.",
        run: Run::Op(folding::fold),
    },
    Node {
        name: "joints",
        group: "Folding sheets",
        inputs: &[
            req("sheet", "Sheet", ""),
            opt("amount", "Number", 1.0, "as far as `fold`"),
            opt(
                "flat",
                "Bool",
                0.0,
                "true: on the flat pattern, both places that meet (bolt holes: `fill` them with the outline), without the checks",
            ),
            opt(
                "diameter",
                "Length",
                0.0,
                "of the circles (0: three quarters of the flange's width)",
            ),
        ],
        output: "List<Curve>",
        doc: "A circle where the end of every flange with `joint: true` lies on another face once folded: where to weld, glue or bolt it. Warns when an end meets nothing, stays more than the thickness away or runs into the face.",
        run: Run::Op(folding::joints),
    },
    Node {
        name: "thread_shade",
        group: "Toolpaths",
        inputs: &[
            tree(
                "profile",
                "List",
                "the outer wall's bead-centre radius against height: [height 0..1, radius] points, [height, radius, 1] for a corner; a monotone curve through them",
            ),
            req(
                "height",
                "Length",
                "the shade's height (its top: the nearest whole layer)",
            ),
            tree(
                "wing",
                "List",
                "each wing's length 0..1 against height 0..1 over the wing zone: [height, length] points",
            ),
            tree(
                "path",
                "List",
                "how the wings go from the socket (0) out to the wall (1) over `path_len` below the grip: [down 0..1, out 0..1] points (empty: as fast as the overhang allows)",
            ),
            opt(
                "path_len",
                "Length",
                80.0,
                "the path's height below the grip",
            ),
            opt(
                "entries",
                "Number",
                2.0,
                "entry points, 1 to 8: each sends out two wings",
            ),
            opt(
                "wing_zone",
                "Length",
                150.0,
                "how far down from the top the wings reach",
            ),
            opt(
                "max_overhang",
                "Angle",
                45.0,
                "the steepest the wings grow or lean, degrees from vertical",
            ),
            opt("tip_gap", "Length", 0.0, "gap between wing tips"),
            opt(
                "neck_gap",
                "Length",
                0.0,
                "the entry slot's gap (its two lines a line width plus this apart)",
            ),
            opt(
                "wall_gap",
                "Length",
                0.0,
                "air gap between the outer wall and the wings",
            ),
            opt(
                "pin_gap",
                "Length",
                0.0,
                "air gap between a wing's two lines",
            ),
            opt(
                "rotation",
                "Angle",
                0.0,
                "turns the entries round, degrees (0: the first at the back, +Y)",
            ),
            opt("socket_d", "Length", 40.0, "the socket barrel's diameter"),
            opt(
                "engagement",
                "Length",
                1.0,
                "how far the thread sits into the barrel",
            ),
            opt("grip", "Length", 25.0, "the grip's height"),
            opt(
                "hide",
                "Length",
                35.0,
                "how far below the top the grip ends",
            ),
            opt(
                "socket_h",
                "Length",
                55.0,
                "the socket body's height above the grip's bottom (to check it's hidden)",
            ),
            opt(
                "top",
                "Text",
                0.0,
                "above the grip: \"crease\" (only a crease at each entry) or \"full\" (the wings lean back out)",
            ),
            opt("crease", "Length", 5.0, "the crease's depth above the grip"),
            opt(
                "z_by",
                "Text",
                0.0,
                "how the layers rise: \"angle\" (the default, the sketcher's: every point at its angle's height, so every layer rises a layer a turn with no seam and every ring is a true helix), \"flat\" (level layers, only the thread a helix, each layer stepping up at a seam: it shows on the wall) or \"length\" (by the length so far)",
            ),
            opt("line", "Length", 5.0, "line width"),
            req("layer", "Length", "layer height: the thread's pitch"),
            opt("step", "Length", 2.5, "longest step along an arc"),
            opt(
                "strength",
                "Number",
                0.0,
                "overhang compensation by layer height on the outer wall, 0 to 1, as the Lampshade's (the thread keeps its pitch)",
            ),
            opt(
                "steep",
                "Number",
                0.0,
                "steep curve: 0 even, more: less when shallow, more when steep",
            ),
            opt("pivot", "Angle", 45.0, "the steep curve's pivot"),
            opt("scale", "Number", 1.0, "scales the profile's radii"),
            opt(
                "output",
                "Text",
                0.0,
                "\"path\": the line (a layer below the nozzle, for `toolpath`); \"wall\": the outer wall, radius against height; \"info\": [top, layers, wall pushed out, too many entries, wings slowed, path slowed, steepest wall lean (°), grip bottom, grip top, grip radius, grip full, socket shows (mm), room to the socket above the grip, room at the top opening, wing zone short, line length, widest Ø, bottom Ø, thinnest layer, the most the wing rings move in or out a layer, the steepest the arm climbs between the wings' heights and the wall's (°), the thinnest the wings and the arm get (mm), the same for their layer's rise (1: as planned), the thickest for it]",
            ),
            opt(
                "wall_line",
                "Length",
                0.0,
                "the outer wall's and the wings' line width (0: `line`, the thread's)",
            ),
            opt(
                "wall_layer",
                "Length",
                0.0,
                "the outer wall's and the wings' layer height, at most the pitch (0: the pitch); the thread grows from it into the pitch over the layers before the grip",
            ),
            opt(
                "pockets",
                "Bool",
                1.0,
                "the gap between the wing lines (which opens from none where the wings start) closes again before the grip, none all over the socket: closed pockets (the default)",
            ),
            opt(
                "leaf",
                "Bool",
                0.0,
                "the wings as drawn: `wing` is the leaf's width (0..1 of the room between entries) over the wing zone, exactly; they run in a straight line from the wall where they start to the socket; `max_overhang`, `path` and `path_len` aren't used. Off: the sketcher's wings",
            ),
        ],
        output: "Curve | List",
        doc: "A pendant shade whose wings thread onto the lampholder, as one line: the Thread Lampshade Sketcher's pendant, point for point, with overhang compensation by layer height on the outer wall (the thread keeps its pitch) and, if set, a thinner wall and wings than the thread (`wall_line`, `wall_layer`). The outer wall follows the profile; at each entry the line turns in (a crease at first, deepening by at most the overhang a layer), then runs out as two wings, out along a middle ring and back along an inner ring; in the grip the inner rings sit on the socket's barrel. The layers are flat except the thread: the inner rings in the grip are a true helix one `layer` a turn, easing in and out over 4 layers (with `z_by: \"angle\"`, every point's height comes from its angle, every ring a helix: the sketcher's). The line carries its own bead (each move's width and layer, the first layer's for the gap over the bed): print it with `toolpath(…, width: line, layer: layer)`. Where the thread rises faster than the wall it pulls ahead of it, and in each layer the slot and the wings climb from the wall's height to the thread's. Heights are from the bed: the first layer's nozzle rises from 0 to a layer.",
        run: Run::Op(printing::thread_shade),
    },
    Node {
        name: "petal_glass",
        group: "Toolpaths",
        inputs: &[
            tree(
                "profile",
                "List",
                "the glass's inside (the inner ring's inside edge) from the bed to the top: [height 0..1, radius] points, [height, radius, 1] for a corner; a monotone curve through them",
            ),
            req(
                "height",
                "Length",
                "the glass's height (its top: the nearest whole layer)",
            ),
            req(
                "diameter",
                "Length",
                "the outer cylinder's outside diameter",
            ),
            opt(
                "bottom",
                "Length",
                1.2,
                "the glass's bottom: a flat spiral on the bed inside the inner ring, this thick",
            ),
            opt(
                "overlap",
                "Length",
                0.25,
                "how far each wing tip runs past the next one's, so the beads fuse and the inside holds a drink (at most a line width)",
            ),
            req("line", "Length", "line width"),
            req("layer", "Length", "layer height"),
            opt(
                "step",
                "Length",
                4.0,
                "longest step along an arc (shorter where a chord would stray over `tolerance`)",
            ),
            opt(
                "output",
                "Text",
                0.0,
                "\"path\": the lines (a layer below the nozzle, each carrying its bead, for `toolpath`); \"inside\": the glass's inside, radius against height, for `revolve`; \"info\": [layers, inside pushed in, the most the inner ring moves in or out a layer (mm), where (mm), the drink's volume from the bottom to the top (ml)]",
            ),
            opt(
                "tolerance",
                "Length",
                0.05,
                "how far a chord may stray from its arc",
            ),
        ],
        output: "List",
        doc: "The Petal's wings around a glass: a straight cylinder outside and, every layer, the Petal's wing-zone layer as one line: the outer wall round (rising a layer a turn, no seam), and at each of two entries the Petal's slot in, out along the middle ring to a tip, round onto the inner ring and along it past the slot to the other tip, back along the middle ring and out. The wings reach all the way round, their tips running past each other by `overlap`, so the inner rings close into the glass's wall; its inside follows `profile` from the bed to the top. Open between the cylinder and the wings, as the Petal is; the glass's bottom is a flat spiral on the bed inside the inner ring, joined by a travel. Print with `toolpath(…, width: line, layer: layer, layers: …)`; docs/glass.md.",
        run: Run::Op(printing::petal_glass),
    },
    Node {
        name: "weave",
        group: "Toolpaths",
        inputs: &[
            req(
                "curve",
                "Curve",
                "the stroke's centre line, drawn flat (z is ignored), open or closed, in drawing order",
            ),
            req("line", "Length", "line width: the stroke is one bead wide"),
            req("layer", "Length", "layer height: the rise a pass"),
            req("height", "Length", "the wall's height (whole passes)"),
            opt(
                "share",
                "Number",
                0.5,
                "at a crossing, how much of the layer the first passage to arrive lays (0.25 to 0.75): it dips by the rest, and the second runs across at full height on top of it",
            ),
            opt(
                "turn",
                "Length",
                0.0,
                "how far before each end the line climbs to the next layer (0: two lines)",
            ),
            opt(
                "top",
                "Text",
                0.0,
                "which passage ends on top at the crossings: \"later\" (the default: drawn last) or \"earlier\"",
            ),
            opt(
                "output",
                "Text",
                0.0,
                "\"path\": the passes, a layer below the nozzle, each carrying its moves' beads and starting where the last ended, for `toolpath(…, layered: true)`; \"info\": [passes, crossings, tightest bend's radius (mm), stroke length (mm), thinnest bead, thickest bead (shares of a layer)]",
            ),
        ],
        output: "List",
        doc: "A line drawing printed as one continuous line, a wall one bead wide, its crossings woven: a logo drawn in one stroke, a knot, a signature. Back and forth along the stroke, a layer a pass, climbing over the last `turn` before each end and turning back on itself; no travel. Each crossing is passed twice a pass, so the passages share its layer: the first to arrive dips and lays `share` of it, the second runs across on top. Both run unbroken through every crossing, the roles swapping every pass (the direction does): the strands interlace, the last pass putting `top` on top. Every move extrudes what's empty under it (the space up to the nozzle across the bead), so nothing is laid twice; docs/logo.md.",
        run: Run::Op(printing::weave),
    },
    Node {
        name: "leg_rings",
        group: "Curves",
        inputs: &[
            req("count", "Count", "how many rings, from the centre out"),
            req(
                "width",
                "Length",
                "line width: ring i's radius is width / 2 + i × width",
            ),
            all(
                "legs",
                "List<Angle>",
                "the legs' directions, e.g. [180, 60, -60]",
            ),
            opt(
                "leg_rings",
                "Count",
                0.0,
                "how many outer rings run out into each leg (0: a plain disc)",
            ),
            opt(
                "tip",
                "Length",
                0.0,
                "how far the tips' round caps are centred from the middle",
            ),
            opt(
                "fillet",
                "Length",
                0.0,
                "fillet where the outermost ring leaves the circle (each ring inward adds a width)",
            ),
            opt("seam", "Text", 0.0, "\"staircase\" (default) or \"zipper\""),
            opt(
                "spread",
                "Number",
                0.0,
                "how much of the spread to apply, 0..1 (0: none)",
            ),
            opt(
                "spread_gap",
                "Number",
                0.0,
                "extra gap between a leg's hairpins where it bends, in line widths",
            ),
            opt(
                "spread_at",
                "Length",
                0.0,
                "where it bends: this far outside the seat's rim, on each leg",
            ),
            opt(
                "spread_r1",
                "Length",
                0.0,
                "full spread within this distance of where it bends",
            ),
            opt("spread_r2", "Length", 0.0, "none beyond this distance"),
            opt(
                "drop",
                "Number",
                0.0,
                "overhang drop 0..1: pulls the spread back along the slope",
            ),
            opt(
                "tolerance",
                "Length",
                0.05,
                "largest gap between a chord and the true curve",
            ),
            opt(
                "outline",
                "Bool",
                0.0,
                "true: the outermost ring as one closed outline (for a brim)",
            ),
        ],
        output: "List<Curve>",
        doc: "Rings one line apart from the centre out, the outer ones running out along straight legs and back (hairpins, filleted where they leave the circle, a round cap at the tip), linked by a staircase or zipper seam: EasyGCode's bend stool seat, point for point. Each ring starts where the one before it stopped. `spread` widens the gaps between a leg's hairpins near where it bends down; each point's z is how far it was spread (0 elsewhere), to sink it with a field: `move(rings, z: -0.5 * z)`. Use `outline: true` for the closed outline to brim or fit the bed by.",
        run: Run::Op(printing::leg_rings),
    },
    // ------------------------------------------------------------------ transforms
    Node {
        name: "scale",
        group: "Transforms",
        inputs: &[
            req("geometry", GEOMETRY, "what to scale"),
            opt("factor", NUM, 1.0, "uniform scale"),
            opt("x", NUM, 1.0, "extra scale in X"),
            opt("y", NUM, 1.0, "extra scale in Y"),
            opt("z", NUM, 1.0, "extra scale in Z"),
            opt_pt("center", "Point", [0.0, 0.0, 0.0], ""),
        ],
        output: GEOMETRY,
        doc: "Scales about `center`. `scale(c, 2)` doubles everything; `scale(c, y: 0.5)` squashes Y only. A field scales each point by its own value: `scale(wall, 1 + 0.002 * z)` flares a wall upward. (Grasshopper: Scale, Scale NU)",
        run: Run::Op(toolbox::scale),
    },
    Node {
        name: "rotate",
        group: "Transforms",
        inputs: &[
            req("geometry", GEOMETRY, "what to rotate"),
            req(
                "angle",
                "Angle | Field",
                "degrees, counter-clockwise looking against the axis",
            ),
            opt_pt(
                "axis",
                "Vector",
                [0.0, 0.0, 1.0],
                "the direction to turn about",
            ),
            opt_pt("center", "Point", [0.0, 0.0, 0.0], "a point on the axis"),
        ],
        output: GEOMETRY,
        doc: "Rotates about an axis through `center` (the vertical one through the origin by default). `rotate(c, 30, axis: [0, 1, 0])` tilts about Y. A field turns each point by its own angle: `rotate(wall, z * 0.5)` twists 0.5° per mm of height. (Grasshopper: Rotate 3D)",
        run: Run::Op(toolbox::rotate),
    },
    Node {
        name: "move",
        group: "Transforms",
        inputs: &[
            req("geometry", GEOMETRY, "what to move"),
            opt("x", "Length | Field", 0.0, ""),
            opt("y", "Length | Field", 0.0, ""),
            opt("z", "Length | Field", 0.0, ""),
        ],
        output: GEOMETRY,
        doc: "Moves by x, y and z. `move(c, z: 10)` lifts by 10 mm. A field moves each point by its own value: `move(c, z: 0.3 * x)` tilts a flat curve into a slope, as if projected onto a tilted plane. (Grasshopper: Move)",
        run: Run::Op(toolbox::translate),
    },
    Node {
        name: "place",
        group: "Transforms",
        inputs: &[
            req("geometry", GEOMETRY, "a part's toolpath or shape"),
            opt("z", "Length", 0.0, "how far up it goes"),
            opt(
                "flip",
                "Bool",
                0.0,
                "turned over first (upside down, about the X axis)",
            ),
            opt("x", "Length", 0.0, ""),
            opt("y", "Length", 0.0, ""),
            opt(
                "tilt",
                "Angle",
                0.0,
                "leaned about the X axis, before it's turned and moved: 90 stands it up",
            ),
            opt(
                "turn",
                "Angle",
                0.0,
                "turned about the vertical through the origin, before it's moved by x and y",
            ),
        ],
        output: GEOMETRY,
        doc: "Puts a part where it goes in an assembly: turned over (`flip`) and lifted by `z` (or leaned, turned and moved: several folded pieces of one thing). A toolpath is only shown there, and still prints as it is, on the bed; a shape is moved there. The engine warns when placed parts' beads run into each other.",
        run: Run::Op(place),
    },
    Node {
        name: "mirror",
        group: "Transforms",
        inputs: &[
            req("geometry", GEOMETRY, ""),
            req("plane", "Plane", "the mirror"),
        ],
        output: GEOMETRY,
        doc: "Mirrors through a plane; `mirror(c, plane(normal: [1, 0, 0]))` flips X. (Grasshopper: Mirror)",
        run: Run::Op(toolbox::mirror),
    },
    Node {
        name: "project_along",
        group: "Transforms",
        inputs: &[
            req("geometry", GEOMETRY, ""),
            req("plane", "Plane", "where the points land"),
            opt_pt(
                "direction",
                "Vector",
                [0.0, 0.0, 1.0],
                "the direction they travel (straight up and down by default)",
            ),
        ],
        output: GEOMETRY,
        doc: "Moves every point along `direction` until it lies in the plane: a circle projected onto a tilted plane is the top edge of a cylinder cut at that angle. (Grasshopper: Project Along)",
        run: Run::Op(toolbox::project_along),
    },
    Node {
        name: "center",
        group: "Transforms",
        inputs: &[all(
            "geometry",
            "Geometry | List",
            "one thing, or a list moved together",
        )],
        output: GEOMETRY,
        doc: "Moved in X and Y so the bounding box of all of it is centred on the origin, which prints at the bed's centre: `center(rotate(c, 45))` is EasyGCode's \"rotate onto the diagonal and recentre\". A list is moved together, by one offset. (Grasshopper: Move to bounding box centre)",
        run: Run::Op(curve_tools::center),
    },
    // ------------------------------------------------------------------ surfaces
    Node {
        name: "loft",
        group: "Surfaces",
        inputs: &[all(
            "sections",
            "List<Curve>",
            "two or more curves, bottom to top",
        )],
        output: "Surface",
        doc: "A smooth surface through the section curves, in order. Each section's first point is its seam.",
        run: Run::Op(loft),
    },
    Node {
        name: "cap",
        group: "Surfaces",
        inputs: &[req("surface", "Surface", "a loft of closed sections")],
        output: "Solid",
        doc: "Closes both ends of a lofted tube with flat caps, making a solid. (Grasshopper: Cap Holes)",
        run: Run::Op(cap),
    },
    Node {
        name: "extrude",
        group: "Surfaces",
        inputs: &[
            req("curve", "Curve", ""),
            req("height", "Length", "up along Z"),
        ],
        output: "Surface",
        doc: "The curve swept straight up. (Grasshopper: Extrude)",
        run: Run::Op(toolbox::extrude),
    },
    Node {
        name: "revolve",
        group: "Surfaces",
        inputs: &[req(
            "profile",
            "Curve",
            "drawn in the XZ plane: x is the distance from the Z axis, z the height",
        )],
        output: "Surface",
        doc: "A surface of revolution about the Z axis, built from horizontal circles, so it caps and prints in vase mode like a loft. (Grasshopper: Revolution)",
        run: Run::Op(toolbox::revolve),
    },
    Node {
        name: "thicken",
        group: "Surfaces",
        inputs: &[
            req(
                "surface",
                "Surface",
                "a wall all the way round (closed sections), from loft or revolve",
            ),
            req(
                "thickness",
                "Length",
                "the wall's thickness, centred on the surface: the line width for a printed wall",
            ),
        ],
        output: "Solid",
        doc: "The wall made solid: offset half the thickness to each side, normal to the surface, and closed across both ends, as the bead lies on a vase-mode path. A surface of revolution stays exact (its profile is offset, and a STEP file gets true round faces); a loft is offset point by point. For exports (`export solid as \"part.step\"`), not for slicing. A bend tighter than half the thickness is refused. (Grasshopper: Offset Surface, solid)",
        run: Run::Op(toolbox::thicken),
    },
    Node {
        name: "contour",
        group: "Surfaces",
        inputs: &[
            req("surface", "Surface", "sections stacked upward"),
            req(
                "layer",
                "Length | Field",
                "layer height; a field (of height, read on the seam) changes it from layer to layer",
            ),
            opt(
                "pace",
                "Number",
                0.0,
                "0..5: closer layers where the wall leans (1: each step is layer × cos(lean), EasyGCode's overhang-paced vessel; more, closer still, never under 5 % of the layer)",
            ),
            opt(
                "steep",
                "Number",
                0.0,
                "shape the pace by the lean: × (lean / pivot)^steep, less on shallow overhangs and more on steep ones (0: the same at every lean)",
            ),
            opt(
                "pivot",
                "Angle",
                45.0,
                "with `steep`: the lean (degrees from vertical) where the pace is as set",
            ),
            opt(
                "across",
                "Bool",
                0.0,
                "pace each point by its own lean, not the whole layer by the seam's: layers closer only where that part of the wall leans, straight parts the full layer (not flat)",
            ),
            opt(
                "flat_top",
                "Bool",
                0.0,
                "with `across`: end flat on the top section, every line taking as many layers as the one needing most (the others make it up where the wall leans); off, the lines that lean stop short of the top",
            ),
        ],
        output: "List<Curve>",
        doc: "Flat layer curves through the surface, `layer` apart from bottom to top (height snapped to whole layers), ready for `spiralize` or `toolpath`, or to bend with fields first. With `pace`, layers come closer where the wall leans out or in, so the beads stay one layer apart along the wall, and the steps are fitted to end exactly at the top. A `layer` field (e.g. of `z`) makes each layer as tall as the field halfway up it: thin layers at the bottom easing into thick ones. (Grasshopper: Contour)",
        run: Run::Op(toolbox::contour),
    },
    // ------------------------------------------------------------------ toolpaths
    Node {
        name: "toolpath",
        group: "Toolpaths",
        inputs: &[
            all("curves", "List<Curve>", "printed in order"),
            req("width", "Length", "line width"),
            req("layer", "Length", "layer height"),
            opt("speed", "Speed", 40.0, "print speed in mm/s"),
            opt(
                "flow",
                "Number",
                0.0,
                "volumetric flow in mm³/s; when set, it sets the speed (flow ÷ bead area)",
            ),
            opt(
                "layers",
                "Count",
                0.0,
                "how many layers it prints, for the count shown (0: one per curve)",
            ),
            opt(
                "layered",
                "Bool",
                0.0,
                "curves given layer by layer: one that starts exactly where the last ended carries straight on (no travel), and one that starts at least half a layer above where the current layer started begins the next (layers counted from it, the part fan on after the first): `weave`'s passes",
            ),
        ],
        output: "Toolpath",
        doc: "Prints curves exactly as drawn, in order, with a travel move to the start of each. A curve drawn at z = 0 prints on the bed (the nozzle one layer up). Its layers are counted one per curve; a hand-built spiral (one long curve climbing many layers) says how many with `layers:`. A curve that carries its own bead (`thread_shade`'s line: a thin wall and a thick thread) prints each move for its point's width and layer height; `width`/`layer` are where it has none.",
        run: Run::Op(toolpath),
    },
    Node {
        name: "vase_spiral",
        group: "Toolpaths",
        inputs: &[
            req(
                "wall",
                "Surface",
                "a loft of closed sections stacked upward",
            ),
            req("layer", "Length", "layer height: the rise per turn"),
            req("width", "Length", "line width"),
            opt("speed", "Speed", 40.0, "print speed in mm/s"),
            opt(
                "flow",
                "Number",
                0.0,
                "volumetric flow in mm³/s; when set, it sets the speed (flow ÷ bead area)",
            ),
            opt(
                "flat_top",
                "Bool",
                1.0,
                "true: a flat closing turn for a level rim; false: an open top",
            ),
            opt(
                "steady_start",
                "Bool",
                0.0,
                "true: the extruder runs at the set flow from the start; the first turn moves faster where its bead is thin (each move's speed ÷ its share of a full bead), never faster than the printer's travel speed. For pellet extruders, which can't follow a ramp quickly",
            ),
        ],
        output: "Toolpath",
        doc: "One continuous spiral up the wall (vase mode, as in EasyGCode): starts on the bed with extrusion ramping up (with `steady_start`, at a steady flow: faster where the bead is thin), snaps to whole layers, and ends with a flat turn that ramps extrusion down (or, with `flat_top: false`, stops at full flow as it reaches the top: EasyGCode's open top).",
        run: Run::Op(vase_spiral),
    },
    Node {
        name: "vase_revolve",
        group: "Toolpaths",
        inputs: &[
            req(
                "profile",
                "Curve",
                "radius (x) against height (z), drawn in the XZ plane from the bottom up",
            ),
            req(
                "layer",
                "Length | Field",
                "rise per turn; a field is read once per turn, at its middle",
            ),
            req(
                "width",
                "Length | Field",
                "line width; a field is read once per turn, at its middle",
            ),
            opt("speed", "Speed", 40.0, "print speed in mm/s"),
            opt(
                "flow",
                "Number | Field",
                0.0,
                "volumetric flow in mm³/s (sets the speed); a field is read once per turn",
            ),
            opt(
                "bead_layer",
                "Length | Field",
                0.0,
                "extrude every turn for this layer height instead of its rise (0: its rise); a field is read once per turn, at its middle",
            ),
            opt(
                "tolerance",
                "Length",
                0.05,
                "how far a chord may stray from the true circle (at least 24 points per turn)",
            ),
            opt(
                "seam",
                "Angle",
                90.0,
                "where each turn starts, degrees from +X (90: the back)",
            ),
            opt(
                "flat_top",
                "Bool",
                1.0,
                "true: a flat closing turn for a level rim; false: an open top",
            ),
            opt(
                "steady_start",
                "Bool",
                0.0,
                "true: the extruder runs at the set flow from the start; the first turn moves faster where its bead is thin (each move's speed ÷ its share of a full bead), never faster than the printer's travel speed. For pellet extruders, which can't follow a ramp quickly",
            ),
            opt(
                "surface",
                "Bool",
                0.0,
                "true: slice along the surface: each turn steps its `layer` along the profile's own length (rising cos of the lean, moving out sin of it), the fields read z as the distance along the profile, and the profile may run flat; false: each turn rises its `layer` in height",
            ),
            opt(
                "ramp",
                "Bool",
                1.0,
                "true: the first turn ramps extrusion up at one radius (EasyGCode's); false: it follows the profile at full extrusion from its first point, carrying on from a printed bottom",
            ),
        ],
        output: "Toolpath",
        doc: "Vase mode around the Z axis following a profile, turn by turn: EasyGCode's lampshade. With `surface: true` the turns step along the wall instead of up it (slicing along the surface), so a shade that opens out flat prints as rings side by side, arc-overhang style. Each turn has as many points as its size needs and reads the radius from the profile at each point; the rise, width and flow can change from turn to turn (fields of height, e.g. from `graph`), which is how overhang compensation and flow ramps work. The first turn ramps extrusion up on the bed (with `steady_start`, at a steady flow: faster where the bead is thin), a flat closing turn ramps it down (or, with `flat_top: false`, the spiral stops at full flow as it reaches the top, its last turn at the same pitch as the rest and part way round: an open rim).",
        run: Run::Op(vase_revolve),
    },
    Node {
        name: "vase_turns",
        group: "Toolpaths",
        inputs: &[
            all(
                "turns",
                "List<Curve>",
                "one closed curve per turn, from the bed up (drawn flat); the last repeats",
            ),
            req("layer", "Length", "how far each turn climbs"),
            req(
                "height",
                "Length",
                "where the spiral stops (part way round if not whole layers)",
            ),
            req("width", "Length", "line width"),
            opt("speed", "Speed", 40.0, "print speed in mm/s"),
            opt(
                "flow",
                "Number",
                0.0,
                "volumetric flow in mm³/s; when set, it sets each move's speed (flow ÷ bead area)",
            ),
        ],
        output: "Toolpath",
        doc: "Vase mode where every turn has its own shape (EasyGCode's coat hanger): turn k follows the k-th curve as drawn, climbing one `layer` by how far along its own length it has come, so a turn that changes shape sharply (a detour through the inside) prints exactly as drawn instead of blending in over the turn before (as `spiralize` does). Starts on the bed with extrusion ramping up over the first turn (its long moves cut to a line width) and stops at `height`: an open top.",
        run: Run::Op(toolbox::vase_turns),
    },
    Node {
        name: "spiralize",
        group: "Toolpaths",
        inputs: &[
            all(
                "layers",
                "List<Curve>",
                "closed curves from the bottom (on the bed) up; flat or not",
            ),
            req("width", "Length", "line width"),
            opt("speed", "Speed", 40.0, "print speed in mm/s"),
            opt(
                "flow",
                "Number",
                0.0,
                "volumetric flow in mm³/s; when set, it sets each move's speed (flow ÷ bead area)",
            ),
            opt(
                "flat_top",
                "Bool",
                1.0,
                "true: a flat closing turn for a level rim; false: an open top",
            ),
            opt(
                "ramp",
                "Bool",
                1.0,
                "true: start on the bed, extrusion ramping up; false: carry on at full extrusion from something printed before (a flat bottom)",
            ),
            opt(
                "steady_start",
                "Bool",
                0.0,
                "true: the extruder runs at the set flow from the start; the first turn moves faster where its bead is thin (each move's speed ÷ its share of a full bead), never faster than the printer's travel speed. For pellet extruders, which can't follow a ramp quickly",
            ),
            opt(
                "seam_ramp",
                "Length",
                0.0,
                "mm over which each turn climbs to the next layer, from the seam, along an S-curve, running level the rest of the turn (0: climbing evenly the whole turn)",
            ),
        ],
        output: "Toolpath",
        doc: "Vase mode through any stack of layers, flat or tilted: `seam_ramp` (mm) climbs from layer to layer only over that stretch after the seam (an S-curve, its moves cut finely), each turn level after it, so a part that shouldn't spiral prints layer by layer with a short smooth step at the seam (move the seam with `seam`). Without it: one continuous spiral that blends each layer into the next, each move extruded for its own local layer height (thin where layers are close, thick where they're apart). Same start ramp (and `steady_start`) and closing turn as vase_spiral; flat, evenly spaced layers print exactly like it. `bead(path, layer: …)` extrudes it for one layer height throughout instead (EasyGCode's squeeze, where layers come closer on overhangs).",
        run: Run::Op(toolbox::spiralize),
    },
    Node {
        name: "helix",
        group: "Toolpaths",
        inputs: &[
            req(
                "circle",
                "Curve",
                "from `circle`: its centre and radius, where the helix starts and which way it turns",
            ),
            req("pitch", "Length", "rise per turn; also the layer height"),
            req("height", "Length", "where it ends; more than one pitch"),
            req("width", "Length", "line width"),
            opt("speed", "Speed", 40.0, "print speed in mm/s"),
            opt(
                "flow",
                "Number",
                0.0,
                "volumetric flow in mm³/s; when set, it sets the speed (flow ÷ bead area)",
            ),
            opt(
                "steady_start",
                "Bool",
                0.0,
                "true: the extruder runs at the set flow from the start; the first turn moves faster where its bead is thin (each move's speed ÷ its share of a full bead), never faster than the printer's travel speed. For pellet extruders, which can't follow a ramp quickly",
            ),
        ],
        output: "Toolpath",
        doc: "Vase mode around a circle, rising exactly `pitch` per turn to exactly `height` (any fraction of a turn included, nothing snapped): EasyGCode's thread connector. Starts on the circle's first point with extrusion ramping up over the first turn (with `steady_start`, at a steady flow), ends with a flat turn that ramps it down. One move per point of the circle: `circle(r, tolerance: 0.01)` keeps within 0.01 mm of the true circle. Counter-clockwise rising (a right-hand thread) for a circle as `circle` makes it.",
        run: Run::Op(helix),
    },
    Node {
        name: "stack",
        group: "Toolpaths",
        inputs: &[
            req("path", "Toolpath", "one layer (or more)"),
            req("count", "Count", "how many copies (0: none)"),
            opt(
                "lift",
                "Number",
                1.0,
                "layers above the new copy that the nozzle travels back to the start at; 0 goes straight over at the new layer's height",
            ),
            opt(
                "wipe",
                "Length",
                0.0,
                "instead: one straight move to this far above the new copy's start, then down onto it",
            ),
        ],
        output: "Toolpath",
        doc: "Prints the toolpath `count` times, each copy one layer higher. Between copies the nozzle travels back to the start clear of the print, like EasyGCode: lift 1 (its spiral disc), 0 (its spoon), or a wipe of two layers (its bend stool, which wipes clear without stopping to lift).",
        run: Run::Op(stack),
    },
    Node {
        name: "join",
        group: "Toolpaths",
        inputs: &[
            all("paths", "List<Toolpath>", "printed in order"),
            opt(
                "clear",
                "Length",
                0.0,
                "travel at least this high above the bed between parts (EasyGCode: twice the brim's layer height after a brim); 0 is one layer above the higher end",
            ),
            opt(
                "wipe",
                "Length",
                0.0,
                "instead: one straight move to this far above the next part's start, then down onto it",
            ),
            opt(
                "link",
                "Bool",
                0.0,
                "true: print the step to each next part (with its bead) instead of travelling, all one layer: rings stepping out",
            ),
        ],
        output: "Toolpath",
        doc: "Toolpaths printed one after another (a brim, then a wall), each with its own width, layer and speed. Between parts the nozzle goes up, over and down (or wipes across, with `wipe`); a part that starts where the last one ended carries straight on (no travel), and empty parts are skipped (their machine events still happen). One-layer parts at the start belong to the first layer, so the fan comes on after the brim *and* the first layer printed inside it. With `link: true` each step to the next part is printed with that part's bead and all count as one layer: a seat's rings stepping out, each at its own layer height.",
        run: Run::Op(join),
    },
    Node {
        name: "bead",
        group: "Toolpaths",
        inputs: &[
            req("path", "Toolpath", ""),
            opt(
                "width",
                "Length | Field",
                0.0,
                "line width to extrude for; 0 keeps it",
            ),
            opt(
                "layer",
                "Length | Field",
                0.0,
                "layer height to extrude for; 0 keeps it",
            ),
        ],
        output: "Toolpath",
        doc: "The same moves extruded for another bead (EasyGCode's bead overrides, like its spoon's stick): nothing moves, only the plastic each move gets, and at a set flow its speed. Join it to the rest to print part of a path thicker or thinner. Fields are read at the middle of every move, so the bead can blend from one size to another a little at each move: `bead(width: 3 + (2 - 3) * smoothstep(z / 8))` eases from 3 mm wide on the bed to 2 mm 8 mm up.",
        run: Run::Op(curve_tools::bead),
    },
    Node {
        name: "tilt",
        group: "Toolpaths",
        inputs: &[
            req("path", "Toolpath", ""),
            opt(
                "max",
                "Angle",
                45.0,
                "the most the nozzle leans from upright; 0: upright (nothing changes)",
            ),
            opt(
                "smooth",
                "Length",
                20.0,
                "the lean averaged over this much path, so the wrist turns gently",
            ),
            opt(
                "bed",
                "Length",
                0.0,
                "the most grows from 0 on the bed to `max` this high up (the tool's fans clear the bed)",
            ),
            opt(
                "bead",
                "Bool",
                1.0,
                "false: keep each move's bead (it's already the full layer, as `vase_revolve`'s `bead_layer`)",
            ),
        ],
        output: "Toolpath",
        doc: "For a robot arm: the nozzle held along the wall instead of upright, each bead laid on the one underneath. The direction at each point is up the wall (from the bead underneath), averaged over `smooth` mm of path, at most `max` from upright (less near the bed with `bed`). Nothing moves; each move's bead becomes its gap along the nozzle (layer height ÷ cos(lean) × cos(lean − tilt), at most the part's layer height), so a wall sliced with overhang compensation by layer height gets its full bead again. Put it last: steps after it that build a new toolpath drop the tilt. Only the robot's program uses it (G-code stays upright); the view's nozzle shows it.",
        run: Run::Op(printing::tilt),
    },
    Node {
        name: "adjust",
        group: "Toolpaths",
        inputs: &[
            req("path", "Toolpath", ""),
            opt(
                "speed",
                NUM,
                1.0,
                "speed factor (at a set flow, the flow scales with it)",
            ),
            opt("extrude", NUM, 1.0, "extrusion factor"),
        ],
        output: "Toolpath",
        doc: "Every printing move's speed and extrusion multiplied by the fields at its middle: a slower band (`speed: 1 - 0.5 * greater(z, 50)`), a flow that ramps up over a fillet, wider beads where a wall overhangs. Travels are left alone.",
        run: Run::Op(printing::adjust),
    },
    Node {
        name: "slow_overhangs",
        group: "Toolpaths",
        inputs: &[
            req("path", "Toolpath", ""),
            opt(
                "by",
                NUM,
                0.0,
                "0..1: how much of the squeeze the speed follows (1: a layer squeezed to 5 % runs at 5 % of the speed; 0.5: at 52.5 %)",
            ),
        ],
        output: "Toolpath",
        doc: "Slower on squeezed overhangs: each printing move's speed × (1 − by · (1 − rise / layer)), the rise being the real gap under the nozzle (as the deposit view simulates it) and the layer the move's bead height. Follows any layer-height compensation (`contour(pace: …)`, a squeeze in `vase_revolve`, `thread_shade`); full layers keep their speed. At a set flow the flow drops with it, so the bead stays the same. Travels and a vase's closing turn are left alone.",
        run: Run::Op(printing::slow_overhangs),
    },
    Node {
        name: "min_layer_time",
        group: "Toolpaths",
        inputs: &[
            req("path", "Toolpath", ""),
            opt(
                "seconds",
                NUM,
                0.0,
                "each layer gets at least this long to cool (0: off)",
            ),
            opt(
                "ease",
                NUM,
                0.0,
                "seconds: layers shorter than this are slowed a little already, so it eases in (at most `seconds`: a hard minimum)",
            ),
            opt(
                "slowest",
                NUM,
                0.5,
                "never slower than this share of the speed (0 to 1)",
            ),
        ],
        output: "Toolpath",
        doc: "Slower where layers are quick, so each gets `seconds` to cool before the next goes on top: a vase's throat, a narrow top. For every printing move it finds how long ago the plastic right under it was laid (no layer counting: spirals, layered parts and weaves alike), and slows it to take the wanted time, eased in from `ease` seconds and smoothed along the path. At a set flow the flow drops with it, so the bead stays the same. The printers' Min layer time does this for every print (don't do both).",
        run: Run::Op(printing::min_layer_time),
    },
    Node {
        name: "lift",
        group: "Toolpaths",
        inputs: &[
            req("path", "Toolpath", ""),
            opt(
                "z",
                NUM,
                0.0,
                "mm up (0 to 500); a field is read at each point",
            ),
        ],
        output: "Toolpath",
        doc: "Every point raised by `z` (a field is read at each point, where it was), each move's extrusion left as it was: the same bead laid from higher up, squeezed less onto the layer below, so it bonds more weakly. A lift that is the same for a band only loosens the band's first layer (each layer above sits as far from the last as ever); one that grows by the same amount every layer loosens every layer of it, the layers above carrying on at the raised height: `lift(path, z: 0.6 * clamp((z - 200) / layer, 0, 200 / layer))`, every layer from 200 to 400 mm 0.6 mm further from the one below (the coil lamp's released layers).",
        run: Run::Op(printing::lift),
    },
    Node {
        name: "nudge",
        group: "Toolpaths",
        inputs: &[
            req("path", "Toolpath", ""),
            opt(
                "x",
                NUM,
                0.0,
                "mm along X (-100 to 100); a field is read at each point",
            ),
            opt(
                "y",
                NUM,
                0.0,
                "mm along Y (-100 to 100); a field is read at each point",
            ),
        ],
        output: "Toolpath",
        doc: "Every point moved sideways by `x` and `y` (fields are read at each point, where it was), its height and the plastic per mm as they were: a line swung in or out at one place of one turn, where a spiral through curves can only change from turn to turn (the coil lamp's bumps: in toward the axis, with `adjust` making the bead wider there). Keep it under about half a line, or the bead loses the layer below.",
        run: Run::Op(printing::nudge),
    },
    Node {
        name: "accelerate",
        group: "Toolpaths",
        inputs: &[
            req("path", "Toolpath", ""),
            req("acceleration", "Number", "mm/s²"),
            opt(
                "decelerate",
                "Number",
                0.0,
                "mm/s² to slow down into slower moves (true: the same as speeding up; 0 or false: at once)",
            ),
        ],
        output: "Toolpath",
        doc: "Speed that only rises as fast as `acceleration` allows: wherever a move is faster than the one before, the stretch after it is cut into 8 pieces that speed up step by step (EasyGCode's acceleration ramps after its spikes and bridges). `decelerate` (mm/s², or `true` for the same rate) also eases down into every slower move (then `acceleration` may be 0: up at once), and where two slow parts are too close for the full speed it only gets as fast as it can between them: 8 steps on each move between the slowest it's allowed and its own speed, each piece at the step at or just above what's allowed.",
        run: Run::Op(printing::accelerate),
    },
    Node {
        name: "beads",
        group: "Toolpaths",
        inputs: &[req("path", "Toolpath", "")],
        output: "List<Surface>",
        doc: "The printed beads as solids, to export (`export beads(path) as \"part.stl\"`): each unbroken run of printing moves one tube with flat ends, its cross-section the bead's (width × layer height, rounded at the sides, its top at the nozzle), mitred at corners. A placed toolpath (`place`) gives its beads where it's shown, in the assembly.",
        run: Run::Op(printing::beads),
    },
    Node {
        name: "slow_bends",
        group: "Toolpaths",
        inputs: &[
            req("path", "Toolpath", ""),
            req(
                "speed",
                "Number",
                "the most speed where it bends, as a factor of the part's (at a set flow, the flow scales with it); slower moves keep theirs",
            ),
            req("radius", "Length", "bends tighter than this radius count"),
        ],
        output: "Toolpath",
        doc: "Slower where the path bends: every printing move whose bend at either end (in plan: the turn over the moves' mean length) is tighter than `radius` goes no faster than `speed` times its part's speed (a move already slower, a bridge, keeps its own). Rounded corners, curves and detours go slower wherever they are; straight stretches, and a long straight move meeting a curve at a slight angle, keep their speed. Put it before steps that add their own slow moves (`spikes`), and before `accelerate` to ease in and out.",
        run: Run::Op(printing::slow_bends),
    },
    Node {
        name: "skip",
        group: "Toolpaths",
        inputs: &[
            req("path", "Toolpath", ""),
            req(
                "where",
                NUM,
                "a field: 1 (more than 0.5) where the path doesn't print, 0 where it does",
            ),
            opt(
                "step",
                "Length",
                0.5,
                "how often each move is read to find the edges, in mm",
            ),
        ],
        output: "Toolpath",
        doc: "Gaps in a toolpath, a negative Boolean: where `where` is more than 0.5 (holes through a wall, `less((x - 20)^2 + (z - 30)^2, 4^2)`) the line doesn't print but travels straight on at the printer's travel speed, cut exactly where it crosses in and out, so the gap is clean and the line starts printing again right at its edge.",
        run: Run::Op(printing::skip),
    },
    Node {
        name: "fan",
        group: "Toolpaths",
        inputs: &[
            req("path", "Toolpath", ""),
            req("level", NUM, "0–100 %; a field sets it zone by zone"),
        ],
        output: "Toolpath",
        doc: "Part fan levels along the toolpath, read at each move: the fan changes wherever the level does (EasyGCode's fan on the bumps only). Replaces the automatic \"fan on after the first layer\"; like it, only written with the printer's start and end blocks.",
        run: Run::Op(printing::fan),
    },
    Node {
        name: "dwell",
        group: "Toolpaths",
        inputs: &[
            req("path", "Toolpath", ""),
            all(
                "at",
                "List<Point>",
                "the printing move ending nearest each point gets a pause",
            ),
            req("seconds", "Number", "0..600"),
        ],
        output: "Toolpath",
        doc: "A pause with the nozzle in place (`G4`) after the move nearest each point, as EasyGCode pauses at a spike's tip to let it set.",
        run: Run::Op(printing::dwell),
    },
    Node {
        name: "temperature",
        group: "Toolpaths",
        inputs: &[
            req("path", "Toolpath", ""),
            opt(
                "nozzle",
                NUM,
                0.0,
                "°C: a filament printer's nozzle, and any pellet zone not given; 0 is the printer's own",
            ),
            opt(
                "up",
                NUM,
                0.0,
                "°C: the pellet printer's upper zone; 0 is `nozzle` or the printer's own",
            ),
            opt("mid", NUM, 0.0, "°C: its middle zone"),
            opt(
                "down",
                NUM,
                0.0,
                "°C: its lower zone, at the nozzle (a filament printer uses it when `nozzle` is 0)",
            ),
            opt(
                "at_end",
                "Bool",
                0.0,
                "after the toolpath's last move, instead of before its first printing move",
            ),
        ],
        output: "Toolpath",
        doc: "New heater temperatures, set right before the toolpath prints (after the travel to its start) or right after it; printing carries on while they change. With nothing given it goes back to the printer's own (the Print tab's). Written as the printer's own commands: the pellet printer's three zone macros, the filament printer's `M104`. EasyGCode's foaming heats this way after the first layer.",
        run: Run::Op(printing::temperature),
    },
    Node {
        name: "wait_temperature",
        group: "Toolpaths",
        inputs: &[
            req("path", "Toolpath", ""),
            opt("nozzle", NUM, 0.0, "°C to wait for; 0 is the printer's own"),
            opt("up", NUM, 0.0, "°C: the pellet printer's upper zone"),
            opt("mid", NUM, 0.0, "°C: its middle zone"),
            opt("down", NUM, 0.0, "°C: its lower zone, at the nozzle"),
            opt(
                "cool",
                "Bool",
                0.0,
                "wait until cool enough instead of hot enough (pellet printer only)",
            ),
            opt(
                "at_end",
                "Bool",
                0.0,
                "after the toolpath's last move, instead of before its first printing move",
            ),
        ],
        output: "Toolpath",
        doc: "Waits, with the nozzle in place, until the heaters reach the temperatures: hot enough (the zone at the nozzle within 2 °C below; `M109` on a filament printer) or, with `cool`, cool enough (every zone within 2 °C above). Tolerant, as EasyGCode waits, because the zones settle near their target, never exactly on it. Put it on a primer line, so what oozes while waiting goes there.",
        run: Run::Op(printing::wait_temperature),
    },
    Node {
        name: "brim",
        group: "Toolpaths",
        inputs: &[
            req("path", "Toolpath", ""),
            opt("lines", NUM, 4.0, "rings round the first turn (0: no brim)"),
            opt(
                "width",
                "Length",
                0.0,
                "each ring's line width (0: the path's)",
            ),
            opt(
                "layer",
                "Length",
                0.0,
                "the rings' layer height (0: the path's first bead's)",
            ),
            opt("flow", NUM, 0.0, "mm³/s (0: the path's)"),
            opt(
                "extrusion",
                NUM,
                1.0,
                "the rings' plastic, 1 as planned (a % setting: 110 % is 1.1)",
            ),
            opt(
                "clear",
                "Length",
                0.0,
                "travel at least this high between the brim and the path (0: twice the brim's layer)",
            ),
        ],
        output: "Toolpath",
        doc: "A brim for any print: rings round the toolpath's first turn (its outline on the bed, however it goes round), outermost first, the innermost touching the first bead, each starting beside the path's start, printed first as a print aid (`aid`) and joined to the path (`join`). For a pellet extruder it's also the start: the plastic gets going on the brim, not on the wall. `path |> brim(lines: 6, layer: 1.5, extrusion: 110 %)` (EasyGCode's coat hanger brim, without the recipe).",
        run: Run::Op(printing::brim),
    },
    Node {
        name: "aid",
        group: "Toolpaths",
        inputs: &[req("path", "Toolpath", "")],
        output: "Toolpath",
        doc: "Marks a toolpath as a print aid, there only to print safely (a brim, a skirt): it prints and shows as before, but it isn't part of the object, so the Plan leaves it out and the check for parts running into each other ignores it. `join([aid(brim), shade])`.",
        run: Run::Op(printing::aid),
    },
    Node {
        name: "speed_override",
        group: "Toolpaths",
        inputs: &[
            req("path", "Toolpath", ""),
            req("percent", NUM, "1..1000; 100 is as written"),
            opt(
                "at_end",
                "Bool",
                0.0,
                "after the toolpath's last move, instead of before its first printing move",
            ),
        ],
        output: "Toolpath",
        doc: "The printer's speed override (`M220`, whole percent): every move from here on runs this much faster or slower, until the next override. With `extrusion_override` at 100 × 100 ÷ that percent, the material flow stays the same: EasyGCode's foaming prints foamed layers at 38 % extrusion and 263 % speed.",
        run: Run::Op(printing::speed_override),
    },
    Node {
        name: "extrusion_override",
        group: "Toolpaths",
        inputs: &[
            req("path", "Toolpath", ""),
            req("percent", NUM, "1..1000; 100 is as written"),
            opt(
                "at_end",
                "Bool",
                0.0,
                "after the toolpath's last move, instead of before its first printing move",
            ),
        ],
        output: "Toolpath",
        doc: "The printer's extrusion override (`M221`, whole percent): every move from here on extrudes this share of what it's written with, until the next override. Foaming material expands, so it needs less.",
        run: Run::Op(printing::extrusion_override),
    },
    Node {
        name: "spokes",
        group: "Toolpaths",
        inputs: &[
            req(
                "path",
                "Toolpath",
                "a path round the Z axis: a vase's bottom and wall",
            ),
            req(
                "height",
                "Length",
                "where the spokes go in: the first where the path first reaches this height (the nozzle's), the rest spread over the turn after; their legs lie flat at it",
            ),
            opt("count", "Number", 4.0, "how many (4: a cross)"),
            req(
                "width",
                "Length",
                "line width: the legs run half of it either side of the spoke",
            ),
            opt(
                "inner",
                "Length",
                0.0,
                "how far from the axis each spoke turns round (its half circle's middle; 0: 1.25 line widths)",
            ),
            opt(
                "angle",
                "Number",
                1000.0,
                "where round the first spoke goes, in degrees from +X (the next place the path passes it; spokes at several heights with one angle stack); past ±360: where it reaches the height",
            ),
            opt(
                "layers",
                "Number",
                1.0,
                "how many sets, on top of each other (0: none)",
            ),
            opt("layer", "Length", 0.0, "how far apart the sets are, up"),
        ],
        output: "Toolpath",
        doc: "Spokes into a path round the Z axis: at each, the line leaves the wall, runs in to the middle half a line to one side, turns round a half circle near the axis and runs back out half a line to the other side, into the wall again. The legs lie flat at `height`, each move with the bead of the wall move it starts from; the bit of wall between the legs is left out (they close it). Put one layer above a flat bottom, they cross its spiral and tie it to the wall: `spokes(join([bottom, wall]), height: 2 * layer, count: 4, width: line)` makes a cross.",
        run: Run::Op(printing::spokes),
    },
    Node {
        name: "spiral_tie",
        group: "Toolpaths",
        inputs: &[
            req(
                "path",
                "Toolpath",
                "a path round the Z axis: a vase's bottom and wall",
            ),
            req(
                "height",
                "Length",
                "where it goes in: where the path first reaches this height (the nozzle's); it lies flat at it",
            ),
            req(
                "width",
                "Length",
                "line width: the arms are two of it apart",
            ),
            opt(
                "count",
                "Number",
                1.0,
                "how many, on top of each other (0: none)",
            ),
            opt("layer", "Length", 0.0, "how far apart they are, up"),
        ],
        output: "Toolpath",
        doc: "A second bottom tied to the wall, in one line: where the path first reaches the height, it spirals in to the middle two lines apart (the other way round from a bottom spiralling out), turns round and spirals back out in the gap, into the wall where it went in. More of them (`count`) go a `layer` up each, on the one below.",
        run: Run::Op(printing::spiral_tie),
    },
    Node {
        name: "spikes",
        group: "Toolpaths",
        inputs: &[
            req("path", "Toolpath", "usually a vase spiral"),
            all(
                "at",
                "List<Point>",
                "where the spikes go (the nearest place on the path)",
            ),
            req("width", "Length", "between the way out and the way back"),
            req(
                "length",
                "Length",
                "how far a spike sticks out; negative goes in",
            ),
            opt("angle", "Angle", 0.0, "tilts the spike up (degrees)"),
            opt("out_speed", "Number", 1.0, "speed factor on the way out"),
            opt("tip_speed", "Number", 1.0, "speed factor across the tip"),
            opt("in_speed", "Number", 1.0, "speed factor on the way back"),
            opt("dwell", "Number", 0.0, "pause at the tip, seconds"),
            opt(
                "bead_width",
                "Length",
                0.0,
                "line width the spike is extruded for (0: the path's); the moves stay put",
            ),
            opt(
                "bead_layer",
                "Length",
                0.0,
                "layer height the spike is extruded for (0: the path's)",
            ),
            opt(
                "close",
                "Number",
                0.0,
                "where the way back ends: 0 a width on, 1 (or true) where the spike left the wall, between for part of the way; the wall carries on from there",
            ),
            opt(
                "base_fillet",
                "Length",
                0.0,
                "fillet radius where the spike leaves the wall and comes back into it (0: sharp), at the wall's speed",
            ),
            opt(
                "tip_fillet",
                "Length",
                0.0,
                "fillet radius at the tip's corners (0: sharp; half the width: a round tip), at the tip's speed",
            ),
        ],
        output: "Toolpath",
        doc: "Spikes pulled out of the toolpath (EasyGCode's staples): at each place the path leaves the wall, runs out `length`, across the tip, pauses, and comes back `width` further on. Out is the right of travel: outward on a counter-clockwise wall. `bead_width`/`bead_layer` extrude the spike's three moves for another bead (more or less plastic on the same moves; at a set flow, their speed follows). `close` moves where the way back ends: 0 a width on (EasyGCode's), 1 (or `true`) the very point where the spike left the wall (its end pressed onto its start), 0.5 half way; the wall carries on from there over the stretch it skipped. `base_fillet` and `tip_fillet` round its corners (arcs, a point every 15°, smaller where there's no room): leaving and rejoining the wall at the wall's speed, the tip's two at the tip's speed; `tip_fillet` half the width makes a round tip. `scatter` makes good places.",
        run: Run::Op(printing::spikes),
    },
    Node {
        name: "wave",
        group: "Toolpaths",
        inputs: &[
            req("geometry", GEOMETRY, "a toolpath, curve or surface"),
            req(
                "amplitude",
                "Length | Field",
                "how far the wave pushes in and out; a field makes it vary",
            ),
            req(
                "count",
                "Number",
                "waves per turn (toolpath, spiral) or per loop (curve)",
            ),
            opt("phase", "Number", 0.0, "shift, in waves"),
            opt(
                "bump",
                "Number",
                0.0,
                "0: the sine, in and out; more: every half-wave a bump pushing only out, sin^bump along it",
            ),
            opt(
                "gap",
                "Number | Field",
                0.0,
                "with bump: a share of each half-wave (0 to 0.9) left flat round its ends",
            ),
        ],
        output: GEOMETRY,
        doc: "Pushes points in and out sideways in a sine wave. On a toolpath, whole counts stack into straight ribs, a fraction makes each layer shift (0.5 alternates, for a weave). With `bump`, every half-wave pushes only out, a bump sin^bump along it with `gap` of it flat round its ends: scallops held on the line between them; a fractional count shifts them every turn, so they cross.",
        run: Run::Op(wave),
    },
];

/// Looks a node up by name.
pub fn find(name: &str) -> Option<&'static Node> {
    NODES.iter().find(|n| n.name == name)
}

/// `name(input: Kind, …) -> Output`, for messages and the catalog.
pub fn signature(node: &Node) -> String {
    let inputs: Vec<String> = node
        .inputs
        .iter()
        .map(|i| match (i.default, i.point) {
            (_, Some(p)) => format!(
                "{}: {} = [{}, {}, {}]",
                i.name,
                i.kind,
                easycad_lang::format_number(p[0]),
                easycad_lang::format_number(p[1]),
                easycad_lang::format_number(p[2])
            ),
            (Some(d), None) if i.kind == "Bool" => {
                format!("{}: {} = {}", i.name, i.kind, d != 0.0)
            }
            (Some(d), None) => format!(
                "{}: {} = {}",
                i.name,
                i.kind,
                easycad_lang::format_number(d)
            ),
            (None, None) => format!("{}: {}", i.name, i.kind),
        })
        .collect();
    format!("{}({}) -> {}", node.name, inputs.join(", "), node.output)
}

/// The node catalog as plain text: one signature, description and input notes per node.
pub fn catalog() -> String {
    let mut out = String::new();
    let mut group = "";
    for node in NODES {
        if node.group != group {
            group = node.group;
            out.push_str(&format!("\n## {group}\n\n"));
        }
        out.push_str(&signature(node));
        out.push('\n');
        out.push_str(&format!("    {}\n", node.doc));
        let notes: Vec<String> = node
            .inputs
            .iter()
            .filter(|i| !i.doc.is_empty())
            .map(|i| format!("{}: {}", i.name, i.doc))
            .collect();
        if !notes.is_empty() {
            out.push_str(&format!("    ({})\n", notes.join("; ")));
        }
    }
    out.trim_start().to_string()
}

// ---------------------------------------------------------------------------------------------
// Calling a node: list replication and typed access to the inputs
// ---------------------------------------------------------------------------------------------

/// Runs `node` on `args` (one per input), replicating over lists.
pub fn call(ctx: &mut Ctx, node: &'static Node, args: Vec<Value>) -> Result<Value, String> {
    let replicable = |i: usize, v: &Value| -> bool {
        match (node.inputs.get(i).map(|x| x.access), v) {
            (Some(Access::Item), Value::List(_)) => true,
            // `[0, 0, 1]` is one point; a list of points (or of such lists) runs once per point.
            (Some(Access::Point), Value::List(l)) => as_point(l).is_none(),
            // A list of lists runs a list input once per inner list, except that a list of
            // `[x, y, z]` lists is one list of points for an input that takes points.
            (Some(Access::List), Value::List(l)) => {
                let points = node
                    .inputs
                    .get(i)
                    .is_some_and(|x| x.kind.starts_with("List<Point"))
                    && l.items
                        .iter()
                        .all(|x| matches!(x, Value::List(p) if as_point(p).is_some()));
                !points
                    && !l.items.is_empty()
                    && l.items.iter().all(|x| matches!(x, Value::List(_)))
            }
            _ => false,
        }
    };
    replicate(ctx, &args, &replicable, &mut |ctx, values| {
        let out = match node.run {
            Run::Op(f) => f(ctx, &Args { node, values })?,
            Run::Math(f) => math(node, f, values)?,
        };
        if !out.is_finite() {
            return Err("the result has invalid coordinates (infinite or not a number); check the values going in".into());
        }
        Ok(out)
    })
}

/// A math node on numbers, or on fields point by point.
fn math(node: &Node, f: MathFn, values: &[Value]) -> Result<Value, String> {
    let mut numbers = Vec::with_capacity(values.len());
    let mut fields = Vec::with_capacity(values.len());
    for (i, v) in values.iter().enumerate() {
        match v {
            Value::Number(n) => {
                numbers.push(*n);
                fields.push(Rc::new(Field::constant(*n)));
            }
            Value::Field(fl) => fields.push(fl.clone()),
            other => {
                let name = node.inputs.get(i).map_or("?", |x| x.name);
                return Err(format!(
                    "`{name}` must be a number or a field, got {}",
                    other.kind()
                ));
            }
        }
    }
    if numbers.len() == values.len() {
        f(&numbers).map(Value::Number)
    } else {
        Ok(Value::Field(Rc::new(Field::map(f, fields)?)))
    }
}

fn arg(a: &[f64], i: usize) -> f64 {
    a.get(i).copied().unwrap_or(0.0)
}

/// What [`replicate`] runs once per set of items.
pub type Apply<'a> = dyn FnMut(&mut Ctx, &[Value]) -> Result<Value, String> + 'a;

/// Runs `f` once per item wherever `replicable` says an argument's list should be split up,
/// matching lists by the longest-list rule (shorter lists repeat their last item). Nested
/// lists replicate level by level.
pub fn replicate(
    ctx: &mut Ctx,
    args: &[Value],
    replicable: &dyn Fn(usize, &Value) -> bool,
    f: &mut Apply<'_>,
) -> Result<Value, String> {
    let lists: Vec<(usize, Rc<crate::value::List>)> = args
        .iter()
        .enumerate()
        .filter(|(i, v)| replicable(*i, v))
        .filter_map(|(i, v)| {
            if let Value::List(l) = v {
                Some((i, l.clone()))
            } else {
                None
            }
        })
        .collect();
    if lists.is_empty() {
        return f(ctx, args);
    }
    if lists.iter().any(|(_, l)| l.items.is_empty()) {
        return Value::list(Vec::new());
    }
    let n = lists.iter().map(|(_, l)| l.items.len()).max().unwrap_or(0);
    ctx.spend(n)?;
    let mut out = Vec::with_capacity(n);
    let mut sub = args.to_vec();
    for k in 0..n {
        for (i, l) in &lists {
            if let (Some(slot), Some(item)) =
                (sub.get_mut(*i), l.items.get(k.min(l.items.len() - 1)))
            {
                *slot = item.clone();
            }
        }
        out.push(replicate(ctx, &sub, replicable, f)?);
    }
    Value::list(out)
}

/// A node's inputs, after replication: item inputs hold single values.
pub struct Args<'a> {
    node: &'static Node,
    values: &'a [Value],
}

impl Args<'_> {
    fn name(&self, i: usize) -> &'static str {
        self.node.inputs.get(i).map_or("?", |x| x.name)
    }

    fn get(&self, i: usize) -> Result<&Value, String> {
        self.values
            .get(i)
            .ok_or_else(|| format!("missing `{}`", self.name(i)))
    }

    fn wrong(&self, i: usize, wanted: &str, got: &Value) -> String {
        format!("`{}` must be {wanted}, got {}", self.name(i), got.kind())
    }

    pub fn num(&self, i: usize) -> Result<f64, String> {
        match self.get(i)? {
            Value::Number(n) if n.is_finite() => Ok(*n),
            Value::Number(_) => Err(format!("`{}` is not a finite number", self.name(i))),
            other => Err(self.wrong(i, "a number", other)),
        }
    }

    /// A number that must be more than zero.
    pub fn positive(&self, i: usize) -> Result<f64, String> {
        let v = self.num(i)?;
        if v > 0.0 {
            Ok(v)
        } else {
            Err(format!("`{}` must be more than 0, got {v}", self.name(i)))
        }
    }

    /// A count: rounded to a whole number, which must be within `min..=max`.
    pub fn count(&self, i: usize, min: usize, max: usize) -> Result<usize, String> {
        let v = self.num(i)?.round();
        if v < min as f64 || v > max as f64 {
            return Err(format!(
                "`{}` must be between {min} and {max}, got {v}",
                self.name(i)
            ));
        }
        Ok(v as usize)
    }

    /// A number or a field, as a field.
    pub fn field(&self, i: usize) -> Result<Rc<Field>, String> {
        match self.get(i)? {
            Value::Number(n) if n.is_finite() => Ok(Rc::new(Field::constant(*n))),
            Value::Field(f) => Ok(f.clone()),
            other => Err(self.wrong(i, "a number or a field", other)),
        }
    }

    pub fn curve(&self, i: usize) -> Result<&Rc<Curve>, String> {
        match self.get(i)? {
            Value::Curve(c) => Ok(c),
            other => Err(self.wrong(i, "a curve", other)),
        }
    }

    pub fn surface(&self, i: usize) -> Result<&Rc<Surface>, String> {
        match self.get(i)? {
            Value::Surface(s) => Ok(s),
            other => Err(self.wrong(i, "a surface (from loft)", other)),
        }
    }

    pub fn toolpath(&self, i: usize) -> Result<&Rc<Toolpath>, String> {
        match self.get(i)? {
            Value::Toolpath(p) => Ok(p),
            other => Err(self.wrong(i, "a toolpath", other)),
        }
    }

    pub fn sheet(&self, i: usize) -> Result<&Rc<Sheet>, String> {
        match self.get(i)? {
            Value::Sheet(s) => Ok(s),
            other => Err(self.wrong(i, "a sheet (from sheet or flange)", other)),
        }
    }

    /// A list input's items (a single value counts as a list of one).
    pub fn items(&self, i: usize) -> Result<&[Value], String> {
        match self.get(i)? {
            Value::List(l) => Ok(&l.items),
            single => Ok(std::slice::from_ref(single)),
        }
    }

    /// A point or vector: a point value, or a list of 2 or 3 numbers.
    pub fn point(&self, i: usize) -> Result<P3, String> {
        match self.get(i)? {
            Value::Point(p) => Ok(*p),
            Value::List(l) => as_point(l).ok_or_else(|| {
                format!(
                    "`{}` must be a point: point(x, y, z) or [x, y, z]",
                    self.name(i)
                )
            }),
            other => Err(self.wrong(i, "a point (point(x, y, z) or [x, y, z])", other)),
        }
    }

    pub fn plane(&self, i: usize) -> Result<Plane, String> {
        match self.get(i)? {
            Value::Plane(p) => Ok(*p),
            other => Err(self.wrong(i, "a plane (from plane)", other)),
        }
    }

    /// Yes or no: `true`/`false`, or a number (0 is no).
    pub fn flag(&self, i: usize) -> Result<bool, String> {
        match self.get(i)? {
            Value::Bool(b) => Ok(*b),
            Value::Number(n) => Ok(*n != 0.0),
            other => Err(self.wrong(i, "true or false", other)),
        }
    }

    /// A text, like a dropdown's choice.
    pub fn text(&self, i: usize) -> Result<&str, String> {
        match self.get(i)? {
            Value::Text(t) => Ok(t),
            other => Err(self.wrong(i, "a text in quotes", other)),
        }
    }

    /// Whether input `i` holds a field (rather than a plain number).
    pub fn is_field(&self, i: usize) -> bool {
        matches!(self.values.get(i), Some(Value::Field(_)))
    }
}

/// A list of 2 or 3 numbers read as a point (z = 0 when missing).
pub fn as_point(l: &crate::value::List) -> Option<P3> {
    let n = |k: usize| match l.items.get(k) {
        Some(Value::Number(v)) => Some(*v),
        _ => None,
    };
    match l.items.len() {
        2 => Some([n(0)?, n(1)?, 0.0]),
        3 => Some([n(0)?, n(1)?, n(2)?]),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::Quality;
    use crate::geom::Xform;

    #[test]
    fn names_are_unique_and_documented() {
        for (i, n) in NODES.iter().enumerate() {
            assert!(
                NODES[..i].iter().all(|m| m.name != n.name),
                "duplicate node {}",
                n.name
            );
            assert!(!n.doc.is_empty(), "{} has no doc", n.name);
            assert!(
                !easycad_lang::RESERVED.contains(&n.name),
                "{} is a reserved word",
                n.name
            );
        }
        let cat = catalog();
        assert!(cat.starts_with("## Numbers & lists"));
        assert!(cat.contains("vase_spiral(wall: Surface, layer: Length, width: Length, speed: Speed = 40, flow: Number = 0, flat_top: Bool = true, steady_start: Bool = false) -> Toolpath"));
        assert!(cat.contains("fade(distance: Number | Field, inside: Number | Field, outside: Number | Field, band: Number | Field = 0) -> Number | Field"));
    }

    #[test]
    fn replication_follows_the_longest_list() {
        let mut ctx = Ctx::new(Quality::Preview);
        let node = find("lerp").unwrap();
        let n = |x: f64| Value::Number(x);
        let ts = Value::list(vec![n(0.0), n(0.5), n(1.0)]).unwrap();
        let ends = Value::list(vec![n(10.0), n(20.0)]).unwrap();
        let out = call(&mut ctx, node, vec![n(0.0), ends, ts]).unwrap();
        // b: [10, 20, 20 (repeats its last item)], t: [0, 0.5, 1]
        assert_eq!(out, Value::list(vec![n(0.0), n(10.0), n(20.0)]).unwrap());
        let empty = Value::list(vec![]).unwrap();
        assert_eq!(
            call(&mut ctx, node, vec![n(0.0), n(1.0), empty.clone()]).unwrap(),
            empty
        );
    }

    #[test]
    fn math_on_fields_gives_fields() {
        let mut ctx = Ctx::new(Quality::Preview);
        let c = Value::Curve(Rc::new(Curve::circle(10.0, 8)));
        let d = call(&mut ctx, find("distance").unwrap(), vec![c]).unwrap();
        let out = call(
            &mut ctx,
            find("clamp").unwrap(),
            vec![d, Value::Number(-1.0), Value::Number(1.0)],
        )
        .unwrap();
        let Value::Field(f) = out else {
            panic!("expected a field")
        };
        assert_eq!(f.at([0.0, 0.0, 0.0]), -1.0);
        assert_eq!(f.at([10.5, 0.0, 0.0]), 0.5);
        let curve = Value::Curve(Rc::new(Curve::circle(1.0, 8)));
        assert_eq!(
            call(&mut ctx, find("sin").unwrap(), vec![curve]).unwrap_err(),
            "`angle` must be a number or a field, got a curve"
        );
    }

    #[test]
    fn lists_of_lists_loft_once_per_inner_list() {
        let mut ctx = Ctx::new(Quality::Preview);
        let c = |z: f64| {
            Value::Curve(Rc::new(
                Curve::circle(5.0, 8).transformed(&Xform::translate(0.0, 0.0, z)),
            ))
        };
        let pair = || Value::list(vec![c(0.0), c(10.0)]).unwrap();
        let out = call(
            &mut ctx,
            find("loft").unwrap(),
            vec![Value::list(vec![pair(), pair()]).unwrap()],
        )
        .unwrap();
        let Value::List(l) = out else {
            panic!("expected a list")
        };
        assert_eq!(l.items.len(), 2);
        assert!(matches!(l.items[0], Value::Surface(_)));
    }

    #[test]
    fn helpful_errors() {
        let mut ctx = Ctx::new(Quality::Preview);
        let n = |x: f64| Value::Number(x);
        let star = find("star").unwrap();
        assert_eq!(
            call(&mut ctx, star, vec![n(7.0), n(-1.0), n(1.0)]).unwrap_err(),
            "`outer` must be more than 0, got -1"
        );
        assert_eq!(
            call(&mut ctx, star, vec![n(1.0), n(5.0), n(1.0)]).unwrap_err(),
            "`points` must be between 2 and 500, got 1"
        );
        let curve = Value::Curve(Rc::new(Curve::circle(1.0, 8)));
        assert_eq!(
            call(&mut ctx, star, vec![curve, n(5.0), n(1.0)]).unwrap_err(),
            "`points` must be a number, got a curve"
        );
        assert!(
            call(
                &mut ctx,
                find("range").unwrap(),
                vec![n(0.0), n(1.0), n(1e9)]
            )
            .is_err()
        );
        assert_eq!(
            call(
                &mut ctx,
                find("scale").unwrap(),
                vec![
                    n(1.0),
                    n(2.0),
                    n(1.0),
                    n(1.0),
                    n(1.0),
                    Value::Point([0.0; 3])
                ]
            )
            .unwrap_err(),
            "works on curves, surfaces, toolpaths, sheets, points and planes, got a number"
        );
    }

    #[test]
    fn range_hits_both_ends() {
        let mut ctx = Ctx::new(Quality::Preview);
        let out = call(
            &mut ctx,
            find("range").unwrap(),
            vec![Value::Number(0.0), Value::Number(0.3), Value::Number(4.0)],
        )
        .unwrap();
        let Value::List(l) = out else {
            panic!("expected a list")
        };
        assert_eq!(l.items.last(), Some(&Value::Number(0.3)));
        assert_eq!(l.items.len(), 4);
    }
}
