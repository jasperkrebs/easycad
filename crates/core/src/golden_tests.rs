//! Golden tests: EasyCAD's G-code against G-code produced by EasyGCode itself.
//!
//! The fixtures in `fixtures/easygcode/` come from running EasyGCode's own `gcode.js` headlessly
//! (`scripts/easygcode-fixtures.cjs`; the commit is in `SOURCE`). Each case runs a *recipe*
//! built only from general steps with the same settings, and compares the G-code command by
//! command (comments aside): every command must be byte-identical, and the start and end blocks
//! too, comments included.
//!
//! - The spiral disc template (`web/templates/spiral-disc.easycad`) against EasyGCode's spiral
//!   disc: its defaults in volumetric flow mode, and three cases at a set speed.
//! - `vase_spiral` on a cylinder against EasyGCode's lampshade generator with a straight
//!   "cone" whose ends are the same size: the same vase mode (ramped first turn, whole layers,
//!   flat closing turn), at a set speed and in flow mode. `spiralize` through the same
//!   cylinder's flat layers must print exactly the same.
//! - The thread connector template against EasyGCode's thread connector (`helix`, a brim and
//!   the hop over it), and the spoon template against its spoon (`spiral` with exact turns,
//!   `center`, `bead`, continuous joins, `stack` straight over): three cases each.
//!
//! `spiralize` through tilted layers and the toolpath tuning steps (`adjust`, `accelerate`,
//! `fan`, `dwell`) have no EasyGCode counterpart to compare with directly, so they're compared
//! with hand-checked fixtures instead (`fixtures/hand-checked/`, worked out from the geometry
//! in exact arithmetic by `scripts/hand-checked-fixtures.py`, every move annotated for checking
//! by hand).

use crate::eval::{Quality, evaluate};
use crate::gcode::{self, Filament, Mode, Pellet, Profile};
use easycad_lang::{Literal, set_values};

const SPIRAL_DISC: &str = include_str!("../../../fixtures/templates/spiral-disc.easycad");

struct Case {
    fixture: &'static str,
    values: &'static [(&'static str, f64)],
    /// Print at this speed (mm/s) instead of the template's volumetric flow.
    speed: Option<f64>,
    profile: fn() -> Profile,
}

const CASES: [Case; 4] = [
    // The template exactly as it ships: EasyGCode's defaults in flow mode (20 mm³/s).
    Case {
        fixture: include_str!("../../../fixtures/easygcode/sdisc-flow.gcode"),
        values: &[],
        speed: None,
        profile: Profile::default,
    },
    Case {
        fixture: include_str!("../../../fixtures/easygcode/sdisc-default.gcode"),
        values: &[],
        speed: Some(20.0),
        profile: Profile::default,
    },
    Case {
        fixture: include_str!("../../../fixtures/easygcode/sdisc-filament.gcode"),
        values: &[
            ("outer", 16.0),
            ("ring", 9.0),
            ("open", 250.0),
            ("band", 2.0),
            ("fade_in", 5.0),
            ("fade_out", 3.0),
            ("bumps", 15.0),
            ("layers", 2.0),
            ("layer", 0.3),
            ("line", 0.6),
        ],
        speed: Some(30.0),
        profile: || Profile {
            mode: Mode::Filament,
            multiplier: 0.95,
            end_lift: 30.0,
            travel_speed: 150.0,
            center: [128.0, 128.0],
            filament: Filament {
                diameter: 1.75,
                nozzle: 210.0,
                bed: 65.0,
                fan: 80.0,
            },
            ..Profile::default()
        },
    },
    Case {
        fixture: include_str!("../../../fixtures/easygcode/sdisc-bare.gcode"),
        values: &[
            ("outer", 20.0),
            ("ring", 10.0),
            ("open", 300.0),
            ("band", 0.0),
            ("fade_in", 20.0),
            ("fade_out", 0.0),
            ("bumps", 8.0),
            ("layers", 3.0),
            ("layer", 0.4),
            ("line", 1.2),
        ],
        speed: Some(15.0),
        profile: || Profile {
            include_start_end: false,
            center: [100.0, 100.0],
            pellet: Pellet::default(),
            ..Profile::default()
        },
    },
];

/// The commands of a G-code file: comments and blank lines removed.
fn commands(text: &str) -> Vec<&str> {
    text.lines()
        .map(|l| l.split(';').next().unwrap_or("").trim())
        .filter(|l| !l.is_empty())
        .collect()
}

/// Compares two command lines: same words, numbers equal to the last printed digit.
fn same_command(ours: &str, theirs: &str) -> Result<bool, String> {
    if ours == theirs {
        return Ok(true);
    }
    let (a, b): (Vec<&str>, Vec<&str>) = (
        ours.split_whitespace().collect(),
        theirs.split_whitespace().collect(),
    );
    if a.len() != b.len() {
        return Err(format!("`{ours}` vs EasyGCode's `{theirs}`"));
    }
    for (x, y) in a.iter().zip(&b) {
        if x == y {
            continue;
        }
        let (lx, nx) = x.split_at(1);
        let (ly, ny) = y.split_at(1);
        let tolerance = match lx {
            "E" => 1.01e-5,
            "X" | "Y" | "Z" => 1.01e-3,
            _ => 0.0,
        };
        match (lx == ly, nx.parse::<f64>(), ny.parse::<f64>()) {
            (true, Ok(vx), Ok(vy)) if (vx - vy).abs() <= tolerance => {}
            _ => return Err(format!("`{ours}` vs EasyGCode's `{theirs}`")),
        }
    }
    Ok(false)
}

/// The lines from the one starting with `from` through the one starting with `to`.
fn block<'a>(text: &'a str, from: &str, to: &str) -> Vec<&'a str> {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.iter().position(|l| l.starts_with(from));
    let end = lines.iter().rposition(|l| l.starts_with(to));
    match (start, end) {
        (Some(s), Some(e)) if s <= e => lines[s..=e].to_vec(),
        _ => Vec::new(),
    }
}

/// Checks our G-code against EasyGCode's: every command identical, and the start and end blocks
/// identical comments included.
fn assert_matches(ours: &str, fixture: &str) {
    let (a, b) = (commands(ours), commands(fixture));
    assert_eq!(a.len(), b.len(), "command count differs from EasyGCode's");
    let mut identical = 0;
    for (i, (x, y)) in a.iter().zip(&b).enumerate() {
        match same_command(x, y) {
            Ok(true) => identical += 1,
            Ok(false) => {}
            Err(msg) => panic!("command {}: {msg}", i + 1),
        }
    }
    // Every command is byte-identical today. (`same_command` already allows a difference in the
    // last printed digit, so a failure here means only that: two programs' floating-point
    // arithmetic rounding a hair differently. Investigate before loosening.)
    assert_eq!(
        identical,
        a.len(),
        "{} of {} commands differ in the last digit",
        a.len() - identical,
        a.len()
    );
    for (from, to) in [
        ("; --- start G-code", "; --- end of start G-code ---"),
        ("; --- end G-code", "M84"),
    ] {
        assert_eq!(block(ours, from, to), block(fixture, from, to));
    }
}

#[test]
fn spiral_disc_recipe_matches_easygcode() {
    for case in &CASES {
        let values: Vec<(String, Literal)> = case
            .values
            .iter()
            .map(|(k, v)| (k.to_string(), Literal::Number(*v)))
            .collect();
        let template = match case.speed {
            Some(v) => SPIRAL_DISC.replace("flow: flow", &format!("speed: {v}")),
            None => SPIRAL_DISC.to_string(),
        };
        let recipe = set_values(&template, &values).unwrap();
        let e = evaluate(&recipe, Quality::Final);
        assert!(e.errors().next().is_none(), "{:?}", e.diagnostics);
        let path = &e.print.as_ref().unwrap().path;
        let ours = gcode::write(path, &(case.profile)(), "Spiral disc")
            .unwrap()
            .text;
        assert_matches(&ours, case.fixture);
    }
}

/// EasyGCode's lampshade with both ends the same size is a cylinder in vase mode: 40 turns of
/// 0.5 mm at radius 20.4 mm, 192 points per turn, the seam at the back (+Y). Once at a set
/// speed, once in volumetric flow mode.
#[test]
fn vase_spiral_matches_easygcodes_vase_mode() {
    for (speed, fixture) in [
        (
            "speed: 20",
            include_str!("../../../fixtures/easygcode/lamp-cylinder.gcode"),
        ),
        (
            "flow: 8",
            include_str!("../../../fixtures/easygcode/lamp-cylinder-flow.gcode"),
        ),
    ] {
        let recipe = format!(
            "easycad 0.1
base = circle(20.4) |> rotate(90)
wall = loft([base, base |> move(z: 20)])
path = vase_spiral(wall, layer: 0.5, width: 0.8, {speed})
print path
"
        );
        let e = evaluate(&recipe, Quality::Final);
        assert!(e.errors().next().is_none(), "{:?}", e.diagnostics);
        let path = &e.print.as_ref().unwrap().path;
        assert_eq!((path.samples_per_turn, path.layers), (192, 40));
        let ours = gcode::write(path, &Profile::default(), "Cylinder")
            .unwrap()
            .text;
        assert_matches(&ours, fixture);
    }
}

/// The same cylinder as layer curves instead of a wall: `spiralize` through flat, evenly spaced
/// layers is EasyGCode's vase mode exactly.
#[test]
fn spiralize_through_flat_layers_matches_easygcodes_vase_mode() {
    for (speed, fixture) in [
        (
            "speed: 20",
            include_str!("../../../fixtures/easygcode/lamp-cylinder.gcode"),
        ),
        (
            "flow: 8",
            include_str!("../../../fixtures/easygcode/lamp-cylinder-flow.gcode"),
        ),
    ] {
        let recipe = format!(
            "easycad 0.1
base = circle(20.4) |> rotate(90)
layers = base |> move(z: range(0, 20, count: 41))
path = spiralize(layers, width: 0.8, {speed})
print path
"
        );
        let e = evaluate(&recipe, Quality::Final);
        assert!(e.diagnostics.is_empty(), "{:?}", e.diagnostics);
        let path = &e.print.as_ref().unwrap().path;
        assert_eq!((path.samples_per_turn, path.layers), (192, 40));
        let ours = gcode::write(path, &Profile::default(), "Cylinder")
            .unwrap()
            .text;
        assert_matches(&ours, fixture);
    }
}

/// A diamond whose top is cut by a tilted plane, three layers tweened in between: every move is
/// extruded (and, at a set flow, sped up or slowed down) for its own layer height.
#[test]
fn spiralize_through_tilted_layers_matches_the_hand_checked_fixture() {
    let fixture = include_str!("../../../fixtures/hand-checked/spiralize-tilted.gcode");
    // The recipe is quoted in the fixture's header.
    let recipe: String = fixture
        .lines()
        .filter_map(|l| l.strip_prefix(";   "))
        .map(|l| format!("{l}\n"))
        .collect();
    assert!(recipe.starts_with("easycad 0.1\n") && recipe.contains("spiralize("));
    let e = evaluate(&recipe, Quality::Final);
    assert!(e.diagnostics.is_empty(), "{:?}", e.diagnostics);
    let path = &e.print.as_ref().unwrap().path;
    let profile = Profile {
        include_start_end: false,
        ..Profile::default()
    };
    let ours = gcode::write(path, &profile, "Tilted diamond").unwrap().text;
    assert_matches(&ours, fixture);
}

/// The lampshade's steady start, read back from its G-code: at 100 mm³/s, in the first turn every
/// move extrudes the set flow (E × F ÷ 60 ÷ length), going faster where the bead is thin, except
/// the first few, which would have to go faster than the travel moves (100 mm/s) and so run at
/// that, extruding less per second.
#[test]
fn the_lampshade_starts_at_a_steady_flow() {
    let values = [("flow".to_string(), Literal::Number(100.0))];
    let e = evaluate(
        &set_values(LAMPSHADE_TEMPLATE, &values).unwrap(),
        Quality::Final,
    );
    assert!(e.errors().next().is_none(), "{:?}", e.diagnostics);
    let path = &e.print.as_ref().unwrap().path;
    let text = gcode::write(path, &Profile::default(), "Steady")
        .unwrap()
        .text;
    let (mut at, mut feed) = ([0.0f64; 3], 0.0f64);
    let (mut steady, mut capped) = (0, 0);
    let mut speeds = vec![];
    for line in text.lines() {
        let word = |c: char| {
            line.split_whitespace()
                .find_map(|w| w.strip_prefix(c).and_then(|v| v.parse::<f64>().ok()))
        };
        if !line.starts_with("G1") && !line.starts_with("G0") {
            continue;
        }
        if let Some(f) = word('F') {
            feed = f;
        }
        let to = [
            word('X').unwrap_or(at[0]),
            word('Y').unwrap_or(at[1]),
            word('Z').unwrap_or(at[2]),
        ];
        let len = crate::geom::dist3(at, to);
        if let (Some(ex), true) = (
            word('E'),
            word('X').is_some() && to[2] < 2.5 - 1e-6 && len > 1e-3,
        ) {
            let rate = ex * feed / 60.0 / len;
            speeds.push(feed / 60.0);
            if (feed - 6000.0).abs() < 1e-9 {
                assert!(rate < 100.0 * 1.01, "capped, at {rate}");
                capped += 1;
            } else {
                assert!((rate - 100.0).abs() < 0.02 * 100.0, "{line}: {rate} mm³/s");
                steady += 1;
            }
        }
        at = to;
    }
    assert!(
        capped >= 1 && steady > 5 * capped,
        "{capped} capped, {steady} steady"
    );
    // Fast at the start, slowing to the full bead's speed (100 mm³/s through 6 × 2.5 mm).
    assert!(speeds.first().copied().unwrap_or(0.0) >= 99.0, "{speeds:?}");
    let full = 100.0 / crate::bead::bead_area(6.0, 2.5);
    assert!(
        speeds.last().copied().unwrap_or(0.0) < 2.5 * full,
        "{speeds:?}"
    );
}

/// Runs a template with some settings changed and compares its G-code with a fixture.
fn template_matches(template: &str, values: &[(&str, Literal)], profile: &Profile, fixture: &str) {
    let values: Vec<(String, Literal)> = values
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect();
    let recipe = set_values(template, &values).unwrap();
    let e = evaluate(&recipe, Quality::Final);
    assert!(e.errors().next().is_none(), "{:?}", e.diagnostics);
    let path = &e.print.as_ref().unwrap().path;
    let ours = gcode::write(path, profile, "Golden").unwrap().text;
    if std::env::var("GOLDEN_DUMP").is_ok() {
        std::fs::write(std::env::temp_dir().join("ours.gcode"), &ours).unwrap();
    }
    assert_matches(&ours, fixture);
}

/// The lampshade's "Steep curve" scales the overhang compensation by (angle / pivot)^steep: at 0
/// it's the compensation EasyGCode's lampshade uses (golden above); above 0 a bell, which leans
/// from upright to almost flat, gets narrower beads where it leans a little and wider ones where
/// it leans a lot (reaching the max width sooner), the same width where it's upright.
#[test]
fn the_lampshade_compensates_steep_overhangs_more_on_a_curve() {
    use Literal::{Number, Text};
    let widths_at = |steep: f64, pivot: f64| {
        let values = [
            ("shape".to_string(), Text("bell".into())),
            ("max_width".to_string(), Number(3.0)),
            ("steep".to_string(), Number(steep)),
            ("pivot".to_string(), Number(pivot)),
        ];
        let e = evaluate(&set_values(&lampshade(), &values).unwrap(), Quality::Final);
        assert!(e.errors().next().is_none(), "{:?}", e.diagnostics);
        let path = &e.print.as_ref().unwrap().path;
        (0..path.points.len())
            .filter(|&i| !path.travel[i])
            .map(|i| path.bead_of(i).0)
            .collect::<Vec<f64>>()
    };
    let widths = |steep: f64| widths_at(steep, 45.0);
    let (even, curved) = (widths(0.0), widths(2.0));
    assert_eq!(even.len(), curved.len());
    let line = 6.0;
    let (mut less, mut more) = (0, 0);
    for (a, b) in even.iter().zip(&curved) {
        assert!(*b <= 3.0 * line + 1e-9);
        if (a - line).abs() < 1e-12 {
            assert!((b - line).abs() < 1e-12, "upright, yet {b} wide");
        } else if b < a {
            less += 1;
        } else if b > a {
            more += 1;
        }
    }
    assert!(less > 0 && more > 0, "{less} narrower, {more} wider");
    // Steep enough, both reach the max width; on the curve it gets there lower down.
    let capped = |w: &[f64]| w.iter().filter(|w| (*w - 3.0 * line).abs() < 1e-9).count();
    // A higher pivot: as now at a steeper angle, so never wider than at 45°, and narrower where
    // it leans.
    let later = widths_at(2.0, 70.0);
    assert!(later.iter().zip(&curved).all(|(a, b)| a <= b));
    assert!(later.iter().zip(&curved).any(|(a, b)| a < b));
    assert!(
        capped(&curved) > capped(&even),
        "{} capped, was {}",
        capped(&curved),
        capped(&even)
    );
}

const THREAD: &str = include_str!("../../../fixtures/templates/thread-connector.easycad");

/// The thread connector template against EasyGCode's thread connector: its defaults (M8,
/// 20 mm, no brim); an M12 with a brim of its own layer height on the filament printer (the hop
/// over the brim at twice its layer height, the fan after the helix's first turn, a fraction of
/// a turn at the top, a tighter fit); and an M3 with a set line width, a brim of another width
/// and no start/end blocks.
#[test]
fn thread_connector_recipe_matches_easygcode() {
    use Literal::{Bool, Number, Text};
    template_matches(
        THREAD,
        &[],
        &Profile::default(),
        include_str!("../../../fixtures/easygcode/thread-default.gcode"),
    );
    template_matches(
        THREAD,
        &[
            ("size", Text("M12".into())),
            ("height", Number(15.5)),
            ("fit", Number(-0.1)),
            ("flow", Number(15.0)),
            ("brim", Bool(true)),
            ("brim_lines", Number(3.0)),
            ("brim_layer", Number(0.8)),
            ("brim_flow", Number(10.0)),
        ],
        &Profile {
            mode: Mode::Filament,
            end_lift: 30.0,
            travel_speed: 150.0,
            filament: Filament {
                diameter: 1.75,
                nozzle: 215.0,
                bed: 65.0,
                fan: 100.0,
            },
            ..Profile::default()
        },
        include_str!("../../../fixtures/easygcode/thread-brim.gcode"),
    );
    template_matches(
        THREAD,
        &[
            ("size", Text("M3".into())),
            ("height", Number(6.0)),
            ("fit", Number(0.05)),
            ("line", Number(1.0)),
            ("flow", Number(5.0)),
            ("tolerance", Number(0.02)),
            ("brim", Bool(true)),
            ("brim_lines", Number(2.0)),
            ("brim_line", Number(1.2)),
            ("brim_flow", Number(5.0)),
        ],
        &Profile {
            include_start_end: false,
            center: [100.0, 110.0],
            ..Profile::default()
        },
        include_str!("../../../fixtures/easygcode/thread-bare.gcode"),
    );
}

const SPOON: &str = include_str!("../../../fixtures/recipes/spoon.easycad");

/// The spoon template against EasyGCode's spoon: its defaults in volumetric flow mode; one
/// printed from the stick's tip with a thicker stick bead on the filament printer; and one with
/// no stick, one layer and no start/end blocks.
#[test]
fn spoon_recipe_matches_easygcode() {
    use Literal::{Bool, Number};
    template_matches(
        SPOON,
        &[],
        &Profile::default(),
        include_str!("../../../fixtures/easygcode/spoon-flow.gcode"),
    );
    template_matches(
        SPOON,
        &[
            ("turns", Number(4.5)),
            ("start_radius", Number(5.0)),
            ("stick", Number(30.0)),
            ("layers", Number(2.0)),
            ("from_stick", Bool(true)),
            ("stick_line", Number(3.0)),
            ("stick_layer", Number(0.8)),
            ("layer", Number(0.4)),
            ("line", Number(1.2)),
            ("flow", Number(12.0)),
        ],
        &Profile {
            mode: Mode::Filament,
            end_lift: 30.0,
            travel_speed: 150.0,
            center: [128.0, 128.0],
            filament: Filament {
                diameter: 1.75,
                nozzle: 210.0,
                bed: 60.0,
                fan: 80.0,
            },
            ..Profile::default()
        },
        include_str!("../../../fixtures/easygcode/spoon-stick.gcode"),
    );
    template_matches(
        SPOON,
        &[
            ("turns", Number(3.0)),
            ("start_radius", Number(2.0)),
            ("stick", Number(0.0)),
            ("layers", Number(1.0)),
            ("layer", Number(0.5)),
            ("line", Number(1.5)),
            ("flow", Number(10.0)),
        ],
        &Profile {
            include_start_end: false,
            center: [110.0, 120.0],
            ..Profile::default()
        },
        include_str!("../../../fixtures/easygcode/spoon-bare.gcode"),
    );
}

const STOOL: &str = include_str!("../../../fixtures/templates/bend-stool.easycad");

/// The bend stool template against EasyGCode's bend stool (its seat, without legs): as it
/// ships, one layer in volumetric flow mode; foaming over four layers at EasyGCode's set feed
/// (the heat-up after the first layer, the waits on primer lines at the bed's corner, the
/// overrides, the hops at twice the tallest print so far); foaming with a cool-down below the
/// printer's own temperatures and a reheat, a zigzag cool-down primer, primers at a set flow,
/// another size and the print centred elsewhere; and three plain layers without start/end
/// blocks (the wipe between layers).
#[test]
fn bend_stool_recipe_matches_easygcode() {
    use Literal::{Bool, Number};
    // EasyGCode's own defaults for its bend stool (the template ships with the owner's stool).
    let seat = |extra: &[(&'static str, Literal)]| -> Vec<(&'static str, Literal)> {
        let mut v = vec![
            ("diameter", Number(100.0)),
            ("layers", Number(1.0)),
            ("dome", Number(1.0)),
            ("legs", Bool(false)),
            ("spread", Bool(false)),
            ("layer", Number(0.6)),
            ("line", Number(2.0)),
            ("flow", Number(20.0)),
            ("tolerance", Number(0.05)),
            ("brim", Bool(false)),
            ("brim_top", Bool(false)),
            ("foam", Bool(false)),
            ("foam_up", Number(230.0)),
            ("foam_mid", Number(230.0)),
            ("foam_down", Number(230.0)),
            ("foam_extrusion", Number(38.0)),
            ("primer_x", Number(-125.0)),
            ("primer_y", Number(-125.0)),
            ("enter_length", Number(40.0)),
            ("enter_width", Number(2.0)),
            ("enter_layer", Number(0.3)),
            ("enter_speed", Number(10.0)),
            ("exit_length", Number(60.0)),
            ("exit_width", Number(2.0)),
            ("exit_layer", Number(0.3)),
            ("exit_speed", Number(10.0)),
        ];
        for (k, x) in extra {
            v.retain(|(name, _)| name != k);
            v.push((k, x.clone()));
        }
        v
    };
    template_matches(
        STOOL,
        &seat(&[]),
        &Profile::default(),
        include_str!("../../../fixtures/easygcode/stool-flow.gcode"),
    );
    template_matches(
        &STOOL.replace("flow: flow", "speed: 30"),
        &seat(&[("layers", Number(4.0)), ("foam", Bool(true))]),
        &Profile::default(),
        include_str!("../../../fixtures/easygcode/stool-foam.gcode"),
    );
    template_matches(
        STOOL,
        &seat(&[
            ("diameter", Number(61.0)),
            ("layers", Number(5.0)),
            ("layer", Number(0.5)),
            ("line", Number(1.5)),
            ("flow", Number(15.0)),
            ("tolerance", Number(0.04)),
            ("foam", Bool(true)),
            ("foam_up", Number(240.0)),
            ("foam_mid", Number(235.0)),
            ("foam_down", Number(230.0)),
            ("foam_extrusion", Number(45.0)),
            ("exit_cool", Number(185.0)),
            ("primer_x", Number(-150.0)),
            ("primer_y", Number(-140.0)),
            ("enter_length", Number(30.0)),
            ("enter_width", Number(1.8)),
            ("enter_layer", Number(0.4)),
            ("enter_flow", Number(5.0)),
            ("exit_length", Number(50.0)),
            ("exit_lines", Number(3.0)),
            ("exit_width", Number(1.6)),
            ("exit_layer", Number(0.35)),
            ("exit_flow", Number(4.0)),
        ]),
        &Profile {
            center: [150.0, 140.0],
            ..Profile::default()
        },
        include_str!("../../../fixtures/easygcode/stool-cool.gcode"),
    );
    template_matches(
        &STOOL.replace("flow: flow", "speed: 25"),
        &seat(&[
            ("diameter", Number(30.0)),
            ("layers", Number(3.0)),
            ("layer", Number(0.4)),
            ("line", Number(1.2)),
        ]),
        &Profile {
            include_start_end: false,
            center: [100.0, 110.0],
            ..Profile::default()
        },
        include_str!("../../../fixtures/easygcode/stool-bare.gcode"),
    );
    // Legs with a zipper seam (every other ring reversed), no brim so a lead-in line, four
    // plain layers at a set feed.
    template_matches(
        &STOOL.replace("flow: flow", "speed: 30"),
        &seat(&[
            ("diameter", Number(90.0)),
            ("layers", Number(4.0)),
            ("layer", Number(1.0)),
            ("line", Number(3.0)),
            ("tolerance", Number(0.04)),
            ("legs", Bool(true)),
            ("zipper", Bool(true)),
            ("seat_height", Number(120.0)),
            ("leg_width", Number(18.0)),
            ("leg_fillet", Number(30.0)),
        ]),
        &Profile {
            center: [200.0, 180.0],
            ..Profile::default()
        },
        include_str!("../../../fixtures/easygcode/stool-zipper.gcode"),
    );
    // A domed seat without legs: thinner layers in the middle, eased out to the rim, a full
    // top layer; a brim; five layers in flow mode.
    template_matches(
        STOOL,
        &seat(&[
            ("diameter", Number(80.0)),
            ("layers", Number(5.0)),
            ("dome", Number(0.4)),
            ("layer", Number(0.8)),
            ("line", Number(2.4)),
            ("flow", Number(12.0)),
            ("brim", Bool(true)),
            ("brim_lines", Number(2.0)),
            ("brim_width", Number(2.0)),
            ("brim_layer", Number(0.5)),
            ("brim_speed", Number(15.0)),
        ]),
        &Profile::default(),
        include_str!("../../../fixtures/easygcode/stool-dome.gcode"),
    );
}

/// The owner's Ginger G1 as their EasyGCode settings have it: the stool centred at 500/500,
/// zones at 195 °C, the bed at 65 °C, travel at 3000 mm/min.
fn owner_g1() -> Profile {
    Profile {
        travel_speed: 50.0,
        center: [500.0, 500.0],
        pellet: Pellet {
            up: 195.0,
            mid: 195.0,
            down: 195.0,
            bed: 65.0,
            ..Pellet::default()
        },
        ..Profile::default()
    }
}

/// The bend stool template, against EasyGCode's G-code for the owner's own stool
/// (their EasyGCode settings of 21 Jul 2026): three legs of five hairpins with fillets, the
/// bend zone spread layer by layer with an overhang drop, a domed seat, a brim around the legs,
/// foaming with primers, 11 layers at 225 mm³/s. 88,000 commands, every one the same.
#[test]
fn bend_stool_with_legs_matches_easygcode() {
    use Literal::{Bool, Number};
    template_matches(
        STOOL,
        &[("brim_top", Bool(false)), ("brim_lines", Number(3.0))],
        &owner_g1(),
        include_str!("../../../fixtures/easygcode/stool-legs.gcode"),
    );
}

/// The owner's stool with the brim around the top layer's outline projected down, keeping clear
/// of the spread bend zones (EasyGCode's `offsetClosedTrim`), as their settings of 1 Nov 2026
/// have it: four lines. Their own G-code file is this fixture, and EasyCAD's matches it command
/// for command. But its outermost line runs about a millimetre past the 1000 mm bed on every
/// side (EasyGCode doesn't check), so EasyCAD refuses to write it as a file to print; the
/// template ships with three lines, which fit.
#[test]
fn bend_stool_with_a_brim_from_the_top_layer_matches_easygcode() {
    use Literal::Number;
    let fixture = include_str!("../../../fixtures/easygcode/stool-top-brim.gcode");
    let values = vec![("brim_lines".to_string(), Number(4.0))];
    let e = evaluate(&set_values(STOOL, &values).unwrap(), Quality::Final);
    assert!(e.errors().next().is_none(), "{:?}", e.diagnostics);
    let path = &e.print.as_ref().unwrap().path;
    let refused = gcode::write(path, &owner_g1(), "Golden").unwrap_err();
    assert!(refused.contains("leaves the bed"), "{refused}");
    let ours = gcode::write_unchecked(path, &owner_g1(), "Golden")
        .unwrap()
        .text;
    assert_matches(&ours, fixture);
    // Three lines (the template as it ships) fit, and are the same G-code but for the
    // outermost brim line.
    let three = evaluate(STOOL, Quality::Final);
    let path = &three.print.as_ref().unwrap().path;
    let text = gcode::write(path, &owner_g1(), "Golden").unwrap().text;
    let (a, b) = (commands(&text), commands(fixture));
    let line = b.len() - a.len();
    assert!(line > 1000 && line < 2000, "{line}");
    let tail = a.len() - 60;
    assert_eq!(a[..20], b[..20]);
    assert_eq!(a[a.len() - tail..], b[b.len() - tail..]);
}

/// The toolpath tuning steps (`adjust`, `accelerate`, `fan`, `dwell`) write speeds, fan levels
/// and pauses that EasyGCode has no single project for, so they're compared with a hand-checked
/// fixture: the moves between the printer's start and end blocks (those are EasyGCode's, and
/// golden-tested above).
#[test]
fn toolpath_tuning_matches_the_hand_checked_fixture() {
    let fixture = include_str!("../../../fixtures/hand-checked/machine-events.gcode");
    let recipe: String = fixture
        .lines()
        .filter_map(|l| l.strip_prefix(";   "))
        .map(|l| format!("{l}\n"))
        .collect();
    assert!(recipe.starts_with("easycad 0.1\n") && recipe.contains("accelerate("));
    let e = evaluate(&recipe, Quality::Final);
    assert!(e.diagnostics.is_empty(), "{:?}", e.diagnostics);
    let path = &e.print.as_ref().unwrap().path;
    let ours = gcode::write(path, &Profile::default(), "Tuned square")
        .unwrap()
        .text;
    let body: String = ours
        .lines()
        .skip_while(|l| !l.starts_with("; --- end of start G-code"))
        .skip(1)
        .take_while(|l| !l.starts_with("; --- end G-code"))
        .map(|l| format!("{l}\n"))
        .collect();
    assert_matches(&body, fixture);
}

const LAMPSHADE_TEMPLATE: &str = include_str!("../../../fixtures/templates/lampshade.easycad");
const STEADY_ON: &str = "param steady     = true ";

const COMPENSATION: &str = "param compensation = \"layer height\"";

/// The lampshade as EasyGCode prints it: its first turn ramps the flow up with the extrusion
/// (the template's steady start, for pellet extruders, is EasyCAD's own), its overhangs get
/// wider beads (EasyGCode's default; the template's is layer height) at full strength with no
/// steep curve (the template's are test 8's), and it ends with a flat closing turn (the
/// template's default is an open spiral).
fn lampshade() -> String {
    as_easygcode(LAMPSHADE_TEMPLATE)
}

const OPEN_TOP: &str = "param flat_top   = false";

/// The template's overhang compensation (test 8, 23 Nov 2026: 86 %, steep 0.85, pivot 73°);
/// EasyGCode's is the full strength, even at every angle (no steep curve).
const STRENGTH: &str = "param strength   = 86 % ";
const STEEP: &str = "param steep      = 0.85 ";

fn as_easygcode(template: &str) -> String {
    assert!(
        template.contains(STEADY_ON)
            && template.contains(COMPENSATION)
            && template.contains(OPEN_TOP)
            && template.contains(STRENGTH)
            && template.contains(STEEP)
    );
    template
        .replace(STEADY_ON, "param steady     = false")
        .replace(COMPENSATION, "param compensation = \"width\"")
        .replace(OPEN_TOP, "param flat_top   = true ")
        .replace(STRENGTH, "param strength   = 100 %")
        .replace(STEEP, "param steep      = 0    ")
}

/// The lampshade template against EasyGCode's lampshade (`vase_revolve` and the shades as
/// profiles): as it ships (E27, a cone with a fillet, width compensation, volumetric flow); a
/// capped bell on an E14 with layer-height compensation and a brim at a set feed; a sphere with
/// a lip, wide edge down, its flow ramping over the fillet; and a dome on a custom thread
/// without compensation, with a set ramp height and no start/end blocks.
#[test]
fn lampshade_recipe_matches_easygcode() {
    use Literal::{Bool, Number, Text};
    template_matches(
        &lampshade(),
        &[],
        &Profile::default(),
        include_str!("../../../fixtures/easygcode/lampshade-flow.gcode"),
    );
    template_matches(
        &lampshade().replace("flow: flow_at", "speed: 20"),
        &[
            ("socket", Text("E14".into())),
            ("fit", Number(-0.2)),
            ("shape", Text("bell".into())),
            ("throat", Number(15.0)),
            ("opening", Number(180.0)),
            ("transition", Number(60.0)),
            ("max_angle", Number(55.0)),
            ("compensation", Text("layer height".into())),
            ("strength", Number(80.0)),
            ("brim", Bool(true)),
            ("brim_lines", Number(3.0)),
            ("brim_width", Number(5.0)),
            ("brim_layer", Number(2.0)),
        ],
        &Profile::default(),
        include_str!("../../../fixtures/easygcode/lampshade-bell.gcode"),
    );
    template_matches(
        &lampshade(),
        &[
            ("shape", Text("sphere".into())),
            ("throat", Number(12.0)),
            ("opening", Number(120.0)),
            ("sphere", Number(220.0)),
            ("lip", Bool(true)),
            ("lip_length", Number(8.0)),
            ("wide_down", Bool(true)),
            ("max_width", Number(2.0)),
            ("flow", Number(18.0)),
            ("shade_flow", Number(30.0)),
        ],
        &Profile::default(),
        include_str!("../../../fixtures/easygcode/lampshade-sphere.gcode"),
    );
    template_matches(
        &lampshade(),
        &[
            ("socket", Text("custom".into())),
            ("thread_d", Number(35.0)),
            ("thread_pitch", Number(3.0)),
            ("shape", Text("dome".into())),
            ("throat", Number(10.0)),
            ("fillet", Number(25.0)),
            ("opening", Number(160.0)),
            ("transition", Number(70.0)),
            ("compensation", Text("off".into())),
            ("flow", Number(15.0)),
            ("shade_flow", Number(25.0)),
            ("flow_ramp", Number(30.0)),
            ("line", Number(5.0)),
            ("tolerance", Number(0.08)),
        ],
        &Profile {
            include_start_end: false,
            center: [150.0, 150.0],
            ..Profile::default()
        },
        include_str!("../../../fixtures/easygcode/lampshade-dome.gcode"),
    );
}

const LAMP_TEMPLATE: &str = include_str!("../../../fixtures/templates/lamp.easycad");

/// The lamp builder's first shade (`docs/lamp-builder.md`), set up as each of the lampshade's
/// golden prints, prints EasyGCode's G-code too: its shade is the lampshade's arithmetic, its
/// part's settings in the `part` line, and where it's shown in the lamp doesn't touch the G-code.
#[test]
fn the_lamps_first_shade_prints_the_lampshades_gcode() {
    use Literal::{Bool, Number, Text};
    let lamp = || as_easygcode(LAMP_TEMPLATE);
    let cone = [
        ("main.shape", Text("cone".into())),
        ("main.end_straight", Bool(false)),
    ];
    template_matches(
        &lamp(),
        &cone,
        &Profile::default(),
        include_str!("../../../fixtures/easygcode/lampshade-flow.gcode"),
    );
    template_matches(
        &lamp().replace("flow: flow_at", "speed: 20"),
        &[
            ("socket", Text("E14".into())),
            ("fit", Number(-0.2)),
            ("main.shape", Text("bell".into())),
            ("main.end_straight", Bool(false)),
            ("main.start_len", Number(15.0)),
            ("main.opening", Number(180.0)),
            ("main.transition", Number(60.0)),
            ("main.max_angle", Number(55.0)),
            ("compensation", Text("layer height".into())),
            ("strength", Number(80.0)),
            ("brim", Bool(true)),
            ("brim_lines", Number(3.0)),
            ("brim_width", Number(5.0)),
            ("brim_layer", Number(2.0)),
        ],
        &Profile::default(),
        include_str!("../../../fixtures/easygcode/lampshade-bell.gcode"),
    );
    template_matches(
        &lamp(),
        &[
            ("main.shape", Text("sphere".into())),
            ("main.start_len", Number(12.0)),
            ("main.opening", Number(120.0)),
            ("main.sphere", Number(220.0)),
            ("main.end_straight", Bool(true)),
            ("main.end_len", Number(8.0)),
            ("main.wide_down", Bool(true)),
            ("max_width", Number(2.0)),
            ("flow", Number(18.0)),
            ("shade_flow", Number(30.0)),
        ],
        &Profile::default(),
        include_str!("../../../fixtures/easygcode/lampshade-sphere.gcode"),
    );
    template_matches(
        &lamp(),
        &[
            ("socket", Text("custom".into())),
            ("thread_d", Number(35.0)),
            ("thread_pitch", Number(3.0)),
            ("main.shape", Text("dome".into())),
            ("main.end_straight", Bool(false)),
            ("main.start_len", Number(10.0)),
            ("main.fillet", Number(25.0)),
            ("main.opening", Number(160.0)),
            ("main.transition", Number(70.0)),
            ("compensation", Text("off".into())),
            ("flow", Number(15.0)),
            ("shade_flow", Number(25.0)),
            ("flow_ramp", Number(30.0)),
            ("line", Number(5.0)),
            ("tolerance", Number(0.08)),
        ],
        &Profile {
            include_start_end: false,
            center: [150.0, 150.0],
            ..Profile::default()
        },
        include_str!("../../../fixtures/easygcode/lampshade-dome.gcode"),
    );
}

/// The lampshade with an open top (`flat_top: false`) prints EasyGCode's lampshade without its
/// closing turn, up to its last turn exactly; that last turn, what's left below the top (less
/// than a whole turn's rise), EasyGCode prints as a whole turn rising only that much (under its
/// closing turn, which levels it); an open top goes on at the turn before's pitch and stops part
/// way round where it reaches the top, at full flow (13 Nov 2026: a whole flat turn at the top
/// of a thread looked like the spiral ran down). Checked here move by move against the turn
/// EasyGCode would print. As it ships (width compensation, volumetric flow) and the capped bell
/// (layer-height compensation, a brim, a set feed).
#[test]
fn an_open_lampshade_is_easygcodes_without_the_closing_turn() {
    use Literal::{Bool, Number, Text};
    let bell = [
        ("socket", Text("E14".into())),
        ("fit", Number(-0.2)),
        ("shape", Text("bell".into())),
        ("throat", Number(15.0)),
        ("opening", Number(180.0)),
        ("transition", Number(60.0)),
        ("max_angle", Number(55.0)),
        ("compensation", Text("layer height".into())),
        ("strength", Number(80.0)),
        ("brim", Bool(true)),
        ("brim_lines", Number(3.0)),
        ("brim_width", Number(5.0)),
        ("brim_layer", Number(2.0)),
    ];
    type Values<'a> = &'a [(&'a str, Literal)];
    let cases: [(String, Values, &str); 2] = [
        (
            lampshade(),
            &[],
            include_str!("../../../fixtures/easygcode/lampshade-flow.gcode"),
        ),
        (
            lampshade().replace("flow: flow_at", "speed: 20"),
            &bell,
            include_str!("../../../fixtures/easygcode/lampshade-bell.gcode"),
        ),
    ];
    for (template, values, fixture) in cases {
        let run = |flat_top: bool| {
            let mut values: Vec<(String, Literal)> = values
                .iter()
                .map(|(k, v)| (k.to_string(), v.clone()))
                .collect();
            values.push(("flat_top".into(), Bool(flat_top)));
            let recipe = set_values(&template, &values).unwrap();
            let e = evaluate(&recipe, Quality::Final);
            assert!(e.errors().next().is_none(), "{:?}", e.diagnostics);
            e.print.unwrap().path
        };
        let (flat, open) = (run(true), run(false));
        // The last turn's moves (turn values past the one before), the closing turn's after it.
        let last_turn = |p: &crate::toolpath::Toolpath, layers: usize| {
            (0..p.points.len())
                .filter(|&i| {
                    p.turn[i] > (layers - 1) as f64 + 1e-9 && p.turn[i] <= layers as f64 + 1e-9
                })
                .collect::<Vec<usize>>()
        };
        // The spiral's turns (a brim, a print aid, isn't counted among the layers): the open
        // top's last turn number, rounded up.
        let n = open.turn.iter().copied().fold(0.0, f64::max).ceil() as usize;
        assert_eq!(flat.layers, open.layers);
        let (ef, eo) = (last_turn(&flat, n), last_turn(&open, n));
        let cap = flat.points.len() - 1 - ef[ef.len() - 1];
        assert!(cap >= 24, "the closing turn has at least 24 points");
        assert_eq!(
            eo[eo.len() - 1],
            open.points.len() - 1,
            "the open top ends on its last turn"
        );
        // EasyGCode's G-code without the closing turn and the last turn; ours without its last
        // turn: the same, command for command.
        let drop_last = |text: &str, n: usize| -> String {
            let lines: Vec<&str> = text.lines().collect();
            let end = lines
                .iter()
                .position(|l| l.starts_with("; --- end G-code"))
                .unwrap();
            let mut dropped = 0;
            let mut kept: Vec<&str> = Vec::new();
            for (i, l) in lines.iter().enumerate().rev() {
                if i < end && dropped < n && l.starts_with("G1 ") {
                    dropped += 1;
                } else {
                    kept.push(l);
                }
            }
            assert_eq!(dropped, n);
            kept.reverse();
            kept.iter().map(|l| format!("{l}\n")).collect()
        };
        let ours = gcode::write(&open, &Profile::default(), "Golden")
            .unwrap()
            .text;
        assert_matches(
            &drop_last(&ours, eo.len()),
            &drop_last(fixture, cap + ef.len()),
        );
        // The last turn: from where EasyGCode's starts, rising at the turn before's pitch, round
        // only as far as it takes to reach EasyGCode's top, on its radius there.
        let start = flat.points[ef[0] - 1];
        assert!(crate::geom::dist3(open.points[eo[0] - 1], start) < 1e-9);
        let (top, end) = (flat.points[ef[ef.len() - 1]], open.points[eo[eo.len() - 1]]);
        assert!(
            (end[2] - top[2]).abs() < 1e-9
                && (end[0].hypot(end[1]) - top[0].hypot(top[1])).abs() < 1e-6
        );
        let round = open.turn[eo[eo.len() - 1]] - (n - 1) as f64;
        assert!(round > 0.0 && round < 1.0, "part of a turn: {round}");
        let before = start[2] - flat.points[last_turn(&flat, n - 1)[0] - 1][2];
        let pitch = (end[2] - start[2]) / round;
        assert!(
            (pitch - before).abs() < 0.1 * before,
            "pitch {pitch} after {before}"
        );
        for &i in &eo {
            let u = open.turn[i] - (n - 1) as f64;
            let q = open.points[i];
            assert!((q[2] - (start[2] + pitch * u)).abs() < 1e-6, "rises evenly");
            assert!(open.flow[i] == 1.0 && !open.travel[i], "at full flow");
        }
    }
}

/// The machine events on the filament printer (`M104`, `M109`, `M220`, `M221`, back to the
/// printer's own temperature) have no EasyGCode counterpart (its foaming is for the pellet
/// printer, golden-tested above), so they're compared with a hand-checked fixture. The moves
/// between the printer's start and end blocks, as for the tuning steps.
#[test]
fn machine_events_on_the_filament_printer_match_the_hand_checked_fixture() {
    let fixture = include_str!("../../../fixtures/hand-checked/filament-machine.gcode");
    let recipe: String = fixture
        .lines()
        .filter_map(|l| l.strip_prefix(";   "))
        .map(|l| format!("{l}\n"))
        .collect();
    assert!(recipe.starts_with("easycad 0.1\n") && recipe.contains("wait_temperature("));
    let e = evaluate(&recipe, Quality::Final);
    assert!(e.diagnostics.is_empty(), "{:?}", e.diagnostics);
    let path = &e.print.as_ref().unwrap().path;
    let profile = Profile {
        mode: Mode::Filament,
        bed: [256.0, 256.0, 256.0],
        filament: Filament {
            nozzle: 210.0,
            ..Filament::default()
        },
        ..Profile::default()
    };
    let ours = gcode::write(path, &profile, "Filament events")
        .unwrap()
        .text;
    let body: String = ours
        .lines()
        .skip_while(|l| !l.starts_with("; --- end of start G-code"))
        .skip(1)
        .take_while(|l| !l.starts_with("; --- end G-code"))
        .map(|l| format!("{l}\n"))
        .collect();
    assert_matches(&body, fixture);
    // The stats count the overrides: layer 1 (80 mm) and the primer (10 mm) as written, layer 2
    // (80 mm) at 80 % extrusion.
    let st = path.stats();
    let full = 2.0 * 80.0 + 10.0;
    let counted = 80.0 + 10.0 + 0.8 * 80.0;
    assert!((st.volume_mm3 / path.parts[0].area() - counted).abs() < 1e-9 * full);
}
