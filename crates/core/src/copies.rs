//! Copies of a print on the bed, printed one after another in one G-code: a small production
//! run. They're laid out in columns (X) and rows (Y), centred on the recipe's origin (the middle
//! of the copies' positions sits where the single print would), centre to centre `x` and `y`
//! apart (negative: the first copy at the other end), each column `stagger` further in Y, so with
//! enough stagger every copy has a band of Y to itself and the X gantry never passes over a
//! finished one (or `alternate`: every other column `stagger` further, a zigzag that packs round
//! prints closer). Between copies the nozzle goes straight up to `clearance` above the tallest
//! copy, across, and straight down to the next one's start. Each copy prints exactly as the
//! single print does, its part fan off on its first layer and on after.
//!
//! Optionally a prime line before each copy (a pellet extruder that sat idle on the way): a
//! straight line on the bed, `prime_length` long along X from the copy's origin plus
//! (`prime_x`, `prime_y`), at the copy's first bead, a print aid (not part of the object). From
//! its end the nozzle hops only one layer up and over to the copy's start, not up over the
//! tallest copy.
//!
//! No collision checks with the printer's gantry or toolhead: the layout is the user's.

use crate::curve::Curve;
use crate::toolpath::{Event, EventKind, MAX_PATH_POINTS, Settings, Toolpath, from_curves, join};
use serde::Deserialize;

/// The copies' layout and prime lines (the printer settings' `copies`).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Copies {
    /// Columns along X (1: one).
    pub columns: f64,
    /// Rows along Y (1: one).
    pub rows: f64,
    /// Centre to centre along X and Y, mm (negative: towards −X, −Y).
    pub x: f64,
    pub y: f64,
    /// Each column this much further along Y, mm.
    pub stagger: f64,
    /// The stagger on every other column only: 0, 1, 0, 1 … of it (false: 0, 1, 2, 3 …).
    pub alternate: bool,
    /// Column by column (false: row by row).
    pub by_columns: bool,
    /// Travels between copies this far above the tallest copy, mm.
    pub clearance: f64,
    /// A prime line this long before each copy, mm (0: none).
    pub prime_length: f64,
    /// Where the prime line starts, from the copy's origin, mm.
    pub prime_x: f64,
    pub prime_y: f64,
    /// The prime line's flow, mm³/s (0: the copy's first move's).
    pub prime_flow: f64,
    /// A prime line before the first copy too (the start block already purges).
    pub prime_first: bool,
}

impl Default for Copies {
    fn default() -> Self {
        Copies {
            columns: 1.0,
            rows: 1.0,
            x: 200.0,
            y: 200.0,
            stagger: 0.0,
            alternate: false,
            by_columns: false,
            clearance: 20.0,
            prime_length: 0.0,
            prime_x: 0.0,
            prime_y: -100.0,
            prime_flow: 0.0,
            prime_first: false,
        }
    }
}

/// The most copies in one run.
pub const MAX_COPIES: usize = 400;

impl Copies {
    /// Columns and rows as whole numbers.
    fn grid(&self) -> Result<(usize, usize), String> {
        let whole = |v: f64, what: &str| -> Result<usize, String> {
            if v.is_finite() && v >= 1.0 && v.fract().abs() < 1e-9 {
                Ok(v as usize)
            } else {
                Err(format!(
                    "the copies' {what} are a whole number, 1 or more, not {v}"
                ))
            }
        };
        let (c, r) = (whole(self.columns, "columns")?, whole(self.rows, "rows")?);
        if c.saturating_mul(r) > MAX_COPIES {
            return Err(format!("at most {MAX_COPIES} copies, not {c} × {r}"));
        }
        Ok((c, r))
    }

    /// Whether this makes anything but the single print as it is.
    pub fn active(&self) -> bool {
        self.columns.round() * self.rows.round() > 1.0
            || (self.prime_first && self.prime_length > 0.0)
    }

    /// The copies' offsets (x, y) from the recipe's origin, in the order they print: the grid
    /// centred on it (the middle of the smallest box round the copies' positions).
    pub fn offsets(&self) -> Result<Vec<[f64; 2]>, String> {
        let (c, r) = self.grid()?;
        for (v, what) in [
            (self.x, "X spacing"),
            (self.y, "Y spacing"),
            (self.stagger, "Y stagger"),
        ] {
            if !v.is_finite() || v.abs() > 100_000.0 {
                return Err(format!("the copies' {what} is not a usable distance: {v}"));
            }
        }
        let at = |col: usize, row: usize| {
            let staggers = if self.alternate { col % 2 } else { col };
            [
                col as f64 * self.x,
                row as f64 * self.y + staggers as f64 * self.stagger,
            ]
        };
        let mut out = Vec::with_capacity(c * r);
        if self.by_columns {
            for col in 0..c {
                for row in 0..r {
                    out.push(at(col, row));
                }
            }
        } else {
            for row in 0..r {
                for col in 0..c {
                    out.push(at(col, row));
                }
            }
        }
        let mid = |k: usize| {
            let lo = out.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min);
            let hi = out.iter().map(|p| p[k]).fold(f64::NEG_INFINITY, f64::max);
            (lo + hi) / 2.0
        };
        let (mx, my) = (mid(0), mid(1));
        for p in &mut out {
            p[0] -= mx;
            p[1] -= my;
        }
        Ok(out)
    }

    /// The G-code header's line about the run, or none for one copy.
    pub fn describe(&self) -> Option<String> {
        let (c, r) = self.grid().ok()?;
        if c * r <= 1 {
            return None;
        }
        let num = crate::gcode::num;
        let mut s = format!(
            "{c} × {r} copies, {} × {} mm apart (centre to centre)",
            num(self.x),
            num(self.y)
        );
        if self.stagger != 0.0 {
            let which = if self.alternate {
                "every other column"
            } else {
                "a column"
            };
            s += &format!(", Y stagger {} mm {which}", num(self.stagger));
        }
        s += if self.by_columns {
            ", column by column"
        } else {
            ", row by row"
        };
        s += &format!(", travels {} mm above them", num(self.clearance));
        if self.prime_length > 0.0 {
            s += &format!(", a {} mm prime line before each", num(self.prime_length));
        }
        Some(s)
    }
}

/// The path as copies on the bed, one after another (see the module). One copy and no prime
/// line: the path as it is.
pub fn arrange(path: &Toolpath, c: &Copies, fan: f64) -> Result<Toolpath, String> {
    let offsets = c.offsets()?;
    if !c.active() {
        return Ok(path.clone());
    }
    for (v, what) in [
        (c.clearance, "clearance"),
        (c.prime_length, "prime line's length"),
        (c.prime_flow, "prime flow"),
    ] {
        if !(v.is_finite() && v >= 0.0) {
            return Err(format!("the copies' {what} must be 0 or more, got {v}"));
        }
    }
    let printed: Vec<usize> = (1..path.points.len())
        .filter(|&i| !path.travel.get(i).copied().unwrap_or(true))
        .collect();
    let Some(&first) = printed.first() else {
        return Err("there's nothing printed to copy".into());
    };
    let top = printed
        .iter()
        .map(|&i| path.points[i][2])
        .fold(f64::NEG_INFINITY, f64::max);
    let clear = top + c.clearance;
    if clear > 1000.0 {
        return Err(format!(
            "the travels between copies would be {clear:.0} mm up, over the 1000 mm the printer allows: less clearance"
        ));
    }
    // The prime line: the copy's first bead, on the bed.
    let prime = if c.prime_length > 0.0 {
        let s = path.settings(first);
        let (w, h) = path.bead_of(first);
        let mut settings = Settings::new(w, h, s.speed)?;
        settings.flow = if c.prime_flow > 0.0 {
            Some(c.prime_flow)
        } else {
            s.flow
        };
        settings.aid = true;
        let line = Curve::new(
            vec![
                [c.prime_x, c.prime_y, 0.0],
                [c.prime_x + c.prime_length, c.prime_y, 0.0],
            ],
            false,
        );
        Some(from_curves(&[&line], settings, MAX_PATH_POINTS)?)
    } else {
        None
    };
    // The part fan by copy: off for its first layer, on after (the automatic fan only knows one
    // first layer). A recipe that sets its own fan keeps it, copy by copy.
    let own_fan = path
        .events
        .iter()
        .any(|e| matches!(e.kind, EventKind::Fan(_)));
    let first_layer_end = path
        .layer_starts
        .get(1)
        .copied()
        .unwrap_or(path.points.len());
    let mut pieces: Vec<Toolpath> = Vec::new();
    for (k, [dx, dy]) in offsets.iter().copied().enumerate() {
        let mut copy = shifted(path, dx, dy);
        let mut primer = prime
            .as_ref()
            .filter(|_| k > 0 || c.prime_first)
            .map(|p| shifted(p, dx, dy));
        if fan > 0.0 && !own_fan {
            if k > 0 {
                let off = Event {
                    after: 0,
                    kind: EventKind::Fan(0.0),
                };
                match primer.as_mut() {
                    Some(p) => p.events.push(off),
                    None => copy.events.push(off),
                }
            }
            copy.events.push(Event {
                after: first_layer_end.saturating_sub(1),
                kind: EventKind::Fan(fan),
            });
        }
        // A primer leads straight into its copy: a low hop (one layer above), not up over the
        // tallest copy, so the bead it primed is still flowing when the copy starts.
        pieces.push(match primer {
            Some(primer) => {
                let mut both = join(&[&primer, &copy], 0.0, 0.0, false, MAX_PATH_POINTS)?;
                // The line (an aid) is no layer, so the copy's first layer isn't merged away.
                both.layers = copy.layers;
                both
            }
            None => copy,
        });
    }
    let refs: Vec<&Toolpath> = pieces.iter().collect();
    join(&refs, clear, 0.0, false, MAX_PATH_POINTS)
}

/// The path moved by (dx, dy).
fn shifted(path: &Toolpath, dx: f64, dy: f64) -> Toolpath {
    let mut out = path.clone();
    for p in &mut out.points {
        p[0] += dx;
        p[1] += dy;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::{Quality, evaluate};

    /// A 20 mm cylinder, 30 mm tall in 2 mm layers.
    fn vase() -> Toolpath {
        let e = evaluate(
            "a = circle(10)\nwall = loft([a, a |> move(z: 30)])\np = spiralize(contour(wall, 2), width: 4, flow: 20)\nprint p\n",
            Quality::Final,
        );
        e.prints[0].path.as_ref().clone()
    }

    fn grid(columns: f64, rows: f64) -> Copies {
        Copies {
            columns,
            rows,
            x: 100.0,
            y: 50.0,
            stagger: 10.0,
            ..Copies::default()
        }
    }

    #[test]
    fn copies_are_laid_out_in_order_with_the_stagger() {
        let rows = grid(3.0, 2.0).offsets().unwrap();
        assert_eq!(
            rows,
            vec![
                [-100.0, -35.0],
                [0.0, -25.0],
                [100.0, -15.0],
                [-100.0, 15.0],
                [0.0, 25.0],
                [100.0, 35.0]
            ]
        );
        let columns = Copies {
            by_columns: true,
            ..grid(3.0, 2.0)
        }
        .offsets()
        .unwrap();
        assert_eq!(
            columns[..3],
            [[-100.0, -35.0], [-100.0, 15.0], [0.0, -25.0]]
        );
        let back = Copies {
            x: -100.0,
            ..grid(2.0, 1.0)
        };
        assert_eq!(back.offsets().unwrap(), vec![[50.0, -5.0], [-50.0, 5.0]]);
        assert!(grid(1.5, 1.0).offsets().is_err());
        assert!(grid(0.0, 1.0).offsets().is_err());
        assert!(grid(30.0, 30.0).offsets().is_err());
        assert!(!grid(1.0, 1.0).active());
        assert!(grid(2.0, 1.0).active());
    }

    #[test]
    fn alternate_staggers_every_other_column() {
        let zigzag = Copies {
            alternate: true,
            ..grid(4.0, 2.0)
        };
        assert_eq!(
            zigzag.offsets().unwrap(),
            vec![
                [-150.0, -30.0],
                [-50.0, -20.0],
                [50.0, -30.0],
                [150.0, -20.0],
                [-150.0, 20.0],
                [-50.0, 30.0],
                [50.0, 20.0],
                [150.0, 30.0]
            ]
        );
        assert!(
            zigzag
                .describe()
                .unwrap()
                .contains("Y stagger 10 mm every other column")
        );
        // Two columns zigzag either way.
        let two = grid(2.0, 3.0);
        let same = Copies {
            alternate: true,
            ..two
        };
        assert_eq!(same.offsets(), two.offsets());
        assert!(two.describe().unwrap().contains("10 mm a column"));
    }

    #[test]
    fn each_copy_prints_as_the_one_and_travels_above_them() {
        let one = vase();
        // One copy: the path as it is.
        assert_eq!(arrange(&one, &grid(1.0, 1.0), 100.0).unwrap(), one);
        let four = arrange(&one, &grid(2.0, 2.0), 100.0).unwrap();
        let printed = |p: &Toolpath| -> f64 {
            (1..p.points.len())
                .filter(|&i| !p.travel[i])
                .map(|i| crate::geom::dist3(p.points[i - 1], p.points[i]))
                .sum()
        };
        assert!((printed(&four) - 4.0 * printed(&one)).abs() < 1e-6);
        assert_eq!(four.layers, 4 * one.layers);
        // Centred: the fourth copy sits at (50, 30), exactly the one moved there.
        let n = one.points.len();
        let last = &four.points[four.points.len() - n + 1..];
        for (a, b) in last.iter().zip(&one.points[1..]) {
            assert!((a[0] - b[0] - 50.0).abs() < 1e-9 && (a[1] - b[1] - 30.0).abs() < 1e-9);
        }
        // Between copies the travels go up to 20 mm above the top (30 + the layer's lift).
        let top = one.points.iter().map(|p| p[2]).fold(0.0, f64::max);
        let high: Vec<usize> = (1..four.points.len())
            .filter(|&i| four.travel[i] && (four.points[i][2] - (top + 20.0)).abs() < 1e-9)
            .collect();
        assert_eq!(high.len(), 6, "up and over, three times");
        // The part fan: on after each copy's first layer, off as the next begins.
        let fans: Vec<f64> = four
            .events
            .iter()
            .filter_map(|e| match e.kind {
                EventKind::Fan(f) => Some(f),
                _ => None,
            })
            .collect();
        assert_eq!(fans, vec![100.0, 0.0, 100.0, 0.0, 100.0, 0.0, 100.0]);
        assert!(
            arrange(&one, &grid(2.0, 1.0), 0.0)
                .unwrap()
                .events
                .is_empty()
        );
        // Too high to travel over: refused.
        let tall = Copies {
            clearance: 990.0,
            ..grid(2.0, 1.0)
        };
        assert!(
            arrange(&one, &tall, 0.0)
                .unwrap_err()
                .contains("less clearance")
        );
    }

    #[test]
    fn prime_lines_come_before_the_copies_as_print_aids() {
        let one = vase();
        let c = Copies {
            prime_length: 30.0,
            prime_x: -5.0,
            prime_y: -20.0,
            prime_flow: 10.0,
            ..grid(2.0, 1.0)
        };
        let two = arrange(&one, &c, 0.0).unwrap();
        // One prime line, before the second copy (the start block purges for the first).
        let aids: Vec<usize> = (1..two.points.len())
            .filter(|&i| !two.travel[i] && two.is_aid(i))
            .collect();
        assert!(!aids.is_empty());
        let (a, b) = (two.points[aids[0] - 1], two.points[*aids.last().unwrap()]);
        assert!(
            (a[0] - 45.0).abs() < 1e-9 && (a[1] - (5.0 - 20.0)).abs() < 1e-9,
            "{a:?}"
        );
        assert!((b[0] - 75.0).abs() < 1e-9, "{b:?}");
        assert_eq!(two.settings(aids[0]).flow, Some(10.0));
        // Up over the first copy (30 high, clearance 20) to the prime line, but from the line
        // only a low hop to its copy's start: never above two layers.
        let last = *aids.last().unwrap();
        let next = (last + 1..two.points.len())
            .find(|&i| !two.travel[i])
            .unwrap();
        let hop = (last..next)
            .map(|i| two.points[i][2])
            .fold(f64::NEG_INFINITY, f64::max);
        assert!(hop <= 4.0 + 1e-9, "{hop}");
        let before = (1..aids[0]).map(|i| two.points[i][2]).fold(0.0, f64::max);
        assert!(before >= 50.0 - 1e-9, "{before}");
        // Not a layer of the object.
        assert_eq!(two.layers, 2 * one.layers);
        // With the first copy too: two lines.
        let both = arrange(
            &one,
            &Copies {
                prime_first: true,
                ..c
            },
            0.0,
        )
        .unwrap();
        let lines = (1..both.points.len())
            .filter(|&i| !both.travel[i] && both.is_aid(i) && both.travel[i - 1])
            .count();
        assert_eq!(lines, 2);
        // A single copy with a prime line before it.
        let single = Copies {
            prime_first: true,
            ..Copies { columns: 1.0, ..c }
        };
        assert!(single.active());
        assert!(arrange(&one, &single, 0.0).unwrap().points.len() > one.points.len());
    }
}
