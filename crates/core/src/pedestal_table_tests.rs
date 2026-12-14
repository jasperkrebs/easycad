//! The Pedestal table template (web/templates/pedestal-table.easycad): a wooden top on one
//! wooden post, joined by two printed parts, a foot and a top mount, each one line in vase mode
//! with four arms, layers that thin along the arms, and screw holes the line travels across.

use crate::eval::{Evaluation, Quality, evaluate};
use crate::toolpath::Toolpath;
use easycad_lang::{Literal, set_values};

const TEMPLATE: &str = include_str!("../../../fixtures/templates/pedestal-table.easycad");

/// The table these tests measure: the template's settings before it shipped the owner's own
/// (a 110 × 95 leg, plain arms), so their numbers stay put when the defaults change.
fn base() -> Vec<(String, Literal)> {
    let t = |s: &str| Literal::Text(s.into());
    let curve = |pts: &[[f64; 2]]| {
        Literal::List(
            pts.iter()
                .map(|p| Literal::List(vec![n(p[0]), n(p[1])]))
                .collect(),
        )
    };
    [
        ("leg_width", n(110.0)),
        ("leg_depth", n(95.0)),
        ("fit", n(0.5)),
        ("foot_h", n(150.0)),
        ("foot_tip_h", n(112.0)),
        ("foot_arm", n(280.0)),
        ("foot_insert", n(10.0)),
        ("foot_hole_depth", n(30.0)),
        ("foot_tip_fillet", n(0.0)),
        ("foot_chamfer", n(0.0)),
        ("foot_corner", t("chamfer")),
        ("foot_curve", curve(&[[0.0, 0.0], [1.0, 1.0]])),
        ("corner_loop", n(0.0)),
        ("tube_width", n(60.0)),
        ("tube_curve", curve(&[[0.0, 0.0], [0.5, 1.0], [1.0, 0.0]])),
        ("tube_end", n(50.0)),
        ("mount_h", n(80.0)),
        ("mount_tip_h", n(60.0)),
        ("mount_arm", n(250.0)),
        ("mount_insert", n(10.0)),
        ("mount_hole_depth", n(30.0)),
        ("mount_tip_fillet", n(0.0)),
        ("mount_corner", t("chamfer")),
        ("same_curve", Literal::Bool(true)),
        ("mount_curve", curve(&[[0.0, 0.0], [1.0, 1.0]])),
        ("screw_d", n(5.0)),
        ("screw_in", n(20.0)),
        ("flow", n(150.0)),
        ("seam_ramp", n(60.0)),
        ("foot_seam", n(0.0)),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect()
}

fn table(values: &[(&str, Literal)]) -> Evaluation {
    let mut v = base();
    v.retain(|(k, _)| values.iter().all(|(o, _)| o != k));
    v.extend(values.iter().map(|(k, x)| (k.to_string(), x.clone())));
    evaluate(&set_values(TEMPLATE, &v).unwrap(), Quality::Final)
}

#[test]
fn the_shipped_table_prints_clean() {
    // As it ships: the owner's table (a 118 × 100 leg) with bulbs round the leg's corners.
    let e = evaluate(TEMPLATE, Quality::Final);
    assert!(e.diagnostics.is_empty(), "{:?}", e.diagnostics);
    let names: Vec<&str> = e.prints.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["foot", "mount"]);
    assert!(e.prints.iter().all(|p| p.path.points.len() > 1000));
}

fn n(x: f64) -> Literal {
    Literal::Number(x)
}

fn print<'a>(e: &'a Evaluation, name: &str) -> &'a Toolpath {
    &e.prints.iter().find(|p| p.name == name).expect(name).path
}

/// The printing moves: (index, middle).
fn printed(p: &Toolpath) -> Vec<(usize, [f64; 3])> {
    (1..p.points.len())
        .filter(|&i| !p.travel[i])
        .map(|i| {
            let (a, b) = (p.points[i - 1], p.points[i]);
            (
                i,
                [
                    (a[0] + b[0]) / 2.0,
                    (a[1] + b[1]) / 2.0,
                    (a[2] + b[2]) / 2.0,
                ],
            )
        })
        .collect()
}

fn top_z(p: &Toolpath, keep: impl Fn([f64; 3]) -> bool) -> f64 {
    printed(p)
        .iter()
        .map(|&(i, _)| p.points[i])
        .filter(|&q| keep(q))
        .map(|q| q[2])
        .fold(f64::MIN, f64::max)
}

#[test]
fn a_table_as_it_ships() {
    let e = table(&[]);
    assert!(e.diagnostics.is_empty(), "{:?}", e.diagnostics);
    let names: Vec<&str> = e.prints.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["foot", "mount"]);
    let foot = print(&e, "foot");
    // Round the leg (110 × 95 + 0.5 fit + half a 6 mm line: ±58.5 × ±51), 150 mm tall there; the
    // arms' tips 112 mm, their ring's middle 280 mm out from the side.
    let (la, lb) = (58.5, 51.0);
    let at_leg = |q: [f64; 3]| q[0].abs() <= la + 1e-6 && q[1].abs() <= lb + 1e-6;
    assert!((top_z(foot, at_leg) - 150.0).abs() < 1e-6);
    let tip = |q: [f64; 3]| q[1] < -(lb + 270.0);
    assert!((top_z(foot, tip) - 112.0).abs() < 1e-6);
    let far = printed(foot).iter().map(|m| -m.1[1]).fold(0.0, f64::max);
    assert!((far - (lb + 280.0 + 5.0 + 3.0)).abs() < 0.1, "{far}");
    // Whole layers at the leg (at most 3 mm, a little closer where the tube leans out or in);
    // along the arms each move is extruded for its own, thinner layer: 112/150 of the leg's
    // at the tip, layer for layer (every layer the same share of the way up every line).
    let layer = |i: usize| foot.bead_of(i).1;
    let leg_moves: Vec<(usize, f64)> = printed(foot)
        .iter()
        .filter(|m| at_leg(m.1) && m.1[2] > 10.0 && m.1[2] < 140.0)
        .map(|m| (m.0, m.1[2]))
        .collect();
    assert!(
        leg_moves
            .iter()
            .all(|&(i, _)| layer(i) <= 3.0 + 1e-6 && layer(i) > 2.8)
    );
    // Half way up it stands straight: the full layer.
    assert!(
        leg_moves
            .iter()
            .filter(|m| (m.1 - 75.0).abs() < 3.0)
            .all(|&(i, _)| (layer(i) - 3.0).abs() < 0.05)
    );
    let tip_moves: Vec<usize> = printed(foot)
        .iter()
        .filter(|m| tip(m.1) && m.1[2] > 10.0 && m.1[2] < 100.0)
        .map(|m| m.0)
        .collect();
    assert!(!tip_moves.is_empty());
    assert!(
        tip_moves
            .iter()
            .all(|&i| layer(i) <= 3.05 * 112.0 / 150.0 && layer(i) > 2.8 * 112.0 / 150.0)
    );
    // Without the tube: whole 3 mm layers at the leg, 112/150 of it at the tip.
    let flat = table(&[("tube", Literal::Bool(false))]);
    let flat = print(&flat, "foot");
    assert!(
        printed(flat)
            .iter()
            .filter(|m| at_leg(m.1) && m.1[2] > 10.0 && m.1[2] < 140.0)
            .all(|m| (flat.bead_of(m.0).1 - 3.0).abs() < 1e-6)
    );
    assert!(
        printed(flat)
            .iter()
            .filter(|m| m.1[1] < -(lb + 274.0) && m.1[2] > 10.0 && m.1[2] < 100.0)
            .all(|m| (flat.bead_of(m.0).1 - 3.0 * 112.0 / 150.0).abs() < 1e-6)
    );
    // The top mount: shown turned over under the tabletop, printed flat on the bed.
    let mount = print(&e, "mount");
    assert!(mount.view.is_some());
    assert!(mount.points.iter().all(|q| q[2] >= -1e-9));
    assert!((top_z(mount, at_leg) - 80.0).abs() < 1e-6);
}

#[test]
fn the_top_mounts_tips_make_a_square() {
    // Also under a leg that isn't square: the arms lean off 45°.
    let e = table(&[
        ("leg_width", n(160.0)),
        ("leg_depth", n(60.0)),
        ("tube", Literal::Bool(false)),
    ]);
    assert!(e.diagnostics.is_empty(), "{:?}", e.diagnostics);
    let mount = print(&e, "mount");
    let (la, lb) = (83.5, 33.5);
    let t = (la + lb) / 2.0 + 250.0 / 2f64.sqrt();
    let ring = 5.0 + 3.0;
    // The farthest printed point in each diagonal direction is its ring's far side.
    for (sx, sy) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let far = printed(mount)
            .iter()
            .map(|m| (m.1[0] * sx + m.1[1] * sy) / 2f64.sqrt())
            .fold(f64::MIN, f64::max);
        assert!((far - (t * 2f64.sqrt() + ring)).abs() < 0.1, "{far}");
    }
}

#[test]
fn screws_go_through_clean_gaps() {
    // Four on the front and back, the arms flat (the tube opens the faces: its own test).
    let e = table(&[
        ("four_on", Literal::Text("front and back".into())),
        ("tube", Literal::Bool(false)),
    ]);
    let foot = print(&e, "foot");
    let (la, lb, r) = (58.5, 51.0, 2.5);
    // Front and back: the face's corners, 20 mm in (x ±38.5, z 20 and 130); left and right:
    // half way up (z 75), 20 mm in from the sides (y ±31).
    let inside = |q: [f64; 3]| {
        let fb = (q[1].abs() - lb).abs() < 1.0
            && ((q[0].abs() - (la - 20.0)).powi(2)
                + (q[2] - 20.0).abs().min((q[2] - 130.0).abs()).powi(2))
                < r * r;
        let lr = (q[0].abs() - la).abs() < 1.0
            && ((q[1].abs() - (lb - 20.0)).powi(2) + (q[2] - 75.0).powi(2)) < r * r;
        fb || lr
    };
    // No plastic inside a hole; the line travels across each, every one of the 12 crossed.
    assert!(printed(foot).iter().all(|m| !inside(m.1)));
    let gaps: Vec<[f64; 3]> = (1..foot.points.len())
        .filter(|&i| foot.travel[i])
        .map(|i| {
            let (a, b) = (foot.points[i - 1], foot.points[i]);
            [
                (a[0] + b[0]) / 2.0,
                (a[1] + b[1]) / 2.0,
                (a[2] + b[2]) / 2.0,
            ]
        })
        .collect();
    assert!(gaps.iter().all(|&g| inside(g)));
    let mut holes: Vec<(i64, i64, i64)> = gaps
        .iter()
        .map(|g| {
            (
                (g[0] / 10.0).round() as i64,
                (g[1] / 10.0).round() as i64,
                ((g[2] - 10.0) / 40.0).round() as i64,
            )
        })
        .collect();
    holes.sort();
    holes.dedup();
    assert_eq!(holes.len(), 12, "{holes:?}");
    // The line starts printing again right at the hole's edge.
    for i in (1..foot.points.len()).filter(|&i| foot.travel[i]) {
        let q = foot.points[i];
        let fb = (q[1].abs() - lb).abs() < 1.0;
        if fb {
            let d = ((q[0].abs() - (la - 20.0)).powi(2)
                + (q[2] - 20.0).abs().min((q[2] - 130.0).abs()).powi(2))
            .sqrt();
            assert!((d - r).abs() < 0.01, "{d}");
        }
    }
    // Without screws, the line never leaves the plastic.
    let e = table(&[
        ("screws", Literal::Bool(false)),
        ("tube", Literal::Bool(false)),
    ]);
    let foot = print(&e, "foot");
    assert!((1..foot.points.len()).all(|i| !foot.travel[i]));
}

#[test]
fn what_doesnt_fit_says_so() {
    let warns = |values: &[(&str, Literal)]| -> String {
        table(values)
            .diagnostics
            .iter()
            .map(|d| d.message.clone())
            .collect::<Vec<_>>()
            .join("; ")
    };
    assert!(warns(&[("foot_arm", n(20.0)), ("foot_chamfer", n(30.0))]).contains("too short"));
    assert!(warns(&[("height", n(200.0))]).contains("don't fit on the leg"));
    assert!(warns(&[("mount_arm", n(800.0))]).contains("off its edge"));
    assert!(warns(&[("screw_in", n(100.0))]).contains("screw holes"));
    // No chamfer: the arms leave the sides square.
    let e = table(&[("foot_chamfer", n(0.0)), ("mount_chamfer", n(0.0))]);
    assert!(e.diagnostics.is_empty(), "{:?}", e.diagnostics);
}

#[test]
fn it_all_exports_in_place() {
    use crate::files::{Which, make};
    use crate::gcode::Profile;
    let e = table(&[]);
    let files: Vec<&str> = e.exports.iter().map(|x| x.file.as_str()).collect();
    assert_eq!(
        files,
        [
            "pedestal-table-wood.step",
            "pedestal-table-foot.stl",
            "pedestal-table-mount.stl",
            "pedestal-table.stl"
        ]
    );
    for (i, file) in files.iter().enumerate() {
        assert!(
            make(&e, Which::Export(i), &Profile::default()).is_ok(),
            "{file}"
        );
    }
    // The top mount's beads where it's shown: turned over, its flat side against the
    // tabletop's underside (735 mm up), 80 mm down from there.
    let crate::value::Value::List(l) = &e.exports[2].value else {
        panic!("a list of beads")
    };
    let zs: Vec<f64> = l
        .items
        .iter()
        .filter_map(|v| match v {
            crate::value::Value::Surface(s) => Some(s.sections.iter().flatten().map(|p| p[2])),
            _ => None,
        })
        .flatten()
        .collect();
    let (lo, hi) = zs
        .iter()
        .fold((f64::MAX, f64::MIN), |m, &z| (m.0.min(z), m.1.max(z)));
    assert!(
        (hi - 735.0).abs() < 1e-6 && (lo - 655.0).abs() < 1e-6,
        "{lo} {hi}"
    );
}

/// The front arm's printed moves near the leg (from the chamfer's end out to half the arm), at
/// heights between `lo` and `hi`: how far its lines stand from the arm's axis.
fn front_arm_spread(p: &Toolpath, lo: f64, hi: f64) -> f64 {
    printed(p)
        .iter()
        .filter(|m| m.1[1] < -(51.0 + 20.0) && m.1[1] > -(51.0 + 130.0) && m.1[0].abs() < 50.0)
        .filter(|m| m.1[2] >= lo && m.1[2] < hi)
        .map(|m| m.1[0].abs())
        .fold(0.0, f64::max)
}

#[test]
fn the_foots_arms_open_into_a_tube() {
    // As it ships: 60 mm across at the widest (the lines' middles 24 mm out past the line's
    // half), touching on the bed and at the top, open half way up.
    let e = table(&[]);
    assert!(e.diagnostics.is_empty(), "{:?}", e.diagnostics);
    let foot = print(&e, "foot");
    let bed = front_arm_spread(foot, 0.0, 3.0);
    assert!(bed < 6.0, "{bed}");
    let mid = front_arm_spread(foot, 70.0, 80.0);
    assert!((mid - 27.0).abs() < 0.6, "{mid}");
    assert!(front_arm_spread(foot, 20.0, 25.0) < mid - 5.0);
    assert!(front_arm_spread(foot, 143.0, 150.0) < 6.0);
    // Past `tube_end` it closes into the tip ring: next to the ring the lines are together.
    let near_tip = printed(foot)
        .iter()
        .filter(|m| m.1[1] < -(51.0 + 262.0) && m.1[1] > -(51.0 + 270.0) && m.1[0].abs() < 50.0)
        .map(|m| m.1[0].abs())
        .fold(0.0, f64::max);
    assert!(near_tip < 4.0, "{near_tip}");
    // Off: a flat strip all the way up.
    let flat = table(&[("tube", Literal::Bool(false))]);
    let foot = print(&flat, "foot");
    assert!(front_arm_spread(foot, 0.0, 150.0) < 3.0 + 1e-6);
    // Wider, and closing later (75 %): open further along the arm.
    let late = table(&[("tube_end", n(90.0)), ("tube_width", n(40.0))]);
    let foot = print(&late, "foot");
    assert!((front_arm_spread(foot, 70.0, 80.0) - 17.0).abs() < 0.6);
    let out_far = printed(foot)
        .iter()
        .filter(|m| m.1[1] < -(51.0 + 230.0) && m.1[1] > -(51.0 + 236.0) && m.1[0].abs() < 50.0)
        .filter(|m| m.1[2] > 50.0 && m.1[2] < 70.0)
        .map(|m| m.1[0].abs())
        .fold(0.0, f64::max);
    assert!(out_far > 15.0, "{out_far}");
}

#[test]
fn overhangs_get_closer_layers() {
    // A wide tube leans far: the foot takes more layers than the 50 its leg needs at 3 mm, and
    // the lines that lean most get the thinnest layers.
    let wide = table(&[("tube_width", n(150.0)), ("screws", Literal::Bool(false))]);
    assert!(wide.diagnostics.is_empty(), "{:?}", wide.diagnostics);
    let foot = print(&wide, "foot");
    let plain = table(&[("tube", Literal::Bool(false))]);
    assert!(foot.layers > print(&plain, "foot").layers);
    let thinnest = |lo: f64, hi: f64| {
        printed(foot)
            .iter()
            .filter(|m| m.1[1] < -80.0 && m.1[1] > -150.0 && m.1[2] > lo && m.1[2] < hi)
            .map(|m| foot.bead_of(m.0).1)
            .fold(f64::INFINITY, f64::min)
    };
    // Low down it leans out most; half way it stands straight.
    assert!(thinnest(15.0, 30.0) < thinnest(70.0, 80.0) - 0.2);
}

#[test]
fn the_height_curves_shape_the_top() {
    // Rising fast then flattening: a fifth of the way along, 80 % of the way down to the tip's
    // height (150 → 112: 119.6), read as the graph draws it.
    let e = table(&[
        ("tube", Literal::Bool(false)),
        (
            "foot_curve",
            Literal::List(vec![
                Literal::List(vec![n(0.0), n(0.0)]),
                Literal::List(vec![n(0.2), n(0.8)]),
                Literal::List(vec![n(1.0), n(1.0)]),
            ]),
        ),
    ]);
    assert!(e.diagnostics.is_empty(), "{:?}", e.diagnostics);
    let foot = print(&e, "foot");
    let along = 0.2 * (280.0 - 8.0);
    let top = top_z(foot, |q| {
        (q[1] + 51.0 + along).abs() < 3.0 && q[0].abs() < 5.0
    });
    assert!((top - (150.0 - 38.0 * 0.8)).abs() < 1.0, "{top}");
    // The top mount follows it too, unless it has its own.
    let mount = print(&e, "mount");
    let m_len = {
        let t = (58.5 + 51.0) / 2.0 + 250.0 / 2f64.sqrt();
        ((t - 58.5f64).powi(2) + (t - 51.0f64).powi(2)).sqrt()
    };
    let corner_out = |q: [f64; 3], f: f64| {
        let d = ((q[0] - 58.5).powi(2) + (q[1] + 51.0).powi(2)).sqrt();
        q[0] > 58.5 && q[1] < -51.0 && (d - f * (m_len - 8.0)).abs() < 3.0
    };
    let m_top = top_z(mount, |q| corner_out(q, 0.2));
    assert!((m_top - (80.0 - 20.0 * 0.8)).abs() < 1.5, "{m_top}");
    let own = table(&[
        ("tube", Literal::Bool(false)),
        ("same_curve", Literal::Bool(false)),
        (
            "foot_curve",
            Literal::List(vec![
                Literal::List(vec![n(0.0), n(0.0)]),
                Literal::List(vec![n(0.2), n(0.8)]),
                Literal::List(vec![n(1.0), n(1.0)]),
            ]),
        ),
    ]);
    let m_top = top_z(print(&own, "mount"), |q| corner_out(q, 0.2));
    assert!((m_top - (80.0 - 20.0 * 0.2)).abs() < 1.5, "{m_top}");
}

#[test]
fn the_layers_run_smoothly_along_the_arms() {
    // Every layer the same share of the way up every line: along a straight arm (a straight
    // height curve) each layer climbs evenly, never stepping between neighbouring moves, also
    // where the tube closes.
    for end in [52.0, 75.0, 90.0] {
        let e = table(&[("tube_end", n(end)), ("seam_ramp", n(0.0))]);
        let p = print(&e, "foot");
        let q = &p.points;
        let mut worst: f64 = 0.0;
        for i in 2..q.len() {
            let (a, b, c) = (q[i - 2], q[i - 1], q[i]);
            let on_arm =
                |r: [f64; 3]| r[1] < -75.0 && r[1] > -300.0 && r[0].abs() < 40.0 && r[2] > 6.0;
            if p.travel[i] || p.travel[i - 1] || !(on_arm(a) && on_arm(b) && on_arm(c)) {
                continue;
            }
            let (d1, d2) = (
                (b[0] - a[0]).hypot(b[1] - a[1]),
                (c[0] - b[0]).hypot(c[1] - b[1]),
            );
            if d1 < 1.0 || d2 < 1.0 {
                continue;
            }
            worst = worst.max(((c[2] - b[2]) / d2 - (b[2] - a[2]) / d1).abs());
        }
        assert!(worst < 0.01, "{end} %: {worst}");
    }
}

#[test]
fn the_line_leaves_the_leg_straight_into_the_tube() {
    // No chamfer (as it ships): along the front face the line stops where the tube starts at
    // that height (half way up, 27 mm from the arm's axis: half a line plus 24 open), then
    // turns straight out; on the bed, where the tube is shut, half a line.
    let e = table(&[]);
    assert!(e.diagnostics.is_empty(), "{:?}", e.diagnostics);
    let foot = print(&e, "foot");
    let nearest_on_face = |lo: f64, hi: f64| {
        foot.points
            .iter()
            .filter(|q| (q[1] + 51.0).abs() < 0.05 && q[2] >= lo && q[2] < hi && q[0].abs() < 58.0)
            .map(|q| q[0].abs())
            .fold(f64::INFINITY, f64::min)
    };
    assert!(
        (nearest_on_face(74.0, 76.0) - 27.0).abs() < 0.3,
        "{}",
        nearest_on_face(74.0, 76.0)
    );
    assert!(nearest_on_face(0.5, 3.0) < 4.5);
    // A 15 mm chamfer runs along the edge where the face meets the tube, the same size all the
    // way up: on the bed it starts 15 mm out (plus half a line), half way up 15 mm past the
    // tube (3 + 24 + 15).
    let e = table(&[("foot_chamfer", n(15.0))]);
    let foot = print(&e, "foot");
    let nearest_on_face = |lo: f64, hi: f64| {
        foot.points
            .iter()
            .filter(|q| (q[1] + 51.0).abs() < 0.05 && q[2] >= lo && q[2] < hi && q[0].abs() < 58.0)
            .map(|q| q[0].abs())
            .fold(f64::INFINITY, f64::min)
    };
    // (Already a little open 3 mm up.)
    let bed = nearest_on_face(0.5, 3.0);
    assert!((18.0 - 0.3..18.0 + 1.5).contains(&bed), "{bed}");
    assert!(
        (nearest_on_face(74.0, 76.0) - 42.0).abs() < 0.3,
        "{}",
        nearest_on_face(74.0, 76.0)
    );
    // The screws: a tube that opens over one says so.
    let e = table(&[("four_on", Literal::Text("front and back".into()))]);
    assert!(
        e.diagnostics
            .iter()
            .any(|d| d.message.contains("over a screw hole"))
    );
}

/// How far a tip ring's line reaches from its middle `c`, at heights `lo` to `hi`.
fn ring_reach(p: &Toolpath, c: [f64; 2], lo: f64, hi: f64) -> f64 {
    printed(p)
        .iter()
        .map(|m| p.points[m.0])
        .filter(|q| q[2] >= lo && q[2] < hi && (q[0] - c[0]).hypot(q[1] - c[1]) < 12.0)
        .map(|q| (q[0] - c[0]).hypot(q[1] - c[1]))
        .fold(0.0, f64::max)
}

#[test]
fn tip_holes_go_as_deep_as_set_then_close() {
    // As it ships: the 10 mm holes full size 30 mm up from the flat side (the ring's line 8 mm
    // from its middle: 5 + half a line), then closing smoothly to a solid round end at the top
    // of the tip (half a line).
    let e = table(&[]);
    let (foot, mount) = (print(&e, "foot"), print(&e, "mount"));
    let f_tip = [0.0, -(51.0 + 280.0)];
    assert!((ring_reach(foot, f_tip, 3.0, 29.0) - 8.0).abs() < 0.01);
    let mid = ring_reach(foot, f_tip, 70.0, 72.0);
    assert!(mid > 3.5 && mid < 7.5, "{mid}");
    assert!((ring_reach(foot, f_tip, 110.0, 113.0) - 3.0).abs() < 0.1);
    // Closing: never wider further up.
    let mut prev = f64::INFINITY;
    for z in (30..110).step_by(5) {
        let r = ring_reach(foot, f_tip, z as f64, z as f64 + 3.0);
        assert!(r <= prev + 0.05, "{z}: {r} after {prev}");
        prev = r;
    }
    let t = (58.5 + 51.0) / 2.0 + 250.0 / 2f64.sqrt();
    let m_tip = [t, -t];
    assert!((ring_reach(mount, m_tip, 3.0, 29.0) - 8.0).abs() < 0.01);
    assert!((ring_reach(mount, m_tip, 58.0, 61.0) - 3.0).abs() < 0.2);
    // Its own depth, and all the way through.
    let e = table(&[
        ("foot_hole_depth", n(60.0)),
        ("mount_hole_through", Literal::Bool(true)),
    ]);
    assert!(e.diagnostics.is_empty(), "{:?}", e.diagnostics);
    let (foot, mount) = (print(&e, "foot"), print(&e, "mount"));
    assert!((ring_reach(foot, f_tip, 3.0, 59.0) - 8.0).abs() < 0.01);
    assert!(ring_reach(foot, f_tip, 100.0, 103.0) < 6.0);
    assert!((ring_reach(mount, m_tip, 3.0, 61.0) - 8.0).abs() < 0.01);
}

#[test]
fn the_arms_corner_can_be_a_fillet() {
    // A 10 mm corner where the front arm leaves the leg (flat arms): the chamfer cuts straight
    // across, its middle 7.07 mm from the corner it cuts (10 / √2); the fillet curves round it,
    // tangent to the face and the arm's line, its middle a quarter of the way in on each
    // (3.54 mm).
    let nearest_to_corner = |corner: &str| {
        let e = table(&[
            ("tube", Literal::Bool(false)),
            ("screws", Literal::Bool(false)),
            ("foot_chamfer", n(10.0)),
            ("foot_corner", Literal::Text(corner.into())),
            ("mount_corner", Literal::Text(corner.into())),
        ]);
        assert!(e.diagnostics.is_empty(), "{:?}", e.diagnostics);
        let foot = print(&e, "foot");
        // The corner it cuts: the face (y −51) meets the arm's line (x −3). The nearest any
        // printed move near it comes, in plan.
        let c = [-3.0, -51.0];
        printed(foot)
            .iter()
            .filter(|m| m.1[2] > 5.0 && m.1[2] < 8.0)
            .map(|m| (foot.points[m.0 - 1], foot.points[m.0]))
            .filter(|(a, b)| {
                [a, b]
                    .iter()
                    .all(|q| (q[0] - c[0]).hypot(q[1] - c[1]) < 16.0 && q[1] < -50.9 && q[0] < -2.9)
            })
            .map(|(a, b)| {
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let l2 = (dx * dx + dy * dy).max(1e-12);
                let t = (((c[0] - a[0]) * dx + (c[1] - a[1]) * dy) / l2).clamp(0.0, 1.0);
                (a[0] + t * dx - c[0]).hypot(a[1] + t * dy - c[1])
            })
            .fold(f64::INFINITY, f64::min)
    };
    let chamfer = nearest_to_corner("chamfer");
    let fillet = nearest_to_corner("fillet");
    assert!((chamfer - 10.0 / 2f64.sqrt()).abs() < 0.3, "{chamfer}");
    assert!((fillet - 2.5 * 2f64.sqrt()).abs() < 0.3, "{fillet}");
}

/// The sharpest turn (degrees, in plan) between neighbouring moves within 26 mm of `c`, at
/// heights `lo` to `hi`.
fn sharpest_turn(p: &Toolpath, c: [f64; 2], lo: f64, hi: f64) -> f64 {
    let q = &p.points;
    let mut worst: f64 = 0.0;
    for i in 1..q.len() - 1 {
        let (a, b, d) = (q[i - 1], q[i], q[i + 1]);
        if (b[0] - c[0]).hypot(b[1] - c[1]) > 26.0 || b[2] < lo || b[2] > hi {
            continue;
        }
        let (v1, v2) = ([b[0] - a[0], b[1] - a[1]], [d[0] - b[0], d[1] - b[1]]);
        let (n1, n2) = (v1[0].hypot(v1[1]), v2[0].hypot(v2[1]));
        if n1 < 0.05 || n2 < 0.05 {
            continue;
        }
        let cos = ((v1[0] * v2[0] + v1[1] * v2[1]) / n1 / n2).clamp(-1.0, 1.0);
        worst = worst.max(cos.acos().to_degrees());
    }
    worst
}

#[test]
fn the_lines_can_meet_the_tip_ring_with_a_fillet() {
    let t = (58.5 + 51.0) / 2.0 + 250.0 / 2f64.sqrt();
    let (f_tip, m_tip) = ([0.0, -(51.0 + 280.0)], [t, -t]);
    // Sharp (as it ships): the lines meet the ring at a corner (about 62°).
    let e = table(&[]);
    assert!(sharpest_turn(print(&e, "foot"), f_tip, 5.0, 25.0) > 55.0);
    // A 4 mm fillet: smooth all the way up, also where the hole closes into a round end (the
    // fillet's 12 pieces turn at most about 13° each).
    let e = table(&[("foot_tip_fillet", n(4.0)), ("mount_tip_fillet", n(4.0))]);
    assert!(e.diagnostics.is_empty(), "{:?}", e.diagnostics);
    let (foot, mount) = (print(&e, "foot"), print(&e, "mount"));
    for (lo, hi) in [(5.0, 25.0), (40.0, 60.0), (80.0, 110.0)] {
        let turn = sharpest_turn(foot, f_tip, lo, hi);
        assert!(turn < 15.0, "foot {lo}–{hi}: {turn}");
    }
    for (lo, hi) in [(5.0, 25.0), (35.0, 45.0), (50.0, 60.0)] {
        let turn = sharpest_turn(mount, m_tip, lo, hi);
        assert!(turn < 15.0, "mount {lo}–{hi}: {turn}");
    }
    // The hole keeps its size: the ring's far side 8 mm out past its middle below the depth.
    let far = printed(foot)
        .iter()
        .map(|m| foot.points[m.0])
        .filter(|q| q[2] > 3.0 && q[2] < 29.0 && q[0].abs() < 12.0)
        .map(|q| -q[1] - 331.0)
        .fold(f64::MIN, f64::max);
    // (Within the ring's chord tolerance, 0.05 mm: its points needn't land on the far tip.)
    assert!((far - 8.0).abs() < 0.06, "{far}");
}

#[test]
fn layers_climb_only_at_the_seam() {
    // As it ships: each layer runs level (flat arms: every point on the leg's back face, far
    // from the seam, at a whole number of 3 mm layers) and climbs to the next over 60 mm after
    // the seam; with a ramp of 0 it spirals the whole way round (the back face's points in
    // between).
    let on_back = |p: &Toolpath| -> Vec<f64> {
        printed(p)
            .iter()
            .map(|m| p.points[m.0])
            .filter(|q| {
                (q[1] - 51.0).abs() < 0.01 && q[0].abs() < 30.0 && q[2] > 5.0 && q[2] < 140.0
            })
            .map(|q| q[2])
            .collect()
    };
    let level = table(&[("tube", Literal::Bool(false))]);
    assert!(level.diagnostics.is_empty(), "{:?}", level.diagnostics);
    let zs = on_back(print(&level, "foot"));
    assert!(!zs.is_empty());
    assert!(
        zs.iter()
            .all(|z| (z / 3.0 - (z / 3.0).round()).abs() < 1e-6),
        "{zs:?}"
    );
    let spiral = table(&[("tube", Literal::Bool(false)), ("seam_ramp", n(0.0))]);
    let zs = on_back(print(&spiral, "foot"));
    assert!(
        zs.iter()
            .any(|z| (z / 3.0 - (z / 3.0).round()).abs() > 0.05)
    );
}

/// The sharpest turn (degrees) between consecutive printing moves within `r` of `c`, and how
/// many moves were looked at.
fn sharpest_near(p: &Toolpath, c: [f64; 2], r: f64) -> (f64, usize) {
    let near = |q: [f64; 3]| (q[0] - c[0]).hypot(q[1] - c[1]) < r;
    let mut worst = 0.0f64;
    let mut seen = 0;
    for i in 2..p.points.len() {
        let (a, b, q) = (p.points[i - 2], p.points[i - 1], p.points[i]);
        if p.travel[i] || p.travel[i - 1] || !near(a) || !near(q) {
            continue;
        }
        let (u, v) = ([b[0] - a[0], b[1] - a[1]], [q[0] - b[0], q[1] - b[1]]);
        let (lu, lv) = (u[0].hypot(u[1]), v[0].hypot(v[1]));
        if lu < 1e-6 || lv < 1e-6 {
            continue;
        }
        let cos = ((u[0] * v[0] + u[1] * v[1]) / (lu * lv)).clamp(-1.0, 1.0);
        worst = worst.max(cos.acos().to_degrees());
        seen += 1;
    }
    (worst, seen)
}

#[test]
fn the_leg_corners_can_be_bulbed() {
    // An 8 mm bulb at each of the leg's corners (flat arms): a drop outside the corner (58.5,
    // −51), its round end's circle through the corner with its middle on the diagonal, joined
    // to both sides by 8 mm fillets: never through the corner, the same both ways round it, no
    // sharp turn, at the leg's height.
    let e = table(&[("corner_loop", n(8.0)), ("tube", Literal::Bool(false))]);
    assert!(e.diagnostics.is_empty(), "{:?}", e.diagnostics);
    let foot = print(&e, "foot");
    let c = [58.5, -51.0];
    let a = 8.0 / 2f64.sqrt();
    let q = [c[0] + a, c[1] - a];
    let layer: Vec<[f64; 3]> = (1..foot.points.len())
        .map(|i| foot.points[i])
        .filter(|p| (p[2] - 75.0).abs() < 1e-9 && (p[0] - c[0]).hypot(p[1] - c[1]) < 30.0)
        .collect();
    // The round end: 8 mm from its middle, round the outside (away from the corner).
    let round: Vec<&[f64; 3]> = layer
        .iter()
        .filter(|p| ((p[0] - q[0]).hypot(p[1] - q[1]) - 8.0).abs() < 1e-6)
        .collect();
    assert!(round.len() >= 25, "{}", round.len());
    assert!(
        round
            .iter()
            .any(|p| (p[0] - q[0] - 8.0 / 2f64.sqrt()).abs() < 0.5
                && (p[1] - q[1] + 8.0 / 2f64.sqrt()).abs() < 0.5)
    );
    // Off the sides only outside the leg, never nearer the corner than the round end allows.
    for p in &layer {
        let (u, v) = (p[0] - c[0], -(p[1] - c[1]));
        assert!(u >= -1e-6 || v >= -1e-6, "{p:?} inside the leg");
    }
    // The same both ways round: each point off the sides mirrored across the diagonal is a
    // point too.
    for p in &layer {
        let (u, v) = (p[0] - c[0], -(p[1] - c[1]));
        if u > -20.0 && v > -20.0 && u.max(v) > 1e-6 {
            let m = [c[0] + v, c[1] - u];
            assert!(
                layer
                    .iter()
                    .any(|r| (r[0] - m[0]).abs() < 1e-6 && (r[1] - m[1]).abs() < 1e-6),
                "{p:?}"
            );
        }
    }
    // Smooth all the way round, full flow, at the leg's height.
    let (worst, seen) = sharpest_near(foot, c, 30.0);
    assert!(seen > 1000, "{seen}");
    assert!(worst < 20.0, "{worst}");
}

#[test]
fn the_bulbs_give_way_to_the_arms() {
    // The owner's table with 15 mm bulbs: on the 100 mm sides, where the tube (49 mm) opens
    // wide, the arms' 15 mm fillets and the bulbs' would run into each other. Both shrink there
    // until they meet on the side: the line never crosses itself, never turns sharply, and the
    // bulbs stay the same both ways round.
    let e = evaluate(
        &set_values(
            TEMPLATE,
            &[
                ("corner_loop".to_string(), n(15.0)),
                ("screw_in".to_string(), n(18.0)),
            ],
        )
        .unwrap(),
        Quality::Final,
    );
    assert!(e.diagnostics.is_empty(), "{:?}", e.diagnostics);
    let foot = print(&e, "foot");
    // The loop's corner (118 × 100 leg, 1 mm fit, half a 6 mm line).
    let c = [63.0, -54.0];
    let last = foot.turn.iter().fold(0.0f64, |a, &t| a.max(t)) as usize;
    let cross = |a: [f64; 3], b: [f64; 3], p: [f64; 3], q: [f64; 3]| {
        let o = |a: [f64; 3], b: [f64; 3], c: [f64; 3]| {
            (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
        };
        o(a, b, p) * o(a, b, q) < -1e-9 && o(p, q, a) * o(p, q, b) < -1e-9
    };
    let mut checked = 0;
    for k in (1..last).step_by(3) {
        let segs: Vec<usize> = (1..foot.points.len())
            .filter(|&i| {
                let q = foot.points[i];
                foot.turn[i].floor() as usize == k
                    && foot.turn[i - 1].floor() as usize == k
                    && (q[0] - c[0]).hypot(q[1] - c[1]) < 70.0
            })
            .collect();
        for (n1, &i) in segs.iter().enumerate() {
            for &j in &segs[n1 + 1..] {
                if j <= i + 1 {
                    continue;
                }
                let (a, b, p, q) = (
                    foot.points[i - 1],
                    foot.points[i],
                    foot.points[j - 1],
                    foot.points[j],
                );
                assert!(!cross(a, b, p, q), "turn {k}: {b:?} {q:?}");
            }
        }
        checked += segs.len();
    }
    assert!(checked > 500, "{checked}");
    let (worst, seen) = sharpest_near(foot, c, 45.0);
    assert!(seen > 1000, "{seen}");
    assert!(worst < 25.0, "{worst}");
}
