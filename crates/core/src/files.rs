//! The files a recipe makes: G-code for each toolpath it prints (each part of the project), and
//! the file of each `export` line (STL or STEP for shapes, G-code for a toolpath). The app asks
//! for them through the WebAssembly facade; the command line and MCP will ask the same way.

use crate::eval::{Evaluation, ExportKind, ParamInfo};
use crate::gcode::{self, Profile};
use crate::surface::{Mesh, Surface};
use crate::value::Value;
use crate::{step, stl};
use easycad_lang::{Literal, format_number};

/// Which file to make.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    /// G-code for the toolpath of one of the recipe's `print` lines, by its index in
    /// `Evaluation::prints` (0: the first).
    Print(usize),
    /// The file of one of the recipe's `export` lines, by its index in `Evaluation::exports`.
    Export(usize),
    /// The bead centreline of one of the recipe's `print` lines, as JSON (`beads`): for a
    /// machine whose own pipeline plans the motion (a robot cell).
    Beads(usize),
    /// The G-code of one of the recipe's `print` lines packaged for Bambu Lab's apps
    /// (`.gcode.3mf`, [`crate::bambu`]): what Bambu Connect sends to a P1P.
    Bambu(usize),
}

/// A file to save. `name` is empty when the recipe doesn't name it (the printed G-code; with
/// several parts, the part's name).
#[derive(Debug, Clone, PartialEq)]
pub struct File {
    pub name: String,
    pub bytes: Vec<u8>,
}

/// Makes a file from a recipe's evaluation. A broken recipe makes nothing: half a shape or half
/// a toolpath is worse than a clear message.
pub fn make(e: &Evaluation, which: Which, profile: &Profile) -> Result<File, String> {
    if let Some(d) = e.errors().next() {
        return Err(format!(
            "fix the recipe first (line {}: {})",
            d.line, d.message
        ));
    }
    let title = e.project.as_deref().unwrap_or("project");
    match which {
        Which::Beads(i) => {
            let print = e
                .prints
                .get(i)
                .ok_or("this recipe has no such part to print")?;
            let settings = settings(&e.params);
            let text = crate::beads::json(
                &*printed(&print.path, profile)?,
                &crate::beads::Meta {
                    project: title,
                    part: &print.name,
                    settings: &settings,
                },
            );
            Ok(File {
                name: format!("{}.json", print.name),
                bytes: text.into_bytes(),
            })
        }
        Which::Bambu(i) => {
            if profile.robot.is_some() || profile.mode != gcode::Mode::Filament {
                return Err("a Bambu file is for the Bambu P1P: choose it in the Print tab".into());
            }
            let print = e
                .prints
                .get(i)
                .ok_or("this recipe doesn't print anything: add a line like `print path`")?;
            let several = e.prints.len() > 1;
            let title = if several {
                format!("{title} — {}", print.name)
            } else {
                title.to_string()
            };
            let path = printed(&print.path, profile)?;
            let text = gcode::write(&path, profile, &title)?.text;
            let info =
                crate::bambu::Info::from_toolpath(&path, profile.filament.diameter, profile.center);
            // Bambu's apps refuse a file for another nozzle than the printer's.
            let nozzle = profile.nozzle_size;
            if !crate::bambu::NOZZLES
                .iter()
                .any(|d| (d - nozzle).abs() < 1e-9)
            {
                return Err(format!(
                    "the P1P's nozzle is 0.2, 0.4, 0.6 or 0.8 mm, not {nozzle} (the Print tab's Nozzle size)"
                ));
            }
            let printer = crate::bambu::Printer {
                nozzle,
                ..crate::bambu::P1P
            };
            Ok(File {
                name: if several {
                    print.name.clone()
                } else {
                    String::new()
                },
                bytes: crate::bambu::package(&text, &title, printer, &info),
            })
        }
        Which::Print(i) => {
            if e.prints.is_empty() {
                return Err(
                    "this recipe doesn't print anything: add a line like `print path`".into(),
                );
            }
            let print = e
                .prints
                .get(i)
                .ok_or("this recipe has no such part to print")?;
            let path = printed(&print.path, profile)?;
            // A robot arm: its program's two files in a ZIP, named after the part.
            if let Some(robot) = &profile.robot {
                let title = if e.prints.len() == 1 {
                    title.to_string()
                } else {
                    format!("{title} — {}", print.name)
                };
                let program = crate::krl::write(
                    &path,
                    robot,
                    profile.bed,
                    profile.center,
                    profile.multiplier,
                    &title,
                )?;
                return Ok(File {
                    name: if e.prints.len() == 1 {
                        String::new()
                    } else {
                        print.name.clone()
                    },
                    bytes: crate::krl::zip(&program),
                });
            }
            // One part: the project's file. Several: each named after its part.
            let (name, text) = if e.prints.len() == 1 {
                (String::new(), gcode::write(&path, profile, title)?.text)
            } else {
                let title = format!("{title} — {}", print.name);
                (
                    print.name.clone(),
                    gcode::write(&path, profile, &title)?.text,
                )
            };
            Ok(File {
                name,
                bytes: text.into_bytes(),
            })
        }
        Which::Export(i) => {
            let export = e.exports.get(i).ok_or("this recipe has no such export")?;
            let bytes = match (&export.kind, &export.value) {
                (ExportKind::Gcode, Value::Toolpath(_)) if profile.robot.is_some() => {
                    return Err("on the robot, save the printed toolpath's program instead".into());
                }
                (ExportKind::Gcode, Value::Toolpath(p)) => {
                    gcode::write(&*printed(p, profile)?, profile, title)?
                        .text
                        .into_bytes()
                }
                (ExportKind::Stl, value) => {
                    let mut mesh = Mesh::default();
                    add_surfaces(value, &mut mesh);
                    stl::binary(&mesh, title)
                }
                (ExportKind::Step, value) => {
                    let mut surfaces = Vec::new();
                    collect_surfaces(value, &mut surfaces);
                    let mut description = vec![format!("EasyCAD: {title}"), "units: mm".into()];
                    description.extend(settings(&e.params));
                    step::write(&surfaces, title, &export.file, &description)?.into_bytes()
                }
                _ => return Err("this export doesn't match its file type".into()),
            };
            Ok(File {
                name: export.file.clone(),
                bytes,
            })
        }
    }
}

/// Every surface and solid in a value.
fn collect_surfaces<'a>(value: &'a Value, out: &mut Vec<&'a Surface>) {
    match value {
        Value::Surface(s) => out.push(s),
        Value::List(l) => l.items.iter().for_each(|v| collect_surfaces(v, out)),
        _ => {}
    }
}

/// The settings a file was made with, as `Label: value`, for its header: the ones that apply
/// (a setting shown only for another choice is left out). A thread's pitch, for one, is printed
/// by the bead rather than modelled, so whoever slices the shape needs to read it here.
fn settings(params: &[ParamInfo]) -> Vec<String> {
    let value_of = |name: &str| params.iter().find(|p| p.name == name).map(|p| &p.value);
    // Each condition (the first, and every one after `and`) must hold.
    let holds = |c: &easycad_lang::Condition| {
        let Some(v) = value_of(&c.name) else {
            return true;
        };
        let hit = if c.values.is_empty() {
            match v {
                Literal::Bool(b) => *b,
                Literal::Number(n) => *n != 0.0,
                Literal::Text(t) => !t.is_empty(),
                Literal::List(l) => !l.is_empty(),
            }
        } else {
            c.values.contains(v)
        };
        hit != c.not
    };
    let applies = |p: &ParamInfo| p.when.as_ref().is_none_or(|c| c.parts().all(holds));
    params
        .iter()
        .filter(|p| applies(p))
        .map(|p| {
            let value = literal(&p.value);
            let unit = if p.unit.is_empty() || matches!(p.value, Literal::List(_)) {
                String::new()
            } else {
                format!(" {}", p.unit)
            };
            let label = if p.label.is_empty() {
                &p.name
            } else {
                &p.label
            };
            match &p.part {
                Some(part) => format!("{part}: {label}: {value}{unit}"),
                None => format!("{label}: {value}{unit}"),
            }
        })
        .collect()
}

fn literal(v: &Literal) -> String {
    match v {
        Literal::Number(n) => format_number(*n),
        Literal::Bool(b) => if *b { "on" } else { "off" }.into(),
        Literal::Text(t) => t.clone(),
        Literal::List(l) => format!("[{}]", l.iter().map(literal).collect::<Vec<_>>().join(", ")),
    }
}

/// Every surface and solid in a value, meshed at full quality.
fn add_surfaces(value: &Value, mesh: &mut Mesh) {
    match value {
        Value::Surface(s) => mesh.append(&s.mesh(2)),
        Value::List(l) => l.items.iter().for_each(|v| add_surfaces(v, mesh)),
        _ => {}
    }
}

/// The toolpath as it goes to the printer: scaled by the profile's `scale` (a test print in
/// miniature), ended as the printer's `finish` says, laid out as copies on the bed, then slowed for the minimum layer time, or as it
/// is.
pub fn printed<'a>(
    path: &'a crate::toolpath::Toolpath,
    profile: &Profile,
) -> Result<std::borrow::Cow<'a, crate::toolpath::Toolpath>, String> {
    let scaled = if (profile.scale - 1.0).abs() <= 1e-12 {
        std::borrow::Cow::Borrowed(path)
    } else {
        std::borrow::Cow::Owned(path.scaled(profile.scale, profile.max_flow)?)
    };
    let scaled = if profile.finish.active() {
        std::borrow::Cow::Owned(crate::finish::finish(&scaled, &profile.finish)?)
    } else {
        scaled
    };
    let copied = if profile.copies.active() {
        std::borrow::Cow::Owned(crate::copies::arrange(
            &scaled,
            &profile.copies,
            profile.fan(),
        )?)
    } else {
        scaled
    };
    if profile.min_layer_time <= 0.0 {
        return Ok(copied);
    }
    crate::cooling::min_layer_time(&copied, &profile.cooling()).map(std::borrow::Cow::Owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::{Quality, evaluate};
    use crate::gcode::Mode;
    use std::collections::HashMap;

    const VASE: &str = include_str!("../../../fixtures/recipes/twisted-vase.easycad");

    #[test]
    fn a_minimum_layer_time_slows_the_gcode_and_says_so() {
        let e = evaluate(VASE, Quality::Final);
        let plain = make(&e, Which::Print(0), &Profile::default()).unwrap();
        let off = Profile {
            layer_time_ease: 90.0,
            ..Profile::default()
        };
        assert_eq!(make(&e, Which::Print(0), &off).unwrap().bytes, plain.bytes);
        let on = Profile {
            min_layer_time: 600.0,
            ..Profile::default()
        };
        let slow = String::from_utf8(make(&e, Which::Print(0), &on).unwrap().bytes).unwrap();
        assert!(slow.contains(
            "; slowed for a minimum layer time of 600 s (eased in below 600 s, at most to 50 %)"
        ));
        assert_ne!(slow.as_bytes(), plain.bytes.as_slice());
    }

    #[test]
    fn the_end_move_retracts_each_copy_and_unretracts_before_the_next() {
        let e = evaluate(VASE, Quality::Final);
        let plain = make(&e, Which::Print(0), &Profile::default()).unwrap();
        let profile = Profile {
            bed: [2000.0, 2000.0, 1000.0],
            center: [1000.0, 1000.0],
            finish: crate::finish::Finish {
                coast: 20.0,
                wipe: 10.0,
                exit: 30.0,
                rise: 5.0,
                inward: 2.0,
                retract: 3.0,
                retract_speed: 40.0,
                ..Default::default()
            },
            copies: crate::copies::Copies {
                columns: 2.0,
                x: 300.0,
                ..crate::copies::Copies::default()
            },
            ..Profile::default()
        };
        let g = String::from_utf8(make(&e, Which::Print(0), &profile).unwrap().bytes).unwrap();
        assert_ne!(g.as_bytes(), plain.bytes.as_slice());
        assert!(g.contains(
            "; the end: coast 20 mm, wipe 10 mm, exit 30 mm rising 5 mm, 2 mm inward, retract 3 mm³"
        ));
        // Pellet E is mm³: 3 back at 40 mm³/s (2400 a minute), twice; pushed out once, before
        // the second copy's first extruding move.
        assert_eq!(g.matches("G1 E-3.00000 F2400 ; retract").count(), 2);
        let un: Vec<usize> = g
            .lines()
            .enumerate()
            .filter(|(_, l)| *l == "G1 E3.00000 F2400 ; unretract")
            .map(|(i, _)| i)
            .collect();
        assert_eq!(un.len(), 1);
        let lines: Vec<&str> = g.lines().collect();
        assert!(lines[un[0] + 1].starts_with("G1 X"), "{}", lines[un[0] + 1]);
    }

    fn p1p() -> Profile {
        Profile {
            mode: Mode::Filament,
            bed: [256.0, 256.0, 256.0],
            ..Profile::default()
        }
    }

    /// Triangles of a binary STL, as corner positions.
    fn triangles(stl: &[u8]) -> Vec<[[f32; 3]; 3]> {
        let f = |at: usize| f32::from_le_bytes([stl[at], stl[at + 1], stl[at + 2], stl[at + 3]]);
        let count = u32::from_le_bytes([stl[80], stl[81], stl[82], stl[83]]) as usize;
        assert_eq!(stl.len(), 84 + 50 * count);
        (0..count)
            .map(|t| {
                let at = 84 + 50 * t + 12; // after the normal
                [0, 1, 2].map(|c| [0, 1, 2].map(|k| f(at + 12 * c + 4 * k)))
            })
            .collect()
    }

    /// The moves of a G-code file that extrude: (x, y, z, e, feed) as they stand after each.
    fn extruding(text: &str) -> Vec<[f64; 5]> {
        let (mut x, mut y, mut z, mut f) = (0.0, 0.0, 0.0, 0.0);
        let mut out = Vec::new();
        // The print itself: between the start and end blocks (a purge line is in the start).
        let body = text
            .split("; --- end of start G-code ---")
            .nth(1)
            .unwrap_or("");
        let body = body.split("; --- end G-code").next().unwrap_or("");
        for line in body.lines().filter(|l| l.starts_with("G1 ")) {
            let mut e = 0.0;
            for w in line.split_whitespace().skip(1) {
                let v: f64 = w[1..].parse().unwrap_or(0.0);
                match &w[..1] {
                    "X" => x = v,
                    "Y" => y = v,
                    "Z" => z = v,
                    "E" => e = v,
                    "F" => f = v,
                    _ => {}
                }
            }
            if e > 0.0 {
                out.push([x, y, z, e, f]);
            }
        }
        out
    }

    /// A Ginger-sized cylinder (radius 50 mm, 10 turns of 2 mm, a 5 mm line at 100 mm³/s).
    const BIG: &str = "easycad 0.1\nprinter \"Ginger G1\"\nbase = circle(50)\nwall = loft([base, base |> move(z: 20)])\nprint vase_spiral(wall, layer: 2, width: 5, flow: 100)\n";

    #[test]
    fn a_scaled_print_is_the_same_toolpath_in_miniature_on_the_chosen_printer() {
        let e = evaluate(BIG, Quality::Final);
        let full = make(
            &e,
            Which::Print(0),
            &Profile {
                bed: [1000.0; 3],
                ..p1p()
            },
        )
        .unwrap();
        let tenth = Profile {
            scale: 0.1,
            max_flow: 20.0,
            center: [128.0, 128.0],
            ..p1p()
        };
        let small = make(&e, Which::Print(0), &tenth).unwrap();
        let (full, small) = (
            String::from_utf8(full.bytes).unwrap(),
            String::from_utf8(small.bytes).unwrap(),
        );
        assert!(
            small.contains(
                "; scaled 1:10 (positions, line widths and layer heights), flow at most 20 mm3/s\n"
            ),
            "{}",
            &small[..400]
        );
        assert!(small.contains("; part 1: lineWidth=0.5 layerHeight=0.2 flow 20 mm3/s"));
        assert!(!full.contains("; scaled"));
        let (a, b) = (extruding(&full), extruding(&small));
        // The same moves, a tenth the size, around the P1P's bed centre.
        assert_eq!(a.len(), b.len());
        let top = |m: &Vec<[f64; 5]>| m.iter().map(|p| p[2]).fold(0.0, f64::max);
        assert!((top(&b) - 2.0).abs() < 0.01, "top {}", top(&b));
        let xs = |m: &Vec<[f64; 5]>, c: f64| m.iter().map(|p| (p[0] - c).abs()).fold(0.0, f64::max);
        assert!(
            (xs(&b, 128.0) - 5.0).abs() < 0.05,
            "radius {}",
            xs(&b, 128.0)
        );
        // Filament per move: the bead's volume (a thousandth: a hundredth the area, a tenth the
        // length) over the filament's cross-section.
        let area = crate::bead::bead_area(0.5, 0.2);
        // 20 mm³/s through this bead is 218 mm/s: the writer keeps print moves at most the
        // printer's travel speed (100 mm/s here).
        let feed = (20.0 * 60.0 / area).min(6000.0);
        assert!(
            b.iter().skip(5).all(|p| (p[4] - feed).abs() < 1.0),
            "feed {} vs {feed}",
            b[10][4]
        );
        let volume: f64 =
            b.iter().map(|p| p[3]).sum::<f64>() * std::f64::consts::PI * 0.875 * 0.875;
        let length = 2.0 * std::f64::consts::PI * 5.0 * 10.0;
        assert!(
            (volume / (area * length) - 1.0).abs() < 0.08,
            "volume {volume}"
        );
    }

    #[test]
    fn a_scale_is_checked_and_a_flow_under_the_limit_is_kept() {
        let e = evaluate(BIG, Quality::Final);
        for bad in [0.0, -1.0, f64::NAN, 1000.0] {
            let err = make(
                &e,
                Which::Print(0),
                &Profile {
                    scale: bad,
                    ..p1p()
                },
            )
            .unwrap_err();
            assert!(err.contains("scale"), "{err}");
        }
        // 1:2 on the big bed: 100 mm³/s stays under a 200 limit, and with no limit.
        for max_flow in [200.0, 0.0] {
            let half = Profile {
                scale: 0.5,
                max_flow,
                bed: [1000.0; 3],
                ..p1p()
            };
            let text = String::from_utf8(make(&e, Which::Print(0), &half).unwrap().bytes).unwrap();
            assert!(
                text.contains("lineWidth=2.5 layerHeight=1 flow 100 mm3/s"),
                "{}",
                &text[..400]
            );
        }
        // 1:10 with no limit: the 100 mm³/s of a 5 mm bead would be far over 1000 mm/s through
        // a 0.5 mm one, so the bead's fastest move sets the flow (the writer then slows it to
        // the travel speed); the spiral disc at 1:10 was refused before.
        let tiny = Profile {
            scale: 0.1,
            max_flow: 0.0,
            ..p1p()
        };
        let made = make(&e, Which::Print(0), &tiny);
        assert!(made.is_ok(), "{:?}", made.err());
        // Too big for the P1P's bed: refused as any print off the bed is.
        assert!(
            make(
                &e,
                Which::Print(0),
                &Profile {
                    scale: 3.0,
                    ..p1p()
                }
            )
            .is_err()
        );
        // The Bambu file carries the scaled print too.
        let tenth = Profile {
            scale: 0.1,
            max_flow: 20.0,
            ..p1p()
        };
        assert!(make(&e, Which::Bambu(0), &tenth).is_ok());
        // The nozzle fitted goes in the file Bambu's apps check; one the P1P doesn't take is
        // refused.
        let wide = Profile {
            scale: 0.1,
            nozzle_size: 0.8,
            ..p1p()
        };
        let files = crate::zip::read_stored(&make(&e, Which::Bambu(0), &wide).unwrap().bytes);
        let slice = files
            .iter()
            .find(|(n, _)| n == "Metadata/slice_info.config")
            .map(|(_, b)| String::from_utf8_lossy(b).into_owned())
            .unwrap_or_default();
        assert!(
            slice.contains(r#"key="nozzle_diameters" value="0.8""#),
            "{slice}"
        );
        let odd = Profile {
            scale: 0.1,
            nozzle_size: 0.5,
            ..p1p()
        };
        let err = make(&e, Which::Bambu(0), &odd).unwrap_err();
        assert!(err.contains("0.2, 0.4, 0.6 or 0.8"), "{err}");
    }

    #[test]
    fn each_part_of_the_lamp_makes_its_bead_centreline() {
        let lamp = include_str!("../../../fixtures/templates/lamp.easycad");
        let e = evaluate(lamp, Quality::Final);
        assert!(!e.prints.is_empty());
        for (i, print) in e.prints.iter().enumerate() {
            let file = make(&e, Which::Beads(i), &Profile::default()).unwrap();
            assert_eq!(file.name, format!("{}.json", print.name));
            let text = String::from_utf8(file.bytes).unwrap();
            assert!(text.starts_with("{\n  \"format\": \"easycad-beads 1\",\n"));
            assert!(text.contains(&format!("\"part\": \"{}\"", print.name)));
            // Every point has its row, and the settings it was made with are in the header.
            let rows = text.lines().filter(|l| l.starts_with("    [")).count();
            assert_eq!(rows, print.path.points.len());
            assert!(text.contains("\"Line width: "), "{}", &text[..600]);
        }
        assert!(make(&e, Which::Beads(e.prints.len()), &Profile::default()).is_err());
    }

    #[test]
    fn the_vase_template_makes_gcode_and_a_closed_stl() {
        let e = evaluate(VASE, Quality::Final);
        let gcode = make(&e, Which::Print(0), &p1p()).unwrap();
        let text = String::from_utf8(gcode.bytes).unwrap();
        assert!(gcode.name.is_empty());
        assert!(text.starts_with("; EasyCAD — Twisted star vase\n"));
        assert!(text.contains("; --- start G-code (filament / Marlin) ---"));
        assert!(text.trim_end().ends_with("M84 ; disable steppers"));

        assert_eq!(e.exports.len(), 1);
        let stl = make(&e, Which::Export(0), &p1p()).unwrap();
        assert_eq!(stl.name, "twisted-vase.stl");
        let tris = triangles(&stl.bytes);
        assert!(tris.len() > 1000);
        // Watertight with consistent winding: every edge is used once in each direction.
        let key = |p: [f32; 3]| p.map(f32::to_bits);
        let mut edges: HashMap<([u32; 3], [u32; 3]), i32> = HashMap::new();
        let mut volume = 0.0f64;
        for t in &tris {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *edges.entry((key(a), key(b))).or_default() += 1;
                *edges.entry((key(b), key(a))).or_default() -= 1;
            }
            let [a, b, c] = t.map(|p| p.map(f64::from));
            volume += (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                + a[2] * (b[0] * c[1] - b[1] * c[0]))
                / 6.0;
        }
        assert!(
            edges.values().all(|&n| n == 0),
            "the mesh has holes or flipped triangles"
        );
        // Facing outward: a positive volume, about that of a 160 mm tall star of radius ≤ 45 mm.
        assert!(
            volume > 200_000.0 && volume < std::f64::consts::PI * 45.0 * 45.0 * 160.0,
            "{volume}"
        );
    }

    #[test]
    fn nothing_is_made_from_a_broken_or_empty_recipe() {
        let broken = evaluate("x = (1 +", Quality::Final);
        assert!(
            make(&broken, Which::Print(0), &p1p())
                .unwrap_err()
                .starts_with("fix the recipe first (line 1")
        );
        let empty = evaluate("c = circle(5)\nshow c", Quality::Final);
        assert!(
            make(&empty, Which::Print(0), &p1p())
                .unwrap_err()
                .contains("print path")
        );
        assert_eq!(
            make(&empty, Which::Export(0), &p1p()).unwrap_err(),
            "this recipe has no such export"
        );
        // The printer's bed is checked: a 256 mm bed can't hold a 400 mm disc.
        let wide = "w = loft([circle(200), circle(200) |> move(z: 2)])\np = vase_spiral(w, layer: 1, width: 2)\nprint p";
        let wide = evaluate(wide, Quality::Final);
        assert!(
            make(&wide, Which::Print(0), &p1p())
                .unwrap_err()
                .contains("leaves the bed")
        );
    }

    #[test]
    fn each_part_is_its_own_gcode_file() {
        let src = "project \"Shaker\"\nw = loft([circle(10), circle(10) |> move(z: 3)])\nbase = vase_spiral(w, layer: 1, width: 2)\nlid = vase_spiral(w |> scale(1.2), layer: 1, width: 2)\nprint base\nprint lid";
        let e = evaluate(src, Quality::Final);
        let base = make(&e, Which::Print(0), &p1p()).unwrap();
        let lid = make(&e, Which::Print(1), &p1p()).unwrap();
        assert_eq!((base.name.as_str(), lid.name.as_str()), ("base", "lid"));
        let text = String::from_utf8(lid.bytes).unwrap();
        assert!(
            text.starts_with("; EasyCAD — Shaker — lid\n"),
            "{}",
            &text[..40]
        );
        assert_eq!(
            make(&e, Which::Print(2), &p1p()).unwrap_err(),
            "this recipe has no such part to print"
        );
        // One part: the project's own file, unnamed.
        let one = evaluate(&src.replace("\nprint lid", ""), Quality::Final);
        assert_eq!(make(&one, Which::Print(0), &p1p()).unwrap().name, "");
    }

    #[test]
    fn a_toolpath_exports_as_gcode() {
        let src =
            "c = circle(10)\np = toolpath(c, width: 1, layer: 0.5)\nexport p as \"ring.gcode\"";
        let e = evaluate(src, Quality::Final);
        let file = make(&e, Which::Export(0), &Profile::default()).unwrap();
        assert_eq!(file.name, "ring.gcode");
        assert!(
            String::from_utf8(file.bytes)
                .unwrap()
                .contains("; --- start G-code (pellet / Klipper) ---")
        );
    }

    /// The lampshade's wall as an exact STEP surface (no thickness: an open shell of cones and
    /// cylinders); its header says what it was made with (the socket gives the thread's pitch).
    #[test]
    fn the_lampshade_exports_its_wall_as_a_step_surface() {
        let src = include_str!("../../../fixtures/templates/lampshade.easycad");
        let e = evaluate(src, Quality::Final);
        let i = e
            .exports
            .iter()
            .position(|x| x.kind == ExportKind::Step)
            .unwrap();
        assert_eq!(e.exports[i].file, "lampshade.step");
        let file = make(&e, Which::Export(i), &p1p()).unwrap();
        assert_eq!(file.name, "lampshade.step");
        let text = String::from_utf8(file.bytes).unwrap();
        assert!(text.starts_with("ISO-10303-21;"));
        let counts = crate::step::tests::check(&text);
        // The surface itself, no thickness: an open shell of exact faces, no solid.
        assert_eq!(counts["SHELL_BASED_SURFACE_MODEL"], 1, "{counts:?}");
        assert_eq!(counts["OPEN_SHELL"], 1, "{counts:?}");
        assert!(!counts.contains_key("MANIFOLD_SOLID_BREP"));
        assert!(counts["CONICAL_SURFACE"] > 5, "{counts:?}");
        assert!(counts["CYLINDRICAL_SURFACE"] >= 1, "{counts:?}");
        assert!(text.contains("'EasyCAD: Lampshade'"));
        assert!(text.contains("'Socket: E27'"), "{}", &text[..2000]);
        assert!(text.contains("'Line width: 6 mm'"));
        // The custom pitch only applies to a custom socket: left out.
        assert!(!text.contains("Custom thread pitch"));
        // The same surface as STL: its triangles.
        let as_stl = evaluate(
            &src.replace("\"lampshade.step\"", "\"lampshade.stl\""),
            Quality::Final,
        );
        let stl = make(&as_stl, Which::Export(i), &p1p()).unwrap();
        assert!(stl.bytes.len() > 84 + 50 * 100);
        // The G-code doesn't change for it: the export is a side branch.
        let without = evaluate(
            &src.replace("export wall as \"lampshade.step\"\n", ""),
            Quality::Final,
        );
        assert!(without.exports.is_empty());
        assert_eq!(
            make(&without, Which::Print(0), &p1p()).unwrap().bytes,
            make(&e, Which::Print(0), &p1p()).unwrap().bytes
        );
    }

    /// Each of the lamp's shades exports its own STEP file, named after its part, where it goes
    /// in the lamp.
    #[test]
    fn each_lamp_shade_exports_its_own_step_file() {
        let lamp = include_str!("../../../fixtures/templates/lamp.easycad");
        let src = easycad_lang::add_part(lamp, "shade", "top", &[]).unwrap();
        let e = evaluate(&src, Quality::Final);
        let steps: Vec<(usize, &str)> = e
            .exports
            .iter()
            .enumerate()
            .filter(|(_, x)| x.kind == ExportKind::Step)
            .map(|(i, x)| (i, x.file.as_str()))
            .collect();
        assert_eq!(
            steps.iter().map(|s| s.1).collect::<Vec<_>>(),
            ["main-shade.step", "top-shade.step"]
        );
        for (i, name) in steps {
            let file = make(&e, Which::Export(i), &p1p()).unwrap();
            assert_eq!(file.name, name);
            let text = String::from_utf8(file.bytes).unwrap();
            let counts = crate::step::tests::check(&text);
            assert_eq!(counts["SHELL_BASED_SURFACE_MODEL"], 1, "{name}");
            assert!(!counts.contains_key("MANIFOLD_SOLID_BREP"), "{name}");
        }
        // Closed at the end: the disc reaches the axis, still one surface.
        let closed = easycad_lang::set_values(
            lamp,
            &[("main.closed".into(), easycad_lang::Literal::Bool(true))],
        )
        .unwrap();
        let e = evaluate(&closed, Quality::Final);
        let i = e
            .exports
            .iter()
            .position(|x| x.kind == ExportKind::Step)
            .unwrap();
        let text = String::from_utf8(make(&e, Which::Export(i), &p1p()).unwrap().bytes).unwrap();
        assert_eq!(
            crate::step::tests::check(&text)["SHELL_BASED_SURFACE_MODEL"],
            1
        );
    }

    #[test]
    fn step_and_stp_are_export_kinds_and_others_are_named() {
        let src = "w = revolve(polyline([[10, 0, 0], [12, 0, 30]]))\nexport w as \"a.STP\"\nexport w as \"b.obj\"";
        let e = evaluate(src, Quality::Final);
        assert_eq!(e.exports.len(), 1);
        assert_eq!(e.exports[0].kind, ExportKind::Step);
        assert!(
            e.diagnostics
                .iter()
                .any(|d| d.message.contains(".stl or .step (for shapes)"))
        );
        // A surface without thickness is written as a surface model.
        let text = String::from_utf8(make(&e, Which::Export(0), &p1p()).unwrap().bytes).unwrap();
        assert_eq!(crate::step::tests::check(&text)["OPEN_SHELL"], 1);
    }

    /// Thickened, a solid can't be sliced, capped or thickened again: each says so.
    #[test]
    fn a_thickened_wall_is_for_export_only() {
        let base = "w = revolve(polyline([[10, 0, 0], [12, 0, 30]]))\ns = thicken(w, 2)\n";
        for (tail, says) in [
            ("p = vase_spiral(s, layer: 1, width: 2)", "thicken"),
            ("c = cap(s)", "already a solid"),
            ("t = thicken(s, 1)", "already a solid"),
            ("t = thicken(w, 0)", "more than 0"),
            (
                "z = revolve(polyline([[20, 0, 0], [20, 0, 10], [22, 0, 10], [22, 0, 0]]))\nt = thicken(z, 6)",
                "folds over itself",
            ),
        ] {
            let e = evaluate(&format!("{base}{tail}"), Quality::Final);
            assert!(
                e.errors().any(|d| d.message.contains(says)),
                "{tail}: {:?}",
                e.diagnostics
            );
        }
    }
}
