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
    // One line from the middle of the bottom into the wall: the layers take turns out and in,
    // the last ending at the wall's seam, each part printed on from the last. No travel at all,
    // with or without a bottom, any number of layers.
    let travels = |p: &Toolpath| (1..p.points.len()).filter(|&i| p.travel[i]).count();
    assert_eq!(travels(p), 0);
    assert_eq!(travels(q), 0);
    for b in [1.0, 3.0, 4.0] {
        let e = run(&[
            ("brim", Literal::Bool(false)),
            ("bottom", Literal::Number(b)),
        ]);
        assert_eq!(travels(path(&e)), 0, "{b} layers");
    }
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

/// The radius of the outermost point in each angle bucket of the turns between `lo` and `hi`.
fn crests(p: &Toolpath, lo: f64, hi: f64) -> Vec<f64> {
    let mut best = vec![0.0_f64; 72];
    for i in printing(p) {
        let q = p.points[i];
        if q[2] < lo || q[2] >= hi {
            continue;
        }
        let a = q[1].atan2(q[0]).to_degrees().rem_euclid(360.0);
        let k = ((a / 5.0) as usize).min(71);
        best[k] = best[k].max(q[0].hypot(q[1]));
    }
    best
}

#[test]
fn scallops_cross_from_a_height_up() {
    // Scallops from 100 mm up: past the wall by up to the reach there, nothing below.
    let plain = run(&[("brim", Literal::Bool(false))]);
    let on = |shift: f64| {
        run(&[
            ("brim", Literal::Bool(false)),
            ("scalloped", Literal::Bool(true)),
            ("scallop_from", Literal::Number(100.0)),
            ("scallop_shift", Literal::Number(shift)),
        ])
    };
    let e = on(0.5);
    assert!(e.errors().next().is_none(), "{:?}", e.diagnostics);
    let (p, q) = (path(&plain), path(&e));
    let reach = |p: &Toolpath, lo: f64, hi: f64| {
        printing(p)
            .into_iter()
            .filter(|&i| p.points[i][2] >= lo && p.points[i][2] < hi)
            .map(|i| p.points[i][0].hypot(p.points[i][1]))
            .fold(0.0, f64::max)
    };
    let out = reach(q, 110.0, 200.0) - reach(p, 110.0, 200.0);
    assert!(out > 12.0 && out < 15.5, "reaches {out} mm past the wall");
    assert!(
        (reach(q, 0.0, 99.0) - reach(p, 0.0, 99.0)).abs() < 1e-6,
        "below the height, as drawn"
    );
    // Two turns' crests, 50 % shifted: where one reaches out, the other is near the wall (they
    // cross); with 0 they stack, out in the same places.
    let turns = |e: &Evaluation| {
        let p = path(e);
        let plain = path(&plain);
        let (a, b) = (crests(p, 112.0, 113.0), crests(p, 116.0, 117.0));
        let (pa, pb) = (crests(plain, 112.0, 113.0), crests(plain, 116.0, 117.0));
        (0..72)
            .map(|k| ((a[k] - pa[k]) - (b[k] - pb[k])).abs())
            .fold(0.0, f64::max)
    };
    let stacked = turns(&on(0.0));
    let crossed = turns(&e);
    assert!(
        crossed > 5.0,
        "crossing: the turns differ by up to {crossed} mm"
    );
    assert!(
        stacked < crossed / 2.0,
        "stacked {stacked} vs crossed {crossed}"
    );
}

#[test]
fn the_bowl_prints_with_tall_wide_layers() {
    // An 8 mm nozzle's bead: 12 mm wide, 10 mm layers, with a bottom and scallops.
    let e = run(&[
        ("line", Literal::Number(12.0)),
        ("layer", Literal::Number(10.0)),
        ("first_h", Literal::Number(8.0)),
        ("bottom", Literal::Number(2.0)),
        ("scalloped", Literal::Bool(true)),
        ("scallop_from", Literal::Number(60.0)),
    ]);
    assert!(e.errors().next().is_none(), "{:?}", e.diagnostics);
    let p = path(&e);
    let part = &p.parts[usize::from(p.part[*printing(p).last().unwrap()])];
    assert_eq!((part.width, part.layer), (12.0, 10.0));
}

#[test]
fn the_bottoms_edge_is_the_foots_full_circle() {
    // Under the wall's first turn the bottom reaches the foot's circle (82 mm) all the way round:
    // rings, not a spiral whose last loop runs in by a line (within the chord tolerance, 0.1).
    let e = run(&[
        ("brim", Literal::Bool(false)),
        ("bottom", Literal::Number(1.0)),
    ]);
    let p = path(&e);
    let mut best = [0.0_f64; 36];
    for i in printing(p) {
        let q = p.points[i];
        if (q[2] - 2.5).abs() > 1e-6 {
            continue;
        }
        let a = q[1].atan2(q[0]).to_degrees().rem_euclid(360.0);
        best[((a / 10.0) as usize).min(35)] =
            best[((a / 10.0) as usize).min(35)].max(q[0].hypot(q[1]));
    }
    assert!(best.iter().all(|r| (r - 82.0).abs() <= 0.1), "{best:?}");
}
