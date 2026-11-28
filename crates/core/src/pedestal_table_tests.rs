//! The Pedestal table template (web/templates/pedestal-table.easycad): a wooden top on one
//! wooden post, joined by two printed parts, a foot and a top mount, each one line in vase mode
//! with four arms, layers that thin along the arms, and screw holes the line travels across.

use crate::eval::{Evaluation, Quality, evaluate};
use crate::toolpath::Toolpath;
use easycad_lang::{Literal, set_values};

const TEMPLATE: &str = include_str!("../../../web/templates/pedestal-table.easycad");

fn table(values: &[(&str, Literal)]) -> Evaluation {
    let v: Vec<(String, Literal)> = values
        .iter()
        .map(|(k, x)| (k.to_string(), x.clone()))
        .collect();
    evaluate(&set_values(TEMPLATE, &v).unwrap(), Quality::Final)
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
    // Whole layers at the leg (50 of 3 mm); along the arms each move is extruded for its own,
    // thinner layer: 112/150 of the leg's at the tip.
    let layer = |i: usize| foot.bead_of(i).1;
    let leg_moves: Vec<usize> = printed(foot)
        .iter()
        .filter(|m| at_leg(m.1) && m.1[2] > 10.0 && m.1[2] < 140.0)
        .map(|m| m.0)
        .collect();
    assert!(leg_moves.iter().all(|&i| (layer(i) - 3.0).abs() < 1e-6));
    let tip_moves: Vec<usize> = printed(foot)
        .iter()
        .filter(|m| tip(m.1) && m.1[2] > 10.0 && m.1[2] < 100.0)
        .map(|m| m.0)
        .collect();
    assert!(!tip_moves.is_empty());
    assert!(
        tip_moves
            .iter()
            .all(|&i| (layer(i) - 3.0 * 112.0 / 150.0).abs() < 1e-6)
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
    let e = table(&[("leg_width", n(160.0)), ("leg_depth", n(60.0))]);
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
    let e = table(&[]);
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
    let e = table(&[("screws", Literal::Bool(false))]);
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
