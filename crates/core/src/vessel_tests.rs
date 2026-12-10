//! The Vessel template (web/templates/vessel.easycad): its flat bottom's own extrusion and the
//! ramp where the wall leaves a filleted bottom.

use crate::eval::{Evaluation, Quality, evaluate};
use crate::toolpath::Toolpath;
use easycad_lang::{Literal, set_values};

const TEMPLATE: &str = include_str!("../../../web/templates/vessel.easycad");

/// The vessel as printed on the Ginger: a 6 mm layer, a 9 mm line and a 1 mm fillet.
fn vessel(values: &[(&str, f64)]) -> Evaluation {
    let mut all: Vec<(&str, f64)> = vec![
        ("size", 45.0),
        ("height", 200.0),
        ("layer", 6.0),
        ("line", 9.0),
        ("flow", 250.0),
        ("fillet", 1.0),
    ];
    all.extend_from_slice(values);
    let v: Vec<(String, Literal)> = all
        .iter()
        .map(|(k, x)| (k.to_string(), Literal::Number(*x)))
        .collect();
    let e = evaluate(&set_values(TEMPLATE, &v).unwrap(), Quality::Final);
    let errors: Vec<_> = e.errors().collect();
    assert!(errors.is_empty(), "{errors:?}");
    e
}

fn path(e: &Evaluation) -> &Toolpath {
    &e.prints.first().expect("a print").path
}

/// Each extruding move's flow and the height of its middle.
fn moves(p: &Toolpath) -> Vec<(f64, f64)> {
    (1..p.points.len())
        .filter(|&i| !p.travel[i] && p.flow[i] > 0.0)
        .map(|i| ((p.points[i - 1][2] + p.points[i][2]) / 2.0, p.flow[i]))
        .collect()
}

/// The flow of the wall's moves between `lo` and `hi` mm up, on average.
fn flow_between(m: &[(f64, f64)], lo: f64, hi: f64) -> f64 {
    let f: Vec<f64> = m
        .iter()
        .filter(|(z, _)| *z > lo && *z < hi)
        .map(|(_, f)| *f)
        .collect();
    assert!(!f.is_empty(), "no moves between {lo} and {hi}");
    f.iter().sum::<f64>() / f.len() as f64
}

#[test]
fn at_100_percent_nothing_changes() {
    let plain = vessel(&[]);
    let same = vessel(&[("start_extrusion", 100.0), ("start_turns", 3.0)]);
    assert_eq!(path(&plain).flow, path(&same).flow);
}

#[test]
fn the_wall_start_ramps_up_over_its_turns() {
    let plain = moves(path(&vessel(&[])));
    let ramped = moves(path(&vessel(&[
        ("start_extrusion", 20.0),
        ("start_turns", 1.0),
    ])));
    let wall = flow_between(&plain, 30.0, 60.0);
    // Just above the bottom: about a fifth of the wall's.
    let start = flow_between(&ramped, 6.001, 6.6);
    assert!(start < 0.3 * wall, "{start} vs {wall}");
    // Half way up the first turn: about 60 %.
    let half = flow_between(&ramped, 8.7, 9.3) / flow_between(&plain, 8.7, 9.3);
    assert!((half - 0.6).abs() < 0.08, "{half}");
    // From the second turn on, as before.
    assert!((flow_between(&ramped, 13.0, 60.0) - flow_between(&plain, 13.0, 60.0)).abs() < 1e-9);
    // The flat bottom is left alone.
    assert!((flow_between(&ramped, 5.0, 6.001) - flow_between(&plain, 5.0, 6.001)).abs() < 1e-9);
}

#[test]
fn the_bottom_has_its_own_extrusion() {
    let plain = moves(path(&vessel(&[])));
    let less = moves(path(&vessel(&[("bottom_extrusion", 60.0)])));
    let ratio = flow_between(&less, 5.0, 6.001) / flow_between(&plain, 5.0, 6.001);
    assert!((ratio - 0.6).abs() < 1e-9, "{ratio}");
    assert!((flow_between(&less, 13.0, 60.0) - flow_between(&plain, 13.0, 60.0)).abs() < 1e-9);
}
