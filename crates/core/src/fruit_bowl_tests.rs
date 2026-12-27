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
fn the_bowl_can_have_a_filleted_bottom() {
    let travels = |p: &Toolpath| (1..p.points.len()).filter(|&i| p.travel[i]).count();
    let open = run(&[("brim", Literal::Bool(false))]);
    assert!(open.errors().next().is_none(), "{:?}", open.diagnostics);
    let p = path(&open);
    assert_eq!(travels(p), 0, "open: the ring runs on into the wall");
    // Open: on the bed only the foot's ring (82 mm to the bead's middle).
    let on_bed = |p: &Toolpath| -> Vec<f64> {
        printing(p)
            .into_iter()
            .filter(|&i| (p.points[i][2] - 2.5).abs() < 1e-6)
            .map(|i| p.points[i][0].hypot(p.points[i][1]))
            .collect()
    };
    assert!(on_bed(p).iter().all(|r| *r > 70.0));

    // Fillet: a spiral from the middle out to 63.5 mm (10 inside the drawn foot 10 mm up, 73.5),
    // first_h on the bed, then the wall from its edge at the same height and full extrusion
    // (no ramp turn), stepping out and rounding up into the drawn foot: one line, as the Vessel.
    let e = run(&[
        ("brim", Literal::Bool(false)),
        ("bottom", Literal::Text("fillet".into())),
    ]);
    assert!(e.errors().next().is_none(), "{:?}", e.diagnostics);
    let q = path(&e);
    assert_eq!(travels(q), 0, "one line");
    let idx = printing(q);
    let first = q.points[idx[0]];
    assert!(
        first[0].hypot(first[1]) < 6.0,
        "starts in the middle: {first:?}"
    );
    // (The bottom's own part: the wall's opening turn starts at the same height.)
    let outer = idx
        .iter()
        .filter(|&&i| q.part[i] == q.part[idx[0]])
        .map(|&i| q.points[i][0].hypot(q.points[i][1]))
        .fold(0.0, f64::max);
    assert!((outer - 63.5).abs() < 0.3, "bottom out to {outer}");
    // No ramp: every move of the wall at full extrusion, the first starting where the bottom ends.
    let wall: Vec<usize> = idx
        .iter()
        .copied()
        .filter(|&i| q.part[i] != q.part[idx[0]])
        .collect();
    assert!(wall.iter().all(|&i| (q.flow[i] - 1.0).abs() < 1e-9));
    // The wall's first move leaves from the bottom's last point (on its circle, on its layer).
    let from = q.points[wall[0] - 1];
    assert!((from[0].hypot(from[1]) - outer).abs() < 0.1 && (from[2] - 2.5).abs() < 1e-6);
    // The wall carries on from the bottom's edge, stepping out about a line on its first turn
    // and less after, and meets the drawn profile (no fillet) 10 mm up.
    let wall_r_at = |p: &Toolpath, z: f64| {
        printing(p)
            .into_iter()
            .filter(|&i| (p.points[i][2] - z).abs() < 0.15)
            .map(|i| p.points[i][0].hypot(p.points[i][1]))
            .fold(0.0, f64::max)
    };
    let (f, d) = (wall_r_at(q, 12.5), wall_r_at(p, 12.5));
    assert!((f - d).abs() < 1.0, "at the fillet's top: {f} vs drawn {d}");
    // Its first turns step out from the spiral, closer than a line where they run flat.
    let step = wall_r_at(q, 3.07) - outer;
    assert!(step > 1.0 && step < 6.0, "first turn steps out {step}");
}

#[test]
fn the_bottom_can_have_a_hole_for_a_cord() {
    let with = |hole: f64, line: f64| {
        run(&[
            ("brim", Literal::Bool(false)),
            ("bottom", Literal::Text("fillet".into())),
            ("line", Literal::Number(line)),
            ("hole", Literal::Number(hole)),
        ])
    };
    let radii = |p: &Toolpath| -> Vec<f64> { p.points.iter().map(|q| q[0].hypot(q[1])).collect() };
    for line in [6.0, 9.0] {
        let closed = with(0.0, line);
        for hole in [5.0, 8.0, 10.0, 12.0, 15.0, 25.0, 40.0, 60.0] {
            let e = with(hole, line);
            assert!(e.errors().next().is_none(), "{:?}", e.diagnostics);
            let (p, q) = (path(&closed), path(&e));
            // The spiral starts half a line outside the hole and nothing on the bed is nearer.
            let r = radii(q);
            assert!((2.0 * r[0] - line - hole).abs() < 0.5, "{hole}: {}", r[0]);
            assert!(
                q.points
                    .iter()
                    .zip(&r)
                    .all(|(p, r)| p[2] > 3.0 || *r > q.points[0][0].hypot(q.points[0][1]) - 0.01)
            );
            // The rest is the closed bottom's own line, to the rim, with no travel.
            assert!((1..q.points.len()).all(|i| !q.travel[i]));
            let skip = p.points.len() - q.points.len();
            assert!(skip > 0);
            for i in 1..q.points.len() {
                for k in 0..3 {
                    assert!((q.points[i][k] - p.points[i + skip][k]).abs() < 1e-6);
                }
                assert!((q.flow[i] - p.flow[i + skip]).abs() < 1e-9);
            }
        }
    }
    // Wider than the bottom: a turn is left round it, and it says so.
    let e = with(200.0, 9.0);
    assert!(e.errors().next().is_none(), "{:?}", e.diagnostics);
    assert!(
        e.diagnostics
            .iter()
            .any(|d| d.message.contains("hole is as wide"))
    );
    assert!(path(&e).points[0][0].hypot(path(&e).points[0][1]) < 63.5 - 8.0);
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
        ("bottom", Literal::Text("fillet".into())),
        ("scalloped", Literal::Bool(true)),
        ("scallop_from", Literal::Number(60.0)),
    ]);
    assert!(e.errors().next().is_none(), "{:?}", e.diagnostics);
    let p = path(&e);
    let part = &p.parts[usize::from(p.part[*printing(p).last().unwrap()])];
    assert_eq!((part.width, part.layer), (12.0, 10.0));
}

/// 100 % is full on: `fan(level:)` takes 0 to 100, a `%` setting is 0 to 1 (it ran at 1 %).
#[test]
fn the_part_fan_runs_at_its_setting() {
    let levels = |e: &Evaluation| -> Vec<f64> {
        let fans = path(e).events.iter().filter_map(|ev| match ev.kind {
            crate::toolpath::EventKind::Fan(v) => Some(v),
            _ => None,
        });
        fans.collect()
    };
    let full = run(&[
        ("fan", Literal::Number(100.0)),
        ("fan_flat", Literal::Number(100.0)),
    ]);
    let top = levels(&full).into_iter().fold(0.0, f64::max);
    assert!((top - 100.0).abs() < 1e-6, "{top}");
}
