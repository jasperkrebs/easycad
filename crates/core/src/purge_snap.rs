//! Snapping off after the pellet printer's purge (the printer settings' `purgeSnap`). Ginger's
//! purge macro lays a line along the bed's front, +X from X0, and the print's first move then
//! goes low across the bed, dragging the string from the purge under the first layer. Instead,
//! as a print can end ([`crate::finish`]), right after the start block:
//!
//! - **coast** on along +X without extruding, **retract**, **lift** slowly, **wait** with the
//!   part fan full on, and **snap** off along +X at the travel speed, away from the print;
//! - then up to `height`, across to above the print's start, the fan off, and straight down.
//!   What was retracted is pushed out again before the first extruding move.
//!
//! The moves off the purge line are relative, so they start wherever the macro ends.

use crate::gcode::{Profile, fixed, num};
use serde::Deserialize;

/// The snap after the purge (all lengths and times 0: none, straight to the print).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PurgeSnap {
    /// On along the purge line without extruding, mm.
    pub coast: f64,
    /// Pulled back there, mm³, at `retract_speed` mm³/s.
    pub retract: f64,
    pub retract_speed: f64,
    /// Straight up, mm, at `lift_speed` mm/s.
    pub lift: f64,
    pub lift_speed: f64,
    /// With the nozzle still and the fan on, s.
    pub wait: f64,
    /// On along +X at the travel speed, mm.
    pub snap: f64,
    /// The way over to the print is this high above the bed, mm.
    pub height: f64,
}

impl Default for PurgeSnap {
    fn default() -> Self {
        PurgeSnap {
            coast: 0.0,
            retract: 0.0,
            retract_speed: 50.0,
            lift: 0.0,
            lift_speed: 2.0,
            wait: 0.0,
            snap: 0.0,
            height: 30.0,
        }
    }
}

/// The nozzle comes down no lower than this, mm: a wall that ramps up from the bed starts at
/// Z0, where what was retracted couldn't come out again.
const LOWEST_START: f64 = 0.7;

impl PurgeSnap {
    /// Whether it changes anything.
    pub fn active(&self) -> bool {
        [self.coast, self.retract, self.lift, self.wait, self.snap]
            .iter()
            .any(|&v| v > 0.0)
    }

    /// Refuses settings that aren't safe to run, on a purge line ending at `profile`'s length.
    pub fn check(&self, profile: &Profile) -> Result<(), String> {
        if !self.active() {
            return Ok(());
        }
        for (name, v, lo, hi) in [
            ("coast", self.coast, 0.0, 1000.0),
            ("retract", self.retract, 0.0, 1000.0),
            ("retract speed", self.retract_speed, 0.1, 10000.0),
            ("lift", self.lift, 0.0, 1000.0),
            ("lift speed", self.lift_speed, 0.1, 100.0),
            ("wait", self.wait, 0.0, 600.0),
            ("snap", self.snap, 0.0, 1000.0),
            ("travel height", self.height, 1.0, 1000.0),
        ] {
            if !(lo..=hi).contains(&v) {
                return Err(format!(
                    "the {name} after the purge must be between {} and {}, got {v}",
                    num(lo),
                    num(hi)
                ));
            }
        }
        let end = profile.pellet.purge_length + self.coast + self.snap;
        if end > profile.bed[0] {
            return Err(format!(
                "the snap after the purge ends at X{}, off the bed ({} mm wide): shorten the snap",
                num(end),
                num(profile.bed[0])
            ));
        }
        let top = self.height.max(profile.pellet.parking_layer + self.lift);
        if top > profile.bed[2] {
            return Err(format!(
                "the lift or travel after the purge goes up to {} mm, over the build height ({} mm)",
                num(top),
                num(profile.bed[2])
            ));
        }
        Ok(())
    }

    /// The header line describing it, when it's on.
    pub fn describe(&self) -> Option<String> {
        self.active().then(|| {
            format!(
                "after the purge: coast {} mm, retract {} mm³, lift {} mm, wait {} s, snap {} mm, over to the print at {} mm",
                num(self.coast),
                num(self.retract),
                num(self.lift),
                num(self.wait),
                num(self.snap),
                num(self.height)
            )
        })
    }

    /// The G-code from the purge line's end to the print's first point `start` (on the bed), in
    /// place of the first travel. `e_factor`: E per mm³, as the print's own.
    pub(crate) fn lines(&self, profile: &Profile, start: [f64; 3], e_factor: f64) -> Vec<String> {
        let f3 = |v: f64| fixed(v, 3);
        let travel = fixed(profile.travel_speed * 60.0, 0);
        let mut out = vec![
            "; --- snap off after the purge ---".to_string(),
            "M106 S255 ; part fan on to set the string".into(),
            "G91 ; relative: from wherever the purge line ends".into(),
        ];
        if self.coast > 0.0 {
            let feed = fixed(profile.pellet.purge_speed, 0);
            out.push(format!("G1 X{} F{feed} ; coast", f3(self.coast)));
        }
        if self.retract > 0.0 {
            out.push(format!(
                "G1 E-{} F{} ; retract",
                fixed(self.retract * e_factor, 5),
                fixed((self.retract_speed * e_factor * 60.0).max(1.0), 0)
            ));
        }
        if self.lift > 0.0 {
            let feed = fixed(self.lift_speed * 60.0, 0);
            out.push(format!("G1 Z{} F{feed} ; lift", f3(self.lift)));
        }
        if self.wait > 0.0 {
            out.push(format!("G4 P{} ; wait", fixed(self.wait * 1000.0, 0)));
        }
        if self.snap > 0.0 {
            out.push(format!("G0 X{} F{travel} ; snap", f3(self.snap)));
        }
        let down = start[2].max(LOWEST_START);
        let over = self
            .height
            .max(profile.pellet.parking_layer + self.lift)
            .max(down);
        let (x, y) = (f3(start[0]), f3(start[1]));
        out.extend([
            "G90 ; absolute positioning".into(),
            format!("G0 Z{} F3000 ; up", f3(over)),
            format!("G0 X{x} Y{y} Z{} F{travel} ; over the start", f3(over)),
            "M106 S0 ; part fan off".into(),
            format!("G0 X{x} Y{y} Z{} F1800 ; straight down", f3(down)),
            "; --- end of the snap ---".into(),
        ]);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::{Quality, evaluate};
    use crate::gcode::{Mode, write};

    fn gcode(profile: &Profile, z: &str) -> Result<String, String> {
        let src = format!(
            "easycad 0.1\nt = toolpath([circle(20) |> move(z: {z})], width: 4, layer: 2, flow: 20)\nprint(t)\n"
        );
        let e = evaluate(&src, Quality::Final);
        let errors: Vec<_> = e.errors().collect();
        assert!(errors.is_empty(), "{errors:?}");
        write(&e.prints[0].path, profile, "t").map(|o| o.text)
    }

    fn on() -> Profile {
        Profile {
            multiplier: 0.9,
            center: [200.0, 200.0],
            purge_snap: PurgeSnap {
                coast: 10.0,
                retract: 40.0,
                lift: 5.0,
                wait: 15.0,
                snap: 100.0,
                ..PurgeSnap::default()
            },
            ..Profile::default()
        }
    }

    /// As the G-code Bruno tests by hand (22 Dec 2026): the string is snapped off along the front
    /// edge, and nothing goes low across the bed before the print.
    #[test]
    fn snaps_off_along_the_purge_line_then_goes_over_high() {
        let text = gcode(&on(), "0").unwrap();
        let after = text
            .split("; --- end of start G-code ---\n")
            .nth(1)
            .unwrap();
        let head: Vec<&str> = after.lines().take(20).collect();
        let want = "G90 ; absolute positioning\nM83 ; relative extrusion\n; --- layer 1 of 1 ---\n\
            ; --- snap off after the purge ---\nM106 S255 ; part fan on to set the string\n\
            G91 ; relative: from wherever the purge line ends\nG1 X10.000 F500 ; coast\n\
            G1 E-36.00000 F2700 ; retract\nG1 Z5.000 F120 ; lift\nG4 P15000 ; wait\n\
            G0 X100.000 F6000 ; snap\nG90 ; absolute positioning\nG0 Z30.000 F3000 ; up\n\
            G0 X220.000 Y200.000 Z30.000 F6000 ; over the start\nM106 S0 ; part fan off\n\
            G0 X220.000 Y200.000 Z2.000 F1800 ; straight down\n; --- end of the snap ---\n\
            G1 E36.00000 F2700 ; unretract";
        assert_eq!(head[..18].join("\n"), want, "{after:.1200}");
        assert!(text.contains("; after the purge: coast 10 mm, retract 40 mm³"));
        // The rest is the print as it was.
        let plain = Profile {
            purge_snap: PurgeSnap::default(),
            ..on()
        };
        let plain = gcode(&plain, "0").unwrap();
        let rest = |t: &str| {
            let at = t.find("G1 X").map(|_| ()).and_then(|()| {
                t.lines()
                    .position(|l| l.starts_with("G1 X") && l.contains(" Z"))
            });
            t.lines().skip(at.unwrap()).collect::<Vec<_>>().join("\n")
        };
        assert_eq!(rest(&text), rest(&plain));
        assert!(!plain.contains("G91"));
    }

    #[test]
    fn never_pushes_the_plastic_back_out_against_the_bed() {
        let text = gcode(&on(), "-2").unwrap();
        assert!(
            text.contains("Z0.700 F1800 ; straight down"),
            "{text:.2000}"
        );
    }

    #[test]
    fn only_after_the_purge_and_within_the_bed() {
        let mut p = on();
        p.include_start_end = false;
        assert!(!gcode(&p, "2").unwrap().contains("snap"));
        let mut p = on();
        p.mode = Mode::Filament;
        assert!(!gcode(&p, "2").unwrap().contains("snap"));
        let mut p = on();
        p.purge_snap.snap = 700.0;
        assert!(gcode(&p, "2").unwrap_err().contains("off the bed"));
        let mut p = on();
        p.purge_snap.wait = f64::NAN;
        assert!(gcode(&p, "2").unwrap_err().contains("wait"));
        let mut p = on();
        p.purge_snap.height = 2000.0;
        assert!(gcode(&p, "2").is_err());
    }
}
