//! A toolpath as its bead centreline, in JSON (`easycad-beads 1`): every point in print order,
//! with the bead it lays and which way the wall runs there, and no machine in it. It's what a
//! robot cell's own pipeline starts from (`docs/printers.md`, "Bead centreline"): that side
//! chooses the nozzle's direction, solves the arm and checks it, and writes the program.
//!
//! One row per point, in the part's own frame (the bed at z = 0, the part's axis at x = y = 0,
//! z up as printed):
//!
//! | column | |
//! |---|---|
//! | `x`, `y`, `z` | the nozzle's tip, mm |
//! | `up_x`, `up_y`, `up_z` | up the wall there (from the bead underneath, square to the travel; straight up on the bed, on the first turn and where nothing is underneath) |
//! | `width`, `height` | the bead the move that ends here lays, mm (its line width and the layer height it rises by) |
//! | `flow` | what that move extrudes, mm³/s (0 for a travel) |
//! | `speed` | its speed along the path, mm/s (0 for a travel: the machine's own) |
//! | `travel` | 1 for a travel (no extrusion), 0 for a printed move; the first point is reached by a travel |
//! | `layer` | the layer (or spiral turn) from 1 |
//! | `turn` | the position along a spiral in turns (0 where there's none) |
//! | `axis_x`, `axis_y`, `axis_z` | the nozzle's own direction, only when the toolpath has one (`tilt`) |

use crate::geom::P3;
use crate::toolpath::Toolpath;
use crate::wall::up_the_wall;
use std::fmt::Write;

/// The format's name and version, the file's first field.
pub const FORMAT: &str = "easycad-beads 1";

/// What a file says about where it came from.
pub struct Meta<'a> {
    pub project: &'a str,
    pub part: &'a str,
    /// The settings it was made with, as `Label: value`.
    pub settings: &'a [String],
}

/// The bead centreline of `path` as JSON (see the module).
pub fn json(path: &Toolpath, meta: &Meta) -> String {
    let n = path.points.len();
    let ups = up_the_wall(path);
    let tilted = path.axis.len() == n && n > 0;
    let stats = path.stats();
    let mut out = String::with_capacity(n * 96 + 4096);
    out.push_str("{\n");
    let _ = writeln!(out, "  \"format\": {},", text(FORMAT));
    let _ = writeln!(out, "  \"project\": {},", text(meta.project));
    let _ = writeln!(out, "  \"part\": {},", text(meta.part));
    out.push_str(
        "  \"frame\": \"the part's own: the bed at z = 0, its axis at x = y = 0, z up as printed; mm\",\n",
    );
    let settings: Vec<String> = meta.settings.iter().map(|s| text(s)).collect();
    let _ = writeln!(out, "  \"settings\": [{}],", settings.join(", "));
    let _ = writeln!(
        out,
        "  \"stats\": {{\"points\": {n}, \"layers\": {}, \"height\": {}, \"length\": {}, \"volume\": {}, \"time\": {}}},",
        stats.layers,
        num(stats.printed_height_mm, 3),
        num(stats.path_length_mm, 1),
        num(stats.volume_mm3, 1),
        num(stats.time_s, 1)
    );
    let mut columns = vec![
        "x", "y", "z", "up_x", "up_y", "up_z", "width", "height", "flow", "speed", "travel",
        "layer", "turn",
    ];
    if tilted {
        columns.extend(["axis_x", "axis_y", "axis_z"]);
    }
    let columns: Vec<String> = columns.iter().map(|c| text(c)).collect();
    let _ = writeln!(out, "  \"columns\": [{}],", columns.join(", "));
    out.push_str("  \"points\": [\n");
    let mut layer = 0usize;
    for (i, p) in path.points.iter().enumerate() {
        // The layers started by here (`layer_starts` is in order).
        while path.layer_starts.get(layer).is_some_and(|&s| s <= i) {
            layer += 1;
        }
        let travel = i == 0 || path.travel.get(i).copied().unwrap_or(false);
        let (width, height) = path.bead_of(i);
        let (flow, speed) = if travel {
            (0.0, 0.0)
        } else {
            let area = path.area(i);
            let speed = path.settings(i).speed_for(area) * path.speed_factor(i);
            (
                area * speed * path.flow.get(i).copied().unwrap_or(1.0),
                speed,
            )
        };
        let up: P3 = ups.get(i).copied().unwrap_or([0.0, 0.0, 1.0]);
        let mut row = vec![
            num(p[0], 4),
            num(p[1], 4),
            num(p[2], 4),
            num(up[0], 5),
            num(up[1], 5),
            num(up[2], 5),
            num(width, 4),
            num(height, 4),
            num(flow, 4),
            num(speed, 4),
            String::from(if travel { "1" } else { "0" }),
            layer.max(1).to_string(),
            num(path.turn.get(i).copied().unwrap_or(0.0), 5),
        ];
        if tilted {
            let a = path.axis[i];
            row.extend([num(a[0], 5), num(a[1], 5), num(a[2], 5)]);
        }
        let _ = write!(out, "    [{}]", row.join(","));
        out.push_str(if i + 1 < n { ",\n" } else { "\n" });
    }
    out.push_str("  ]\n}\n");
    out
}

/// A number with at most `digits` decimals, trailing zeros dropped (JSON has no NaN: 0).
fn num(v: f64, digits: usize) -> String {
    if !v.is_finite() {
        return "0".into();
    }
    let s = format!("{v:.digits$}");
    let s = if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    };
    if s == "-0" { "0".into() } else { s }
}

/// A JSON string.
fn text(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toolpath::Settings;

    fn square() -> Toolpath {
        // Two square layers 10 mm a side, 0.5 wide and 0.2 high, at 2 mm³/s.
        let mut points = Vec::new();
        for z in [0.2, 0.4] {
            for [x, y] in [
                [0.0, 0.0],
                [10.0, 0.0],
                [10.0, 10.0],
                [0.0, 10.0],
                [0.0, 0.0],
            ] {
                points.push([x, y, z]);
            }
        }
        let n = points.len();
        let mut travel = vec![false; n];
        travel[0] = true;
        travel[5] = true;
        Toolpath {
            points,
            travel,
            flow: vec![1.0; n],
            turn: vec![0.0; n],
            part: vec![0; n],
            height: Vec::new(),
            width: Vec::new(),
            parts: vec![Settings::with_flow(0.5, 0.2, 2.0).unwrap()],
            speed: Vec::new(),
            events: Vec::new(),
            layer_starts: vec![0, 5],
            samples_per_turn: 0,
            layers: 2,
            view: None,
            fold: None,
            axis: Vec::new(),
        }
    }

    #[test]
    fn a_square_reads_back_point_by_point() {
        let meta = Meta {
            project: "Sq \"1\"",
            part: "main",
            settings: &["Line: 0.5 mm".into()],
        };
        let j = json(&square(), &meta);
        assert!(j.starts_with("{\n  \"format\": \"easycad-beads 1\",\n"));
        assert!(j.contains("\"project\": \"Sq \\\"1\\\"\""));
        assert!(j.contains("\"settings\": [\"Line: 0.5 mm\"]"));
        assert!(j.contains(
            "\"columns\": [\"x\", \"y\", \"z\", \"up_x\", \"up_y\", \"up_z\", \"width\", \"height\", \"flow\", \"speed\", \"travel\", \"layer\", \"turn\"]"
        ));
        // The first point: a travel, on layer 1.
        assert!(j.contains("    [0,0,0.2,0,0,1,0.5,0.2,0,0,1,1,0],\n"));
        // A printed move on layer 1: 2 mm³/s through a 0.5 × 0.2 bead (area 0.5·0.2 −
        // 0.2²·(1 − π/4) ≈ 0.0914 mm²) is about 21.9 mm/s.
        let second = j.lines().find(|l| l.starts_with("    [10,0,0.2,")).unwrap();
        let cols: Vec<f64> = second
            .trim()
            .trim_start_matches('[')
            .trim_end_matches("],")
            .split(',')
            .map(|c| c.parse().unwrap())
            .collect();
        assert_eq!(cols.len(), 13);
        assert!((cols[8] - 2.0).abs() < 1e-3, "flow {}", cols[8]);
        assert!(cols[10] == 0.0 && cols[11] == 1.0);
        // The second layer's travel starts layer 2, and its moves are on layer 2.
        assert!(j.contains("    [0,0,0.4,"));
        let last = j.lines().rev().nth(2).unwrap();
        assert!(last.ends_with(",0,2,0]"), "{last}");
        // No trailing comma before the end of the list.
        assert!(j.ends_with("]\n  ]\n}\n"));
    }

    #[test]
    fn numbers_are_short_and_never_nan() {
        assert_eq!(num(1.5, 4), "1.5");
        assert_eq!(num(2.0, 4), "2");
        assert_eq!(num(-0.00001, 4), "0");
        assert_eq!(num(f64::NAN, 4), "0");
        assert_eq!(num(-12.34567, 3), "-12.346");
        assert_eq!(text("a\u{1}b"), "\"a\\u0001b\"");
    }

    #[test]
    fn a_tilted_toolpath_adds_the_nozzle_axis() {
        let mut p = square();
        p.axis = vec![[0.0, 0.0, 1.0]; p.points.len()];
        let j = json(
            &p,
            &Meta {
                project: "p",
                part: "p",
                settings: &[],
            },
        );
        assert!(j.contains("\"axis_x\", \"axis_y\", \"axis_z\"]"));
        assert!(j.contains("    [0,0,0.2,0,0,1,0.5,0.2,0,0,1,1,0,0,0,1],\n"));
    }
}
