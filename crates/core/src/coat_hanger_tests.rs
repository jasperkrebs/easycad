//! The Coat hanger template (web/templates/coat-hanger.easycad): EasyGCode's coat hanger, a
//! rounded rectangle in vase mode with hooks on its flat front and two hanging pockets on the back.
//! Its walls, pockets, blends, hooks and slow zones were checked against EasyGCode's own G-code for
//! the owner's two settings files (the same moves to within 0.01 mm, the pockets' blends within
//! 0.4 mm where EasyGCode resamples them); these tests keep what that showed.

use crate::bead::bead_area;
use crate::eval::{Evaluation, Quality, evaluate};
use crate::toolpath::Toolpath;
use easycad_lang::{Literal, set_values};

const TEMPLATE: &str = include_str!("../../../fixtures/templates/coat-hanger.easycad");

/// The template with these values; the hooks' corners sharp unless asked otherwise (most tests
/// check the staple's own corners: EasyGCode's shape).
fn hanger(values: &[(&str, Literal)]) -> Evaluation {
    let mut v: Vec<(String, Literal)> = values
        .iter()
        .map(|(k, x)| (k.to_string(), x.clone()))
        .collect();
    for key in ["hook_fillet", "hook_round"] {
        if !values.iter().any(|(k, _)| *k == key) {
            v.push((key.to_string(), Literal::Number(0.0)));
        }
    }
    evaluate(&set_values(TEMPLATE, &v).unwrap(), Quality::Final)
}

/// The template exactly as it ships.
fn as_shipped(values: &[(&str, Literal)]) -> Evaluation {
    let v: Vec<(String, Literal)> = values
        .iter()
        .map(|(k, x)| (k.to_string(), x.clone()))
        .collect();
    evaluate(&set_values(TEMPLATE, &v).unwrap(), Quality::Final)
}

fn n(x: f64) -> Literal {
    Literal::Number(x)
}

fn path(e: &Evaluation) -> &Toolpath {
    &e.prints.first().expect("it prints").path
}

/// The wall's moves (not the brim's): (index, point).
fn wall(p: &Toolpath, width: f64) -> Vec<usize> {
    (1..p.points.len())
        .filter(|&i| !p.travel[i] && (p.settings(i).width - width).abs() < 1e-9)
        .collect()
}

/// The hooks' tip moves: those that end more than half the length out from the front (above
/// the brim).
fn tips(p: &Toolpath, front: f64, length: f64) -> Vec<usize> {
    (1..p.points.len())
        .filter(|&i| !p.travel[i] && p.points[i][2] > 5.0 && p.points[i][1] < front - length / 2.0)
        .collect()
}

#[test]
fn a_coat_hanger_as_it_ships() {
    let e = hanger(&[]);
    assert!(e.diagnostics.is_empty(), "{:?}", e.diagnostics);
    let p = path(&e);
    let moves = wall(p, 6.0);
    // Clockwise from the front's middle, up to 610 mm, ending half way round (152.5 layers): on
    // the back's middle.
    let first = moves[0];
    assert!(p.points[first][0] < 0.0 && (p.points[first][1] + 16.0).abs() < 1e-9);
    let last = p.points[*moves.last().unwrap()];
    assert!(
        last[0].abs() < 1e-6 && (last[1] - 16.0).abs() < 1e-6 && (last[2] - 610.0).abs() < 1e-6
    );

    // Hooks: out 27 mm, 6 mm wide, only on the front's flat stretch (468 mm: 500 less two 16 mm
    // corners), as many as 0.13 a cm² over it less the free bottom and top (28 and 16 mm). Each
    // on the turn nearest its height, where the spiral passes it (EasyGCode's): up to half a layer
    // below the free bottom, a layer and a half above the free top.
    let t = tips(p, -16.0, 27.0);
    let count = (0.13_f64 * (468.0 - 6.0) * (610.0 - 28.0 - 16.0) / 100.0).round() as usize;
    assert_eq!(t.len(), 2 * count, "two tip corners a hook");
    // (A hook at the very end of the flat can land a rounding's width onto the corner.)
    assert!(t.iter().all(|&i| (p.points[i][1] + 43.0).abs() < 1e-4));
    assert!(t.iter().all(|&i| p.points[i][0].abs() <= 234.0 + 1e-3));
    assert!(
        t.iter()
            .all(|&i| p.points[i][2] > 28.0 - 2.0 && p.points[i][2] < 610.0 - 16.0 + 6.0)
    );
    // Out and along at 24 mm³/s (the wall's 188.5 slowed), back in ramping up to it.
    let flow = |i: usize| p.settings(i).flow.unwrap_or(0.0) * p.speed_factor(i);
    assert!(t.iter().all(|&i| (flow(i) - 24.0).abs() < 1e-9));

    // The pockets, on layer 7 (28 to 32 mm): through each 85 mm gap in the back, 165.84 mm either
    // side of the middle, to a line in from the front (y −10), slowly (6.86 mm³/s).
    let in_gap = |i: usize| {
        let q = p.points[i];
        (q[0].abs() - 165.85).abs() < 42.5 && q[1] > -13.0
    };
    let pocket: Vec<usize> = moves
        .iter()
        .copied()
        .filter(|&i| p.points[i][2] > 28.0 && p.points[i][2] < 32.0 && in_gap(i))
        .collect();
    let deepest = pocket
        .iter()
        .map(|&i| p.points[i][1])
        .fold(f64::INFINITY, f64::min);
    assert!((deepest + 10.0).abs() < 1e-6, "{deepest}");
    assert!(pocket.len() > 200);
    let mid = |i: usize| (p.points[i - 1][0] + p.points[i][0]) / 2.0;
    assert!(
        pocket
            .iter()
            .filter(|&&i| ((mid(i)).abs() - 165.85).abs() < 42.0)
            .all(|&i| (flow(i) - 6.86).abs() < 1e-9)
    );
    // Blending back over 65 layers: half way, the pockets' line is half way back; from layer 73
    // on, and below layer 7, the back wall is plain.
    let deepest_at = |lo: f64, hi: f64| {
        moves
            .iter()
            .filter(|&&i| p.points[i][2] > lo && p.points[i][2] < hi && in_gap(i))
            .map(|&i| p.points[i][1])
            .fold(f64::INFINITY, f64::min)
    };
    let half = deepest_at(4.0 * 39.0, 4.0 * 40.0);
    assert!(half > -1.0 && half < 6.0, "{half}");
    assert!((deepest_at(4.0 * 73.0 + 0.5, 600.0) - 16.0).abs() < 1e-6);
    assert!((deepest_at(1.0, 28.0) - 16.0).abs() < 1e-6);
}

#[test]
fn counter_clockwise_mirrors_it_and_hooks_tilt() {
    let e = hanger(&[
        ("direction", Literal::Text("counter-clockwise".into())),
        ("hook_tilt", n(30.0)),
    ]);
    assert!(e.diagnostics.is_empty(), "{:?}", e.diagnostics);
    let p = path(&e);
    let moves = wall(p, 6.0);
    assert!(p.points[moves[0]][0] > 0.0, "the other way round");
    // Out from the front and up: 27 mm at 30°.
    let t = tips(p, -16.0, 20.0);
    assert!(!t.is_empty());
    for &i in &t {
        let q = p.points[i];
        assert!((q[1] + 16.0 + 27.0 * 30f64.to_radians().cos()).abs() < 1e-4);
    }
    let first = t[0];
    let rise = p.points[first][2] - p.points[first - 1][2];
    assert!(
        (rise - 27.0 * 30f64.to_radians().sin()).abs() < 0.05,
        "{rise}"
    );
}

#[test]
fn hooks_keep_to_the_room_left_for_them() {
    let e = hanger(&[
        ("free_left", n(100.0)),
        ("free_right", n(50.0)),
        ("free_bottom", n(100.0)),
        ("free_top", n(100.0)),
    ]);
    assert!(e.diagnostics.is_empty(), "{:?}", e.diagnostics);
    let p = path(&e);
    let t = tips(p, -16.0, 27.0);
    // Left is −X, seen from the front.
    assert!(t.iter().all(|&i| p.points[i][0] >= -234.0 + 100.0 - 1e-3));
    assert!(t.iter().all(|&i| p.points[i][0] <= 234.0 - 50.0 + 1e-3));
    assert!(
        t.iter()
            .all(|&i| p.points[i][2] > 98.0 && p.points[i][2] < 516.0)
    );
    let count = (0.13_f64 * (468.0 - 150.0 - 6.0) * 410.0 / 100.0).round() as usize;
    assert_eq!(t.len(), 2 * count);
}

#[test]
fn hooks_with_their_own_bead_and_flows() {
    // The owner's second file: 2.5 mm layers, 4 mm line, hooks extruded as a 6 × 4 mm bead.
    let e = hanger(&[
        ("layer", n(2.5)),
        ("line", n(4.0)),
        ("flow", n(175.0)),
        ("out_flow", n(38.0)),
        ("tip_flow", n(15.0)),
        ("in_flow", n(55.0)),
        ("hook_line", n(6.0)),
        ("hook_layer", n(4.0)),
        ("accel", n(6.0)),
        // EasyGCode only speeds up; it never eases down into a slower move.
        ("decel", n(0.0)),
        // And its hook comes back in a hook's width further on.
        ("hook_back", n(0.0)),
    ]);
    assert!(e.diagnostics.is_empty(), "{:?}", e.diagnostics);
    let p = path(&e);
    let t = tips(p, -16.0, 27.0);
    // EasyGCode's feeds: 38 and 15 mm³/s through the hook's own bead.
    let feed = |i: usize| p.settings(i).feed_for(p.area(i)) * p.speed_factor(i);
    let out = t[0];
    assert!((p.area(out) - bead_area(6.0, 4.0)).abs() < 1e-12);
    assert!((feed(out) - 38.0 * 60.0 / bead_area(6.0, 4.0)).abs() < 1e-6);
    assert!((feed(out + 1) - 15.0 * 60.0 / bead_area(6.0, 4.0)).abs() < 1e-6);
    // The way back ramps up to 55 mm³/s, the wall after it up to the wall's flow.
    let back = (out + 2..p.points.len())
        .find(|&i| (p.points[i][1] + 16.0).abs() < 1e-9)
        .unwrap();
    assert!((feed(back) - 55.0 * 60.0 / bead_area(6.0, 4.0)).abs() < 1e-6);
    assert!(feed(back + 1) < feed(back + 8));
}

#[test]
fn what_doesnt_fit_says_so() {
    let warns = |values: &[(&str, Literal)]| -> String {
        hanger(values)
            .diagnostics
            .iter()
            .map(|d| d.message.clone())
            .collect::<Vec<_>>()
            .join("; ")
    };
    assert!(warns(&[("spacing", n(60.0))]).contains("don't fit"));
    assert!(warns(&[("hang_layer", n(200.0))]).contains("reach the top"));
    assert!(warns(&[("free_left", n(500.0))]).contains("No hooks"));
    assert!(warns(&[("radius", n(40.0))]).contains("half the depth"));
    // Off, they're simply not there.
    let e = hanger(&[
        ("hooks", Literal::Bool(false)),
        ("hangers", Literal::Bool(false)),
    ]);
    assert!(e.diagnostics.is_empty(), "{:?}", e.diagnostics);
    let p = path(&e);
    assert!(tips(p, -16.0, 27.0).is_empty());
    assert!(
        wall(p, 6.0)
            .iter()
            .all(|&i| p.points[i][1].abs() > 15.9 || p.points[i][0].abs() > 233.9)
    );
}

#[test]
fn hooks_end_where_they_left_and_corners_go_slower() {
    // Hooks closed (as it ships): each way back ends exactly where its way out left the wall.
    let e = hanger(&[]);
    let p = path(&e);
    let t = tips(p, -16.0, 27.0);
    for k in t.chunks(2) {
        let (out, back) = (k[0] - 1, k[1] + 1);
        let (a, b) = (p.points[out], p.points[back]);
        assert!(
            (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9 && (a[2] - b[2]).abs() < 1e-9
        );
    }
    // Open: the way back comes in a hook's width further on.
    let open = hanger(&[("hook_back", n(0.0))]);
    let q = path(&open);
    let t = tips(q, -16.0, 27.0);
    let (a, b) = (q.points[t[0] - 1], q.points[t[1] + 1]);
    assert!(((a[0] - b[0]).abs() - 6.0).abs() < 1e-3, "{a:?} {b:?}");
    // Half way: half a hook's width (3 mm) on from where it left.
    let half = hanger(&[("hook_back", n(50.0))]);
    let q = path(&half);
    let t = tips(q, -16.0, 27.0);
    let (a, b) = (q.points[t[0] - 1], q.points[t[1] + 1]);
    assert!(((a[0] - b[0]).abs() - 3.0).abs() < 1e-3, "{a:?} {b:?}");

    // Corners at 60 mm³/s: the moves on the four arcs, nothing on the straight sides.
    let e = hanger(&[("corner_flow", n(60.0)), ("hangers", Literal::Bool(false))]);
    let p = path(&e);
    let flow = |i: usize| p.settings(i).flow.unwrap_or(0.0) * p.speed_factor(i);
    let moves = wall(p, 6.0);
    let mid = |i: usize| {
        let (a, b) = (p.points[i - 1], p.points[i]);
        [
            (a[0] + b[0]) / 2.0,
            (a[1] + b[1]) / 2.0,
            (a[2] + b[2]) / 2.0,
        ]
    };
    let arc: Vec<usize> = moves
        .iter()
        .copied()
        .filter(|&i| mid(i)[0].abs() > 234.01 && mid(i)[2] > 10.0)
        .collect();
    assert!(arc.len() > 100);
    assert!(arc.iter().all(|&i| (flow(i) - 60.0).abs() < 1e-9));
    let straight = moves
        .iter()
        .copied()
        .filter(|&i| mid(i)[0].abs() < 233.0 && mid(i)[1].abs() > 15.9 && mid(i)[2] > 10.0);
    assert!(
        straight
            .into_iter()
            .all(|i| (flow(i) - 188.5).abs() < 1e-9 || flow(i) < 30.0)
    );
}

#[test]
fn it_eases_into_and_out_of_the_corners() {
    // Corners at 60 mm³/s, 6 mm/s²: the wall's speed falls in steps before each corner and
    // climbs in steps after it, never jumping more than a step (an eighth of the corner's 60
    // to the wall's 188.5 mm³/s) from one move to the next.
    let e = hanger(&[
        ("corner_flow", n(60.0)),
        ("accel", n(6.0)),
        ("decel", n(6.0)),
        ("hangers", Literal::Bool(false)),
        ("hooks", Literal::Bool(false)),
    ]);
    assert!(e.diagnostics.is_empty(), "{:?}", e.diagnostics);
    let p = path(&e);
    let flow = |i: usize| p.settings(i).flow.unwrap_or(0.0) * p.speed_factor(i);
    let moves: Vec<usize> = wall(p, 6.0)
        .into_iter()
        .filter(|&i| p.points[i][2] > 20.0 && p.points[i][2] < 590.0)
        .collect();
    let step = (188.5 - 60.0) / 8.0 + 1e-6;
    for w in moves.windows(2) {
        if w[1] == w[0] + 1 {
            assert!(
                (flow(w[1]) - flow(w[0])).abs() <= step,
                "{} → {}",
                flow(w[0]),
                flow(w[1])
            );
        }
    }
    // Before a corner, the front's last stretch is already slowing down.
    let slowing = moves
        .iter()
        .filter(|&&i| p.points[i][0].abs() < 233.0 && p.points[i][1].abs() > 15.9)
        .any(|&i| flow(i) < 188.5 - 1.0 && flow(i) > 60.0 + 1.0);
    assert!(slowing);
    // Off: down at once, up in steps.
    let e = hanger(&[
        ("corner_flow", n(60.0)),
        ("accel", n(6.0)),
        ("decel", n(0.0)),
        ("hangers", Literal::Bool(false)),
        ("hooks", Literal::Bool(false)),
    ]);
    let p = path(&e);
    let flow = |i: usize| p.settings(i).flow.unwrap_or(0.0) * p.speed_factor(i);
    let drops = (2..p.points.len())
        .filter(|&i| !p.travel[i] && !p.travel[i - 1] && p.points[i][2] > 20.0)
        .any(|i| flow(i - 1) - flow(i) > 100.0);
    assert!(drops);
}

#[test]
fn every_bend_goes_slower_not_just_the_corners() {
    // 60 mm³/s where the wall bends: the pockets' curves and the blend layers' bulges too, the
    // bridges keeping their own 6.86, the straight walls their 188.5.
    let e = hanger(&[("corner_flow", n(60.0)), ("hooks", Literal::Bool(false))]);
    assert!(e.diagnostics.is_empty(), "{:?}", e.diagnostics);
    let p = path(&e);
    let flow = |i: usize| p.settings(i).flow.unwrap_or(0.0) * p.speed_factor(i);
    let moves = wall(p, 6.0);
    let in_gap = |i: usize| {
        let q = p.points[i];
        (q[0].abs() - 165.85).abs() < 42.5 && q[1] > -13.0
    };
    // The blend layers' bulges (layers 8 to 40), in the gaps: slowed where they curve.
    let bulges: Vec<usize> = moves
        .iter()
        .copied()
        .filter(|&i| in_gap(i) && p.points[i][2] > 33.0 && p.points[i][2] < 160.0)
        .collect();
    assert!(
        bulges
            .iter()
            .filter(|&&i| (flow(i) - 60.0).abs() < 1e-9)
            .count()
            > 500
    );
    assert!(bulges.iter().all(|&i| flow(i) <= 188.5 + 1e-9));
    // The bridges keep theirs.
    let bridge = moves
        .iter()
        .copied()
        .filter(|&i| in_gap(i) && p.points[i][2] > 28.5 && p.points[i][2] < 31.5)
        .filter(|&i| (((p.points[i - 1][0] + p.points[i][0]) / 2.0).abs() - 165.85).abs() < 42.0);
    assert!(bridge.into_iter().all(|i| (flow(i) - 6.86).abs() < 1e-9));
    // High above the pockets, the back wall's straight is at the wall's flow again.
    assert!(
        moves
            .iter()
            .filter(|&&i| p.points[i][2] > 400.0 && p.points[i][0].abs() < 230.0)
            .all(|&i| (flow(i) - 188.5).abs() < 1e-9)
    );
}

#[test]
fn pockets_go_in_only_as_far_as_set() {
    let deepest = |e: &Evaluation| {
        let p = path(e);
        wall(p, 6.0)
            .iter()
            .filter(|&&i| {
                let q = p.points[i];
                q[2] > 28.0 && q[2] < 32.0 && (q[0].abs() - 165.85).abs() < 42.5 && q[1] > -13.0
            })
            .map(|&i| p.points[i][1])
            .fold(f64::INFINITY, f64::min)
    };
    // 5 mm in from the back wall's line (y 16): a shallow slot, the front untouched.
    let e = hanger(&[("pocket_in", n(5.0))]);
    assert!(e.diagnostics.is_empty(), "{:?}", e.diagnostics);
    assert!((deepest(&e) - 11.0).abs() < 1e-6, "{}", deepest(&e));
    // Further than the front wall: it stops against it (a line in from it), and says so.
    let e = hanger(&[("pocket_in", n(100.0))]);
    assert!((deepest(&e) + 10.0).abs() < 1e-6);
    assert!(
        e.diagnostics
            .iter()
            .any(|d| d.message.contains("as far as the front wall"))
    );
}

#[test]
fn hooks_are_rounded_as_they_ship() {
    // A 3 mm fillet leaving and rejoining the wall, a round tip (half the 6 mm hook: 3 mm):
    // the tip's points on a half circle 3 mm round its middle, 27 mm out from the front, at
    // the tip's flow; the way out and back at theirs; the wall's corners at the wall's.
    let e = as_shipped(&[]);
    assert!(e.diagnostics.is_empty(), "{:?}", e.diagnostics);
    let p = path(&e);
    let flow = |i: usize| p.settings(i).flow.unwrap_or(0.0) * p.speed_factor(i);
    // The farthest out any hook goes: its round tip's far side.
    let far = (1..p.points.len())
        .filter(|&i| !p.travel[i] && p.points[i][2] > 5.0)
        .map(|i| -p.points[i][1])
        .fold(0.0, f64::max);
    assert!((far - (16.0 + 27.0)).abs() < 1e-6, "{far}");
    // Every point past 40 mm out is on a tip: printed at the tip's 24 mm³/s.
    let tip: Vec<usize> = (1..p.points.len())
        .filter(|&i| !p.travel[i] && p.points[i][2] > 5.0 && p.points[i][1] < -40.0)
        .collect();
    assert!(!tip.is_empty());
    assert!(tip.iter().all(|&i| (flow(i) - 24.0).abs() < 1e-9));
    // Smooth: the hooks' moves never turn more than about 15° from one to the next (the
    // sharp staple turns 90°), except where a hook's way back meets its way out at the wall.
    let mut worst: f64 = 0.0;
    for i in 2..p.points.len() {
        let (a, b, c) = (p.points[i - 2], p.points[i - 1], p.points[i]);
        if p.travel[i] || p.travel[i - 1] || b[1] > -18.0 || b[2] < 5.0 {
            continue;
        }
        let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
        let (nu, nv) = (u[0].hypot(u[1]), v[0].hypot(v[1]));
        if nu < 0.05 || nv < 0.05 {
            continue;
        }
        let cos = ((u[0] * v[0] + u[1] * v[1]) / nu / nv).clamp(-1.0, 1.0);
        worst = worst.max(cos.acos().to_degrees());
    }
    assert!(worst < 16.0, "{worst}");
}
