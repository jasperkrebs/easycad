//! The lamp builder (`docs/lamp-builder.md`): shades screwed into each other.

use crate::eval::{Evaluation, Quality, Severity, evaluate};
use easycad_lang::{Literal, add_part, set_between, set_values};

const LAMP: &str = include_str!("../../../fixtures/templates/lamp.easycad");

fn run(src: &str) -> Evaluation {
    evaluate(src, Quality::Final)
}

fn with_part(src: &str, name: &str, values: &[(&str, Literal)]) -> String {
    let values: Vec<(String, Literal)> = values
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect();
    add_part(src, "shade", name, &values).unwrap()
}

fn warnings(e: &Evaluation) -> Vec<&str> {
    e.diagnostics
        .iter()
        .map(|d| {
            assert_ne!(d.severity, Severity::Error, "{:?}", e.diagnostics);
            d.message.as_str()
        })
        .collect()
}

fn port<'e>(e: &'e Evaluation, name: &str) -> &'e [f64] {
    &e.ports.iter().find(|p| p.name == name).unwrap().value
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// As it ships: one shade, a sphere with a straight end, on an E27 socket. Its throat runs half
/// a line outside the socket's 40 mm thread; its ports: the throat's outside (the socket fills
/// its inside), and both faces of its straight end, a line plus the fit away.
#[test]
fn the_lamp_starts_with_one_shade_on_the_socket() {
    let e = run(LAMP);
    assert!(warnings(&e).is_empty());
    assert_eq!(e.prints.len(), 1);
    assert_eq!(e.prints[0].name, "main");
    assert_eq!(port(&e, "main.start_out")[..4], [29.0, 0.0, 1.0, 20.0]);
    assert_eq!(port(&e, "main.start_in")[3], 0.0, "the socket's");
    let end = port(&e, "main.end_out");
    assert!(
        close(end[0], 75.0 + 6.0) && end[2] == -1.0 && end[3] == 20.0,
        "{end:?}"
    );
    assert!(close(port(&e, "main.end_in")[0], 75.0 - 6.0));
    // The fit between shades moves every joint.
    let looser = set_values(LAMP, &[("joint_fit".into(), Literal::Number(0.3))]).unwrap();
    assert!(close(port(&run(&looser), "main.end_out")[0], 81.3));
}

/// A tube screwed onto the sphere's straight end, going up: it runs a line outside the end,
/// its start (the holder) along the end's last 20 mm; printed on the bed as any shade, shown in
/// its place. A cone screwed onto the throat, going down, hangs below it, turned over. Nothing
/// runs into anything.
#[test]
fn shades_screw_onto_each_other() {
    use Literal::{Number, Text};
    let src = with_part(
        LAMP,
        "tube",
        &[
            ("mount", Text("main.end_out".into())),
            ("shape", Text("tube".into())),
            ("length", Number(150.0)),
        ],
    );
    let src = with_part(
        &src,
        "skirt",
        &[
            ("mount", Text("main.start_out".into())),
            ("direction", Text("down".into())),
            ("opening", Number(120.0)),
            ("transition", Number(40.0)),
        ],
    );
    let e = run(&src);
    assert!(warnings(&e).is_empty(), "{:?}", e.diagnostics);
    assert_eq!(
        e.prints.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
        ["main", "tube", "skirt"]
    );
    let end = port(&e, "main.end_out").to_vec();
    let tube = &e.prints[1].path;
    let r = tube.points[5][0].hypot(tube.points[5][1]);
    assert!(close(r, end[0]), "{r}");
    // Printed from the bed up, shown with its start 20 mm below the sphere's end.
    assert!(tube.points[0][2] < 3.0);
    let placed = tube.view.unwrap().apply(tube.points[0]);
    assert!((placed[2] - (end[1] - 20.0)).abs() < 3.0, "{placed:?}");
    // Its own ports run its whole length, both ends.
    let start = port(&e, "tube.start_out");
    assert!(close(start[0], end[0] + 6.0) && start[3] == 150.0);
    // The skirt: turned over, below the throat.
    let skirt = &e.prints[2].path;
    let lowest = skirt
        .points
        .iter()
        .map(|q| skirt.view.unwrap().apply(*q)[2])
        .fold(f64::MAX, f64::min);
    assert!(lowest < -30.0, "{lowest}");
    // Each prints: G-code for every shade.
    for p in &e.prints {
        crate::gcode::write(&p.path, &crate::gcode::Profile::default(), "Lamp").unwrap();
    }
    // Taking the sphere away takes everything mounted on it.
    let gone = easycad_lang::remove_part(&src, "main").unwrap();
    assert!(!gone.lines().any(|l| l.starts_with("part ")));
}

/// A cone on the outside of the throat, going up, would cut through the sphere: a warning names
/// both and the height.
#[test]
fn shades_that_run_into_each_other_are_reported() {
    let src = with_part(
        LAMP,
        "bad",
        &[("mount", Literal::Text("main.start_out".into()))],
    );
    let e = run(&src);
    let w = warnings(&e);
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(
        w[0].starts_with("`main` and `bad` run into each other at "),
        "{w:?}"
    );
}

/// The new shapes: a bell and a cone that open out to their widest and close in again, and a
/// tube; each ends straight (more shades screw on there) at its end diameter.
#[test]
fn shades_open_out_and_close_in_again() {
    use Literal::{Bool, Number, Text};
    for (shape, widest) in [
        ("bell in-out", 100.0),
        ("cone in-out", 100.0),
        ("tube", 23.0),
    ] {
        let src = set_values(
            LAMP,
            &[
                ("main.shape".into(), Text(shape.into())),
                ("main.end_d".into(), Number(80.0)),
                ("main.end_straight".into(), Bool(true)),
            ],
        )
        .unwrap();
        let e = run(&src);
        assert!(warnings(&e).is_empty(), "{shape}: {:?}", e.diagnostics);
        let p = &e.prints[0].path;
        let r = |q: &[f64; 3]| q[0].hypot(q[1]);
        let rmax = p.points.iter().map(r).fold(0.0, f64::max);
        assert!((rmax - widest).abs() < 0.5, "{shape}: {rmax}");
        let end = port(&e, "main.end_out");
        let end_r = if shape == "tube" { 23.0 } else { 40.0 };
        assert!(close(end[0], end_r + 6.0), "{shape}: {end:?}");
        assert!(end[3] > 0.0);
        // Straight at the end: the last turns all at the end radius.
        let last = p.points.len() - 1;
        assert!((r(&p.points[last]) - end_r).abs() < 0.01, "{shape}");
        assert!(
            (r(&p.points[last - 3 * p.samples_per_turn.max(24)]) - end_r).abs() < 0.01,
            "{shape}"
        );
    }
}

/// Each shade's surface (shown inside the component, not made from its print) belongs to its
/// part, so the view can colour it, see through it or hide it with its shade.
#[test]
fn each_shades_surface_belongs_to_its_shade() {
    let src = with_part(
        LAMP,
        "tube",
        &[
            ("mount", Literal::Text("main.end_out".into())),
            ("shape", Literal::Text("tube".into())),
        ],
    );
    let e = run(&src);
    let owners: Vec<Option<usize>> = e.drawing.mesh_parts.iter().map(|(_, p)| *p).collect();
    assert_eq!(owners, [Some(0), Some(1)]);
}

/// A shade that opens out into its straight end (a bell flat at its rim, a cone) rounds into it
/// with the fillet, as a sphere closing in does: the wall's angle comes down to vertical in
/// small steps, with no corner, and the straight end then carries on at the opening's radius.
#[test]
fn shades_that_open_out_round_into_their_straight_end() {
    use Literal::{Bool, Number, Text};
    for shape in ["bell", "cone", "sphere"] {
        let src = set_values(
            LAMP,
            &[
                ("main.shape".into(), Text(shape.into())),
                ("main.end_straight".into(), Bool(true)),
                ("main.end_len".into(), Number(60.0)),
                ("main.fillet".into(), Number(100.0)),
            ],
        )
        .unwrap();
        let (e, v) = crate::eval::step_values(&src, Quality::Final);
        assert!(e.errors().next().is_none(), "{shape}: {:?}", e.diagnostics);
        let list = |n: &str| match v.get(n) {
            Some(crate::value::Value::List(l)) => l
                .items
                .iter()
                .map(|x| match x {
                    crate::value::Value::Number(k) => *k,
                    _ => f64::NAN,
                })
                .collect::<Vec<f64>>(),
            _ => panic!("{n}"),
        };
        let (r, l) = (list("main.full_r"), list("main.full_l"));
        let n = r.len();
        assert_eq!(l[n - 1], 0.0, "{shape}: straight at the end");
        assert!(
            (r[n - 1] - r[n - 2]).abs() < 1e-9,
            "{shape}: the straight end"
        );
        // From the shade into the straight end: no step in the wall's angle over 6°.
        let worst = l
            .windows(2)
            .skip(n / 2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f64::max);
        assert!(worst < 6.0, "{shape}: a corner of {worst}°");
    }
}

/// The Plan's marks lead to the settings that drive each piece: a shade's are its own (inside
/// the component, `fillet` is `main.fillet`), placed where it goes; a straight end only has one
/// when it's there. A mark naming no setting is a warning.
#[test]
fn marks_lead_to_each_shades_own_settings() {
    let e = run(LAMP);
    let mark = |label: &str| e.marks.iter().find(|m| m.label.as_deref() == Some(label));
    assert_eq!(
        mark("Fillet").unwrap().settings,
        ["main.fillet", "main.pattern_fillet"]
    );
    assert!(mark("Straight end").is_some(), "the sphere ends straight");
    let start = &mark("Start").unwrap().lines[0];
    assert_eq!((start[0][0], start[0][2]), (23.0, 0.0));
    let tube = with_part(
        LAMP,
        "tube",
        &[
            ("mount", Literal::Text("main.end_out".into())),
            ("shape", Literal::Text("tube".into())),
        ],
    );
    let e = run(&tube);
    let tube_marks: Vec<&str> = e
        .marks
        .iter()
        .filter(|m| m.settings.iter().all(|s| s.starts_with("tube.")))
        .filter_map(|m| m.label.as_deref())
        .collect();
    assert_eq!(tube_marks, ["Start"], "a tube is one straight piece");
    let lampshade = include_str!("../../../fixtures/templates/lampshade.easycad");
    let e = run(lampshade);
    assert!(
        e.marks
            .iter()
            .any(|m| m.settings == ["fillet", "pattern_fillet"])
    );
    assert!(
        e.marks.iter().all(|m| m.label.as_deref() != Some("Lip")),
        "no lip on a cone"
    );
    let broken = lampshade.replace(
        "mark pick(not_tube, mark_fillet, []) for fillet,",
        "mark pick(not_tube, mark_fillet, []) for filet,",
    );
    let e = run(&broken);
    assert!(
        e.diagnostics
            .iter()
            .any(|d| d.message == "`mark … for filet`: there's no setting `filet`")
    );
}

/// A bell or dome wider than it is tall says how to fix it instead of failing deep inside.
#[test]
fn a_shade_too_wide_for_its_height_says_so() {
    use Literal::{Number, Text};
    for (shape, words) in [
        ("bell", "This bell is wider"),
        ("dome", "This dome is wider"),
    ] {
        let src = set_values(
            LAMP,
            &[
                ("main.shape".into(), Text(shape.into())),
                ("main.opening".into(), Number(300.0)),
            ],
        )
        .unwrap();
        let e = run(&src);
        let errors: Vec<_> = e.errors().map(|d| d.message.as_str()).collect();
        assert_eq!(errors.len(), 1, "{shape}: {:?}", e.diagnostics);
        assert!(errors[0].starts_with(words), "{}", errors[0]);
    }
    let src = set_values(
        LAMP,
        &[
            ("main.shape".into(), Text("bell".into())),
            ("main.opening".into(), Number(300.0)),
            ("main.max_angle".into(), Number(60.0)),
        ],
    )
    .unwrap();
    let e = run(&src);
    assert!(e.errors().next().is_none(), "{:?}", e.diagnostics);
}

/// A closed end: the shade's end shut by a flat disc that rises through a fillet into the wall,
/// printed disc down. Its print starts on the bed with the disc (rings in a spiral, out to where
/// the fillet starts), then the shade as any shade prints, from there in one spiral to the
/// start's thread, compensated where it leans (its fillet leaves the disc flat) and a pitch a turn
/// where it's straight; shown where it goes (its disc at the top of a shade going up), its
/// end with no ports. The same shade open prints as before.
#[test]
fn a_shade_with_a_closed_end_prints_its_disc_first() {
    use Literal::{Bool, Number, Text};
    let with = |cap: bool| {
        set_values(
            LAMP,
            &[
                ("main.shape".into(), Text("bell in-out".into())),
                ("main.end_d".into(), Number(120.0)),
                ("main.closed".into(), Bool(cap)),
                ("main.closed_fillet".into(), Number(15.0)),
            ],
        )
        .unwrap()
    };
    let e = run(&with(true));
    assert!(warnings(&e).is_empty(), "{:?}", e.diagnostics);
    let p = &e.prints[0].path;
    // On the bed first, at the disc's layer (the pitch), round the middle.
    let first = p.points.iter().position(|q| q[2] > 0.0).unwrap();
    assert!(
        (p.points[first][2] - 2.5).abs() < 1e-6,
        "{:?}",
        p.points[first]
    );
    let r = |q: &[f64; 3]| q[0].hypot(q[1]);
    let disc: Vec<f64> = p
        .points
        .iter()
        .filter(|q| (q[2] - 2.5).abs() < 1e-6)
        .map(r)
        .collect();
    assert!(
        disc.iter().cloned().fold(f64::MAX, f64::min) < 10.0,
        "the disc fills the middle"
    );
    // Up to the thread at the start's radius (23 mm on the E27), the last turns a pitch apart.
    let last = p.points.len() - 1;
    assert!(
        (r(&p.points[last]) - 23.0).abs() < 0.5,
        "{}",
        r(&p.points[last])
    );
    let top = p.points[last][2];
    let a_turn_down = p.points.iter().rev().find(|q| q[2] < top - 2.4).unwrap();
    assert!(
        (top - a_turn_down[2] - 2.5).abs() < 0.1,
        "{} {}",
        top,
        a_turn_down[2]
    );
    // The fillet is compensated as every shade is (layer height, the default): where it leaves
    // the disc, nearly flat, its turns rise far less than a pitch.
    let starts: Vec<f64> = (0..p.points.len())
        .filter(|&i| p.turn[i] >= 1.0 && p.turn[i].fract() == 0.0 && !p.travel[i])
        .map(|i| p.points[i][2])
        .collect();
    // One travel, to the disc's start: from the disc into the wall it carries straight on.
    assert_eq!(p.travel.iter().filter(|t| **t).count(), 1, "travels");
    let first_rise = starts[1] - starts[0];
    assert!(
        first_rise < 1.0,
        "the fillet's first turn rises {first_rise}"
    );
    // Shown going up from the socket: the disc at the top, the thread at the bottom.
    let x = p.view.unwrap();
    let shown_first = x.apply(p.points[first]);
    let shown_last = x.apply(p.points[last]);
    assert!(
        shown_first[2] > shown_last[2] + 100.0,
        "{shown_first:?} {shown_last:?}"
    );
    assert!(shown_last[2] < 25.0);
    assert_eq!(
        port(&e, "main.end_out")[3],
        0.0,
        "closed: nothing mounts on its end"
    );
    assert!(e.marks.iter().any(|m| m.settings == ["main.closed_fillet"]));
    crate::gcode::write(p, &crate::gcode::Profile::default(), "Lamp").unwrap();
    // Open, it's the vase as before.
    let open = run(&with(false));
    assert!(open.prints[0].path.points[1][2] < 2.5);
    assert!(
        port(&open, "main.end_out")[3] > 0.0,
        "open, its straight end takes shades again"
    );
}

/// A straight start 122–126 mm long met its fillet a rounding error lower (124.99999999999999
/// after 125), and vase_revolve took that for the profile going down. The owner's shade: a cone
/// with a 125 mm start, a 20 mm fillet, opening 195 mm over 107 mm, a 53 mm straight end.
#[test]
fn a_straight_start_of_any_length_meets_its_fillet() {
    use Literal::{Bool, Number, Text};
    for start in [122.0, 123.0, 124.0, 125.0, 126.0] {
        let src = set_values(
            LAMP,
            &[
                ("main.shape".into(), Text("cone".into())),
                ("main.start_len".into(), Number(start)),
                ("main.fillet".into(), Number(20.0)),
                ("main.opening".into(), Number(195.0)),
                ("main.transition".into(), Number(107.0)),
                ("main.end_straight".into(), Bool(true)),
                ("main.end_len".into(), Number(53.0)),
            ],
        )
        .unwrap();
        let e = run(&src);
        assert!(e.errors().next().is_none(), "{start}: {:?}", e.diagnostics);
    }
}

/// The closed end's disc runs straight on into the wall: its spiral ends on the wall's first
/// point (no step out onto the fillet), whatever the slicing or the compensation, in the lamp
/// and in the single lampshade. The owner's
/// shade (12 Nov 2026): a cone opening to 195 mm with an 18 mm closed fillet stepped 1.4 mm out
/// from the disc's edge to the wall's first turn. With the shade's own layer height and line
/// width, the disc (at the shade's end) takes them.
#[test]
fn a_closed_end_runs_from_its_disc_into_the_wall_without_a_step() {
    use Literal::{Bool, Number, Text};
    // The lamp's shade, and the single lampshade (the same arithmetic, its own names); the last
    // rows with the shade's own layer height and line width.
    let lampshade = include_str!("../../../fixtures/templates/lampshade.easycad");
    for ((slicing, comp, layer, shade_layer, shade_line), (template, part)) in [
        ("height", "layer height", 0.0, 0.0, 0.0),
        ("height", "width", 0.0, 0.0, 0.0),
        ("height", "off", 1.5, 0.0, 0.0),
        ("surface", "layer height", 0.0, 0.0, 0.0),
        ("height", "layer height", 0.0, 1.5, 8.0),
        ("height", "width", 0.0, 1.2, 7.0),
        ("surface", "layer height", 0.0, 1.5, 8.0),
    ]
    .into_iter()
    .flat_map(|c| [(c, (LAMP, "main.")), (c, (lampshade, ""))])
    {
        let own = |name: &str| format!("{part}{name}");
        let w = if shade_line > 0.0 { shade_line } else { 6.0 };
        let src = set_values(
            template,
            &[
                (own("shape"), Text("cone".into())),
                (own("opening"), Number(195.0)),
                (own("transition"), Number(107.0)),
                (own("fillet"), Number(20.0)),
                (own("closed"), Bool(true)),
                (own("closed_fillet"), Number(18.0)),
                (own("closed_layer"), Number(layer)),
                ("slicing".into(), Text(slicing.into())),
                ("compensation".into(), Text(comp.into())),
                ("shade_layer".into(), Number(shade_layer)),
                ("shade_line".into(), Number(shade_line)),
            ],
        )
        .unwrap();
        let e = run(&src);
        assert!(warnings(&e).is_empty(), "{:?}", e.diagnostics);
        let p = &e.prints[0].path;
        let disc_z = p.points.iter().find(|q| q[2] > 0.0).unwrap()[2];
        let disc_layer = [layer, shade_layer, 2.5].into_iter().find(|&l| l > 0.0);
        assert!((disc_z - disc_layer.unwrap()).abs() < 1e-9, "{disc_z}");
        let r = |q: [f64; 3]| q[0].hypot(q[1]);
        let ang = |q: [f64; 3]| q[1].atan2(q[0]);
        // Every move on the disc (past its middle) steps out about as fast as its spiral does (a
        // line a turn), the last one onto the wall's first point too.
        let on_disc: Vec<usize> = (1..p.points.len())
            .filter(|&i| p.points[i][2] == disc_z && p.points[i - 1][2] == disc_z)
            .filter(|&i| r(p.points[i - 1]) > 12.0)
            .collect();
        assert!(on_disc.len() > 50);
        for &i in &on_disc {
            let (a, b) = (p.points[i - 1], p.points[i]);
            let turned = (ang(b) - ang(a)).rem_euclid(std::f64::consts::TAU);
            let allowed = 1.1 * w * turned / std::f64::consts::TAU + 0.05;
            assert!(
                (r(b) - r(a)).abs() <= allowed,
                "{slicing} {comp}: a step out from r {} to {} at {a:?}",
                r(a),
                r(b)
            );
        }
        // Then the wall rises from there, round the same circle.
        let last = *on_disc.last().unwrap();
        let next = p.points[last + 1];
        assert!(next[2] > disc_z && (r(next) - r(p.points[last])).abs() < 1e-6);
        // The disc fills the middle, a line apart.
        assert!(p.points.iter().any(|q| q[2] == disc_z && r(*q) < 3.0));
    }
}

/// A closed end's fillet meets a curved wall tangent: on a bell in-out (an S-curve where it
/// ends), the profile's lean never jumps where the fillet ends, in the lamp or the lampshade.
#[test]
fn a_closed_ends_fillet_meets_a_curved_wall_tangent() {
    use Literal::{Bool, Number, Text};
    let lampshade = include_str!("../../../fixtures/templates/lampshade.easycad");
    for (template, part) in [(LAMP, "main."), (lampshade, "")] {
        let own = |name: &str| format!("{part}{name}");
        let src = set_values(
            template,
            &[
                (own("shape"), Text("bell in-out".into())),
                (own("end_d"), Number(120.0)),
                (own("closed"), Bool(true)),
                (own("closed_fillet"), Number(25.0)),
            ],
        )
        .unwrap();
        let (e, v) = crate::eval::step_values(&src, Quality::Final);
        assert!(e.diagnostics.is_empty(), "{:?}", e.diagnostics);
        let Some(crate::value::Value::List(lean)) = v.get(&own("print_l")) else {
            panic!("no lean list");
        };
        let lean: Vec<f64> = lean
            .items
            .iter()
            .map(|x| match x {
                crate::value::Value::Number(n) => *n,
                _ => f64::NAN,
            })
            .collect();
        let worst = lean
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f64::max);
        assert!(worst < 12.0, "{part}: the lean jumps {worst}° ({lean:?})");
    }
}

/// A brim is a print aid (`aid`): it prints, but it isn't part of the shade, so a shade screwed
/// onto the throat right where the brim lies on the bed (a short tube round it) doesn't run into
/// it. Unmarked, it would.
#[test]
fn a_brim_is_a_print_aid_that_nothing_runs_into() {
    use Literal::{Bool, Number, Text};
    let with = |src: &str| {
        let src = set_values(src, &[("brim".into(), Bool(true))]).unwrap();
        with_part(
            &src,
            "cone",
            &[
                ("mount", Text("main.start_out".into())),
                ("along", Number(0.0)),
                ("shape", Text("tube".into())),
                ("length", Number(15.0)),
            ],
        )
    };
    let e = run(&with(LAMP));
    assert!(warnings(&e).is_empty(), "{:?}", e.diagnostics);
    // The brim still prints, round the main shade's first turn, and only it is an aid.
    let main = &e.prints.iter().find(|p| p.name == "main").unwrap().path;
    let aids = (0..main.points.len()).filter(|&i| main.is_aid(i)).count();
    assert!(aids > 100 && aids < main.points.len() / 2, "{aids}");
    let unmarked = LAMP.replace("aid(brim_path)", "(brim_path)");
    assert_ne!(unmarked, LAMP);
    let e = run(&with(&unmarked));
    assert!(
        e.diagnostics
            .iter()
            .any(|d| d.message.contains("run into each other")),
        "{:?}",
        e.diagnostics
    );
}

const LAMPSHADE: &str = include_str!("../../../fixtures/templates/lampshade.easycad");

/// One turn of a vase-mode spiral as printed: where it starts, how far the next one starts
/// above it, its line width and the layer height its bead is extruded for.
#[derive(Debug, Clone, Copy)]
struct TurnAt {
    z: f64,
    rise: f64,
    width: f64,
    layer: f64,
}

/// The spiral's whole turns (from the second on: the first ramps up from the bed), in order.
fn turns(p: &crate::toolpath::Toolpath) -> Vec<TurnAt> {
    let starts: Vec<usize> = (0..p.points.len())
        .filter(|&i| !p.travel[i] && p.turn[i] >= 1.0 && p.turn[i].fract() == 0.0)
        .collect();
    starts
        .windows(2)
        .map(|w| {
            let part = p.parts[p.part[w[0] + 1] as usize];
            TurnAt {
                z: p.points[w[0]][2],
                rise: p.points[w[1]][2] - p.points[w[0]][2],
                width: part.width,
                layer: part.layer,
            }
        })
        .collect()
}

fn lampshade_with(values: &[(&str, Literal)]) -> Evaluation {
    let values: Vec<(String, Literal)> = values
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect();
    run(&set_values(LAMPSHADE, &values).unwrap())
}

/// The shade's own layer height and line width, 0 (as they ship) or set to the thread's pitch
/// and line, print exactly what the thread's alone did: the same toolpath, whatever the
/// slicing, the compensation or the way up.
#[test]
fn a_shade_layer_as_the_threads_changes_nothing() {
    use Literal::{Bool, Number, Text};
    for (slicing, comp, wide) in [
        ("height", "layer height", false),
        ("height", "width", true),
        ("surface", "layer height", false),
    ] {
        let base = [
            ("slicing", Text(slicing.into())),
            ("compensation", Text(comp.into())),
            ("wide_down", Bool(wide)),
            ("shape", Text("bell".into())),
            ("max_angle", Number(60.0)),
            ("brim", Bool(true)),
        ];
        let as_shipped = lampshade_with(&base);
        let mut same = base.to_vec();
        same.push(("shade_layer", Number(2.5)));
        same.push(("shade_line", Number(6.0)));
        let set = lampshade_with(&same);
        let (a, b) = (as_shipped.print.unwrap(), set.print.unwrap());
        assert!(a.path == b.path, "{slicing} {comp} {wide}");
        // The lamp's shade, closed or with a straight end, as well.
        for closed in [false, true] {
            let at = |layer: f64, line: f64| {
                let src = set_values(
                    LAMP,
                    &[
                        ("main.closed".into(), Bool(closed)),
                        ("slicing".into(), Text(slicing.into())),
                        ("compensation".into(), Text(comp.into())),
                        ("shade_layer".into(), Number(layer)),
                        ("shade_line".into(), Number(line)),
                    ],
                )
                .unwrap();
                run(&src).prints[0].path.clone()
            };
            assert!(
                at(0.0, 0.0) == at(2.5, 6.0),
                "lamp {slicing} {comp} {closed}"
            );
        }
    }
}

/// The throat prints at the thread's pitch and line, the shade at its own: through the fillet
/// an S-curve from one to the other, a little every turn; no fillet, at once. Squeezed on the
/// overhang (layer-height compensation), each bead still has its own layer's cross-section.
#[test]
fn the_shade_prints_at_its_own_layer_height_and_line_width() {
    use Literal::{Bool, Number, Text};
    // A cone at 44°: the throat 20 mm, a 30 mm fillet rising to about z 41.
    let e = lampshade_with(&[
        ("fillet", Number(30.0)),
        ("transition", Number(80.0)),
        ("opening", Number(200.0)),
        ("shade_layer", Number(1.5)),
        ("shade_line", Number(8.0)),
        // Even compensation at full strength (the template's is test 8's steep curve).
        ("strength", Number(100.0)),
        ("steep", Number(0.0)),
    ]);
    assert!(e.errors().next().is_none(), "{:?}", e.diagnostics);
    let t = turns(&e.print.as_ref().unwrap().path);
    let throat: Vec<&TurnAt> = t.iter().filter(|t| t.z + t.rise < 20.0 - 1e-9).collect();
    assert!(throat.len() >= 5);
    for t in &throat {
        assert!(
            (t.rise - 2.5).abs() < 1e-9 && t.width == 6.0 && t.layer == 2.5,
            "{t:?}"
        );
    }
    // Well into the shade: 1.5 mm layers squeezed by the lean's cosine (100 %), 8 mm lines, full
    // beads.
    let shade: Vec<&TurnAt> = t.iter().filter(|t| t.z > 50.0).collect();
    assert!(shade.len() > 10);
    let lean = (100.0f64 - 23.0).atan2(80.0);
    for t in &shade {
        assert!(
            (t.rise - 1.5 * lean.cos()).abs() < 1e-6 && t.width == 8.0 && t.layer == 1.5,
            "{t:?}"
        );
    }
    // Through the fillet: the bead's layer only falls and its line only widens, a little at a
    // time.
    for w in t.windows(2) {
        let (a, b) = (w[0], w[1]);
        assert!(b.layer <= a.layer + 1e-12 && b.width >= a.width - 1e-12);
        assert!(b.width - a.width <= 0.2 * 2.0, "{a:?} {b:?}");
        assert!(a.layer - b.layer <= 0.2 * 1.0, "{a:?} {b:?}");
    }
    let between = t.iter().filter(|t| t.width > 6.0 && t.width < 8.0).count();
    assert!(between >= 8, "{between} turns in the fillet");
    // No fillet: the throat's last turn is the thread's, the next the shade's.
    let e = lampshade_with(&[
        ("fillet", Number(0.0)),
        ("shade_layer", Number(1.5)),
        ("shade_line", Number(8.0)),
        ("compensation", Text("off".into())),
    ]);
    let t = turns(&e.print.as_ref().unwrap().path);
    assert!(t.iter().all(|t| t.width == 6.0 || t.width == 8.0));
    let first_shade = t.iter().position(|t| t.width == 8.0).unwrap();
    assert!((t[first_shade - 1].rise - 2.5).abs() < 1e-9);
    assert!((t[first_shade].z - 20.0).abs() < 2.5);
    assert!((t[first_shade + 1].rise - 1.5).abs() < 1e-9);
    // Width compensation scales the shade's own line; wide edge down and along the surface it
    // prints too, without a word.
    for (comp, wide, slicing) in [
        ("width", false, "height"),
        ("layer height", true, "height"),
        ("layer height", false, "surface"),
        ("width", true, "surface"),
    ] {
        let e = lampshade_with(&[
            ("shade_layer", Number(1.5)),
            ("shade_line", Number(8.0)),
            ("compensation", Text(comp.into())),
            ("wide_down", Bool(wide)),
            ("slicing", Text(slicing.into())),
            ("strength", Number(100.0)),
            ("steep", Number(0.0)),
        ]);
        assert!(
            e.diagnostics.is_empty(),
            "{comp} {wide} {slicing}: {:?}",
            e.diagnostics
        );
        let t = turns(&e.print.as_ref().unwrap().path);
        assert!(t.iter().all(|t| t.width >= 6.0 - 1e-9));
        if comp == "width" && slicing == "height" {
            // The 45° cone's beads: 8 ÷ cos 45°.
            assert!(t.iter().any(|t| (t.width - 8.0 * 2f64.sqrt()).abs() < 1e-6));
        }
        // The thread's end (on the bed, or at the top turned over) is at the pitch.
        let thread = if wide { t[t.len() - 2] } else { t[1] };
        assert!(thread.width == 6.0 && thread.layer == 2.5, "{thread:?}");
    }
}

/// In the lamp a shade's straight end is a thread too: through the end's fillet it eases back to
/// the pitch and the line, so shades screw onto it. A tube is all thread.
#[test]
fn a_lamp_shade_eases_back_to_the_thread_at_its_straight_end() {
    use Literal::{Bool, Number, Text};
    let src = set_values(
        LAMP,
        &[
            ("shade_layer".into(), Number(1.5)),
            ("shade_line".into(), Number(8.0)),
        ],
    )
    .unwrap();
    let e = run(&src);
    assert!(warnings(&e).is_empty(), "{:?}", e.diagnostics);
    let t = turns(&e.prints[0].path);
    let top = t.last().map(|t| t.z + t.rise).unwrap();
    // The sphere's straight end is the last 20 mm (as it ships): there, the thread's.
    let end: Vec<&TurnAt> = t.iter().filter(|t| t.z > top - 19.0).collect();
    assert!(end.len() >= 5);
    for t in &end[..end.len() - 1] {
        assert!(
            (t.rise - 2.5).abs() < 1e-9 && t.width == 6.0 && t.layer == 2.5,
            "{t:?}"
        );
    }
    // The start's thread too, and the shade between them at its own.
    assert!(t[1].width == 6.0 && t[1].layer == 2.5);
    assert!(
        t.iter()
            .filter(|t| t.layer == 1.5 && t.width == 8.0)
            .count()
            > 20
    );
    // A tube on the socket: all thread, whatever the shade's settings.
    let tube = set_values(&src, &[("main.shape".into(), Text("tube".into()))]).unwrap();
    let t = turns(&run(&tube).prints[0].path);
    assert!(t.iter().all(|t| t.width == 6.0 && t.layer == 2.5));
    // Closed and printed wide edge down, it runs too.
    for (key, on) in [("main.closed", true), ("main.wide_down", true)] {
        let s = set_values(&src, &[(key.into(), Bool(on))]).unwrap();
        let e = run(&s);
        assert!(warnings(&e).is_empty(), "{key}: {:?}", e.diagnostics);
    }
}

/// A cone in-out's fillets meet its straight lines tangent: the start's fillet ends at the
/// outward line's lean, the straight end's at the inward line's (the owner's lamp, 13 Nov 2026:
/// both ended 8° short, at the average of the two lines' leans, a kink where they met).
#[test]
fn a_cone_in_outs_fillets_meet_its_lines_without_a_kink() {
    use Literal::{Bool, Number, Text};
    let num = |v: Option<&crate::value::Value>| match v {
        Some(crate::value::Value::Number(n)) => *n,
        other => panic!("{other:?}"),
    };
    let lampshade = include_str!("../../../fixtures/templates/lampshade.easycad");
    for (template, part, end) in [(LAMP, "main.", "end_straight"), (lampshade, "", "lip")] {
        let own = |name: &str| format!("{part}{name}");
        let src = set_values(
            template,
            &[
                (own("shape"), Text("cone in-out".into())),
                (own("fillet"), Number(41.0)),
                (own("widest"), Number(330.0)),
                (own("inout_h"), Number(137.0)),
                (own(end), Bool(true)),
            ],
        )
        .unwrap();
        let (e, v) = crate::eval::step_values(&src, Quality::Final);
        assert!(e.diagnostics.is_empty(), "{part}: {:?}", e.diagnostics);
        let (a1, a2) = (num(v.get(&own("coi_a1"))), num(v.get(&own("coi_a2"))));
        assert!(a1 > 40.0 && a2 < -40.0, "{a1} {a2}");
        assert!(num(v.get(&own("blended"))) == 1.0 && num(v.get(&own("lip_arc"))) == 1.0);
        assert!(
            (num(v.get(&own("p_l"))) - a1).abs() < 1e-9,
            "{part}: the start's fillet"
        );
        assert!(
            (num(v.get(&own("q_l"))) + a2).abs() < 1e-9,
            "{part}: the end's fillet"
        );
    }
}

/// A bell in-out with a straight band at its widest (`widest_len`): out, straight down the band
/// at the widest radius, then in, the wall's lean never jumping (level where the curves meet the
/// band), in the lamp and the lampshade, open, closed or with a straight end. 0: no band.
#[test]
fn a_bell_in_out_can_run_straight_at_its_widest() {
    use Literal::{Bool, Number, Text};
    let nums = |v: Option<&crate::value::Value>| match v {
        Some(crate::value::Value::List(l)) => l
            .items
            .iter()
            .map(|x| match x {
                crate::value::Value::Number(n) => *n,
                _ => f64::NAN,
            })
            .collect::<Vec<f64>>(),
        other => panic!("{other:?}"),
    };
    let lampshade = include_str!("../../../fixtures/templates/lampshade.easycad");
    for (template, part, end) in [(LAMP, "main.", "end_straight"), (lampshade, "", "lip")] {
        let own = |name: &str| format!("{part}{name}");
        for (band, extra) in [(60.0, ""), (0.0, ""), (60.0, "closed"), (60.0, "end")] {
            let mut values = vec![
                (own("shape"), Text("bell in-out".into())),
                (own("widest"), Number(240.0)),
                (own("inout_h"), Number(220.0)),
                (own("widest_len"), Number(band)),
            ];
            match extra {
                "closed" => values.push((own("closed"), Bool(true))),
                "end" => values.push((own(end), Bool(true))),
                _ => {}
            }
            let src = set_values(template, &values).unwrap();
            let (e, v) = crate::eval::step_values(&src, Quality::Final);
            assert!(
                e.diagnostics.is_empty(),
                "{part} {band} {extra}: {:?}",
                e.diagnostics
            );
            let (r, z, l) = (
                nums(v.get(&own("bio_r"))),
                nums(v.get(&own("bio_z"))),
                nums(v.get(&own("bio_l"))),
            );
            // At the widest radius (120) it runs straight for the band's length (a point at
            // each end of it with no band: one point there).
            let at: Vec<f64> = (0..r.len())
                .filter(|&i| (r[i] - 120.0).abs() < 1e-9)
                .map(|i| z[i])
                .collect();
            assert_eq!(at.len(), if band > 0.0 { 2 } else { 1 }, "{part} {band}");
            assert!((at[at.len() - 1] - at[0] - band).abs() < 1e-9);
            assert!(z.windows(2).all(|w| w[1] >= w[0]), "rises");
            let jump = l
                .windows(2)
                .map(|w| (w[1] - w[0]).abs())
                .fold(0.0, f64::max);
            assert!(jump < 10.0, "{part} {band}: the lean jumps {jump}°");
            assert!(!e.prints.is_empty() || e.print.is_some());
        }
    }
}

/// A cone in-out with a straight band at its widest and its corners there filleted
/// (`widest_fillet`): the wall's lean turns in steps of a few degrees at most everywhere (tangent
/// arcs, no corner), it never passes the widest radius, and it runs straight for the band
/// between the arcs. In the lamp and the lampshade; open, closed, with a straight end; and with
/// no band (one corner, filleted).
#[test]
fn a_cone_in_out_can_run_straight_at_its_widest_with_filleted_corners() {
    use Literal::{Bool, Number, Text};
    let nums = |v: Option<&crate::value::Value>| match v {
        Some(crate::value::Value::List(l)) => l
            .items
            .iter()
            .map(|x| match x {
                crate::value::Value::Number(n) => *n,
                _ => f64::NAN,
            })
            .collect::<Vec<f64>>(),
        other => panic!("{other:?}"),
    };
    let lampshade = include_str!("../../../fixtures/templates/lampshade.easycad");
    for (template, part, end) in [(LAMP, "main.", "end_straight"), (lampshade, "", "lip")] {
        let own = |name: &str| format!("{part}{name}");
        for (band, extra) in [(50.0, ""), (0.0, ""), (50.0, "closed"), (50.0, "end")] {
            let mut values = vec![
                (own("shape"), Text("cone in-out".into())),
                (own("widest"), Number(260.0)),
                (own("inout_h"), Number(220.0)),
                (own("fillet"), Number(30.0)),
                (own("widest_len"), Number(band)),
                (own("widest_fillet"), Number(30.0)),
            ];
            match extra {
                "closed" => values.push((own("closed"), Bool(true))),
                "end" => values.push((own(end), Bool(true))),
                _ => {}
            }
            let src = set_values(template, &values).unwrap();
            let (e, v) = crate::eval::step_values(&src, Quality::Final);
            assert!(
                e.diagnostics.is_empty(),
                "{part} {band} {extra}: {:?}",
                e.diagnostics
            );
            let (r, z, l) = (
                nums(v.get(&own("coi_r"))),
                nums(v.get(&own("coi_z"))),
                nums(v.get(&own("coi_l"))),
            );
            assert!(
                z.windows(2).all(|w| w[1] >= w[0] - 1e-9),
                "{part} {band}: rises"
            );
            assert!(
                r.iter().all(|&x| x <= 130.0 + 1e-9),
                "{part} {band}: within the widest"
            );
            let jump = l
                .windows(2)
                .map(|w| (w[1] - w[0]).abs())
                .fold(0.0, f64::max);
            assert!(jump < 3.0, "{part} {band} {extra}: the lean jumps {jump}°");
            // Rounded: the corner itself is cut off (nothing reaches the widest radius except
            // along the band).
            let at: Vec<f64> = (0..r.len())
                .filter(|&i| (r[i] - 130.0).abs() < 1e-6)
                .map(|i| z[i])
                .collect();
            if band > 0.0 {
                assert_eq!(at.len(), 2, "{part}: the band's two ends");
                assert!(at[1] - at[0] > 1.0 && at[1] - at[0] < band, "{:?}", at);
            } else {
                assert!(at.len() <= 1, "{part}: one point at most, the arc's top");
            }
        }
    }
}

/// An open top ends at the thread's pitch: the owner's sphere (13 Nov 2026), printed wide edge
/// down with 5 mm shade layers, its throat (the thread, 2.5 mm a turn) on top. What was left
/// below the top (0.68 mm) was a whole turn rising only that much, so the spiral looked to run
/// down at the end; now the last turn rises at the pitch and stops part way round on the top.
#[test]
fn an_open_tops_last_turn_keeps_the_pitch() {
    use Literal::{Bool, Number, Text};
    let lampshade = include_str!("../../../fixtures/templates/lampshade.easycad");
    let src = set_values(
        lampshade,
        &[
            ("shape".into(), Text("sphere".into())),
            ("throat".into(), Number(35.0)),
            ("fillet".into(), Number(60.0)),
            ("opening".into(), Number(178.0)),
            ("transition".into(), Number(80.0)),
            ("sphere".into(), Number(300.0)),
            ("lip".into(), Bool(true)),
            ("lip_length".into(), Number(0.0)),
            ("lip_fillet".into(), Number(32.0)),
            ("wide_down".into(), Bool(true)),
            ("shade_layer".into(), Number(5.0)),
            ("shade_line".into(), Number(10.0)),
            ("strength".into(), Number(60.0)),
            ("steep".into(), Number(0.4)),
        ],
    )
    .unwrap();
    let e = run(&src);
    assert!(e.diagnostics.is_empty(), "{:?}", e.diagnostics);
    let p = &e.prints[0].path;
    let n = p.points.len() - 1;
    let last = p.turn[n];
    let whole = last.floor();
    assert!(
        last - whole > 0.05 && last - whole < 0.95,
        "part of a turn: {last}"
    );
    // Where each of the last turns starts, and where the spiral ends: a pitch a turn throughout.
    let z_at = |k: f64| {
        let i = (0..=n).find(|&i| p.turn[i] >= k - 1e-9).unwrap();
        p.points[i][2]
    };
    let rise = z_at(whole) - z_at(whole - 1.0);
    assert!((rise - 2.5).abs() < 1e-6, "{rise}");
    let pitch = (p.points[n][2] - z_at(whole)) / (last - whole);
    assert!((pitch - 2.5).abs() < 1e-6, "the last turn's pitch: {pitch}");
}

/// The brim's own extrusion (`brim_extrusion`): at 150 % every brim move puts out half as much
/// again, every other move as before; at 100 % (the default) the brim is untouched. In each
/// template with a brim.
#[test]
fn the_brim_has_its_own_extrusion() {
    use crate::gcode::{self, Profile};
    use Literal::{Bool, Number};
    let templates = [
        include_str!("../../../fixtures/templates/lampshade.easycad"),
        LAMP,
        include_str!("../../../fixtures/templates/bend-stool.easycad"),
        include_str!("../../../fixtures/templates/thread-connector.easycad"),
    ];
    for template in templates {
        let moves = |pct: f64| -> Vec<(String, f64)> {
            let src = set_values(
                template,
                &[
                    ("brim".into(), Bool(true)),
                    ("brim_extrusion".into(), Number(pct)),
                ],
            )
            .unwrap();
            let e = run(&src);
            assert!(e.errors().next().is_none(), "{:?}", e.diagnostics);
            let path = &e.prints[0].path;
            let text = gcode::write(
                path,
                &Profile {
                    center: [500.0, 500.0],
                    ..Profile::default()
                },
                "Brim",
            )
            .unwrap()
            .text;
            text.lines()
                .filter(|l| l.starts_with("G1 ") && l.contains(" E"))
                .map(|l| {
                    let e: f64 = l
                        .split_whitespace()
                        .find_map(|w| w.strip_prefix('E'))
                        .and_then(|v| v.parse().ok())
                        .unwrap();
                    let at: String = l
                        .split_whitespace()
                        .filter(|w| !w.starts_with('E') && !w.starts_with('F'))
                        .collect::<Vec<_>>()
                        .join(" ");
                    (at, e)
                })
                .collect()
        };
        let (base, more) = (moves(1.0), moves(1.5));
        assert_eq!(base.len(), more.len());
        let (mut brim, mut rest) = (0, 0);
        for ((a, ea), (b, eb)) in base.iter().zip(&more) {
            assert_eq!(a, b, "the same moves");
            if (eb - ea).abs() < 1e-9 {
                rest += 1;
            } else {
                assert!((eb / ea - 1.5).abs() < 0.01, "{a}: {ea} → {eb}");
                brim += 1;
            }
        }
        assert!(brim > 20 && rest > brim, "{brim} brim moves, {rest} others");
    }
}

/// A tube with wings as a shade (`docs/tube-with-wings.md`): its straight start screws on (the
/// start ports only that long), the wings above it stop where a straight end starts, and more
/// shades screw onto that end, at its radius (wider when the tube widens as the wings fade out).
#[test]
fn a_tube_with_wings_is_a_shade_too() {
    use Literal::{Number, Text};
    // The first shade, on the socket, a tube with wings with these settings.
    let wings = |settings: &str| {
        LAMP.replace(
            "part main = shade(shape: \"sphere\", end_straight: true)",
            &format!(
                "part main = shade(shape: \"tube\", wings_on: true, wing_grow: 0, {settings})"
            ),
        )
    };
    let radius = |p: &crate::geom::P3| p[0].hypot(p[1]);
    // On the socket: 100 % inside, a 30 mm straight end, the wings fading out over 40 mm.
    let src = wings("wings: 100, wing_out: 40, end_straight: true, end_len: 30");
    assert!(src.contains("tube with wings"));
    let e = run(&src);
    assert!(warnings(&e).is_empty(), "{:?}", e.diagnostics);
    let path = &e.prints[0].path;
    assert!(path.travel.iter().skip(1).all(|t| !t));
    // The tube's own radius: half a line outside the socket's 40 mm thread.
    let r = 23.0;
    // Its start screws on only as far as the straight start; the end, 30 mm, a line outside.
    assert_eq!(port(&e, "main.start_out")[3], 20.0);
    let end = port(&e, "main.end_out");
    assert!(close(end[0], r + 6.0) && end[3] == 30.0, "{end:?}");
    // Up there the wings have stopped: one plain circle a layer.
    let top = end[1];
    let in_end: Vec<_> = path.points.iter().filter(|p| p[2] > top - 27.0).collect();
    assert!(in_end.len() > 50 && in_end.iter().all(|p| (radius(p) - r).abs() < 1e-6));
    // Further down, full wings (two walls in).
    let deepest = path
        .points
        .iter()
        .filter(|p| p[2] > 100.0 && p[2] < 120.0)
        .map(radius)
        .fold(f64::MAX, f64::min);
    assert!(close(deepest, r - 12.0), "{deepest}");
    // Without a straight end there's no end port.
    let open = run(&wings("wings: 100"));
    assert!(warnings(&open).is_empty(), "{:?}", open.diagnostics);
    assert_eq!(port(&open, "main.end_out")[3], 0.0);

    // Widening as they fade out, the end is wider: a shade screwed onto it runs a line outside
    // that, and nothing runs into anything.
    let wide = wings(
        "wings: 100, wing_out: 60, wing_widen: \"same layer length\", end_straight: true, end_len: 30",
    );
    let wide = with_part(
        &wide,
        "cone",
        &[
            ("mount", Text("main.end_out".into())),
            ("opening", Number(250.0)),
        ],
    );
    let e = run(&wide);
    assert!(warnings(&e).is_empty(), "{:?}", e.diagnostics);
    let end = port(&e, "main.end_out").to_vec();
    assert!(end[0] > r + 6.0 + 10.0, "{end:?}");
    let cone = &e.prints[1].path;
    assert!(
        close(radius(&cone.points[5]), end[0]),
        "{}",
        radius(&cone.points[5])
    );
}

/// Along a tube with wings a face takes a thread only where it rises exactly a pitch a turn: the
/// tube wall's free face when it rises along the tube wall; the deepest wings' innermost (or
/// outermost) wall when it rises along the wings, at a whole 100 % (or 200 %) of full turns; and
/// only along the full wings (not while they fade). Rising along the whole layer, no face does:
/// no port, so nothing can be screwed on there.
#[test]
fn wings_take_a_thread_only_where_they_rise_a_pitch_a_turn() {
    use Literal::Text;
    // The first shade, on a custom 80 mm thread (room for more walls inside), a 200 mm tube with
    // wings from its 20 mm start, fading in over 60 mm, full to the top: full wings from 60 mm
    // above the start (80 mm up) to the top, 120 mm.
    let tube = |settings: &str| {
        LAMP.replace(
            "param socket       = \"E27\"",
            "param socket       = \"custom\"",
        )
        .replace("param thread_d     = 40 mm", "param thread_d     = 80 mm")
        .replace(
            "part main = shade(shape: \"sphere\", end_straight: true)",
            &format!(
                "part main = shade(shape: \"tube\", wings_on: true, wing_grow: 0, {settings})"
            ),
        )
    };
    // The tube's own radius: half a line outside the 80 mm thread.
    let r = 43.0;
    let ports = |settings: &str| {
        let e = run(&tube(settings));
        assert!(warnings(&e).is_empty(), "{settings}: {:?}", e.diagnostics);
        (
            port(&e, "main.wings_out").to_vec(),
            port(&e, "main.wings_in").to_vec(),
        )
    };
    // Along the whole layer: nothing, inside or out.
    for side in ["inside", "outside"] {
        let (out, inn) = ports(&format!("wings: 100, wing_side: \"{side}\""));
        assert_eq!((out[3], inn[3]), (0.0, 0.0), "{side}");
    }
    // Along the tube wall: its free face, a line plus the fit off it, all of the full wings.
    let (out, inn) = ports("wings: 100, wing_rise: \"tube wall\"");
    assert!(
        close(out[0], r + 6.0) && close(out[3], 120.0) && inn[3] == 0.0,
        "{out:?}"
    );
    assert!(close(out[1], 20.0 + 60.0) && out[2] == 1.0, "{out:?}");
    let (out, inn) = ports("wings: 100, wing_side: \"outside\", wing_rise: \"tube wall\"");
    assert!(
        close(inn[0], r - 6.0) && close(inn[3], 120.0) && out[3] == 0.0,
        "{inn:?}"
    );
    // Fading out over 40 mm, only up to where the fade starts.
    let (out, _) = ports("wings: 100, wing_rise: \"tube wall\", wing_out: 40");
    assert!(close(out[3], 80.0), "{out:?}");
    // Along the wings: the deepest wings' far wall, at 100 % or 200 %, not 150 %.
    let (out, inn) = ports("wings: 100, wing_rise: \"wings\"");
    assert!(
        close(inn[0], r - 12.0 - 6.0) && close(inn[3], 120.0) && out[3] == 0.0,
        "{inn:?}"
    );
    let (out, inn) = ports("wings: 100, wing_side: \"outside\", wing_rise: \"wings\"");
    assert!(
        close(out[0], r + 12.0 + 6.0) && close(out[3], 120.0) && inn[3] == 0.0,
        "{out:?}"
    );
    let (_, inn) = ports("wings: 200, wing_rise: \"wings\"");
    assert!(
        close(inn[0], r - 24.0 - 6.0) && close(inn[3], 120.0),
        "{inn:?}"
    );
    let (out, inn) = ports("wings: 150, wing_rise: \"wings\"");
    assert_eq!((out[3], inn[3]), (0.0, 0.0));
    // A tube screwed onto the wall's free face sits a line outside it, along the full wings,
    // and nothing runs into anything.
    let src = with_part(
        &tube("wings: 100, wing_rise: \"tube wall\""),
        "sleeve",
        &[
            ("mount", Text("main.wings_out".into())),
            ("shape", Text("tube".into())),
            ("along", Literal::Number(30.0)),
            ("length", Literal::Number(60.0)),
        ],
    );
    let e = run(&src);
    assert!(warnings(&e).is_empty(), "{:?}", e.diagnostics);
    let sleeve = &e.prints[1].path;
    assert!(close(
        sleeve.points[5][0].hypot(sleeve.points[5][1]),
        r + 6.0
    ));
}

/// Printed wide edge down (the Plan's and the Prints view's Flip), a tube with wings prints end
/// first from the bed, its straight start (the thread) last: the same tube turned over, shown in
/// the same place in the lamp.
#[test]
fn a_tube_with_wings_can_print_wide_edge_down() {
    let tube = |down: bool| {
        LAMP.replace(
            "part main = shade(shape: \"sphere\", end_straight: true)",
            &format!(
                "part main = shade(shape: \"tube\", wings_on: true, end_straight: true, wings: 100 %, wing_out: 106 mm, wing_widen: \"same layer length\", wing_seams: 3, direction: \"down\", wide_down: {down})"
            ),
        )
    };
    let (up, down) = (run(&tube(false)), run(&tube(true)));
    for e in [&up, &down] {
        assert!(warnings(e).is_empty(), "{:?}", e.diagnostics);
        assert!(e.prints[0].path.travel.iter().skip(1).all(|t| !t));
    }
    let radius = |p: &crate::geom::P3| p[0].hypot(p[1]);
    let (a, b) = (&up.prints[0].path, &down.prints[0].path);
    let top = a.points.last().unwrap()[2];
    // (Each on its nearest whole layer: counted from opposite ends where layers come closer.)
    assert!((b.points.last().unwrap()[2] - top).abs() < 1.25);
    // End first: on the bed at the widened end's radius; last, the straight start, plain turns
    // at the thread's radius a pitch apart.
    let widest = a.points.iter().map(radius).fold(0.0, f64::max);
    assert!(b.points[0][2].abs() < 1e-9 && (radius(&b.points[0]) - widest).abs() < 0.1);
    let last: Vec<_> = b.points.iter().filter(|p| p[2] > top - 17.0).collect();
    assert!(last.len() > 50 && last.iter().all(|p| (radius(p) - 23.0).abs() < 1e-6));
    // The same tube turned over: its widest and narrowest at every height along it.
    let bands = |pts: &[crate::geom::P3], flip: bool| {
        let mut out = vec![(f64::MAX, 0.0f64); 20];
        for p in pts {
            let h = if flip { top - p[2] } else { p[2] };
            let k = ((h / 10.0) as usize).min(19);
            out[k] = (out[k].0.min(radius(p)), out[k].1.max(radius(p)));
        }
        out
    };
    for (k, (x, y)) in bands(&a.points, false)
        .iter()
        .zip(bands(&b.points, true))
        .enumerate()
    {
        // (Within a layer's worth of the widening: they're sliced from opposite ends.)
        assert!(
            (x.1 - y.1).abs() < 1.0 && (x.0 - y.0).abs() < 3.5,
            "{k}: {x:?} {y:?}"
        );
    }
    // Shown where it goes: the same span of the lamp either way.
    let span = |p: &crate::toolpath::Toolpath| {
        let v = p.view.unwrap();
        p.points
            .iter()
            .map(|q| v.apply(*q)[2])
            .fold((f64::MAX, f64::MIN), |(lo, hi), z| (lo.min(z), hi.max(z)))
    };
    let (sa, sb) = (span(a), span(b));
    assert!(
        (sa.0 - sb.0).abs() < 1.25 && (sa.1 - sb.1).abs() < 1.25,
        "{sa:?} {sb:?}"
    );
}

/// The owner's flared winged tube: 8 seams outside on a cone's end, a 10 mm gap between the walls
/// (so the turns never get round to half circles), fading out over 180 mm while it widens to keep
/// each layer as long. The tube's wall only ever widens (no neck where the wings run out), and no
/// layers bunch up (the length of a layer while the turns form was once guessed, not worked out).
#[test]
fn a_flaring_winged_tube_widens_smoothly_to_the_end_of_its_wings() {
    let src = LAMP.replace("param socket       = \"E27\"", "param socket       = \"E14\"")
        .replace("param line       = 6 mm", "param line       = 5 mm")
        .replace(
            "part main = shade(shape: \"sphere\", end_straight: true)",
            "part main = shade(shape: \"cone\", end_straight: true, direction: \"down\", fillet: 10 mm, opening: 120 mm, transition: 25 mm)\npart cone = shade(direction: \"down\", mount: main.end_out, opening: 108 mm, shape: \"tube\", wings_on: true, wing_seams: 8, wing_in: 0 mm, wings: 100 %, wing_gap: 10 mm, wing_out: 180 mm, wing_widen: \"same layer length\", wing_out_curve: \"linear\", length: 200 mm, wing_side: \"outside\")",
        );
    let e = run(&src);
    let path = &e.prints[1].path;
    assert!(path.travel.iter().skip(1).all(|t| !t));
    // The tube's wall (the innermost point of each 4 mm of height) only ever widens.
    let mut inner = vec![f64::MAX; 60];
    for p in &path.points {
        let k = (p[2] / 4.0) as usize;
        if k < 60 {
            inner[k] = inner[k].min(p[0].hypot(p[1]));
        }
    }
    let inner: Vec<f64> = inner.into_iter().filter(|r| *r < f64::MAX).collect();
    assert!(inner.windows(2).all(|w| w[1] >= w[0] - 0.05), "{inner:?}");
    assert!(inner[inner.len() - 1] > 150.0);
    // Never bunched up: no 4 mm of height holds much more of the line than the rest (layers come
    // closer where it leans out, by the overhang compensation, but smoothly).
    let mut per_band = vec![0.0f64; 60];
    for (i, w) in path.points.windows(2).enumerate() {
        let k = (w[1][2] / 4.0) as usize;
        if k < 60 && !path.travel[i + 1] {
            per_band[k] += (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        }
    }
    let mut bands: Vec<f64> = per_band[6..48].to_vec();
    bands.sort_by(f64::total_cmp);
    let median = bands[bands.len() / 2];
    assert!(bands.iter().all(|b| *b < 3.0 * median), "{per_band:?}");
}

/// A shape with wings as a shade: a sphere whose wings keep its layers as long as its equator's,
/// on the socket, with a straight end that takes more shades (plain, at the end's radius). Its
/// wall isn't straight, so no thread along its wings.
#[test]
fn a_shape_with_wings_is_a_shade_too() {
    use Literal::Text;
    let src = LAMP.replace(
        "part main = shade(shape: \"sphere\", end_straight: true)",
        "part main = shade(shape: \"sphere\", wings_on: true, wing_grow: 0, wing_mode: \"fit the shape\", wings: 100 %, end_straight: true)",
    );
    let src = with_part(&src, "top", &[("mount", Text("main.end_out".into()))]);
    let e = run(&src);
    assert!(warnings(&e).is_empty(), "{:?}", e.diagnostics);
    let path = &e.prints[0].path;
    assert!(path.travel.iter().skip(1).all(|t| !t));
    let radius = |p: &crate::geom::P3| p[0].hypot(p[1]);
    // The same sphere's end, without wings.
    let plain = run(LAMP);
    let end = port(&e, "main.end_out").to_vec();
    assert!(close(end[0], port(&plain, "main.end_out")[0]), "{end:?}");
    assert_eq!(end[3], 20.0);
    // Its straight end: plain turns at the end's radius.
    let r_end = end[0] - 6.0;
    let top = end[1];
    let in_end: Vec<_> = path.points.iter().filter(|p| p[2] > top - 17.0).collect();
    assert!(in_end.len() > 30 && in_end.iter().all(|p| (radius(p) - r_end).abs() < 1e-6));
    // Wings in between: more line than the plain sphere's (where it narrows).
    let len = |e: &Evaluation| e.prints[0].stats.path_length_mm;
    assert!(len(&e) > 1.1 * len(&plain), "{} {}", len(&e), len(&plain));
    for p in ["main.wings_out", "main.wings_in"] {
        assert_eq!(port(&e, p)[3], 0.0, "{p}");
    }
    // The shade on its end sits a line outside it.
    let shade = &e.prints[1].path;
    assert!(close(radius(&shade.points[5]), end[0]));
}

/// A shade closed at its start (a standing lamp's top, the cable out through the hole): a disc
/// printed first, from the hole out to where the shade starts, a pitch high; then the shade, a
/// pitch up. In the lamp the disc sits past the start's end, over the end of what it's on, so
/// the two only touch.
#[test]
fn a_shade_can_be_closed_at_its_start() {
    let src = with_part(
        &set_values(
            LAMP,
            &[
                ("main.direction".into(), Literal::Text("down".into())),
                ("main.shape".into(), Literal::Text("bell".into())),
                ("main.start_len".into(), Literal::Number(150.0)),
            ],
        )
        .unwrap(),
        "dome",
        &[
            ("mount", Literal::Text("main.start_out".into())),
            ("direction", Literal::Text("down".into())),
            ("shape", Literal::Text("bell".into())),
            ("start_len", Literal::Number(11.0)),
            ("start_closed", Literal::Bool(true)),
            ("cable_hole", Literal::Number(10.0)),
        ],
    );
    let e = run(&src);
    assert!(warnings(&e).is_empty(), "{:?}", e.diagnostics);
    let dome = &e.prints.iter().find(|p| p.name == "dome").unwrap().path;
    // The disc: the first layer, all at one pitch (E27: 2.5 mm), from 5 mm (the hole) plus half
    // a line out to the dome's start, a line outside main's (the port: 23 + 6 = 29 mm).
    let first = dome.points[1..]
        .iter()
        .take_while(|q| (q[2] - 2.5).abs() < 1e-9)
        .map(|q| q[0].hypot(q[1]))
        .collect::<Vec<_>>();
    assert!(first.len() > 20);
    let (lo, hi) = first
        .iter()
        .fold((f64::MAX, f64::MIN), |m, &r| (m.0.min(r), m.1.max(r)));
    assert!(
        (lo - 8.0).abs() < 0.3 && (hi - 29.0).abs() < 0.3,
        "{lo} {hi}"
    );
    // Then the wall, on top of it.
    assert!(dome.points.iter().all(|q| q[2] >= 2.5 - 1e-9));
    let top = dome.points.iter().map(|q| q[2]).fold(0.0, f64::max);
    assert!(top > 50.0);
}

/// On the socket, `along` moves the holder inside the shade's straight start, not the shade;
/// where the holder's thread reaches past the start's end, another shade screws on there (the
/// `socket_out` port), at the socket's radius.
#[test]
fn the_holder_slides_inside_the_first_shades_start() {
    let base = set_values(
        LAMP,
        &[
            ("socket".into(), Literal::Text("E14".into())),
            ("main.direction".into(), Literal::Text("down".into())),
            ("main.start_len".into(), Literal::Number(150.0)),
        ],
    )
    .unwrap();
    let e = run(&base);
    assert!(e.errors().next().is_none(), "{:?}", e.diagnostics);
    let start = port(&e, "main.start_out").to_vec();
    assert_eq!(
        port(&e, "main.socket_out")[3],
        0.0,
        "the holder inside the start"
    );
    // The holder 130 mm back: its 41 mm thread reaches 21 mm past the start's end (z 150).
    let moved = set_values(&base, &[("main.along".into(), Literal::Number(130.0))]).unwrap();
    let e = run(&moved);
    // (Its eighth number, the light, moves with the holder.)
    assert_eq!(
        &port(&e, "main.start_out")[..7],
        &start[..7],
        "the shade stays"
    );
    let rest = port(&e, "main.socket_out");
    // E14: (28 + 6) / 2 = 17 mm; the thread's end 21 mm above the start's end, running down.
    assert!(
        close(rest[0], 17.0) && close(rest[1], 171.0) && rest[2] == -1.0 && close(rest[3], 21.0),
        "{rest:?}"
    );
    // A shade screwed on there sits on the socket's thread past main's start.
    let two = with_part(
        &moved,
        "cap",
        &[
            ("mount", Literal::Text("main.socket_out".into())),
            ("direction", Literal::Text("up".into())),
            ("shape", Literal::Text("tube".into())),
            ("start_len", Literal::Number(15.0)),
            ("length", Literal::Number(15.0)),
        ],
    );
    let e = run(&two);
    assert!(e.errors().next().is_none(), "{:?}", e.diagnostics);
    assert_eq!(e.prints.len(), 2);
}

/// Shades in between (`shape: "blend"`): each threaded onto the start of the one inside it, its
/// curve point for point between the inner shade's and the outer's. The outer shade's opening is
/// a bell's, the inner's a cone's; the blends' openings step evenly from one to the other, and
/// so do their throats (a line plus the fit apart).
#[test]
fn shades_in_between_blend_from_the_inner_shade_into_the_outer() {
    let inner = LAMP.replace(
        "part main = shade(shape: \"sphere\", end_straight: true)",
        "part main = shade(shape: \"cone\", opening: 150, transition: 80, end_straight: true)",
    );
    let blend = |src: &str, name: &str, on: &str, t: f64| {
        with_part(
            src,
            name,
            &[
                ("mount", Literal::Text(format!("{on}.start_out"))),
                ("shape", Literal::Text("blend".into())),
                ("blend_from", Literal::Text("main.shape_curve".into())),
                ("blend_to", Literal::Text("outer.shape_curve".into())),
                ("blend", Literal::Number(t)),
                ("end_straight", Literal::Bool(true)),
            ],
        )
    };
    let src = blend(&inner, "b1", "main", 1.0 / 3.0);
    let src = blend(&src, "b2", "b1", 2.0 / 3.0);
    let src = with_part(
        &src,
        "outer",
        &[
            ("mount", Literal::Text("b2.start_out".into())),
            ("shape", Literal::Text("bell".into())),
            ("opening", Literal::Number(330.0)),
            ("transition", Literal::Number(200.0)),
            ("end_straight", Literal::Bool(true)),
            ("between", Literal::Number(2.0)),
        ],
    );
    let e = run(&src);
    let errors: Vec<_> = e
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(e.prints.len(), 4);
    let names = ["main", "b1", "b2", "outer"];
    // Throats a line plus the fit apart, one round the next.
    let throats: Vec<f64> = names
        .iter()
        .map(|n| port(&e, &format!("{n}.start_out"))[0])
        .collect();
    for w in throats.windows(2) {
        assert!(close(w[1] - w[0], 6.0), "{throats:?}");
    }
    // Openings (the straight ends' radii) evenly from the cone's to the bell's.
    let ends: Vec<f64> = names
        .iter()
        .map(|n| port(&e, &format!("{n}.end_out"))[0])
        .collect();
    let step = (ends[3] - ends[0]) / 3.0;
    assert!(step > 25.0, "{ends:?}");
    for (k, r) in ends.iter().enumerate() {
        assert!((r - (ends[0] + step * k as f64)).abs() < 0.5, "{ends:?}");
    }
    // A blend with nothing to blend says how it's made.
    let lone = with_part(
        &inner,
        "odd",
        &[
            ("mount", Literal::Text("main.start_out".into())),
            ("shape", Literal::Text("blend".into())),
        ],
    );
    let e = run(&lone);
    assert!(
        e.diagnostics
            .iter()
            .any(|d| d.message.contains("Shades in between")),
        "{:?}",
        e.diagnostics
    );
}

/// "Shades in between" on the outer shade (`set_between`): the parts written before it, each on
/// the one inside it, the outer one on the last; asked again, they're replaced; 0 takes them out
/// and puts the outer shade back on the inner one.
/// The shades in between are the base: each can be fine-tuned (its blend, its opening wider,
/// taller, a bulge), and the tuning stays when the number in between changes.
#[test]
fn a_shade_in_between_is_fine_tuned_and_keeps_it() {
    let src = LAMP.replace(
        "part main = shade(shape: \"sphere\", end_straight: true)",
        "part main = shade(shape: \"cone\", opening: 160, transition: 200, fillet: 20, start_len: 100, end_straight: true)\n\
         part outer = shade(mount: main.start_out, shape: \"bell\", opening: 400, transition: 230, start_len: 20, fillet: 30, max_angle: 70, end_straight: true)",
    );
    let three = set_between(&src, "outer", 3).unwrap();
    let base = run(&three);
    let opening = |e: &Evaluation| port(e, "outer_2.end_out").to_vec();
    let before = opening(&base);
    let tuned = set_values(
        &three,
        &[
            ("outer_2.bl_wider".into(), Literal::Number(40.0)),
            ("outer_2.bl_taller".into(), Literal::Number(10.0)),
        ],
    )
    .unwrap();
    let e = run(&tuned);
    let errors: Vec<_> = e
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    let after = opening(&e);
    // 40 mm wider: 20 mm more radius at the opening; 10 mm taller (its straight end, following
    // the curve's new lean, a little more); the throat where it was.
    assert!(
        (after[0] - before[0] - 20.0).abs() < 0.5,
        "{before:?} {after:?}"
    );
    assert!(
        (after[1] - before[1] - 10.0).abs() < 2.0,
        "{before:?} {after:?}"
    );
    assert!(close(
        port(&e, "outer_2.start_out")[0],
        port(&base, "outer_2.start_out")[0]
    ));
    // Four in between now: outer_2 keeps its tuning (and gets its new blend), the others none.
    let four = set_between(&tuned, "outer", 4).unwrap();
    let line = four
        .lines()
        .find(|l| l.starts_with("part outer_2 "))
        .unwrap();
    assert!(
        line.contains("bl_wider: 40 mm")
            && line.contains("bl_taller: 10 mm")
            && line.contains("blend: 0.4"),
        "{line}"
    );
    assert!(
        !four
            .lines()
            .any(|l| l.starts_with("part outer_3 ") && l.contains("bl_wider"))
    );
}

/// A cone and a bell of about the same height, the outer throat shorter (each shade leaves the
/// one inside it a little lower): the shades in between nest a line apart without touching.
#[test]
fn shades_in_between_of_a_similar_pair_nest_without_touching() {
    let src = LAMP.replace(
        "part main = shade(shape: \"sphere\", end_straight: true)",
        "part main = shade(shape: \"cone\", opening: 160, transition: 200, fillet: 20, start_len: 100)\n\
         part outer = shade(mount: main.start_out, shape: \"bell\", opening: 400, transition: 230, start_len: 20, fillet: 30, max_angle: 70)",
    );
    let src = set_between(&src, "outer", 4).unwrap();
    let e = run(&src);
    assert_eq!(e.prints.len(), 6);
    let bad: Vec<_> = e
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error || d.message.contains("run into"))
        .collect();
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn shades_in_between_are_written_replaced_and_taken_out() {
    let inner = LAMP.replace(
        "part main = shade(shape: \"sphere\", end_straight: true)",
        "part main = shade(shape: \"cone\", opening: 150, transition: 80, start_len: 20 mm)",
    );
    let src = with_part(
        &inner,
        "outer",
        &[
            ("mount", Literal::Text("main.start_out".into())),
            ("shape", Literal::Text("bell".into())),
            ("opening", Literal::Number(330.0)),
            ("transition", Literal::Number(200.0)),
            ("start_len", Literal::Number(50.0)),
        ],
    );
    let two = set_between(&src, "outer", 2).unwrap();
    assert!(two.contains("part outer_1 = shade(mount: main.start_out, shape: \"blend\", blend_from: main.shape_curve, blend_to: outer.shape_curve, blend: 0.333"), "{two}");
    assert!(
        two.contains("part outer_2 = shade(mount: outer_1.start_out,"),
        "{two}"
    );
    // Its numbers part way between the two shades'.
    assert!(
        two.contains("start_len: 30 mm") && two.contains("start_len: 40 mm"),
        "{two}"
    );
    assert!(
        two.contains("part outer = shade(mount: outer_2.start_out,") && two.contains("between: 2)"),
        "{two}"
    );
    // Before the outer shade's line, from the inside out.
    let at = |n: &str| two.find(&format!("part {n} =")).unwrap();
    assert!(
        at("main") < at("outer_1") && at("outer_1") < at("outer_2") && at("outer_2") < at("outer")
    );
    let e = run(&two);
    assert!(
        e.diagnostics.iter().all(|d| d.severity != Severity::Error),
        "{:?}",
        e.diagnostics
    );
    assert_eq!(e.prints.len(), 4);
    // Three instead: replaced, not added.
    let three = set_between(&two, "outer", 3).unwrap();
    assert_eq!(three.matches("shape: \"blend\"").count(), 3);
    assert!(
        three.contains("part outer = shade(mount: outer_3.start_out,")
            && three.contains("between: 3)")
    );
    assert_eq!(run(&three).prints.len(), 5);
    // None: back on the inner shade.
    let none = set_between(&three, "outer", 0).unwrap();
    assert!(
        !none.contains("shape: \"blend\"") && !none.contains("outer_1"),
        "{none}"
    );
    assert!(
        none.contains("part outer = shade(mount: main.start_out,") && none.contains("between: 0)")
    );
    // On the socket there's nothing to blend from.
    assert!(
        set_between(LAMP, "main", 2)
            .unwrap_err()
            .contains("isn't on another shade")
    );
    // A part mounted on a shade in between holds it.
    let held = with_part(
        &two,
        "cap",
        &[("mount", Literal::Text("outer_1.start_in".into()))],
    );
    assert!(
        set_between(&held, "outer", 1)
            .unwrap_err()
            .contains("cap is mounted on outer_1")
    );
}

/// Each turn's point where it crosses the seam (+x), as (radius, height): the printed profile.
fn profile_of(path: &crate::toolpath::Toolpath) -> Vec<[f64; 2]> {
    let pts = &path.points;
    (1..pts.len())
        .filter(|&i| pts[i - 1][1] < 0.0 && pts[i][1] >= 0.0 && pts[i][0] > 0.0)
        .map(|i| [pts[i][0].hypot(pts[i][1]), pts[i][2]])
        .collect()
}

/// The angle (degrees, 0..90) between the light's ray to each point of the profile past `from`
/// (radius) and the wall there, and whether the wall comes back down anywhere.
fn ray_angles(profile: &[[f64; 2]], light: f64, from: f64) -> (Vec<f64>, bool) {
    let mut out = Vec::new();
    for w in profile.windows(3) {
        let [a, p, b] = [w[0], w[1], w[2]];
        if p[0] < from || b[0] < p[0] {
            continue;
        }
        let t = [b[0] - a[0], b[1] - a[1]];
        let r = [p[0], p[1] - light];
        let cos = (t[0] * r[0] + t[1] * r[1]) / (t[0].hypot(t[1]) * r[0].hypot(r[1]));
        let deg = cos.clamp(-1.0, 1.0).acos().to_degrees();
        out.push(deg.min(180.0 - deg));
    }
    let down = profile.windows(2).any(|w| w[1][1] < w[0][1] - 0.01);
    (out, down)
}

/// A log spiral shade (Poul Henningsen's): every ray from the light meets the wall at the
/// spiral angle. The light is the socket's bulb (an A60's centre, 56 mm past where the start
/// opens out), passed on to the shades mounted on it.
#[test]
fn a_log_spiral_shade_meets_every_ray_at_the_spiral_angle() {
    let src = LAMP.replace(
        "part main = shade(shape: \"sphere\", end_straight: true)",
        "part main = shade(shape: \"log spiral\", opening: 220 mm, start_len: 60 mm, spiral: 55 deg)",
    );
    let e = run(&src);
    warnings(&e);
    assert!(close(port(&e, "main.start_out")[7], 116.0));
    let (angles, down) = ray_angles(&profile_of(&e.prints[0].path), 116.0, 29.0 + 25.0);
    assert!(angles.len() > 20 && !down, "{angles:?}");
    assert!(angles.iter().all(|a| (a - 55.0).abs() < 1.5), "{angles:?}");
    // Its own light further in moves it.
    let deeper = set_values(&src, &[("light_at".into(), Literal::Number(80.0))]).unwrap();
    assert!(close(port(&run(&deeper), "main.start_out")[7], 140.0));
    // The socket turned round: its face at the other end of the holder (55 mm back), the light
    // past it the other way.
    let turned = set_values(&src, &[("socket_turned".into(), Literal::Bool(true))]).unwrap();
    assert!(close(
        port(&run(&turned), "main.start_out")[7],
        60.0 - 55.0 - 56.0
    ));
    // The bulb away from the shades (the shade turned round it): the holder's face at the
    // start's other end, the light 56 mm past it, outside; the spiral still meets every ray at
    // its angle.
    let away = set_values(&src, &[("bulb_away".into(), Literal::Bool(true))]).unwrap();
    assert!(close(port(&run(&away), "main.start_out")[7], -56.0));
    // From there (116 mm behind the throat) a log spiral can hardly open out (it is widest
    // where the ray meets it at its angle): the recipe says so.
    assert!(
        run(&away)
            .diagnostics
            .iter()
            .any(|d| d.message.contains("closes in from its throat"))
    );
    // Turned round as well: its face a holder's height in, the light back towards the shade.
    let both = set_values(&away, &[("socket_turned".into(), Literal::Bool(true))]).unwrap();
    assert!(close(port(&run(&both), "main.start_out")[7], 55.0 + 56.0));
}

/// Shades in between two log spirals are log spirals on the same light, part way between their
/// openings: spirals of one angle round one point never cross, so they nest, PH-style. Their
/// throats lean past 90° (each starts above the light, going out and a little back down), so
/// they print along the surface, on the robot; by height that's an error saying so.
#[test]
fn log_spirals_in_between_nest_on_the_light_past_90_on_the_robot() {
    let inner = LAMP.replace(
        "part main = shade(shape: \"sphere\", end_straight: true)",
        "part main = shade(shape: \"log spiral\", opening: 200 mm, start_len: 140 mm)",
    );
    let src = with_part(
        &inner,
        "outer",
        &[
            ("mount", Literal::Text("main.start_out".into())),
            ("shape", Literal::Text("log spiral".into())),
            ("opening", Literal::Number(460.0)),
            ("start_len", Literal::Number(20.0)),
        ],
    );
    let src = set_between(&src, "outer", 3).unwrap();
    let by_height = run(&src);
    assert!(
        by_height
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error
                && d.message.contains("slice it along the surface")),
        "{:?}",
        by_height.diagnostics
    );
    let src = set_values(&src, &[("slicing".into(), Literal::Text("surface".into()))]).unwrap();
    let e = run(&src);
    let said = warnings(&e);
    assert!(
        said.iter().all(|w| w.contains("print it on the robot")),
        "{said:?}"
    );
    assert!(!said.is_empty());
    let mut widest = 0.0;
    for (name, r_t) in [
        ("main", 29.0),
        ("outer_1", 35.0),
        ("outer_2", 41.0),
        ("outer_3", 47.0),
        ("outer", 53.0),
    ] {
        assert!(
            close(port(&e, &format!("{name}.start_out"))[7], 196.0),
            "{name}"
        );
        let print = e.prints.iter().find(|p| p.name == name).unwrap();
        let profile = profile_of(&print.path);
        let (angles, _) = ray_angles(&profile, 196.0, r_t + 25.0);
        assert!(
            angles.len() > 10 && angles.iter().all(|a| (a - 60.0).abs() < 1.5),
            "{name}: {angles:?}"
        );
        // Each wider than the one inside it, and none below the bed.
        let r = profile.iter().map(|p| p[0]).fold(0.0, f64::max);
        assert!(r > widest + 20.0, "{name}: {r}");
        widest = r;
        assert!(print.path.points.iter().all(|p| p[2] > -0.01), "{name}");
    }
    // The outer one comes back down after its throat.
    let outer = e.prints.iter().find(|p| p.name == "outer").unwrap();
    assert!(ray_angles(&profile_of(&outer.path), 196.0, 0.0).1);
}

/// Past 90° (a bell wider than it is tall, its arc curling back down): by height an error that
/// says how, along the surface a toolpath that comes back down, and a warning for the robot.
#[test]
fn a_wall_past_90_prints_along_the_surface_on_the_robot() {
    let src = LAMP.replace(
        "part main = shade(shape: \"sphere\", end_straight: true)",
        "part main = shade(shape: \"bell\", opening: 300 mm, transition: 80 mm, start_len: 40 mm)",
    );
    let e = run(&src);
    assert!(
        e.diagnostics.iter().any(|d| d.severity == Severity::Error
            && d.message.contains("wider than it is tall")
            && d.message.contains("robot")),
        "{:?}",
        e.diagnostics
    );
    let surf = set_values(&src, &[("slicing".into(), Literal::Text("surface".into()))]).unwrap();
    let e = run(&surf);
    assert_eq!(
        warnings(&e),
        ["The wall leans past 90°: print it on the robot, the nozzle along the wall"]
    );
    assert!(ray_angles(&profile_of(&e.prints[0].path), 0.0, 0.0).1);
    // On the robot the nozzle leans along the wall, up to its most.
    let robot = set_values(&surf, &[("robot".into(), Literal::Bool(true))]).unwrap();
    let e = run(&robot);
    let axis = &e.prints[0].path.axis;
    let most = axis
        .iter()
        .map(|a| a[2].clamp(-1.0, 1.0).acos().to_degrees())
        .fold(0.0, f64::max);
    assert!(most > 40.0 && most < 45.5, "{most}");
}
