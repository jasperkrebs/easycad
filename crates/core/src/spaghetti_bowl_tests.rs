//! The Spaghetti bowl template: a clean circle and a loose turn outside it in every layer, in one
//! line, the loose turn drawn as random loops or printed from high above.

use crate::eval::{Quality, evaluate};
use crate::toolpath::Toolpath;
use easycad_lang::{Literal, set_values};

const BOWL: &str = include_str!("../../../fixtures/templates/spaghetti-bowl.easycad");

fn run(values: &[(&str, Literal)]) -> std::rc::Rc<Toolpath> {
    let v: Vec<(String, Literal)> = values
        .iter()
        .map(|(k, x)| (k.to_string(), x.clone()))
        .collect();
    let e = evaluate(&set_values(BOWL, &v).unwrap(), Quality::Final);
    assert!(e.diagnostics.is_empty(), "{:?}", e.diagnostics);
    e.prints.first().expect("it prints").path.clone()
}

/// The clean wall's radius (to the bead's middle) with the nozzle at `z`: 240 inside, a 176
/// bottom, 6 mm lines, 29 layers of 3 mm above the first.
fn wall(z: f64) -> f64 {
    let h = (123.0_f64.powi(2) - 88.0_f64.powi(2)).sqrt();
    let t = ((z - 3.0) / 87.0).clamp(0.0, 1.0);
    (123.0_f64.powi(2) - (h * (1.0 - t)).powi(2)).sqrt()
}

/// One line, a layer of 3 mm per circle, and nothing inside the clean wall above the bottom.
fn check(p: &Toolpath, raised: f64) {
    assert_eq!(p.travel.iter().filter(|&&t| t).count(), 1, "one line");
    assert_eq!(p.layer_starts.len(), 30);
    for q in p.points.iter().filter(|q| q[2] > 3.01) {
        let r = q[0].hypot(q[1]);
        assert!(r > wall(q[2] - raised) - 0.2, "inside the wall: {q:?}");
    }
    let end = p.points[p.points.len() - 1];
    assert!((end[0].hypot(end[1]) - 123.0).abs() < 0.01 && (end[2] - 90.0).abs() < 0.01);
}

#[test]
fn drawn_loops_are_one_line_and_repeat() {
    let p = run(&[]);
    check(&p, 1.5);
    assert_eq!(p.points, run(&[]).points, "the same pattern again");
    let other = run(&[("pattern", Literal::Number(2.0))]);
    check(&other, 1.5);
    assert_ne!(p.points, other.points);
}

#[test]
fn falling_plastic_prints_from_above_with_more() {
    let p = run(&[("outside", Literal::Text("falling plastic".into()))]);
    check(&p, 30.0);
    // Its last loose turn: 30 mm over its layer (the 29th, at 87), half as much plastic again.
    let top = (0..p.points.len())
        .max_by(|&a, &b| p.points[a][2].total_cmp(&p.points[b][2]))
        .unwrap();
    assert!(p.points[top][2] > 116.9 && p.points[top][2] < 120.1);
    assert!((p.bead_of(top).0 - 9.0).abs() < 0.01);
    // The first one lies on the bed.
    let first = p.points.iter().take_while(|q| q[2] < 3.01).count();
    assert!(first > 90, "{first}");
}

#[test]
fn the_clean_circles_rest_on_the_layer_below() {
    // The loose loops may hang (that's their look); the clean wall never does.
    let p = run(&[]);
    let (beads, _) = crate::deposit::simulate(&[&p], &[None], 1.0).expect("simulates");
    let mut clean = 0;
    for (i, q) in p.points.iter().enumerate().skip(1) {
        let k = ((q[2] - 3.0) / 3.0).round();
        let on_layer = (q[2] - 3.0 - 3.0 * k).abs() < 1e-6;
        if on_layer && (q[0].hypot(q[1]) - wall(q[2])).abs() < 0.01 {
            clean += 1;
            assert_eq!(
                beads[0].flags[i] & crate::deposit::UNSUPPORTED,
                0,
                "hangs in the air at {q:?}"
            );
        }
    }
    assert!(clean > 29 * 90, "{clean}");
}

#[test]
fn all_spaghetti_has_no_clean_circles() {
    let all = ("inside", Literal::Text("spaghetti".into()));
    let p = run(std::slice::from_ref(&all));
    assert_eq!(p.travel.iter().filter(|&&t| t).count(), 1, "one line");
    assert_eq!(p.layer_starts.len(), 37);
    // The wall's line runs to either side of the globe (its nozzle 1.5 mm up), within the reach.
    let off: Vec<f64> = p
        .points
        .iter()
        .filter(|q| q[2] > 7.0)
        .map(|q| q[0].hypot(q[1]) - wall(q[2] - 1.5))
        .collect();
    assert!(off.iter().all(|d| d.abs() < 11.0 + 0.5));
    let share =
        |f: &dyn Fn(f64) -> bool| off.iter().filter(|&&d| f(d)).count() as f64 / off.len() as f64;
    assert!(share(&|d| d > 2.0) > 0.2 && share(&|d| d < -2.0) > 0.2);
    // Its loops lie on the ones below often enough: no stretch in the air longer than 60 mm.
    let (beads, _) = crate::deposit::simulate(&[&p], &[None], 1.0).expect("simulates");
    let (mut span, mut longest) = (0.0_f64, 0.0_f64);
    for i in 1..p.points.len() {
        let (a, b) = (p.points[i - 1], p.points[i]);
        let hangs = beads[0].flags[i] & crate::deposit::UNSUPPORTED != 0;
        span = if hangs {
            span + (b[0] - a[0]).hypot(b[1] - a[1])
        } else {
            0.0
        };
        longest = longest.max(span);
    }
    assert!(longest < 60.0, "{longest}");

    // Falling: the nozzle high over the whole wall, the bottom and first turn on the bed.
    let q = run(&[all, ("outside", Literal::Text("falling plastic".into()))]);
    assert_eq!(q.travel.iter().filter(|&&t| t).count(), 1, "one line");
    let end = q.points.len() - 1;
    assert!((q.points[end][2] - 119.4).abs() < 0.01);
    assert!((q.bead_of(end).0 - 9.0).abs() < 0.01 && (q.bead_of(1).0 - 6.0).abs() < 0.01);
}
