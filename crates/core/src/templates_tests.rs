//! Every template the app offers (web/templates/*.easycad) opens and prints: it runs without a
//! problem, prints something, and every part's G-code and every export is made. A few seconds;
//! the quick check for a recipe change (the browser smoke test is for changes to the app).
//!
//! The owner publishes templates from the app with whatever settings they print with
//! (docs/templates.md), and the Template change workflow runs the `every_template_*` tests on
//! them. So those hold only what any template must do. How our own recipes behave (their
//! defaults, no overhangs in the first layers, what a setting does) is tested on the frozen
//! copies in `fixtures/templates/`, which the app never changes.

use crate::eval::{Quality, evaluate};
use crate::files::{Which, make};
use crate::gcode::Profile;

/// The templates that ship, by file name, with their text.
fn templates() -> Vec<(String, String)> {
    recipes_in("web/templates")
}

/// The frozen copies of our own recipes, by file name, with their text.
fn frozen() -> Vec<(String, String)> {
    recipes_in("fixtures/templates")
}

fn recipes_in(dir: &str) -> Vec<(String, String)> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(dir);
    let mut out: Vec<(String, String)> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "easycad"))
        .map(|p| {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            (name, std::fs::read_to_string(&p).unwrap())
        })
        .collect();
    out.sort();
    out
}

#[test]
fn every_template_opens_and_prints() {
    let all = templates();
    assert!(all.len() >= 9, "only {} templates found", all.len());
    for (name, src) in &all {
        let e = evaluate(src, Quality::Final);
        let errors: Vec<String> = e
            .errors()
            .map(|d| format!("line {}: {}", d.line, d.message))
            .collect();
        assert!(errors.is_empty(), "{name}: {errors:?}");
        assert!(!e.prints.is_empty(), "{name} prints nothing");
        // A big bed with the origin in its middle, as the app places a print.
        let profile = Profile {
            center: [500.0, 500.0],
            ..Profile::default()
        };
        for i in 0..e.prints.len() {
            let file = make(&e, Which::Print(i), &profile);
            assert!(
                file.as_ref().is_ok_and(|f| !f.bytes.is_empty()),
                "{name}, part {i}: {:?}",
                file.err()
            );
        }
        for i in 0..e.exports.len() {
            let file = make(&e, Which::Export(i), &profile);
            assert!(
                file.as_ref().is_ok_and(|f| !f.bytes.is_empty()),
                "{name}, export {i}: {:?}",
                file.err()
            );
        }
    }
}

#[test]
fn every_template_starts_on_the_bed() {
    // Each part's first printed move lays its bead on the bed: the nozzle no more than that
    // bead's layer above it.
    for (name, src) in &templates() {
        let e = evaluate(src, Quality::Final);
        for (k, print) in e.prints.iter().enumerate() {
            let p = &print.path;
            let idx: Vec<usize> = (1..p.points.len()).filter(|&i| !p.travel[i]).collect();
            let Some(&first) = idx.first() else { continue };
            let (_, layer) = p.bead_of(first);
            let z = p.points[first][2];
            assert!(
                z <= layer + 0.01,
                "{name}, part {k}: starts at Z{z:.3}, more than its bead's {layer} mm above the bed"
            );
        }
    }
}

#[test]
fn every_recipes_first_layers_hang_nowhere() {
    // In our own recipes' first layers the bead simulation finds nothing hanging in the air (the
    // Coil's first layer began a layer up, 2 Dec 2026). Its ploughing flag isn't checked: it also
    // counts a ring closing onto its own start, which every flat ring does. Only for the frozen
    // copies: a template of the owner's may lean out from the start on purpose, and the app shows
    // the simulation's warning while they design it.
    for (name, src) in &frozen() {
        let e = evaluate(src, Quality::Final);
        for (k, print) in e.prints.iter().enumerate() {
            let p = &print.path;
            let idx: Vec<usize> = (1..p.points.len()).filter(|&i| !p.travel[i]).collect();
            let Some(&first) = idx.first() else { continue };
            let (_, layer) = p.bead_of(first);
            // The Spaghetti bowl's loose loops reach out past the ones below on purpose; its own
            // tests hold its clean circles to this.
            if name == "spaghetti-bowl.easycad" {
                continue;
            }
            let lowest = idx.iter().map(|&i| p.points[i][2]).fold(f64::MAX, f64::min);
            let (beads, _) = crate::deposit::simulate(&[p], &[None], 1.0).expect("simulates");
            for &i in idx
                .iter()
                .filter(|&&i| p.points[i][2] <= lowest + 2.5 * layer && !after_turn(p, i))
            {
                assert_eq!(
                    beads[0].flags[i] & crate::deposit::UNSUPPORTED,
                    0,
                    "{name}, part {k}: hangs in the air at {:?}",
                    p.points[i]
                );
            }
        }
    }
}

/// Whether the move ending at `i` comes within two bead widths after the line turns back on
/// itself (a back-and-forth line, `weave`'s). Going back over the bead it has just laid, a layer
/// up, the simulation takes that bead for its own and looks under it, so it reads the turn as
/// hanging: it isn't (the nozzle lies on the fresh bead).
pub(crate) fn after_turn(p: &crate::toolpath::Toolpath, i: usize) -> bool {
    let (w, _) = p.bead_of(i);
    let mut along = 0.0;
    let mut k = i;
    while k >= 2 && along < 2.0 * w {
        let (a, b, c) = (p.points[k - 2], p.points[k - 1], p.points[k]);
        let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
        let (lu, lv) = (u[0].hypot(u[1]), v[0].hypot(v[1]));
        if lu > 1e-9 && lv > 1e-9 && (u[0] * v[0] + u[1] * v[1]) / (lu * lv) < -0.9 {
            return true;
        }
        along += lv;
        k -= 1;
    }
    false
}

/// The Bambu file (`.gcode.3mf`) of a template on the P1P holds exactly the G-code the plain
/// export makes, with its MD5; on the pellet printer there's none.
#[test]
fn the_bambu_file_holds_the_same_gcode() {
    use crate::gcode::Mode;
    let (_, src) = frozen()
        .into_iter()
        .find(|(n, _)| n == "vessel.easycad")
        .expect("the vessel template");
    let e = evaluate(&src, Quality::Final);
    let p1p = Profile {
        mode: Mode::Filament,
        center: [128.0, 128.0],
        bed: [256.0, 256.0, 256.0],
        ..Profile::default()
    };
    let gcode = make(&e, Which::Print(0), &p1p).unwrap().bytes;
    let package = make(&e, Which::Bambu(0), &p1p).unwrap();
    assert_eq!(package.name, "");
    let files = crate::zip::read_stored(&package.bytes);
    let get = |name: &str| {
        files
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, b)| b.clone())
            .unwrap()
    };
    assert_eq!(get("Metadata/plate_1.gcode"), gcode);
    let md5: String = crate::bambu::md5(&gcode)
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect();
    assert_eq!(get("Metadata/plate_1.gcode.md5"), md5.into_bytes());
    let slice = String::from_utf8(get("Metadata/slice_info.config")).unwrap();
    assert!(!slice.contains(r#"key="prediction" value="0""#), "{slice}");
    assert!(!slice.contains(r#"key="weight" value="0.00""#), "{slice}");
    // The pellet printer (the default profile) has no Bambu file.
    assert!(make(&e, Which::Bambu(0), &Profile::default()).is_err());
}

/// The part fan comes on where the vessel's wall starts climbing (after its flat bottom, or
/// from the first move with no bottom), not a turn later after the first layer (EasyGCode's
/// way, still there with `fan_at_wall` off).
#[test]
fn the_fan_comes_on_where_the_wall_starts() {
    let src = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/templates/vessel.easycad"),
    )
    .unwrap();
    let z_of = |l: &str| -> Option<f64> {
        if !(l.starts_with("G1 ") && l.contains(" E")) {
            return None;
        }
        l.split(' ').find_map(|w| w.strip_prefix('Z')?.parse().ok())
    };
    for bottom in ["fillet", "spiral", "staircase", "zipper", "open"] {
        let text = src.replace(
            "param bottom        = \"fillet\"",
            &format!("param bottom        = \"{bottom}\""),
        );
        let e = evaluate(&text, Quality::Final);
        let gcode = |fan_at_wall| {
            let profile = Profile {
                center: [500.0, 500.0],
                mode: crate::gcode::Mode::Filament,
                fan_at_wall,
                ..Profile::default()
            };
            String::from_utf8(make(&e, Which::Print(0), &profile).unwrap().bytes).unwrap()
        };
        let new = gcode(true);
        let Some(at) = new.find("M106 S255 ; part cooling fan on") else {
            panic!("{bottom}: no fan");
        };
        let before: Vec<f64> = new[..at].lines().filter_map(z_of).collect();
        // Never later than the wall's start: the moves before the fan are the flat bottom's.
        if let Some(z0) = before.first() {
            assert!(
                before.iter().all(|z| z <= &(z0 + 1e-6)),
                "{bottom}: the wall climbed before the fan"
            );
        }
        let old = gcode(false);
        let old_at = old.find("M106 S255 ; part cooling fan on").unwrap();
        let old_before = old[..old_at].lines().filter_map(z_of).count();
        match bottom {
            // Its fan came on where the wall leaves the bottom already.
            "fillet" => {
                assert!(new[at..].starts_with("M106 S255 ; part cooling fan on where the wall"));
                assert_eq!(before.len(), old_before);
            }
            // Straight off the bed: on from the first move, not after the first turn.
            "open" => {
                assert!(
                    before.is_empty(),
                    "{bottom}: {} moves before the fan",
                    before.len()
                );
                assert!(old_before > 50);
            }
            // Ring-fill bottoms in layers: after their first layer, before the wall, as before.
            _ => assert_eq!(before.len(), old_before, "{bottom}"),
        }
    }
}

/// Every recipe of ours with overhang compensation by layer height has a `slow_down` slider (off
/// by default): at 100 % it still opens and prints, no move gets faster and some get slower.
#[test]
fn every_overhang_slider_slows_its_overhangs() {
    let speed = |p: &crate::toolpath::Toolpath, i: usize| {
        let s = p.settings(i);
        let k = p.speed.get(i).copied().unwrap_or(1.0);
        s.flow.map_or(s.speed, |q| q / p.area(i)) * k
    };
    let mut found = Vec::new();
    for (name, src) in &frozen() {
        let Some(line) = src.lines().find(|l| l.starts_with("param slow_down")) else {
            continue;
        };
        found.push(name.clone());
        assert!(
            line.contains("= 0 %"),
            "{name}: the slider is off by default"
        );
        let on = src.replace(line, &line.replacen("= 0 %", "= 100 %", 1));
        let (a, b) = (evaluate(src, Quality::Final), evaluate(&on, Quality::Final));
        let errors: Vec<String> = b.errors().map(|d| d.message.clone()).collect();
        assert!(errors.is_empty(), "{name}: {errors:?}");
        let mut slower = 0;
        for (pa, pb) in a.drawing.paths.iter().zip(&b.drawing.paths) {
            assert_eq!(pa.points, pb.points, "{name}: the same moves");
            for i in 1..pa.points.len() {
                if pa.travel[i] {
                    continue;
                }
                let (sa, sb) = (speed(pa, i), speed(pb, i));
                assert!(sb <= sa * (1.0 + 1e-9), "{name}, move {i}: {sa} → {sb}");
                slower += usize::from(sb < sa * 0.97);
            }
        }
        // The petal's default wall hardly leans: it may have nothing to slow.
        assert!(
            slower > 0 || name == "petal.easycad",
            "{name}: nothing slower"
        );
    }
    for t in [
        "lamp",
        "lampshade",
        "fruit-bowl",
        "vessel",
        "salt-shaker",
        "pedestal-table",
        "nutcracker",
        "petal",
    ] {
        assert!(
            found.contains(&format!("{t}.easycad")),
            "{t} has no slow_down slider"
        );
    }
}

/// The vessel's drawn curve: its rows (height 0..1, radius) are the wall's radius, revolved
/// (round the cross-section), with the bottom and the fillet following its first row.
#[test]
fn the_vessels_curve_is_its_wall() {
    let src = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/templates/vessel.easycad"),
    )
    .unwrap();
    for bottom in ["fillet", "spiral", "open"] {
        let text = src
            .replace(
                "param profile_kind = \"spline\"",
                "param profile_kind = \"curve\"",
            )
            .replace(
                "param curve        = [[0, 30], [0.45, 38], [1, 26]]",
                "param curve        = [[0, 40], [0.5, 60, 1], [1, 25]]",
            )
            .replace(
                "param bottom        = \"fillet\"",
                &format!("param bottom        = \"{bottom}\""),
            );
        let e = evaluate(&text, Quality::Final);
        let errors: Vec<String> = e.errors().map(|d| d.message.clone()).collect();
        assert!(errors.is_empty(), "{bottom}: {errors:?}");
        let path = &e.drawing.paths[0];
        let h = path.points.iter().map(|p| p[2]).fold(0.0, f64::max);
        // The radius at a height: the farthest point of the turns near it.
        let r_at = |f: f64| {
            path.points
                .iter()
                .filter(|p| (p[2] - f * h).abs() < 1.0)
                .map(|p| p[0].hypot(p[1]))
                .fold(0.0, f64::max)
        };
        assert!(
            (r_at(0.5) - 60.0).abs() < 1.5,
            "{bottom}: middle {}",
            r_at(0.5)
        );
        assert!(
            (r_at(0.97) - 25.0 - 0.03 * 35.0 * 2.0).abs() < 3.0,
            "{bottom}: top {}",
            r_at(0.97)
        );
        assert!(
            r_at(0.25) > 45.0 && r_at(0.25) < 55.0,
            "{bottom}: a straight line up to the corner: {}",
            r_at(0.25)
        );
    }
}

/// A tall vase whose rim flares out to about 80° (the owner's, which printed its last turn
/// jumping out): at every height, top radius and pace that makes it, the turns step out
/// evenly to the rim, the last no further or higher than about the ones before it.
#[test]
fn a_flared_rim_steps_evenly_to_the_top_at_every_setting() {
    let src = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/recipes/flared-rim-vase.easycad"),
    )
    .unwrap();
    let set = |src: &str, name: &str, v: f64| -> String {
        let line = src
            .lines()
            .find(|l| l.starts_with(&format!("param {name} ")))
            .unwrap();
        let eq = line.find("= ").unwrap() + 2;
        let end = eq + line[eq..].find(' ').unwrap();
        src.replace(line, &format!("{}{v}{}", &line[..eq], &line[end..]))
    };
    let mut cases = Vec::new();
    for h in (226..=260).step_by(2) {
        cases.push(set(&src, "height", f64::from(h)));
    }
    for t in (76..=100).step_by(2) {
        cases.push(set(&src, "arc_top", f64::from(t)));
    }
    for p in [30.0, 60.0, 100.0] {
        cases.push(set(&src, "pace", p));
    }
    for (n, text) in cases.iter().enumerate() {
        let e = evaluate(text, Quality::Final);
        let errors: Vec<String> = e.errors().map(|d| d.message.clone()).collect();
        assert!(errors.is_empty(), "case {n}: {errors:?}");
        let pts = &e.drawing.paths[0].points;
        // Turn by turn (the angle round the axis wrapping): the radius and height at each end.
        let (mut acc, mut prev) = (0.0f64, None::<f64>);
        let mut turns = Vec::new();
        for p in pts {
            let a = p[1].atan2(p[0]);
            if let Some(b) = prev {
                let mut d = a - b;
                if d > std::f64::consts::PI {
                    d -= std::f64::consts::TAU;
                } else if d < -std::f64::consts::PI {
                    d += std::f64::consts::TAU;
                }
                acc += d;
            }
            prev = Some(a);
            if acc.abs() >= std::f64::consts::TAU {
                turns.push((p[0].hypot(p[1]), p[2]));
                acc = 0.0;
            }
        }
        let steps: Vec<(f64, f64)> = turns
            .windows(2)
            .map(|w| ((w[1].0 - w[0].0).abs(), w[1].1 - w[0].1))
            .collect();
        let tail = &steps[steps.len() - 10..];
        for i in 3..tail.len() {
            let dr = tail[i - 3..i].iter().map(|s| s.0).fold(0.0, f64::max);
            let dz = tail[i - 3..i].iter().map(|s| s.1).fold(0.0, f64::max);
            let (r, z) = tail[i];
            assert!(
                r <= 1.35 * dr + 0.5 && z <= 1.35 * dz + 0.05,
                "case {n}, turn {} from the top: out {r:.1} mm, up {z:.2} mm (before: {dr:.1}, {dz:.2})",
                tail.len() - i
            );
        }
    }
}

/// The vessel's ironing turn: the same print, then once round the rim at the top's height with
/// nothing extruded, straight on from where the spiral ended (no travel), after the flat
/// closing turn or the open spiral's end.
#[test]
fn the_vessels_ironing_turn_follows_the_rim_without_extruding() {
    let src = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/templates/vessel.easycad"),
    )
    .unwrap();
    let profile = Profile {
        center: [500.0, 500.0],
        include_start_end: false,
        ..Profile::default()
    };
    let num = |l: &str, k: char| -> Option<f64> {
        l.split(' ').find_map(|w| w.strip_prefix(k)?.parse().ok())
    };
    for flat in ["true", "false"] {
        let base = src.replace(
            "param flat_top   = true ",
            &format!("param flat_top   = {flat} "),
        );
        let ironed = base.replace("param iron       = false", "param iron       = true");
        let g = |text: &str| {
            let e = evaluate(text, Quality::Final);
            let errors: Vec<String> = e.errors().map(|d| d.message.clone()).collect();
            assert!(errors.is_empty(), "{errors:?}");
            String::from_utf8(make(&e, Which::Print(0), &profile).unwrap().bytes).unwrap()
        };
        let moves = |gc: &str| -> Vec<String> {
            gc.lines()
                .filter(|l| l.starts_with("G0") || l.starts_with("G1"))
                .map(String::from)
                .collect()
        };
        let (a, b) = (moves(&g(&base)), moves(&g(&ironed)));
        assert!(
            b.len() > a.len() + 100,
            "flat {flat}: {} more moves",
            b.len() - a.len()
        );
        // The print itself unchanged.
        assert_eq!(a[..], b[..a.len()], "flat {flat}");
        let top = a.iter().filter_map(|l| num(l, 'Z')).fold(0.0, f64::max);
        let last = &a[a.len() - 1];
        let (x0, y0) = (num(last, 'X').unwrap(), num(last, 'Y').unwrap());
        // Then one turn: printing moves only (no travel or hop), flat at the top, no plastic,
        // back round to where it started.
        let extra = &b[a.len()..];
        let mut turned = 0.0f64;
        let mut prev = (y0 - 500.0).atan2(x0 - 500.0);
        for l in extra {
            assert!(
                l.starts_with("G1 "),
                "flat {flat}: {l}\nend of print: {:?}\nironing: {:?}",
                &a[a.len() - 3..],
                &extra[..4.min(extra.len())]
            );
            assert!(num(l, 'E').unwrap_or(0.0).abs() < 1e-9, "flat {flat}: {l}");
            assert!(
                (num(l, 'Z').unwrap() - top).abs() < 1e-3,
                "flat {flat}: {l} (top {top})"
            );
            let a = (num(l, 'Y').unwrap() - 500.0).atan2(num(l, 'X').unwrap() - 500.0);
            let mut d = a - prev;
            if d > std::f64::consts::PI {
                d -= std::f64::consts::TAU;
            } else if d < -std::f64::consts::PI {
                d += std::f64::consts::TAU;
            }
            turned += d;
            prev = a;
        }
        assert!(
            (turned.abs() - std::f64::consts::TAU).abs() < 0.05,
            "flat {flat}: turned {turned}"
        );
        let end = extra.last().unwrap();
        assert!(
            (num(end, 'X').unwrap() - x0).abs() < 0.01
                && (num(end, 'Y').unwrap() - y0).abs() < 0.01
        );
    }
}

/// The folded champagne glass (the owner's rose): one vase spiral with no corners (every turn
/// into a wing and at its tip a half circle, the wings growing in softly), no climbing on the
/// spot at the seam (each layer spread evenly along its length), and `gap` spacing the rings
/// of the folds (the glass wall's weld at the slot stays closed).
#[test]
fn the_folded_champagne_glass_is_one_smooth_line() {
    let src = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/templates/folded-champagne-glass.easycad"),
    )
    .unwrap();
    for gap in [0.0, 2.0] {
        let text = src.replace("param gap    = 0 mm", &format!("param gap    = {gap} mm"));
        let e = evaluate(&text, Quality::Final);
        let errors: Vec<String> = e.errors().map(|d| d.message.clone()).collect();
        assert!(errors.is_empty(), "gap {gap}: {errors:?}");
        let pts = &e.drawing.paths[0].points;
        let (mut still, mut worst) = (0, 0.0_f64);
        for w in pts.windows(3).skip(5) {
            let (a, b, c) = (w[0], w[1], w[2]);
            let (d1, d2) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
            let (l1, l2) = (d1[0].hypot(d1[1]), d2[0].hypot(d2[1]));
            if l1 < 0.02 {
                still += 1;
                continue;
            }
            if l2 < 1e-9 {
                continue;
            }
            let turn = ((d1[0] * d2[0] + d1[1] * d2[1]) / l1 / l2)
                .clamp(-1.0, 1.0)
                .acos();
            if turn > 45f64.to_radians() {
                // How far the corner sticks out from the line past it.
                let (dx, dy) = (c[0] - a[0], c[1] - a[1]);
                let l = dx.hypot(dy);
                let out = if l < 1e-9 {
                    l1.min(l2)
                } else {
                    (dx * d1[1] - dy * d1[0]).abs() / l
                };
                worst = worst.max(out);
            }
        }
        assert!(still < 5, "gap {gap}: {still} moves climb on the spot");
        // A sharp turn only where a fold is born or dies, narrower than a tenth of the line.
        assert!(worst < 0.2, "gap {gap}: a corner sticks out {worst} mm");
        // In the stem every ring is there: at the side, the rings are `press * line + gap` apart.
        let mut radii: Vec<f64> = pts
            .iter()
            .filter(|p| p[2] >= 92.0 && p[2] < 92.6 && p[1] > 0.0 && p[0].abs() < 0.6)
            .map(|p| p[0].hypot(p[1]))
            .collect();
        radii.sort_by(f64::total_cmp);
        let mut rings: Vec<f64> = vec![];
        for r in radii {
            if rings.last().is_none_or(|&l| r - l > 0.8) {
                rings.push(r);
            }
        }
        // (With air, the layer length runs out sooner: the second fold may not be there.)
        let want = if gap == 0.0 { 5 } else { 3 };
        assert!(
            rings.len() >= want,
            "gap {gap}: rings at the side {rings:?}"
        );
        for w in rings.windows(2) {
            assert!(
                (w[1] - w[0] - (1.8 + gap)).abs() < 0.2,
                "gap {gap}: rings {rings:?}"
            );
        }
    }
}
