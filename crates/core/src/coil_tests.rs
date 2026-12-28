//! The Coil template (web/templates/coil.easycad): the coil lamp printed as one vase spiral with a
//! band of weakly bonded layers ([coil.md](../../../docs/coil.md)), and the adhesion tests it prints
//! instead (`piece`) to find the settings for that band.

use crate::eval::{Evaluation, Quality, evaluate};
use crate::toolpath::Toolpath;
use easycad_lang::{Literal, set_values};

const COIL: &str = include_str!("../../../fixtures/templates/coil.easycad");

fn run(src: &str, values: &[(&str, Literal)]) -> Evaluation {
    let v: Vec<(String, Literal)> = values
        .iter()
        .map(|(k, x)| (k.to_string(), x.clone()))
        .collect();
    evaluate(&set_values(src, &v).unwrap(), Quality::Final)
}

fn n(x: f64) -> Literal {
    Literal::Number(x)
}

fn table(rows: &[[f64; 2]]) -> Literal {
    Literal::List(
        rows.iter()
            .map(|r| Literal::List(vec![n(r[0]), n(r[1])]))
            .collect(),
    )
}

fn path(e: &Evaluation) -> &Toolpath {
    &e.prints.first().expect("it prints").path
}

/// The printing moves' indices, the coil's own: not the brim's (a print aid).
fn printing(p: &Toolpath) -> Vec<usize> {
    (1..p.points.len())
        .filter(|&i| !p.travel[i] && !p.parts[usize::from(p.part[i])].aid)
        .collect()
}

/// How far a test's rows lift a point at nominal height `z`: every layer of row j `lift(j)` further
/// from the one below, so the rows below add their lift times their layers and the row being
/// printed adds its lift for each layer so far; the bonded layers carry the total on.
fn rows_lift(
    z: f64,
    base: f64,
    band: f64,
    gap: f64,
    layer: f64,
    rows: usize,
    lift: impl Fn(usize) -> f64,
) -> f64 {
    let zz = z - base;
    if zz <= 0.0 {
        return 0.0;
    }
    let period = band + gap;
    let k = (zz / period).floor() as usize;
    let done: f64 = (0..k.min(rows)).map(&lift).sum::<f64>() * band / layer;
    let now = if k < rows {
        lift(k) * ((zz - period * k as f64) / layer).clamp(0.0, band / layer)
    } else {
        0.0
    };
    done + now
}

#[test]
fn the_coil_is_one_spiral_with_no_seam() {
    let e = run(COIL, &[("release_lift", n(0.0))]);
    assert!(e.errors().next().is_none(), "{:?}", e.diagnostics);
    let p = path(&e);
    let moves = printing(p);
    assert!(moves.len() > 1000);
    // From one point to the next the line never climbs more than a fraction of a layer (2.5 mm):
    // no step where one turn ends and the next starts.
    let steepest = moves
        .windows(2)
        .map(|w| (p.points[w[1]][2] - p.points[w[0]][2]).abs())
        .fold(0.0, f64::max);
    assert!(steepest < 0.1, "a step of {steepest} mm");
    // Up to the printed height (700 mm), on whole layers.
    let top = moves.iter().map(|&i| p.points[i][2]).fold(0.0, f64::max);
    assert!((top - 700.0).abs() < 2.6, "top at {top}");
}

/// How long the turn starting at the first printing move above `z0` takes, in seconds: its moves'
/// lengths over their speeds, round until it's back to the same angle a layer higher.
fn turn_seconds(p: &Toolpath, z0: f64) -> f64 {
    let idx = printing(p);
    let k = idx
        .iter()
        .position(|&i| p.points[i][2] > z0)
        .expect("a point that high");
    let angle = |i: usize| p.points[i][1].atan2(p.points[i][0]);
    let (mut turned, mut t) = (0.0, 0.0);
    for w in idx[k..].windows(2) {
        let (a, b) = (p.points[w[0]], p.points[w[1]]);
        let d = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt();
        let part = &p.parts[usize::from(p.part[w[1]])];
        let (bw, bh) = (part.width, part.layer);
        let area = bw * bh - (1.0 - std::f64::consts::FRAC_PI_4) * bh * bh;
        let mm_s = part.flow.expect("the Coil prints at a set flow") / area * p.speed[w[1]];
        t += d / mm_s;
        let mut da = angle(w[1]) - angle(w[0]);
        if da > std::f64::consts::PI {
            da -= std::f64::consts::TAU;
        } else if da < -std::f64::consts::PI {
            da += std::f64::consts::TAU;
        }
        turned += da.abs();
        if turned >= std::f64::consts::TAU - 1e-9 {
            break;
        }
    }
    t
}

#[test]
fn the_lamp_releases_by_seconds_per_turn() {
    // The default lamp: 60 s a bonded turn, 140 s a released one (575..700 mm), whatever the
    // turn's width; the same bead everywhere, no lift.
    let e = run(COIL, &[]);
    assert!(e.errors().next().is_none(), "{:?}", e.diagnostics);
    let p = path(&e);
    for z in [100.0, 300.0, 500.0] {
        let t = turn_seconds(p, z);
        assert!((t - 60.0).abs() < 1.0, "bonded at {z}: {t} s");
    }
    for z in [600.0, 640.0] {
        let t = turn_seconds(p, z);
        assert!((t - 140.0).abs() < 2.0, "released at {z}: {t} s");
    }
    // A wider turn (the top flares to 58.5 mm) goes faster along the path, so it takes as long.
    let top = turn_seconds(p, 685.0);
    assert!((top - 140.0).abs() < 3.0, "flared top: {top} s");
    // No lift: one turn apart, a layer higher everywhere.
    let lifted = printing(p)
        .iter()
        .map(|&i| p.points[i][2])
        .fold(0.0, f64::max);
    assert!((lifted - 700.0).abs() < 2.6, "top at {lifted}");
}

#[test]
fn the_lamp_can_release_several_sections() {
    let e = run(
        COIL,
        &[("released", table(&[[200.0, 250.0], [400.0, 450.0]]))],
    );
    assert!(e.errors().next().is_none(), "{:?}", e.diagnostics);
    let p = path(&e);
    for (z, want) in [
        (150.0, 60.0),
        (220.0, 140.0),
        (320.0, 60.0),
        (420.0, 140.0),
        (550.0, 60.0),
    ] {
        let t = turn_seconds(p, z);
        assert!((t - want).abs() < 2.0, "at {z}: {t} s, want {want}");
    }
}

#[test]
fn the_lamps_bottom_runs_at_the_stems_flow() {
    // The stem (27.8 mm to the bead's middle, a 5.5 × 2.5 bead of 12.41 mm²) takes 60 s a turn:
    // 2π · 27.8 · 12.41 / 60 ≈ 36.1 mm³/s, so the bottom runs at that, not the 200 set.
    let e = run(COIL, &[("bottom", n(1.0))]);
    assert!(e.errors().next().is_none(), "{:?}", e.diagnostics);
    let p = path(&e);
    let bottom = p.parts[usize::from(p.part[printing(p)[0]])];
    let want = 2.0
        * std::f64::consts::PI
        * 27.8
        * (5.5 * 2.5 - (1.0 - std::f64::consts::FRAC_PI_4) * 6.25)
        / 60.0;
    let got = bottom.flow.expect("a set flow");
    assert!((got - want).abs() < 0.01, "{got} vs {want}");
    // Never past the flow setting.
    let e = run(COIL, &[("bottom", n(1.0)), ("flow", n(20.0))]);
    let p = path(&e);
    let bottom = p.parts[usize::from(p.part[printing(p)[0]])];
    assert_eq!(bottom.flow, Some(20.0));
}

#[test]
fn a_turn_too_wide_for_the_flow_takes_longer_and_says_so() {
    // At 20 mm³/s a turn of a 5.5 × 2.5 bead (12.41 mm²) about 27 mm out takes about
    // 2π · 27 · 12.41 / 20 ≈ 105 s: more than the 60 s asked and the 80 s it bonds up to.
    let e = run(COIL, &[("flow", n(20.0))]);
    let p = path(&e);
    let t = turn_seconds(p, 300.0);
    assert!(t > 100.0 && t < 110.0, "{t} s");
    let msg = format!("{:?}", e.diagnostics);
    assert!(msg.contains("too wide for the flow"), "{msg}");
    // Released turns set faster than slips-from warn too.
    let e = run(COIL, &[("turn_released", n(100.0))]);
    let msg = format!("{:?}", e.diagnostics);
    assert!(msg.contains("may not release"), "{msg}");
}

#[test]
fn a_wider_side_leans_the_turns_toward_it() {
    // The inside of the bend 40 mm, the outside 20, the inside toward +X: circles of 30 mm whose
    // centre sits 10 mm toward +X.
    let e = run(
        COIL,
        &[
            ("height", n(100.0)),
            ("inside", table(&[[0.0, 40.0], [1.0, 40.0]])),
            ("outside", table(&[[0.0, 20.0], [1.0, 20.0]])),
            ("released", Literal::List(vec![])),
        ],
    );
    assert!(e.errors().next().is_none(), "{:?}", e.diagnostics);
    let p = path(&e);
    let mid: Vec<usize> = printing(p)
        .into_iter()
        .filter(|&i| p.points[i][2] > 20.0 && p.points[i][2] < 80.0)
        .collect();
    let (lo, hi) = mid.iter().fold((f64::MAX, f64::MIN), |(lo, hi), &i| {
        (lo.min(p.points[i][0]), hi.max(p.points[i][0]))
    });
    assert!(
        (lo + 20.0).abs() < 0.2 && (hi - 40.0).abs() < 0.2,
        "x from {lo} to {hi}"
    );
}

#[test]
fn the_adhesion_ladder_steps_lift_and_extrusion_band_by_band() {
    let e = run(COIL, &[("piece", Literal::Text("ladder test".into()))]);
    assert!(e.errors().next().is_none(), "{:?}", e.diagnostics);
    let p = path(&e);
    let flat = run(
        COIL,
        &[
            ("piece", Literal::Text("ladder test".into())),
            ("lift_first", n(0.0)),
            ("lift_step", n(0.0)),
        ],
    );
    let q = path(&flat);
    assert_eq!(p.points.len(), q.points.len());
    // The defaults: a 20 mm fused base, then 6 test bands of 15 mm with 10 mm fused between,
    // every layer of band k 0.2 + 0.15 k mm further from the one below; the fused layers above
    // carry the total on, each as far from the last as ever.
    let want = |z: f64| rows_lift(z, 20.0, 15.0, 10.0, 2.5, 6, |j| 0.2 + 0.15 * j as f64);
    for k in 0..6 {
        let z0 = 20.0 + 25.0 * k as f64;
        let inside: Vec<usize> = printing(q)
            .into_iter()
            .filter(|&i| q.points[i][2] > z0 + 4.0 && q.points[i][2] < z0 + 11.0)
            .collect();
        assert!(!inside.is_empty());
        for i in inside {
            let (z, dz) = (q.points[i][2], p.points[i][2] - q.points[i][2]);
            assert!(
                (dz - want(z)).abs() < 1e-6,
                "band {k} at {z}: {dz}, not {}",
                want(z)
            );
        }
        // The fused band above it isn't lifted.
        let between: Vec<usize> = printing(q)
            .into_iter()
            .filter(|&i| q.points[i][2] > z0 + 18.0 && q.points[i][2] < z0 + 22.0)
            .collect();
        let total = rows_lift(z0 + 15.0, 20.0, 15.0, 10.0, 2.5, 6, |j| {
            0.2 + 0.15 * j as f64
        });
        for i in between {
            assert!(
                (p.points[i][2] - q.points[i][2] - total).abs() < 1e-9,
                "fused band {k} not carried on at {total}"
            );
        }
    }
}

#[test]
fn every_adhesion_test_prints() {
    for mode in ["ladder test", "grid test", "switch test", "tall test"] {
        let e = run(COIL, &[("piece", Literal::Text(mode.into()))]);
        assert!(e.errors().next().is_none(), "{mode}: {:?}", e.diagnostics);
        let p = path(&e);
        assert!(!p.points.is_empty(), "{mode} prints nothing");
        // A straight cylinder as wide as the lamp's stem (27.8 mm to the bead's middle).
        let r = printing(p)
            .into_iter()
            .map(|i| p.points[i][0].hypot(p.points[i][1]))
            .fold((f64::MAX, f64::MIN), |(lo, hi), r| (lo.min(r), hi.max(r)));
        assert!(
            (r.0 - 27.8).abs() < 0.3 && (r.1 - 27.8).abs() < 0.3,
            "{mode}: radius {r:?}"
        );
    }
}

#[test]
fn the_switch_test_uses_the_lamps_band_settings() {
    let e = run(
        COIL,
        &[
            ("piece", Literal::Text("switch test".into())),
            ("release_lift", n(0.5)),
        ],
    );
    let p = path(&e);
    // In the switching section (20..80 mm), the +Y half of each turn rides 0.5 mm higher than the
    // -Y half next to it.
    let highest_rise = printing(p)
        .windows(2)
        .filter(|w| p.points[w[0]][2] > 30.0 && p.points[w[0]][2] < 70.0)
        .map(|w| p.points[w[1]][2] - p.points[w[0]][2])
        .fold(0.0, f64::max);
    assert!((highest_rise - 0.5).abs() < 0.05, "rises {highest_rise} mm");
}

#[test]
fn the_coil_sketcher_fills_settings_the_template_has() {
    // The Coil Sketcher (web/coil-sketcher/) saves a Coil project by setting these in the
    // template's text: each must still be a setting there, or its value would be lost.
    let sketcher = include_str!("../../../web/coil-sketcher/index.html");
    let names: Vec<&str> = sketcher
        .split("setParam(t, '")
        .skip(1)
        .filter_map(|s| s.split('\'').next())
        .collect();
    assert!(names.len() >= 8, "found {names:?}");
    for name in names {
        let declared = COIL.lines().any(|l| {
            l.strip_prefix("param ")
                .and_then(|r| r.split('=').next())
                .is_some_and(|k| k.trim() == name)
        });
        assert!(
            declared,
            "the sketcher sets `{name}`, which the template doesn't have"
        );
    }
}

/// A list setting's rows as written, each as long as it is.
fn rows(rows: &[&[f64]]) -> Literal {
    Literal::List(
        rows.iter()
            .map(|r| Literal::List(r.iter().map(|&x| n(x)).collect()))
            .collect(),
    )
}

/// The largest distance from the Z axis of the printed turns between two heights.
fn widest(p: &crate::toolpath::Toolpath, z0: f64, z1: f64) -> f64 {
    printing(p)
        .into_iter()
        .filter(|&i| p.points[i][2] > z0 && p.points[i][2] < z1)
        .map(|i| p.points[i][0].hypot(p.points[i][1]))
        .fold(0.0, f64::max)
}

#[test]
fn a_profile_row_can_be_a_corner_or_have_its_own_tangents() {
    // A 100 mm cylinder of 30 mm with a bulge to 50 mm at half height, both sides alike.
    let lamp = |middle: &[f64]| {
        let t = rows(&[&[0.0, 30.0], middle, &[1.0, 30.0]]);
        run(
            COIL,
            &[
                ("height", n(100.0)),
                ("inside", t.clone()),
                ("outside", t),
                ("released", Literal::List(vec![])),
            ],
        )
    };
    let smooth = lamp(&[0.5, 50.0]);
    let corner = lamp(&[0.5, 50.0, 1.0]);
    let full = lamp(&[0.5, 50.0, 2.0, 0.0, 0.0, 0.5, 0.5]);
    for e in [&smooth, &corner, &full] {
        assert!(e.errors().next().is_none(), "{:?}", e.diagnostics);
    }
    let (smooth, corner, full) = (path(&smooth), path(&corner), path(&full));
    // All reach about the bulge's 50 mm at half height (the nearest turn to it).
    for p in [smooth, corner, full] {
        assert!(
            (widest(p, 45.0, 55.0) - 50.0).abs() < 1.5,
            "{}",
            widest(p, 45.0, 55.0)
        );
    }
    // Just below the middle the corner is already narrowing (a point), the smooth bulge is
    // round, and long level tangents keep it wide longer.
    let below = |p| widest(p, 38.0, 40.0);
    assert!(
        below(corner) < below(smooth) && below(smooth) < below(full),
        "{} {} {}",
        below(corner),
        below(smooth),
        below(full)
    );
}

#[test]
fn the_grid_test_lifts_each_row_and_gives_each_part_its_own_plastic() {
    let grid = |extra: &[(&str, Literal)]| {
        let mut v = vec![("piece", Literal::Text("grid test".into()))];
        v.extend(extra.iter().cloned());
        run(COIL, &v)
    };
    let e = grid(&[]);
    assert!(e.errors().next().is_none(), "{:?}", e.diagnostics);
    let plain = grid(&[
        ("lift_from", n(0.0)),
        ("lift_to", n(0.0)),
        ("plastic_from", n(100.0)),
        ("plastic_to", n(100.0)),
        ("mark", Literal::Bool(false)),
    ]);
    let (p, q) = (path(&e), path(&plain));
    assert_eq!(p.points.len(), q.points.len());
    // The defaults: a 20 mm base, six rows of 15 mm with 10 mm bonded between, lifting 0.3 to
    // 1.8 mm (0.3 a row); four parts round each turn at 100, 95, 90, 85 % plastic.
    let mut seen = [false; 4];
    for k in 0..6 {
        let z0 = 20.0 + 25.0 * k as f64;
        for i in printing(q) {
            let z = q.points[i][2];
            if !(z > z0 + 4.0 && z < z0 + 11.0) {
                continue;
            }
            let dz = p.points[i][2] - z;
            let want = rows_lift(z, 20.0, 15.0, 10.0, 2.5, 6, |j| 0.3 + 0.3 * j as f64);
            assert!((dz - want).abs() < 1e-6, "row {k} at {z}: {dz}, not {want}");
            let a = q.points[i][1]
                .atan2(q.points[i][0])
                .to_degrees()
                .rem_euclid(360.0);
            // Away from the parts' edges: part j covers j·90° to (j+1)·90° from +X.
            if a % 90.0 > 5.0 && a % 90.0 < 85.0 {
                let j = (a / 90.0) as usize;
                let want = 1.0 - 0.05 * j as f64;
                assert!(
                    (p.flow[i] / q.flow[i] - want).abs() < 1e-6,
                    "row {k} at {a}°: {}",
                    p.flow[i] / q.flow[i]
                );
                seen[j] = true;
            }
        }
        // The bonded layers between rows carry the rows' total on (each as far from the last as
        // ever) and aren't thinner (away from the mark).
        let total = rows_lift(z0 + 15.0, 20.0, 15.0, 10.0, 2.5, 6, |j| {
            0.3 + 0.3 * j as f64
        });
        for i in printing(q) {
            let z = q.points[i][2];
            let a = q.points[i][1]
                .atan2(q.points[i][0])
                .to_degrees()
                .rem_euclid(360.0);
            if z > z0 + 18.0 && z < z0 + 22.0 && a > 30.0 {
                assert!((p.points[i][2] - z - total).abs() < 1e-9);
                assert!((p.flow[i] - q.flow[i]).abs() < 1e-9, "at {z}, {a}°");
            }
        }
    }
    assert_eq!(seen, [true; 4]);
    // The mark: a thicker bead in the bonded layers just after +X, not in the first layers.
    let marked: Vec<usize> = printing(q)
        .into_iter()
        .filter(|&i| p.flow[i] > q.flow[i] * 1.3)
        .collect();
    assert!(!marked.is_empty());
    // It goes slower by as much, so its flow (plastic per mm × speed) stays the wall's.
    for &i in &marked {
        let ratio = p.flow[i] * p.speed_factor(i) / (q.flow[i] * q.speed_factor(i));
        assert!(
            (ratio - 1.0).abs() < 1e-6,
            "the mark's flow is {ratio} × the wall's"
        );
    }
    for &i in &marked {
        let a = q.points[i][1]
            .atan2(q.points[i][0])
            .to_degrees()
            .rem_euclid(360.0);
        assert!(
            a < 20.0 && q.points[i][2] > 5.0,
            "mark at {a}°, z {}",
            q.points[i][2]
        );
    }
    // Switching early moves the parts' edges back along the path: the 95 % part now starts
    // before 90° (by 30 mm on the 27.8 mm stem, about 62°).
    let early = grid(&[("switch_early", n(30.0)), ("mark", Literal::Bool(false))]);
    let r = path(&early);
    let at_70 = printing(q).into_iter().find(|&i| {
        let a = q.points[i][1].atan2(q.points[i][0]).to_degrees();
        q.points[i][2] > 26.0 && q.points[i][2] < 31.0 && (a - 70.0).abs() < 2.0
    });
    let i = at_70.expect("a point at 70° in the first row");
    assert!(
        (r.flow[i] / q.flow[i] - 0.95).abs() < 1e-6,
        "{}",
        r.flow[i] / q.flow[i]
    );
}

#[test]
fn every_released_layer_sits_further_from_the_one_below() {
    // The tall test (its weak section 20..320 mm): one turn apart in it, the same place round
    // prints a layer plus the lift higher (2.5 + 0.6 mm); below it, a layer higher; its top
    // 120 layers × 0.6 higher.
    let tall = Literal::Text("tall test".into());
    let e = run(COIL, &[("piece", tall.clone())]);
    let plain = run(COIL, &[("piece", tall), ("release_lift", n(0.0))]);
    let (p, q) = (path(&e), path(&plain));
    let idx = printing(q);
    let turn_at = |z0: f64| {
        let i = *idx
            .iter()
            .find(|&&i| q.points[i][2] > z0)
            .expect("a point at that height");
        let j = *idx
            .iter()
            .find(|&&j| q.points[j][2] > q.points[i][2] + 2.5 - 1e-6)
            .expect("a turn above");
        (
            p.points[j][2] - p.points[i][2],
            q.points[j][2] - q.points[i][2],
        )
    };
    let (gap, plain_gap) = turn_at(200.0);
    assert!((plain_gap - 2.5).abs() < 0.02, "{plain_gap}");
    assert!((gap - plain_gap - 0.6).abs() < 1e-6, "{gap} vs {plain_gap}");
    let (gap, plain_gap) = turn_at(10.0);
    assert!((gap - plain_gap).abs() < 1e-9);
    let top_p = idx.iter().map(|&i| p.points[i][2]).fold(0.0, f64::max);
    let top_q = idx.iter().map(|&i| q.points[i][2]).fold(0.0, f64::max);
    assert!((top_p - top_q - 72.0).abs() < 1e-6, "{top_p} vs {top_q}");
}

#[test]
fn the_first_layer_lies_on_the_bed() {
    // The opening turn climbs from the bed to the first layer while the plastic ramps up, so the
    // first full bead sits on the bed, a layer thick (it began a layer up, in the air: 2 Dec 2026).
    for piece in ["lamp", "grid test"] {
        let e = run(
            COIL,
            &[
                ("piece", Literal::Text(piece.into())),
                ("start", Literal::Text("ramp".into())),
            ],
        );
        let p = path(&e);
        let idx = printing(p);
        let first = p.points[idx[0]][2];
        assert!(first.abs() < 0.05, "{piece}: starts at {first}");
        // A turn later, at full plastic, the nozzle is one layer (2.5 mm) up.
        let full = idx
            .iter()
            .find(|&&i| p.flow[i] > 0.999)
            .copied()
            .expect("full plastic");
        assert!(
            (p.points[full][2] - 2.5).abs() < 0.1,
            "{piece}: full at {}",
            p.points[full][2]
        );
        // Nothing in the first turns hangs: the simulation finds them on the bed (the grid's top
        // rows, lifted far apart on purpose, may).
        let (b, _) = crate::deposit::simulate(&[p], &[None], 1.0).expect("simulates");
        for &i in idx.iter().filter(|&&i| p.points[i][2] < 7.5) {
            assert_eq!(
                b[0].flags[i] & crate::deposit::UNSUPPORTED,
                0,
                "{piece}: hangs at {:?}",
                p.points[i]
            );
        }
    }
}

#[test]
fn too_much_lift_says_so() {
    // 5 mm a layer over the tall test's 300 mm of 2.5 mm layers would lift the top 600 mm.
    let e = run(
        COIL,
        &[
            ("piece", Literal::Text("tall test".into())),
            ("release_lift", n(5.0)),
        ],
    );
    let msg = format!("{:?}", e.errors().collect::<Vec<_>>());
    assert!(msg.contains("adds up to more than 500 mm"), "{msg}");
}

#[test]
fn the_first_layer_can_be_a_flat_ring() {
    // The default: one flat ring at the first layer's height, then the spiral from its top.
    let e = run(COIL, &[("first_h", n(2.0)), ("first_extrusion", n(110.0))]);
    assert!(e.errors().next().is_none(), "{:?}", e.diagnostics);
    let p = path(&e);
    let idx = printing(p);
    // The ring: every move of its first turn at 2 mm, with 110 % of a 2 mm bead's plastic.
    let ring: Vec<usize> = idx
        .iter()
        .copied()
        .take_while(|&i| p.points[i][2] < 2.0 + 1e-6)
        .collect();
    assert!(ring.len() > 100, "{}", ring.len());
    assert!(ring.iter().all(|&i| (p.points[i][2] - 2.0).abs() < 1e-6));
    assert!(
        ring.iter()
            .skip(2)
            .take(ring.len() - 8)
            .all(|&i| (p.flow[i] - 1.1).abs() < 1e-6),
        "{:?}",
        ring.iter().map(|&i| p.flow[i]).take(5).collect::<Vec<_>>()
    );
    // Then the spiral, a layer (2.5 mm) up from the ring a turn later, its plastic ramping up at
    // an even speed (no steady start: no rush while the bead is thin); nothing in the first turns
    // hangs or ploughs into the ring.
    let (b, _) = crate::deposit::simulate(&[p], &[None], 1.0).expect("simulates");
    let bad = crate::deposit::UNSUPPORTED | crate::deposit::COLLISION;
    // The ring's last bead width runs out to nothing as it closes onto its own start; the
    // simulation still counts the nozzle passing over that start as ploughing, so the ring is
    // left out here: the spiral above it is what's checked.
    let ring_ends = ring.last().copied().unwrap_or(0);
    for &i in idx
        .iter()
        .filter(|&&i| i > ring_ends && p.points[i][2] < 8.0)
    {
        assert_eq!(
            b[0].flags[i] & bad,
            0,
            "flagged {} at {:?}",
            b[0].flags[i],
            p.points[i]
        );
    }
    let speeds: Vec<f64> = idx
        .iter()
        .filter(|&&i| p.points[i][2] > 2.0 + 1e-6 && p.points[i][2] < 4.5)
        .map(|&i| p.speed_factor(i))
        .collect();
    let (lo, hi) = speeds
        .iter()
        .fold((f64::MAX, 0.0f64), |(a, b), &v| (a.min(v), b.max(v)));
    // Even (the lamp's speed follows the turn's width for its seconds per turn, so it changes
    // only as slowly as the shape does).
    assert!((hi - lo) / hi < 1e-4, "speeds {lo}..{hi}");
    let after = idx
        .iter()
        .find(|&&i| p.points[i][2] > 4.49)
        .copied()
        .expect("the spiral");
    assert!(p.points[after][2] < 4.6);
}

#[test]
fn the_start_has_a_brim() {
    // By default 4 rings of the wall's bead (5.5 mm) at the first layer's height (2.5 mm),
    // outermost first, before the coil: the innermost touching the first ring, round the stem.
    let e = run(COIL, &[]);
    let p = path(&e);
    let brim: Vec<usize> = (1..p.points.len())
        .filter(|&i| !p.travel[i] && p.parts[usize::from(p.part[i])].aid)
        .collect();
    assert!(!brim.is_empty());
    let first_coil = printing(p)[0];
    assert!(
        brim.iter().all(|&i| i < first_coil),
        "the brim prints first"
    );
    assert!(brim.iter().all(|&i| (p.points[i][2] - 2.5).abs() < 1e-9));
    let mut radii: Vec<f64> = brim
        .iter()
        .map(|&i| p.points[i][0].hypot(p.points[i][1]))
        .collect();
    radii.sort_by(f64::total_cmp);
    radii.dedup_by(|a, b| (*a - *b).abs() < 0.5);
    assert_eq!(radii.len(), 4, "{radii:?}");
    // The stem's bead middle is at 27.8 mm: rings at 27.8 + 5.5 k, k = 1..4.
    for (k, r) in radii.iter().enumerate() {
        let want = 27.8 + 5.5 * (k + 1) as f64;
        assert!((r - want).abs() < 0.3, "ring {k}: {r}, not {want}");
    }
    // Off: no brim at all.
    let bare = run(COIL, &[("brim", Literal::Bool(false))]);
    let q = path(&bare);
    assert!((1..q.points.len()).all(|i| !q.parts[usize::from(q.part[i])].aid));
}

/// The owner's first PLA test (11 Dec 2026): a 60 mm ladder on a one-layer bottom, three layers a
/// band, only the nozzle rising (0 mm, then 0.5 mm more each band), 3 × 5 mm bead.
fn pla_ladder() -> Vec<(&'static str, Literal)> {
    vec![
        ("piece", Literal::Text("ladder test".into())),
        ("test_d", n(60.0)),
        ("base", n(10.0)),
        ("bands", n(8.0)),
        ("band_layers", n(3.0)),
        ("gap", n(0.0)),
        ("lift_first", n(0.0)),
        ("lift_step", n(0.5)),
        ("extrusion_first", n(100.0)),
        ("extrusion_step", n(0.0)),
        ("layer", n(3.0)),
        ("line", n(5.0)),
        ("flow", n(100.0)),
        ("bottom", n(1.0)),
        ("first_h", n(3.0)),
        ("brim", Literal::Bool(false)),
    ]
}

/// Where the coil's own moves cross angle `a` (radians, from +X), turn by turn: their heights.
fn heights_at(p: &Toolpath, a: f64) -> Vec<f64> {
    let idx = printing(p);
    let mut out = Vec::new();
    for w in idx.windows(2) {
        let (i, j) = (w[0], w[1]);
        if j != i + 1 {
            continue;
        }
        let (p0, p1) = (p.points[i], p.points[j]);
        if p0[0].hypot(p0[1]) < 20.0 {
            continue; // the bottom's spiral, not the wall
        }
        let (a0, a1) = (p0[1].atan2(p0[0]), p1[1].atan2(p1[0]));
        let d = (a1 - a0 + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)
            - std::f64::consts::PI;
        let t = ((a - a0 + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)
            - std::f64::consts::PI)
            / d;
        if d > 0.0 && (0.0..1.0).contains(&t) {
            out.push(p0[2] + t * (p1[2] - p0[2]));
        }
    }
    out
}

#[test]
fn a_test_can_be_as_wide_as_set() {
    let e = run(COIL, &pla_ladder());
    let p = path(&e);
    // 60 mm outside: the bead's middle half a line in, 27.5 mm from the axis.
    let walls: Vec<f64> = printing(p)
        .iter()
        .map(|&i| p.points[i])
        .filter(|q| q[2] > 20.0)
        .map(|q| q[0].hypot(q[1]))
        .collect();
    assert!(
        walls.iter().all(|&r| (r - 27.5).abs() < 0.01),
        "{:?}",
        walls.first()
    );
    // 0: as wide as the lamp's stem, as before.
    let mut v = pla_ladder();
    v.retain(|(k, _)| *k != "test_d");
    let e = run(COIL, &v);
    let r = path(&e).points[*printing(path(&e)).last().unwrap()];
    assert!((r[0].hypot(r[1]) - 27.8).abs() < 0.01);
}

#[test]
fn bands_can_be_counted_in_layers() {
    // Three layers a band at 3 mm: the gap to the turn below is 3.0 through the base and band 1,
    // then 0.5 mm more each band, three turns each.
    let e = run(COIL, &pla_ladder());
    let hs = heights_at(path(&e), 1.0);
    let gaps: Vec<f64> = hs.windows(2).map(|w| w[1] - w[0]).collect();
    // The last turn of each band (where the whole turn is at the band's lift).
    let want = [3.0, 3.5, 4.0, 4.5, 5.0, 5.5, 6.0, 6.5];
    for (b, g) in want.iter().enumerate() {
        // gaps[0] is the opening turn climbing off the bottom; the base's and band 1's turns at
        // 3.0 mm follow, then three a band: band b's last at 5 + 3b.
        let last = 5 + 3 * b;
        assert!(
            (gaps[last] - g).abs() < 0.02,
            "band {b}: {} (all: {gaps:?})",
            gaps[last]
        );
    }
    assert_eq!(gaps.len(), 27, "{gaps:?}");
}

#[test]
fn a_test_can_have_a_bottom() {
    let e = run(COIL, &pla_ladder());
    let p = path(&e);
    let idx = printing(p);
    let first = p.points[idx[0]];
    // The bottom: from the middle, on the bed (the nozzle first_h up), out to the wall's circle.
    assert!(first[0].hypot(first[1]) < 2.0, "{first:?}");
    let bottom: Vec<[f64; 3]> = idx
        .iter()
        .map(|&i| p.points[i])
        .take_while(|q| (q[2] - 3.0).abs() < 1e-6)
        .collect();
    assert!(bottom.len() > 50);
    let outer = bottom
        .iter()
        .map(|q| q[0].hypot(q[1]))
        .fold(0.0_f64, f64::max);
    assert!((outer - 27.5).abs() < 0.01, "{outer}");
    // Rings a line apart, so it's closed: every 5 mm out from the middle has a ring.
    for r in [5.0, 10.0, 15.0, 20.0, 25.0] {
        assert!(
            bottom.iter().any(|q| (q[0].hypot(q[1]) - r).abs() < 2.6),
            "{r}"
        );
    }
    // The wall starts on it and climbs: the first turn's top is a layer over the bottom.
    let hs = heights_at(p, 1.0);
    assert!((hs[0] - 3.0).abs() < 3.0 && hs[1] > hs[0]);
    // Two layers of bottom: the second a layer above the first.
    let mut v = pla_ladder();
    v.retain(|(k, _)| *k != "bottom");
    v.push(("bottom", n(2.0)));
    let e = run(COIL, &v);
    let p = path(&e);
    let zs: Vec<f64> = printing(p)
        .iter()
        .map(|&i| p.points[i])
        .filter(|q| q[0].hypot(q[1]) < 2.0)
        .map(|q| q[2])
        .collect();
    assert!(
        zs.iter().any(|&z| (z - 3.0).abs() < 1e-6) && zs.iter().any(|&z| (z - 6.0).abs() < 1e-6),
        "{zs:?}"
    );
}

#[test]
fn the_bottom_can_curve_into_the_wall() {
    // Bruno's neck test (28 Dec 2026): Ø100, 5 × 9 mm bead, a 10 mm fillet (two layers of wall).
    let with = |fillet: f64| {
        let v = [
            ("piece", Literal::Text("ladder test".into())),
            ("test_d", n(100.0)),
            ("base", n(25.0)),
            ("bands", n(1.0)),
            ("band_layers", n(12.0)),
            ("gap", n(20.0)),
            ("lift_first", n(0.0)),
            ("lift_step", n(0.0)),
            ("extrusion_first", n(85.0)),
            ("extrusion_step", n(0.0)),
            ("layer", n(5.0)),
            ("line", n(9.0)),
            ("flow", n(142.0)),
            ("bottom", n(1.0)),
            ("first_h", n(5.0)),
            ("start_min", n(20.0)),
            ("brim", Literal::Bool(false)),
            ("fillet", n(fillet)),
        ];
        path(&run(COIL, &v)).clone()
    };
    let p = with(10.0);
    let idx = printing(&p);
    // One line from the middle to the top, at full plastic all through the base: no change of flow.
    assert!((1..p.points.len()).all(|i| !p.travel[i]));
    for &i in &idx {
        if p.points[i][2] < 24.9 {
            // The plastic itself: the bead's own height times its share, always a whole bead's.
            let bead = |w: f64, h: f64| w * h - (1.0 - std::f64::consts::FRAC_PI_4) * h * h;
            let laid = p.area(i) * p.flow[i];
            assert!(
                (laid / bead(9.0, 5.0) - 1.0).abs() < 0.02,
                "{:?}: {laid} mm²",
                p.points[i]
            );
        }
    }
    let r = |q: [f64; 3]| q[0].hypot(q[1]);
    // The bottom ends the fillet inside the wall's 45.5 mm, and the wall stands from 10 mm over it.
    let flat = idx
        .iter()
        .map(|&i| p.points[i])
        .filter(|q| q[2] < 5.0 + 1e-6);
    assert!((flat.map(r).fold(0.0_f64, f64::max) - 35.5).abs() < 0.05);
    let wall: Vec<[f64; 3]> = idx
        .iter()
        .map(|&i| p.points[i])
        .filter(|q| q[2] >= 15.0)
        .collect();
    assert!(wall.iter().all(|&q| (r(q) - 45.5).abs() < 0.05));
    assert!((wall.last().expect("a wall")[2] - 110.0).abs() < 1e-6);
    // Never more than a bead from the turn before (across: a line; up: a layer), nor much less.
    let mut turns: Vec<[f64; 2]> = Vec::new();
    for w in idx.windows(2) {
        let (a, b) = (p.points[w[0]], p.points[w[1]]);
        let (s, t) = (a[1] - 1e-4 * a[0], b[1] - 1e-4 * b[0]);
        if b[0] < -8.0 && s > 0.0 && t <= 0.0 {
            turns.push([r(b), b[2]]);
        }
    }
    for w in turns.windows(2).filter(|w| w[1][1] < 25.0) {
        let step = ((w[1][0] - w[0][0]) / 9.0).hypot((w[1][1] - w[0][1]) / 5.0);
        assert!(
            (0.6..1.25).contains(&step),
            "{step} at {:?} (all: {turns:?})",
            w[1]
        );
    }
    // 0: the square edge, as before.
    let square = with(0.0);
    let edge = printing(&square)
        .iter()
        .map(|&i| square.points[i])
        .filter(|q| q[2] < 5.0 + 1e-6)
        .map(r)
        .fold(0.0_f64, f64::max);
    assert!((edge - 45.5).abs() < 0.01);
}

#[test]
fn a_small_fillet_is_one_step_at_an_even_flow() {
    // Bruno's desk lamp test (29 Dec 2026): Ø74, 4 × 6 mm bead, a 3 mm fillet. One turn takes the
    // line from the bottom's edge, half a line inside the wall, up onto it; the flow stays the
    // stem's from the bottom's middle into the wall.
    let row = |u: f64| Literal::List(vec![n(u), n(33.5), n(1.0)]);
    let side = Literal::List(vec![row(0.0), row(1.0)]);
    let e = run(
        COIL,
        &[
            ("height", n(248.0)),
            ("inside", side.clone()),
            ("outside", side),
            ("released", table(&[[100.0, 148.0]])),
            ("turn_bonded", n(55.0)),
            ("turn_released", n(150.0)),
            ("layer", n(4.0)),
            ("line", n(6.0)),
            ("flow", n(100.0)),
            ("bottom", n(1.0)),
            ("first_h", n(4.0)),
            ("fillet", n(3.0)),
            ("brim", Literal::Bool(false)),
        ],
    );
    let p = path(&e);
    let r = |q: [f64; 3]| q[0].hypot(q[1]);
    let low: Vec<usize> = printing(p)
        .into_iter()
        .filter(|&i| p.points[i][2] < 60.0)
        .collect();
    for &i in &low {
        let part = &p.parts[usize::from(p.part[i])];
        let full =
            part.width * part.layer - (1.0 - std::f64::consts::FRAC_PI_4) * part.layer * part.layer;
        let mm_s = part.flow.expect("a set flow") / full * p.speed[i];
        let mm3_s = p.area(i) * p.flow[i] * mm_s;
        assert!(
            (mm3_s - 78.7).abs() < 3.0,
            "{:?}: {mm3_s} mm³/s",
            p.points[i]
        );
    }
    let edge = low
        .iter()
        .map(|&i| p.points[i])
        .filter(|q| q[2] < 4.0 + 1e-6)
        .map(r)
        .fold(0.0_f64, f64::max);
    assert!((edge - 30.5).abs() < 0.05, "{edge}");
    assert!(
        low.iter()
            .map(|&i| p.points[i])
            .filter(|q| q[2] >= 8.0)
            .all(|q| (r(q) - 33.5).abs() < 0.05)
    );
}

#[test]
fn the_wall_can_start_with_some_plastic() {
    // 50 %: where the wall climbs off the bottom it lays at least half a bead, then the climb's
    // own share once that's more; the rest of the wall unchanged.
    let flows = |extra: Option<f64>| {
        let mut v = pla_ladder();
        if let Some(m) = extra {
            v.push(("start_min", n(m)));
        }
        let e = run(COIL, &v);
        let p = path(&e).clone();
        printing(&p)
            .iter()
            .filter(|&&i| p.points[i][2] > 3.0 + 1e-6 && p.points[i][2] < 6.0)
            .map(|&i| (p.points[i][2], p.flow[i]))
            .collect::<Vec<_>>()
    };
    let before = flows(None);
    let after = flows(Some(50.0));
    assert_eq!(before.len(), after.len());
    assert!(before.first().unwrap().1 < 0.1, "{:?}", before.first());
    for ((z, f0), (_, f1)) in before.iter().zip(&after) {
        assert!((f1 - f0.max(0.5)).abs() < 0.03, "z {z}: {f0} → {f1}");
    }
}

#[test]
fn the_ladder_can_slow_down_each_band() {
    // The same bead, each band slower: 100 %, then 10 % less each band; the base at the wall's.
    let speeds = |v: Vec<(&'static str, Literal)>| {
        let e = run(COIL, &v);
        let p = path(&e).clone();
        printing(&p)
            .iter()
            .filter(|&&i| p.points[i][0].hypot(p.points[i][1]) > 20.0)
            .map(|&i| (p.points[i][2], p.speed[i], p.flow[i]))
            .collect::<Vec<_>>()
    };
    let mut v = pla_ladder();
    v.retain(|(k, _)| *k != "lift_step");
    v.push(("lift_step", n(0.0)));
    let before = speeds(v.clone());
    v.push(("speed_first", n(100.0)));
    v.push(("speed_step", n(10.0)));
    let after = speeds(v);
    assert_eq!(before.len(), after.len());
    // Base (below 10 mm from the bed): unchanged. Band k (3 layers of 3 mm each, from z 10):
    // 1 − 0.1 k of before, the extrusion per mm the same.
    for ((z, s0, f0), (_, s1, f1)) in before.iter().zip(&after) {
        assert!((f0 - f1).abs() < 1e-9, "z {z}");
        let zz = z - 10.0;
        let want = if zz > 0.05 && zz < 8.0 * 9.0 - 0.05 {
            1.0 - 0.10 * (zz / 9.0).floor()
        } else {
            1.0
        };
        if (zz / 9.0).fract() > 0.02 && (zz / 9.0).fract() < 0.98 || zz < 0.0 {
            assert!(
                (s1 / s0 - want).abs() < 1e-6,
                "z {z}: {} want {want}",
                s1 / s0
            );
        }
    }
}

/// The short lamp with bumps: Ø78 outside, a 5 × 9 line, released from 110 mm.
fn bumped(bumps: f64, depth: f64, above: f64) -> Evaluation {
    run(
        COIL,
        &[
            ("height", n(300.0)),
            ("inside", table(&[[0.0, 34.5]])),
            ("outside", table(&[[0.0, 34.5]])),
            ("released", table(&[[110.0, 200.0]])),
            ("layer", n(5.0)),
            ("first_h", n(5.0)),
            ("line", n(9.0)),
            ("flow", n(150.0)),
            ("turn_bonded", n(60.0)),
            ("turn_released", n(250.0)),
            ("bumps", n(bumps)),
            ("bump_depth", n(depth)),
            ("bump_above", n(above)),
        ],
    )
}

#[test]
fn bumps_sit_inside_on_one_turn_and_leave_the_outside_smooth() {
    let plain = bumped(0.0, 3.0, 0.0);
    let p0 = path(&plain).clone();
    for (above, from) in [(0.0, 105.0), (1.0, 100.0)] {
        let e = bumped(12.0, 3.0, above);
        assert!(e.diagnostics.is_empty(), "{:?}", e.diagnostics);
        let p = path(&e);
        assert_eq!(p.points.len(), p0.points.len());
        let bead =
            |f: f64| (f - 1.0) * (9.0 * 5.0 - (1.0 - std::f64::consts::FRAC_PI_4) * 25.0) / 5.0;
        let (mut deepest, mut tops) = (0.0_f64, 0);
        let mut ins = vec![];
        for i in printing(p) {
            let (a, b) = (p.points[i], p0.points[i]);
            assert_eq!(a[2], b[2]);
            // How far the line moved in, how much wider its bead is, and its flow.
            let moved = b[0].hypot(b[1]) - a[0].hypot(a[1]);
            let wider = bead(p.flow[i] / p0.flow[i]);
            if a[2] <= from + 1e-6 || a[2] >= from + 5.0 - 1e-6 {
                assert!(moved.abs() < 1e-6 && wider.abs() < 0.1, "z {}", a[2]);
                continue;
            }
            // The outside (half the extra width less the move) stays; read at the move's middle,
            // so within the wave's change over half a move.
            assert!((wider / 2.0 - moved).abs() < 0.25, "{wider} {moved}");
            let flow = p.speed[i] * p.flow[i] / (p0.speed[i] * p0.flow[i]);
            assert!((flow - 1.0).abs() < 1e-9, "flow {flow}");
            deepest = deepest.max(moved + wider / 2.0);
            ins.push(moved);
        }
        for w in ins.windows(3) {
            tops += usize::from(w[1] > w[0] && w[1] >= w[2] && w[1] > 1.0);
        }
        assert_eq!(tops, 12);
        assert!((deepest - 3.0).abs() < 0.1, "{deepest}");
    }
}

#[test]
fn bumps_the_line_would_fill_or_with_no_room_warn() {
    let warns = |e: &Evaluation, what: &str| e.diagnostics.iter().any(|d| d.message.contains(what));
    assert!(warns(&bumped(20.0, 3.0, 0.0), "fills the gaps"));
    let e = run(
        COIL,
        &[("released", table(&[[3.0, 60.0]])), ("bumps", n(8.0))],
    );
    assert!(warns(&e, "No room for the bumps"), "{:?}", e.diagnostics);
    assert!(e.errors().next().is_none());
}
