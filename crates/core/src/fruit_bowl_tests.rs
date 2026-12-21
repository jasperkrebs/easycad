//! The Fruit bowl template (web/templates/fruit-bowl.easycad): a footed bowl in one vase line, open
//! through the middle, or with a bottom of flat spiral layers under the foot.

use crate::eval::{Evaluation, Quality, evaluate};
use crate::toolpath::Toolpath;
use easycad_lang::{Literal, set_values};

const BOWL: &str = include_str!("../../../fixtures/templates/fruit-bowl.easycad");

fn run(values: &[(&str, Literal)]) -> Evaluation {
    let v: Vec<(String, Literal)> = values
        .iter()
        .map(|(k, x)| (k.to_string(), x.clone()))
        .collect();
    evaluate(&set_values(BOWL, &v).unwrap(), Quality::Final)
}

fn path(e: &Evaluation) -> &Toolpath {
    &e.prints.first().expect("it prints").path
}

/// The printing moves (not travels, not the brim's).
fn printing(p: &Toolpath) -> Vec<usize> {
    (1..p.points.len())
        .filter(|&i| !p.travel[i] && !p.parts[usize::from(p.part[i])].aid)
        .collect()
}

#[test]
fn the_bowl_can_have_a_bottom() {
    let open = run(&[("brim", Literal::Bool(false))]);
    assert!(open.errors().next().is_none(), "{:?}", open.diagnostics);
    let p = path(&open);
    // Open: on the bed only the foot's ring (82 mm to the bead's middle).
    let inner = |p: &Toolpath, below: f64| {
        printing(p)
            .into_iter()
            .filter(|&i| p.points[i][2] <= below)
            .map(|i| p.points[i][0].hypot(p.points[i][1]))
            .fold(f64::MAX, f64::min)
    };
    assert!(inner(p, 2.6) > 70.0, "open: {}", inner(p, 2.6));

    // Two bottom layers: the bed covered to the middle (2.5 mm, then 2.5 more), then the wall
    // from their top, a layer higher than without.
    let e = run(&[
        ("brim", Literal::Bool(false)),
        ("bottom", Literal::Number(2.0)),
    ]);
    assert!(e.errors().next().is_none(), "{:?}", e.diagnostics);
    let q = path(&e);
    assert!(inner(q, 2.6) < 6.0, "first bottom layer: {}", inner(q, 2.6));
    let second: Vec<usize> = printing(q)
        .into_iter()
        .filter(|&i| (q.points[i][2] - 5.0).abs() < 1e-6)
        .collect();
    assert!(second.len() > 20, "a second layer at 5 mm");
    assert!(
        second
            .iter()
            .map(|&i| q.points[i][0].hypot(q.points[i][1]))
            .fold(f64::MAX, f64::min)
            < 6.0
    );
    // The bottom ends where the flat ring does, so the wall starts as from the ring; the only
    // extra travel is back to the middle for the second layer (a lift, a move, a drop).
    let travels = |p: &Toolpath| (1..p.points.len()).filter(|&i| p.travel[i]).count();
    assert_eq!(travels(q), travels(p) + 3);
    let top = |p: &Toolpath| {
        printing(p)
            .iter()
            .map(|&i| p.points[i][2])
            .fold(0.0, f64::max)
    };
    assert!(
        (top(q) - top(p) - 2.5).abs() < 0.01,
        "{} vs {}",
        top(q),
        top(p)
    );
}

#[test]
fn the_rim_can_be_scalloped() {
    // Two scalloped turns, 16 scallops reaching 15 mm: past the rim (247 mm to the bead's
    // middle) by up to 15 mm, only near the top; the turns below as drawn.
    let plain = run(&[("brim", Literal::Bool(false))]);
    let e = run(&[
        ("brim", Literal::Bool(false)),
        ("scallop_turns", Literal::Number(2.0)),
    ]);
    assert!(e.errors().next().is_none(), "{:?}", e.diagnostics);
    let (p, q) = (path(&plain), path(&e));
    let reach = |p: &Toolpath, lo: f64| {
        printing(p)
            .into_iter()
            .filter(|&i| p.points[i][2] >= lo)
            .map(|i| p.points[i][0].hypot(p.points[i][1]))
            .fold(0.0, f64::max)
    };
    let top = printing(q)
        .iter()
        .map(|&i| q.points[i][2])
        .fold(0.0, f64::max);
    let out = reach(q, 0.0) - reach(p, 0.0);
    assert!(out > 13.0 && out < 15.5, "reaches {out} mm past the rim");
    // Below the scalloped turns, nothing pushed out: the profile is level at the rim (upright), so
    // its turns rise a full layer there and two of them reach 5 mm down.
    let below = |p: &Toolpath| {
        printing(p)
            .into_iter()
            .filter(|&i| p.points[i][2] < top - 6.0)
            .map(|i| p.points[i][0].hypot(p.points[i][1]))
            .fold(0.0, f64::max)
    };
    assert!(
        (below(q) - below(p)).abs() < 0.5,
        "{} vs {}",
        below(q),
        below(p)
    );
}
