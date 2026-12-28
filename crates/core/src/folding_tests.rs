//! The folding sheets' steps put together, on the Fold stool: the owner's stool, first drawn in
//! SolidWorks and printed from Grasshopper. The numbers here were read from those files (the flat
//! pattern, the bend lines, the folded solid and the G-code), so what EasyCAD works out by
//! itself stays that stool.

use crate::curve::Curve;
use crate::eval::{Evaluation, Quality, evaluate};
use crate::fill::crosses_itself;
use crate::geom::{P2, dist3};
use crate::region;
use crate::toolpath::Toolpath;
use crate::value::Value;
use std::rc::Rc;

const STOOL: &str = include_str!("../../../fixtures/templates/fold-stool.easycad");
const FOLDED: &str = include_str!("../../../fixtures/templates/folded-sheet.easycad");

/// The recipe with some settings changed: `("height", "300")`.
fn with(src: &str, values: Settings) -> String {
    let mut out = src.to_string();
    for (name, value) in values {
        let start = out.find(&format!("param {name} ")).unwrap();
        let eq = start + out[start..].find('=').unwrap() + 2;
        let rest = &out[eq..];
        let end = match rest.as_bytes()[0] {
            b'"' => rest[1..].find('"').unwrap() + 2,
            b'[' => rest.find("]]").map_or(2, |e| e + 2),
            _ => rest.find(' ').unwrap(),
        };
        out.replace_range(eq..eq + end, value);
    }
    out
}

fn run(src: &str) -> Evaluation {
    let e = evaluate(src, Quality::Final);
    let errors: Vec<_> = e.errors().map(|d| (d.line, d.message.clone())).collect();
    assert!(errors.is_empty(), "{errors:?}");
    e
}

/// What `name` comes to on the flat sheet: the recipe run up to its filling, that shown instead.
fn curves(src: &str, name: &str) -> Vec<Vec<P2>> {
    let cut = src.find("\nthickness =").unwrap();
    let e = run(&format!("{}\nwanted = {name}\nshow wanted\n", &src[..cut]));
    e.drawing
        .curves
        .iter()
        .map(|c| c.iter().map(|p| [p[0], p[1]]).collect())
        .collect()
}

/// The printed moves of the sheet's one layer: (from, to, bead area, at).
fn sheet_moves(p: &Toolpath) -> Vec<(usize, f64)> {
    (1..p.points.len())
        .take_while(|&i| p.points[i][2] <= 5.0 + 1e-9)
        .filter(|&i| !p.travel[i])
        .map(|i| (i, dist3(p.points[i - 1], p.points[i])))
        .collect()
}

/// How often it goes to a new place without printing.
fn travels(p: &Toolpath) -> usize {
    p.travel.iter().filter(|t| **t).count()
}

/// The plastic it takes (mm³).
fn volume(p: &Toolpath) -> f64 {
    let moves = (1..p.points.len()).filter(|i| !p.travel[*i]);
    moves
        .map(|i| {
            let (w, h) = p.bead_of(i);
            dist3(p.points[i - 1], p.points[i]) * crate::bead::bead_area(w, h)
        })
        .sum()
}

#[test]
fn the_stools_flat_pattern_is_the_drawings() {
    let src = STOOL;
    let bends = curves(src, "bend_lines(s)");
    assert_eq!(bends.len(), 44);
    // As first built: a plain tab halfway down instead of a wrap.
    let tab = with(STOOL, &[("tie", "\"tab\"")]);
    assert_eq!(curves(&tab, "bend_lines(s)").len(), 36);
    // The seat's fold and the wraps' bends, one of each four, as drawn.
    for want in [
        [[2.8026, -214.9346], [214.9346, -2.8026]],
        [[225.49, 3.51], [259.43, 37.45]],
        [[399.93, 345.26], [433.87, 379.20]],
    ] {
        let off = (0..4)
            .flat_map(|q| {
                let turn = move |p: P2| (0..q).fold(p, |p, _| [-p[1], p[0]]);
                bends.iter().map(move |b| {
                    let (a, c) = (turn(b[0]), turn(b[1]));
                    let d = |p: P2, q: P2| (p[0] - q[0]).hypot(p[1] - q[1]);
                    (d(a, want[0]) + d(c, want[1])).min(d(a, want[1]) + d(c, want[0]))
                })
            })
            .fold(f64::INFINITY, f64::min);
        assert!(off < 0.05, "{want:?} is {off} off");
    }
    let flat = curves(src, "flat(s)");
    assert_eq!(flat.len(), 1);
    let area = region::area(&flat[0]);
    assert!((area - 447_983.4).abs() < 60.0, "{area}");
}

#[test]
fn the_stool_folds_to_its_size() {
    let e = run(STOOL);
    let solids = Rc::new(e.drawing.mesh.clone());
    let z = solids.positions.chunks_exact(3).map(|p| p[2]);
    let (low, high) = z.fold((f32::MAX, f32::MIN), |(l, h), z| (l.min(z), h.max(z)));
    assert!(
        low.abs() < 1e-3 && (high - 423.0).abs() < 1e-3,
        "{low} {high}"
    );
    // The tabs lie flush on the arms' outsides (156 from the middle), 3 mm thick; the wraps
    // stand off a little further, as drawn.
    let x = solids.positions.chunks_exact(3).map(|p| p[0]);
    let reach = x.fold(f32::MIN, f32::max);
    assert!((reach - 159.59).abs() < 1e-3, "{reach}");
    // Every joint meets something, none badly.
    assert!(e.diagnostics.is_empty(), "{:?}", e.diagnostics);
    // 4 corners × (corner tab, brace, its tab; the tie's and the foot's wraps, each its end and
    // its pass over the next leg).
    assert_eq!(e.drawing.curves.len(), 28);
}

#[test]
fn the_stools_line_is_the_one_that_printed() {
    // (Then it ran along the seat's bends: the drawing's own offset lines.)
    let e = run(&with(STOOL, &[("crossing", "false")]));
    let p = &e.prints[0].path;
    let moves = sheet_moves(p);
    // One line, 74 717 mm long in plan in the G-code, from the middle of the seat out.
    let plan = |i: usize| {
        let (a, b) = (p.points[i - 1], p.points[i]);
        (b[0] - a[0]).hypot(b[1] - a[1])
    };
    let length: f64 = moves.iter().map(|m| plan(m.0)).sum();
    assert!((length - 74_717.0).abs() < 20.0, "{length}");
    assert!(p.travel[1..moves.len()].iter().all(|t| !t));
    let start = p.points[0];
    assert!((start[0].hypot(start[1]) - 62.95).abs() < 0.01, "{start:?}");
    // Its plastic: 1 790 821 mm³.
    let volume: f64 = moves.iter().map(|&(i, l)| l * p.area(i) * p.flow[i]).sum();
    assert!((volume / 1_790_821.0 - 1.0).abs() < 0.002, "{volume}");
    // 2 mm on the bend lines, 5 away from them, and 8 mm/s everywhere.
    let low = moves
        .iter()
        .map(|&(i, _)| p.points[i][2])
        .fold(9.0, f64::min);
    assert!((low - 2.0).abs() < 0.01, "{low}");
    for &(i, _) in &moves {
        let speed = p.settings(i).speed_for(p.area(i)) * p.speed.get(i).unwrap_or(&1.0);
        assert!((speed - 197.0 / 24.635).abs() < 0.02, "{speed} at {i}");
    }
    // It's only shown folded: the points are flat on the bed, within 500 mm of its middle.
    assert!(p.fold.is_some() && p.view.is_some());
    let far = p.points.iter().flat_map(|q| [q[0].abs(), q[1].abs()]);
    assert!((far.fold(0.0, f64::max) - 499.66).abs() < 0.05);
    assert!(p.shown().iter().all(|q| q[2] > 0.0 && q[2] < 423.0));
}

/// The sheet's own print, its rib cross left out: one line that never runs over itself. How much
/// of it goes over each bend rather than along it, a line to both sides.
fn over_the_bends(src: &str, line: f64) -> Vec<(f64, f64)> {
    let e = run(src);
    let p = &e.prints[0].path;
    assert_eq!(travels(p), 1);
    let l = Curve::new(p.points.iter().map(|q| [q[0], q[1], 0.0]).collect(), false);
    assert!(!crosses_itself(&l));
    let moves = l.simplified(0.01);
    curves(src, "bend_lines(s)")
        .iter()
        .map(|b| {
            let d = [b[1][0] - b[0][0], b[1][1] - b[0][1]];
            let long = d[0].hypot(d[1]);
            let u = [d[0] / long, d[1] / long];
            let place = |q: &[f64; 3]| {
                let r = [q[0] - b[0][0], q[1] - b[0][1]];
                (r[0] * u[0] + r[1] * u[1], r[1] * u[0] - r[0] * u[1])
            };
            let (mut across, mut all) = (0.0, 0.0);
            for (a, c) in moves.segments() {
                let (from, to) = (place(&a), place(&c));
                let n = (dist3(a, c) / 1.5).ceil().max(1.0);
                for k in 0..n as usize {
                    let t = (k as f64 + 0.5) / n;
                    let s = from.0 + (to.0 - from.0) * t;
                    let v = from.1 + (to.1 - from.1) * t;
                    if v.abs() < line && s > 0.0 && s < long {
                        all += 1.0;
                        if (to.1 - from.1).abs() > (to.0 - from.0).abs() {
                            across += 1.0;
                        }
                    }
                }
            }
            (long, across / all)
        })
        .collect()
}

#[test]
fn the_stools_long_bends_are_crossed() {
    let turned = |values: Settings| {
        let own: Vec<_> = [("turn", "0"), ("ribs", "false")]
            .iter()
            .chain(values)
            .copied()
            .collect();
        with(STOOL, &own)
    };
    // Along them, two thirds of a long bend had lines beside it that never went over.
    let before = over_the_bends(&turned(&[("crossing", "false")]), 6.0);
    let now = over_the_bends(&turned(&[]), 6.0);
    assert_eq!(now.iter().filter(|b| b.0 > 200.0).count(), 4);
    for (b, n) in before.iter().zip(&now) {
        assert!(n.1 > 0.9, "{n:?}");
        assert!(b.0 < 200.0 || (b.1 < 0.5 && n.1 > 0.98), "{b:?} {n:?}");
    }
    // As much line as before. The seam goes straight up from the middle, beside a guide.
    let e = run(&turned(&[]));
    let p = &e.prints[0].path;
    let moves = sheet_moves(p);
    let plan: f64 = (1..=moves.len())
        .map(|i| {
            let (a, b) = (p.points[i - 1], p.points[i]);
            (b[0] - a[0]).hypot(b[1] - a[1])
        })
        .sum();
    assert!((plan - 74_717.0).abs() < 40.0, "{plan}");
    let (a, b) = (p.points[0], p.points[moves.len()]);
    for (q, y) in [(a, 9.0), (b, 123.0)] {
        assert!(
            (q[0] - 6.0).abs() < 1.51 && (q[1] - y).abs() < 0.01,
            "{q:?}"
        );
    }
    // Beside the bend at y = 154 the lines turn 29 mm out and 31 in, four lines from the edge.
    let turns: Vec<f64> = Curve::new(p.points[..=moves.len()].to_vec(), false)
        .simplified(0.01)
        .segments()
        .filter(|(a, b)| (a[1] - b[1]).abs() < 0.01 && (a[0] - b[0]).abs() < 6.5)
        .filter(|(a, b)| a[0].abs().max(b[0].abs()) < 88.0 && (120.0..200.0).contains(&a[1]))
        .map(|(a, _)| a[1])
        .collect();
    assert!(turns.len() > 20, "{turns:?}");
    assert!(
        turns
            .iter()
            .all(|y| (y - 183.0).abs() < 0.1 || (y - 123.0).abs() < 0.1),
        "{turns:?}"
    );
}

#[test]
fn other_stools_long_bends_are_crossed_too() {
    for (values, line) in [
        (&[("line", "4"), ("layer", "3"), ("apron", "30")][..], 4.0),
        (&[("line", "8"), ("size", "400")], 8.0),
        (&[("line", "10"), ("apron", "80")], 10.0),
        (&[("bolt", "8"), ("strip", "36")], 6.0),
        (&[("edge_lines", "0"), ("apron", "20")], 6.0),
    ] {
        let mut own = vec![("ribs", "false")];
        own.extend(values);
        for b in over_the_bends(&with(STOOL, &own), line) {
            assert!(b.1 > 0.85, "{values:?}: {b:?}");
        }
    }
}

#[test]
fn a_folded_sheets_bends_are_crossed() {
    for values in [
        &[][..],
        &[
            ("right", "[[30, 90], [30, 90], [30, 90]]"),
            ("tabs", "false"),
        ],
        &[("right", "[[60, 90], [12, 90]]"), ("left", "[]")],
        &[("width", "600"), ("depth", "80"), ("line", "8")],
        &[("bolt", "8"), ("turn", "30")],
    ] {
        let line = if values.iter().any(|v| v.0 == "line") {
            8.0
        } else {
            6.0
        };
        for b in over_the_bends(&with(FOLDED, values), line) {
            assert!(b.1 > 0.85, "{values:?}: {b:?}");
        }
    }
}

#[test]
fn the_stools_plastic_follows_the_bead() {
    // The Grasshopper definition's law: from height ÷ width 5/6 down to 2/6, up to 30 % more.
    let e = run(STOOL);
    let p = &e.prints[0].path;
    for (i, _) in sheet_moves(p) {
        let (_, h) = p.bead_of(i);
        let more = 1.0 + 0.3 * ((0.8333 - h / 6.0) / (0.8333 - 0.3333)).clamp(0.0, 1.0);
        assert!((p.flow[i] - more).abs() < 1e-6, "{h}: {}", p.flow[i]);
    }
}

type Settings<'a> = &'a [(&'a str, &'a str)];

/// The stool with each of these settings: no errors, and every strip a whole, even number of lines.
fn takes(all: &[Settings]) {
    for &values in all {
        let e = run(&with(STOOL, values));
        assert!(!e.prints.is_empty(), "{values:?}");
        // Seat and strips stay whole, even numbers of lines wide.
        let line = values
            .iter()
            .find(|v| v.0 == "line")
            .map_or(6.0, |v| v.1.parse().unwrap());
        for b in curves(&with(STOOL, values), "bend_lines(s)") {
            let lines = (b[0][0] - b[1][0]).hypot(b[0][1] - b[1][1]) / line;
            let whole = (lines / 2.0).round() * 2.0;
            assert!((lines - whole).abs() < 1e-6, "{values:?}: {lines} lines");
        }
    }
}

#[test]
fn the_stool_takes_other_sizes() {
    takes(&[
        &[
            ("size", "400"),
            ("height", "500"),
            ("strip", "64"),
            ("line", "8"),
        ],
        &[
            ("tie", "\"none\""),
            ("feet", "\"none\""),
            ("corner", "false"),
            ("braces", "false"),
        ],
        &[("feet", "\"tab\""), ("foot_round", "24"), ("gap", "6")],
    ]);
}

#[test]
fn the_stool_takes_other_sheets() {
    takes(&[
        &[("fold_thickness", "0"), ("bend_radius", "3"), ("turn", "0")],
        &[
            ("layers", "3"),
            ("layer", "1.5"),
            ("line", "3"),
            ("ribs", "false"),
        ],
        &[
            ("bolt", "8"),
            ("seam", "\"staircase\""),
            ("outward", "false"),
        ],
    ]);
}

#[test]
fn the_stool_folds_part_of_the_way() {
    takes(&[
        &[("folded", "0"), ("marks", "false")],
        &[("apron", "0"), ("brace_at", "60"), ("tie_at", "200")],
    ]);
}

#[test]
fn the_stool_takes_other_aprons() {
    takes(&[
        &[("apron", "150"), ("height", "700")],
        &[("folded", "35"), ("seam", "\"closed\"")],
    ]);
}

#[test]
fn a_folded_sheet_is_a_table_of_folds() {
    let e = run(FOLDED);
    assert!(e.diagnostics.is_empty(), "{:?}", e.diagnostics);
    assert_eq!(e.drawing.curves.len(), 4);
    // A channel, no tabs; a side with no folds has no flange.
    let channel = with(FOLDED, &[("front", "[]"), ("back", "[]")]);
    assert_eq!(curves(&channel, "bend_lines(s)").len(), 4);
    assert!(run(&channel).diagnostics.is_empty());
    // Bolt holes: the line parts round them and carries on, and none runs over one.
    let bolted = with(FOLDED, &[("bolt", "8")]);
    let holes = curves(&bolted, "holes");
    assert_eq!(holes.len(), 8);
    let e = run(&bolted);
    let p = &e.prints[0].path;
    for h in &holes {
        for (i, _) in sheet_moves(p) {
            let q = [p.points[i][0], p.points[i][1]];
            assert!(!region::inside(q, h), "{q:?} is in a hole");
        }
    }
    assert_eq!(travels(p), 1);
    // The rest is as full as without them, but for a hole's pointed ends, where the line parts.
    let bare = run(FOLDED);
    let (full, holed) = (volume(&bare.prints[0].path), volume(p));
    let gone = 8.0 * std::f64::consts::PI * 16.0 * 3.0;
    assert!(
        (full - holed) > gone && (full - holed) < 2.0 * gone,
        "{full} {holed}"
    );
}

#[test]
fn bolts_through_the_stool_cost_no_travels() {
    let plain = run(STOOL);
    let bolted = run(&with(STOOL, &[("bolt", "8")]));
    assert!(bolted.diagnostics.is_empty(), "{:?}", bolted.diagnostics);
    let (a, b) = (&plain.prints[0].path, &bolted.prints[0].path);
    assert_eq!(travels(a), travels(b));
    // It still fits the bed: its edge is where it was.
    let far = |p: &Toolpath| {
        p.points
            .iter()
            .fold(0.0_f64, |m, q| m.max(q[0].abs()).max(q[1].abs()))
    };
    assert!((far(a) - far(b)).abs() < 1e-6, "{} {}", far(a), far(b));
}

#[test]
fn several_folded_pieces_make_one_thing() {
    // Two angles, back to back, each printed flat, shown together.
    let src = "easycad 0.1
param line = 4 mm in 1..10 \"Line\"
s = sheet(rectangle(80, 48), 2, line: line, name: \"foot\") |> flange(\"foot\", \"right\", 90, 40, name: \"wall\")
t = 2 * hinge(s)
one = toolpath(move(fill(flat(s), line) |> subdivide(2), z: t - 2), width: line, layer: 2, flow: 20) |> bead(layer: t)
a = fold(one, 1, sheet: s) |> place(x: -43)
b = fold(one, 1, sheet: s) |> place(x: 43, turn: 180)
print a
print b
";
    let e = run(src);
    assert_eq!(e.prints.len(), 2);
    let side = |k: usize| {
        let shown = e.prints[k].path.shown().into_owned();
        let up = shown.iter().filter(|p| p[2] > 20.0).map(|p| p[0]);
        up.fold((f64::MAX, f64::MIN), |(l, h), x| (l.min(x), h.max(x)))
    };
    // The walls' outsides meet in the middle.
    let ((a0, a1), (b0, b1)) = (side(0), side(1));
    assert!(
        a1 < 0.01 && a0 > -3.1 && b0 > -0.01 && b1 < 3.1,
        "{a0} {a1} {b0} {b1}"
    );
    assert_eq!(e.prints[0].path.points, e.prints[1].path.points);
}

#[test]
fn folded_values_say_what_they_are() {
    let bad = |src: &str| {
        let e = evaluate(src, Quality::Final);
        e.errors()
            .next()
            .map(|d| d.message.clone())
            .unwrap_or_default()
    };
    let s = "s = sheet(rectangle(80, 48), 2)\n";
    assert!(
        bad(&format!(
            "{s}a = flange(s, \"wall\", \"end\", 90, 5)\nshow a"
        ))
        .contains("no face \"wall\"")
    );
    assert!(bad(&format!("{s}a = fold(circle(5), 1)\nshow a")).contains("needs a sheet"));
    assert!(bad(&format!("{s}a = move(s, z: 3)\nshow a")).contains("lies flat on the bed"));
    assert!(bad("a = flat(circle(3))\nshow a").contains("a sheet"));
    assert!(bad("a = sheet(line([0, 0], [5, 0]), 2)\nshow a").contains("closed outline"));
    let folded = format!(
        "{s}p = toolpath(fill(flat(s), 4), width: 4, layer: 2, flow: 9) |> fold(1, sheet: s) |> move(x: 5)\nprint p"
    );
    assert!(bad(&folded).contains("before `fold`"));
    let e = evaluate(&format!("{s}show s"), Quality::Final);
    assert!(
        e.steps
            .iter()
            .any(|x| x.summary.starts_with("sheet · 1 faces"))
    );
    assert_eq!(Value::Number(1.0).kind(), "a number");
}

#[test]
fn a_settings_ends_leave_a_stool_that_works() {
    // Each took something with it before: the wraps, the braces or the tie had no room.
    for (values, says) in [
        (&[("height", "187")][..], "No room for the tie"),
        (
            &[("height", "80"), ("apron", "30")],
            "No room for the braces",
        ),
        (&[("strip", "85.8")], "No room for wraps"),
        (&[("gap", "0"), ("size", "200")], "No room for wraps"),
        (&[("corner_at", "65")], "No corner tabs"),
    ] {
        let e = run(&with(STOOL, values));
        assert!(!e.prints.is_empty(), "{values:?}");
        let said: Vec<_> = e.diagnostics.iter().map(|d| d.message.clone()).collect();
        assert!(
            said.iter().any(|m| m.contains(says)),
            "{values:?}: {said:?}"
        );
    }
    // The bends' radius makes its own room between the arms.
    assert!(run(&with(STOOL, &[("gap", "0")])).diagnostics.is_empty());
    let e = evaluate(&with(STOOL, &[("line", "4")]), Quality::Final);
    let said = e.errors().next().unwrap().message.clone();
    assert!(said.contains("narrower than it's high"), "{said}");
}

#[test]
fn the_stools_line_is_the_same_at_any_angle() {
    // Turned by 180° its strips' sides once closed up to within rounding, and the fill was lost.
    let length = |turn: &str| {
        let e = run(&with(STOOL, &[("turn", turn), ("ribs", "false")]));
        let p = Rc::clone(&e.prints[0].path);
        sheet_moves(&p).iter().map(|m| m.1).sum::<f64>()
    };
    let flat = length("0");
    assert!((length("180") - flat).abs() < 5.0);
    assert!((length("-101") - flat).abs() < 5.0);
}

#[test]
fn tabs_go_where_there_are_walls() {
    // Two folds at the back: one bend per tab all the same. No left wall: no tab towards it.
    let src = with(
        FOLDED,
        &[
            ("back", "[[72, 90], [24, 90]]"),
            ("left", "[]"),
            ("tab_width", "200"),
        ],
    );
    let e = run(&src);
    assert!(e.diagnostics.is_empty(), "{:?}", e.diagnostics);
    // Right 2, back 2, front 1, a tab each from the back and the front.
    assert_eq!(curves(&src, "bend_lines(s)").len(), 7);
    assert_eq!(e.drawing.curves.len(), 2);
}
