//! The Vessel template (web/templates/vessel.easycad): its flat bottom's own extrusion and the
//! ramp where the wall leaves a filleted bottom.

use crate::eval::{Evaluation, Quality, evaluate};
use crate::toolpath::Toolpath;
use easycad_lang::{Literal, set_values};

const TEMPLATE: &str = include_str!("../../../fixtures/templates/vessel.easycad");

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

/// The vessel with an arc profile, open-bottomed: straight up from the size, then one circular
/// arc to the top radius at the rim.
fn arc_vessel(values: &[(&str, f64)]) -> Evaluation {
    let mut v: Vec<(String, Literal)> = vec![
        ("profile_kind".to_string(), Literal::Text("arc".into())),
        ("bottom".to_string(), Literal::Text("open".into())),
    ];
    v.extend(
        values
            .iter()
            .map(|(k, x)| (k.to_string(), Literal::Number(*x))),
    );
    evaluate(&set_values(TEMPLATE, &v).unwrap(), Quality::Final)
}

/// The wall's mean distance from the axis between `lo` and `hi` mm up.
fn radius_between(p: &Toolpath, lo: f64, hi: f64) -> f64 {
    let r: Vec<f64> = p
        .points
        .iter()
        .filter(|q| q[2] > lo && q[2] < hi)
        .map(|q| q[0].hypot(q[1]))
        .collect();
    assert!(!r.is_empty(), "no points between {lo} and {hi}");
    r.iter().sum::<f64>() / r.len() as f64
}

#[test]
fn the_arc_profile_is_straight_then_one_circle_to_the_rim() {
    let e = arc_vessel(&[
        ("size", 45.0),
        ("height", 200.0),
        ("layer", 1.0),
        ("arc_top", 90.0),
        ("straight", 40.0),
        ("arc_start", 0.0),
    ]);
    assert!(
        e.errors().next().is_none(),
        "{:?}",
        e.errors().collect::<Vec<_>>()
    );
    let p = path(&e);
    // Upright to 40 mm, then on the circle that leaves upright at (45, 40) and passes (90, 200).
    let k = 2.0 * 45.0 / (45.0_f64.powi(2) + 160.0_f64.powi(2));
    let big_r = 1.0 / k;
    let on_arc = |z: f64| 45.0 + big_r - (big_r * big_r - (z - 40.0).powi(2)).sqrt();
    assert!((radius_between(p, 20.0, 30.0) - 45.0).abs() < 0.2);
    for z in [80.0, 120.0, 160.0, 190.0] {
        let r = radius_between(p, z - 0.5, z + 0.5);
        assert!((r - on_arc(z)).abs() < 0.3, "at {z}: {r} vs {}", on_arc(z));
    }
}

#[test]
fn an_arc_that_leans_past_level_is_refused() {
    let e = arc_vessel(&[("arc_top", 300.0), ("arc_start", 60.0), ("height", 60.0)]);
    assert!(e.errors().next().is_some());
    assert!(e.prints.is_empty());
}

#[test]
fn the_layer_test_steps_the_layer_height_band_by_band() {
    let v: Vec<(String, Literal)> = vec![
        ("test_bands".to_string(), Literal::Bool(true)),
        ("band_from".to_string(), Literal::Number(6.0)),
        ("band_to".to_string(), Literal::Number(8.0)),
        ("bands".to_string(), Literal::Number(3.0)),
        ("size".to_string(), Literal::Number(45.0)),
        ("height".to_string(), Literal::Number(210.0)),
        ("layer".to_string(), Literal::Number(6.0)),
        ("line".to_string(), Literal::Number(10.0)),
        ("flow".to_string(), Literal::Number(300.0)),
        ("bottom".to_string(), Literal::Text("open".into())),
    ];
    let e = evaluate(&set_values(TEMPLATE, &v).unwrap(), Quality::Final);
    assert!(
        e.errors().next().is_none(),
        "{:?}",
        e.errors().collect::<Vec<_>>()
    );
    let p = path(&e);
    // Each move's bead is extruded for its band's layer: 6, 7 and 8 mm.
    let layer_in = |lo: f64, hi: f64| {
        let l: Vec<f64> = (1..p.points.len())
            .filter(|&i| !p.travel[i] && p.points[i][2] > lo && p.points[i][2] < hi)
            .map(|i| p.bead_of(i).1)
            .collect();
        assert!(!l.is_empty());
        l.iter().sum::<f64>() / l.len() as f64
    };
    assert!((layer_in(20.0, 60.0) - 6.0).abs() < 1e-6);
    assert!((layer_in(80.0, 130.0) - 7.0).abs() < 1e-6);
    assert!((layer_in(150.0, 200.0) - 8.0).abs() < 1e-6);
}

/// The vessel with a waist, open-bottomed.
fn waist_vessel(curve: &str, values: &[(&str, f64)]) -> Evaluation {
    let mut v: Vec<(String, Literal)> = vec![
        ("profile_kind".to_string(), Literal::Text("waist".into())),
        ("waist_curve".to_string(), Literal::Text(curve.into())),
        ("bottom".to_string(), Literal::Text("open".into())),
    ];
    v.extend(
        values
            .iter()
            .map(|(k, x)| (k.to_string(), Literal::Number(*x))),
    );
    evaluate(&set_values(TEMPLATE, &v).unwrap(), Quality::Final)
}

const WAIST: [(&str, f64); 7] = [
    ("size", 39.0),
    ("waist_r", 32.0),
    ("waist_h", 60.0),
    ("arc_top", 48.0),
    ("height", 224.0),
    ("layer", 2.0),
    ("line", 6.0),
];

#[test]
fn the_waist_is_two_circles_upright_at_the_waist() {
    let e = waist_vessel("arcs", &WAIST);
    assert!(
        e.errors().next().is_none(),
        "{:?}",
        e.errors().collect::<Vec<_>>()
    );
    let p = path(&e);
    // Below: the circle upright at (32, 60) through (39, 0); above: through (48, 224).
    let r_lo = (7.0_f64.powi(2) + 60.0_f64.powi(2)) / 14.0;
    let r_hi = (16.0_f64.powi(2) + 164.0_f64.powi(2)) / 32.0;
    let on = |r: f64, z: f64| 32.0 + r - (r * r - (z - 60.0).powi(2)).sqrt();
    for (z, r) in [
        (20.0, r_lo),
        (40.0, r_lo),
        (60.0, r_lo),
        (120.0, r_hi),
        (200.0, r_hi),
    ] {
        let got = radius_between(p, z - 0.5, z + 0.5);
        assert!(
            (got - on(r, z)).abs() < 0.3,
            "at {z}: {got} vs {}",
            on(r, z)
        );
    }
    // The smooth curve also meets the waist at its radius.
    let s = waist_vessel("smooth", &WAIST);
    assert!((radius_between(path(&s), 59.5, 60.5) - 32.0).abs() < 0.3);
}

#[test]
fn a_waist_arc_that_turns_past_level_is_refused() {
    let e = waist_vessel(
        "arcs",
        &[("size", 60.0), ("waist_r", 5.0), ("waist_h", 10.0)],
    );
    assert!(e.errors().next().is_some());
    assert!(e.prints.is_empty());
}

#[test]
fn the_scalloped_rim_adds_level_layers_of_u_shapes_and_a_closing_layer() {
    let v = |cap: bool| -> Vec<(String, Literal)> {
        vec![
            ("bottom".to_string(), Literal::Text("open".into())),
            ("size".to_string(), Literal::Number(30.0)),
            ("height".to_string(), Literal::Number(60.0)),
            ("layer".to_string(), Literal::Number(0.6)),
            ("scallop_turns".to_string(), Literal::Number(2.0)),
            ("scallops".to_string(), Literal::Number(16.0)),
            ("scallop_reach".to_string(), Literal::Number(15.0)),
            ("scallop_gap".to_string(), Literal::Number(4.0)),
            ("scallop_cap".to_string(), Literal::Bool(cap)),
        ]
    };
    let e = evaluate(&set_values(TEMPLATE, &v(false)).unwrap(), Quality::Final);
    assert!(
        e.errors().next().is_none(),
        "{:?}",
        e.errors().collect::<Vec<_>>()
    );
    let p = path(&e);
    let r = |q: &[f64; 3]| q[0].hypot(q[1]);
    let printing = |i: usize| !p.travel[i] && p.flow[i] > 0.0;
    // The wall up to its top (60 mm) is as it was; two level layers of scallops above it, each at
    // its full reach all the way round: only ever out, to the reach, back to the wall between.
    let wall: Vec<f64> = (0..p.points.len())
        .filter(|&i| printing(i) && p.points[i][2] < 60.01)
        .map(|i| r(&p.points[i]))
        .collect();
    assert!(wall.iter().all(|x| (x - 30.0).abs() < 0.05));
    for z in [60.6, 61.2] {
        let ring: Vec<[f64; 3]> = (0..p.points.len())
            .filter(|&i| printing(i) && (p.points[i][2] - z).abs() < 1e-6)
            .map(|i| p.points[i])
            .collect();
        assert!(!ring.is_empty(), "no layer at {z}");
        let (lo, hi) = ring
            .iter()
            .map(r)
            .fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(x), b.max(x)));
        assert!(lo > 29.9 && lo < 30.1, "{lo}");
        assert!((hi - 45.0).abs() < 0.3, "{hi}");
        // 16 scallops, at full reach from the first.
        let mut outs = 0;
        let mut was_out = false;
        for q in &ring {
            let out = r(q) > 37.5;
            if out && !was_out {
                outs += 1;
            }
            was_out = out;
        }
        assert!((15..=17).contains(&outs), "{outs} at {z}");
        // Between them the line runs along the wall: 16 × 4 mm (a little less counted, the moves
        // into each scallop starting off the wall).
        let on_wall: f64 = ring
            .windows(2)
            .filter(|w| r(&w[0]) < 30.2 && r(&w[1]) < 30.2)
            .map(|w| (w[0][0] - w[1][0]).hypot(w[0][1] - w[1][1]))
            .sum();
        assert!(on_wall > 45.0 && on_wall < 70.0, "{on_wall}");
    }
    // With the cap, one plain layer above them, its extrusion ramping down to nothing.
    let e = evaluate(&set_values(TEMPLATE, &v(true)).unwrap(), Quality::Final);
    let p = path(&e);
    let cap: Vec<usize> = (0..p.points.len())
        .filter(|&i| !p.travel[i] && (p.points[i][2] - 61.8).abs() < 1e-6)
        .collect();
    assert!(cap.len() > 100);
    assert!(
        cap.iter()
            .all(|&i| (p.points[i][0].hypot(p.points[i][1]) - 30.0).abs() < 0.05)
    );
    let (first, last) = (cap[1], cap[cap.len() - 1]);
    assert!(p.flow[first] > 0.9, "{}", p.flow[first]);
    assert!(p.flow[last] < 0.05, "{}", p.flow[last]);
}
