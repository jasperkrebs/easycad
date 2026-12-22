//! The Stacking pendant (`docs/stacking-pendant.md`): a cap, a connector repeated, a closed bottom.

use crate::eval::{Evaluation, PrintInfo, Quality, evaluate};
use crate::files::{Which, make};
use crate::gcode::Profile;
use easycad_lang::{Literal, set_values};

const PENDANT: &str = include_str!("../../../fixtures/templates/stacking-pendant.easycad");

fn with(values: &[(&str, f64)]) -> Evaluation {
    let values: Vec<(String, Literal)> = values
        .iter()
        .map(|(k, v)| (k.to_string(), Literal::Number(*v)))
        .collect();
    evaluate(&set_values(PENDANT, &values).unwrap(), Quality::Final)
}

/// The project opens with nothing to report: no errors, no parts running into each other.
fn clean(e: &Evaluation) {
    assert!(e.diagnostics.is_empty(), "{:?}", e.diagnostics);
}

fn print<'e>(e: &'e Evaluation, name: &str) -> &'e PrintInfo {
    e.prints.iter().find(|p| p.name == name).unwrap()
}

/// The part's printed points as [radius, height] on the bed.
fn rz(p: &PrintInfo) -> Vec<[f64; 2]> {
    let path = &p.path;
    path.points
        .iter()
        .map(|q| [q[0].hypot(q[1]), q[2]])
        .collect()
}

fn printing_moves(p: &PrintInfo) -> usize {
    (1..p.path.points.len())
        .filter(|&i| !p.path.travel[i])
        .count()
}

/// The points' radii where the height is in a range: all of them within a hair of `r`.
fn straight(p: &PrintInfo, r: f64, from: f64, to: f64) {
    let here: Vec<f64> = rz(p)
        .iter()
        .filter(|q| q[1] > from && q[1] < to)
        .map(|q| q[0])
        .collect();
    assert!(here.len() > 100, "{}: nothing at {from}..{to}", p.name);
    for q in here {
        assert!(
            (q - r).abs() < 0.11,
            "{}: {q} at {from}..{to}, not {r}",
            p.name
        );
    }
}

/// How far the wall rises a turn between two heights: the points straight above each other.
fn rise_a_turn(p: &PrintInfo, from: f64, to: f64) -> f64 {
    let pts = &p.path.points;
    let mut turned = 0.0;
    let mut first: Option<f64> = None;
    let mut last = 0.0;
    for i in 1..pts.len() {
        let (a, b) = (pts[i - 1], pts[i]);
        if a[2] < from || b[2] > to || p.path.travel[i] {
            continue;
        }
        first.get_or_insert(a[2]);
        last = b[2];
        let d = b[1].atan2(b[0]) - a[1].atan2(a[0]);
        turned +=
            (d + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
    }
    (last - first.unwrap()) / (turned / std::f64::consts::TAU)
}

/// As it ships: three prints, no warnings. A neck runs a line inside the wide part it screws into,
/// and both rise exactly a pitch a turn, counter-clockwise (a right-hand thread) in every part.
#[test]
fn the_necks_screw_into_the_shades_below() {
    let e = with(&[]);
    clean(&e);
    let names: Vec<&str> = e.prints.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["cap", "connector", "bottom"]);
    // The connector: neck 40 mm, up to the step at 45; the joint at 46, from 54 to 74.
    straight(print(&e, "connector"), 40.0, 3.0, 44.9);
    straight(print(&e, "connector"), 46.0, 54.1, 73.9);
    // The cap's tube, printed upside down: its last 20 mm go into the top shade.
    let cap = print(&e, "cap");
    let top = rz(cap).iter().map(|q| q[1]).fold(0.0, f64::max);
    straight(cap, 40.0, top - 20.0, top + 1.0);
    // The bottom: a 2.5 mm disc and an 8 mm fillet, then its joint.
    straight(print(&e, "bottom"), 46.0, 10.6, 30.4);
    for (name, from, to) in [
        ("connector", 5.0, 44.0),
        ("connector", 54.5, 73.5),
        ("cap", top - 20.0, top),
        ("bottom", 11.0, 30.0),
    ] {
        let rise = rise_a_turn(print(&e, name), from, to);
        assert!((rise - 2.5).abs() < 0.02, "{name}: {rise} mm a turn");
    }
}

/// Another fit moves the wide part out, on every part alike, and nothing else.
#[test]
fn the_fit_moves_every_joint() {
    let e = with(&[("joint_fit", 0.4)]);
    clean(&e);
    straight(print(&e, "connector"), 40.0, 3.0, 44.9);
    straight(print(&e, "connector"), 46.4, 54.1, 73.9);
    straight(print(&e, "bottom"), 46.4, 10.6, 30.4);
}

/// More shades: the same three prints (the same G-code), the lamp a spacing taller each, its
/// connectors drawn as many times as they're used.
#[test]
fn more_shades_are_the_same_three_prints() {
    let files = |e: &Evaluation| -> Vec<Vec<u8>> {
        let profile = Profile {
            center: [500.0, 500.0],
            ..Profile::default()
        };
        (0..e.prints.len())
            .map(|i| make(e, Which::Print(i), &profile).unwrap().bytes)
            .collect()
    };
    let three = with(&[]);
    let top = three.drawing.bounds.max[2];
    for n in [2_u32, 3, 4, 6] {
        let e = with(&[("shades", f64::from(n))]);
        clean(&e);
        assert_eq!(e.prints.len(), 3);
        // The cap, the bottom, a connector for every shade but the lowest.
        assert_eq!(e.drawing.paths.len() as u32, n + 1, "{n} shades");
        // Every connector drawn belongs to the one print, and is simulated as that one print.
        let parts = &e.drawing.path_parts;
        let of = |k: usize| parts.iter().filter(|p| **p == Some(k)).count() as u32;
        assert_eq!((of(0), of(1), of(2)), (1, n - 1, 1), "{n} shades");
        let paths: Vec<_> = e.drawing.paths.iter().map(|p| p.as_ref()).collect();
        let (_, lies) = crate::deposit::simulate(&paths, parts, 1.0).unwrap();
        let moves: usize = e.prints.iter().map(printing_moves).sum();
        assert_eq!(lies.moves, moves, "{n} shades");
        assert_eq!(files(&e), files(&three), "{n} shades");
        let taller = e.drawing.bounds.max[2] - top;
        assert!(
            (taller - 54.0 * (f64::from(n) - 3.0)).abs() < 0.01,
            "{taller}"
        );
    }
}

/// The disc rests on the lampholder: its hole is narrower than the holder and wider than the
/// cable's grip, and the holder's cable end is right under it.
#[test]
fn the_cap_rests_on_the_lampholder() {
    let e = with(&[]);
    let holder = &e.ports.iter().find(|p| p.name == "holder").unwrap().value;
    // (Drawn, the disc is its middle, half a layer under its top.)
    let top = e.drawing.bounds.max[2];
    assert!(
        (holder[0] + 55.0 + 1.25 - top).abs() < 0.01,
        "{holder:?}, {top}"
    );
    assert_eq!(holder[1], 1.0);
    let inner = rz(print(&e, "cap"))
        .iter()
        .filter(|q| q[1] < 2.6)
        .map(|q| q[0])
        .fold(f64::MAX, f64::min);
    // The disc's inner edge is half a line inside its first turn.
    assert!((inner - 3.0 - 8.0).abs() < 0.1, "{inner}");
}

/// Each disc runs on into its wall: one line, no travel once it has started.
#[test]
fn the_discs_run_on_into_the_walls() {
    let e = with(&[]);
    for name in ["cap", "bottom"] {
        let p = &print(&e, name).path;
        let first = (1..p.points.len()).find(|&i| !p.travel[i]).unwrap();
        assert!(!p.travel[first..].contains(&true), "{name}");
        for i in first..p.points.len() {
            let (a, b) = (p.points[i - 1], p.points[i]);
            let step = (a[0] - b[0]).hypot(a[1] - b[1]);
            assert!(step < 25.0, "{name}: a {step} mm move at {b:?}");
        }
    }
}

/// Other sizes and beads (a small one for a filament printer) still fit together; sizes that
/// can't say why.
#[test]
fn other_sizes_fit_and_impossible_ones_say_why() {
    for values in [
        &[("opening", 260.0), ("height", 80.0), ("spacing", 90.0)][..],
        &[("opening", 176.0), ("height", 54.0), ("spacing", 52.0)],
        &[("neck", 120.0), ("opening", 200.0), ("joint", 30.0)],
        &[("fillet", 0.0), ("foot", 0.0), ("cap_fillet", 0.0)],
        &[("stem", 0.0), ("shades", 2.0)],
        &[
            ("line", 0.8),
            ("pitch", 0.4),
            ("step_h", 2.0),
            ("joint", 10.0),
        ],
        &[("strength", 0.0)],
    ] {
        let e = with(values);
        assert!(e.diagnostics.is_empty(), "{values:?}: {:?}", e.diagnostics);
        assert_eq!(e.prints.len(), 3, "{values:?}");
    }
    for (values, says) in [
        (&[("opening", 80.0)][..], "don't open"),
        (&[("spacing", 24.0)], "Too close together"),
        (&[("cable_hole", 38.0)], "slip off"),
        (&[("neck", 30.0), ("cable_hole", 20.0)], "leaves no disc"),
    ] {
        let e = with(values);
        assert!(
            e.errors().any(|d| d.message.contains(says)),
            "{values:?}: {:?}",
            e.diagnostics
        );
    }
}
