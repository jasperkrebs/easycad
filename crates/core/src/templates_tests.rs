//! Every template the app offers (web/templates/*.easycad) opens and prints: it runs without a
//! problem, prints something, and every part's G-code and every export is made. A few seconds;
//! the quick check for a recipe change (the browser smoke test is for changes to the app).

use crate::eval::{Quality, evaluate};
use crate::files::{Which, make};
use crate::gcode::Profile;

/// The templates, by file name, with their text.
fn templates() -> Vec<(String, String)> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/templates");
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
    // Each part's first printed move lays its bead on the bed (the nozzle no more than that
    // bead's layer above it), and in its first layers the bead simulation finds nothing hanging
    // in the air (the Coil's first layer began a layer up, 2 Dec 2026). Its ploughing flag isn't
    // checked: it also counts a ring closing onto its own start, which every flat ring does.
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
    let (_, src) = templates()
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

/// Every template with overhang compensation by layer height has a `slow_down` slider (off by
/// default): at 100 % it still opens and prints, no move gets faster and some get slower.
#[test]
fn every_overhang_slider_slows_its_overhangs() {
    let speed = |p: &crate::toolpath::Toolpath, i: usize| {
        let s = p.settings(i);
        let k = p.speed.get(i).copied().unwrap_or(1.0);
        s.flow.map_or(s.speed, |q| q / p.area(i)) * k
    };
    let mut found = Vec::new();
    for (name, src) in &templates() {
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
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/templates/vessel.easycad"),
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
