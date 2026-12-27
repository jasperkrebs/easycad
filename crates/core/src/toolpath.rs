//! Toolpaths: the nozzle's path in print order, with what each move does.
//!
//! A toolpath is made from any curves (`from_curves`), or by a strategy such as `vase_spiral`,
//! and can be stacked (`stack`), joined (`join`) and patterned (`wave_path`). Every move ends at
//! a point and is either a travel (no extrusion) or extrudes a fraction of a full bead, using
//! EasyGCode's bead model with the width, layer height and speed of its part. A move can carry
//! its own layer height (non-planar layers are thicker in some places than others) and its own
//! width (a bead that blends from one size to another), and a part
//! can be printed at a set volumetric flow instead of a set speed: then each move's speed is the
//! flow divided by its bead's cross-section, as in EasyGCode's flow mode.
//!
//! `vase_spiral` follows EasyGCode's vase-mode conventions (its lamp/vessel generators in
//! gcode.js): one continuous helix that rises one layer per turn; the opening turn holds the
//! section the second turn starts on while extrusion ramps 0 → 100 % (averaged over each
//! segment); the height snaps to whole layers; and a flat closing turn ramps extrusion back to 0
//! and ends on the seam.

use crate::bead::bead_area;
use crate::curve::Curve;
use crate::field::Field;
use crate::geom::{Bounds, P2, P3, Xform, dist3, lerp3, signed_area_xy, signed_distance_near};
use crate::sheet::Folded;
use crate::surface::Surface;
use serde::Serialize;
use std::rc::Rc;

/// PLA, for the mass estimate.
const PLA_DENSITY_G_PER_MM3: f64 = 1.24e-3;
/// Above this a toolpath gets too heavy to compute and draw interactively.
pub const MAX_PATH_POINTS: usize = 1_000_000;
/// Travel speed assumed for time estimates (EasyGCode's default, 6000 mm/min).
const TRAVEL_SPEED_MM_S: f64 = 100.0;

/// How one part of a toolpath prints.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Settings {
    /// Line width in mm.
    pub width: f64,
    /// Layer height in mm.
    pub layer: f64,
    /// Print speed in mm/s (with `flow`: the speed of a full-height bead).
    pub speed: f64,
    /// Volumetric flow in mm³/s. When set, each move's speed follows from it: flow ÷ bead area.
    pub flow: Option<f64>,
    /// A print aid (a brim, a skirt): printed and shown like any move, but not part of the
    /// object, so the Plan and the collision check leave it out (`aid`).
    pub aid: bool,
}

impl Settings {
    pub fn new(width: f64, layer: f64, speed: f64) -> Result<Settings, String> {
        check("width", width, 0.05, 20.0, " mm")?;
        check("layer", layer, 0.02, 10.0, " mm")?;
        check("speed", speed, 0.1, 1000.0, " mm/s")?;
        Ok(Settings {
            width,
            layer,
            speed,
            flow: None,
            aid: false,
        })
    }

    /// Printed at a set volumetric flow (mm³/s) instead of a set speed.
    pub fn with_flow(width: f64, layer: f64, flow: f64) -> Result<Settings, String> {
        check("width", width, 0.05, 20.0, " mm")?;
        check("layer", layer, 0.02, 10.0, " mm")?;
        check("flow", flow, 0.1, 1000.0, " mm³/s")?;
        let speed = flow / bead_area(width, layer);
        if speed > 1000.0 {
            return Err(format!(
                "a flow of {} mm³/s is {} mm/s with this bead; lower the flow",
                easycad_lang::format_number(flow),
                easycad_lang::format_number(speed.round())
            ));
        }
        Ok(Settings {
            width,
            layer,
            speed,
            flow: Some(flow),
            aid: false,
        })
    }

    /// By speed, or by flow when `flow` is more than 0 (how the steps take them).
    pub fn from_inputs(width: f64, layer: f64, speed: f64, flow: f64) -> Result<Settings, String> {
        if flow > 0.0 {
            Settings::with_flow(width, layer, flow)
        } else {
            Settings::new(width, layer, speed)
        }
    }

    /// The bead's cross-section in mm².
    pub fn area(&self) -> f64 {
        bead_area(self.width, self.layer)
    }

    /// The speed (mm/s) of a move whose bead has this cross-section.
    pub fn speed_for(&self, area: f64) -> f64 {
        match self.flow {
            Some(q) => q / area.max(1e-6),
            None => self.speed,
        }
    }

    /// The G-code feed (mm/min) of a move whose bead has this cross-section, computed the way
    /// EasyGCode does in flow mode (flow · 60 / area), so both round identically.
    pub fn feed_for(&self, area: f64) -> f64 {
        match self.flow {
            Some(q) => (q * 60.0) / area.max(1e-6),
            None => self.speed * 60.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Toolpath {
    /// Nozzle positions in print order. The first is reached by a travel move.
    pub points: Vec<P3>,
    /// Whether the move that ends at each point is a travel (no extrusion).
    pub travel: Vec<bool>,
    /// Extrusion of the move that ends at each point, as a fraction of a full bead (0..1).
    pub flow: Vec<f64>,
    /// Position along a spiral in turns (turn `k` at fraction `u` of the way round is `k + u`),
    /// so patterns line up from one turn to the next. 0 where there is no spiral.
    pub turn: Vec<f64>,
    /// Which of `parts` prints the move that ends at each point.
    pub part: Vec<u16>,
    /// The layer height of the move that ends at each point, where it differs from its part's
    /// (non-planar layers); 0 means the part's layer height.
    pub height: Vec<f64>,
    /// The line width of the move that ends at each point, where it differs from its part's (a
    /// bead that blends from one width to another); 0 means the part's width.
    pub width: Vec<f64>,
    pub parts: Vec<Settings>,
    /// Speed of the move that ends at each point, as a factor of its part's (1 = as set; at a
    /// set flow, the flow scales with it): per-zone speeds and acceleration ramps.
    pub speed: Vec<f64>,
    /// Machine events (fan changes, dwells), each right after the move that ends at a point,
    /// in order.
    pub events: Vec<Event>,
    /// Index of the first point of each layer (the fan comes on after the first).
    pub layer_starts: Vec<usize>,
    /// Points per turn when the whole path is one regular spiral (for the overhang check).
    pub samples_per_turn: usize,
    /// Number of layers (for a spiral: turns, not counting the closing turn).
    pub layers: usize,
    /// Where it's shown, when that isn't where it prints (`place`: a part in its place in an
    /// assembly). The G-code and every check use the points as they are.
    pub view: Option<Xform>,
    /// Shown folded up with the sheet it lies on (`fold`), before `view`. Only the 3D view reads
    /// it, as `view`; steps that move or rebuild the toolpath drop it, so `fold` comes last.
    pub fold: Option<Rc<Folded>>,
    /// The nozzle's direction at each point (a unit vector from the nozzle tip into the tool:
    /// straight up is upright), for a robot arm that tilts the nozzle (`tilt`). Empty: upright
    /// everywhere (a Cartesian printer's). Steps that add points after `tilt` add upright ones;
    /// steps that build a new toolpath leave it empty, so `tilt` comes last.
    pub axis: Vec<P3>,
}

/// Something the machine does between two moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Event {
    /// Happens right after the move that ends at this point.
    pub after: usize,
    pub kind: EventKind,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EventKind {
    /// Part fan to this level, 0–100 %.
    Fan(f64),
    /// Wait this many seconds with the nozzle where it is.
    Dwell(f64),
    /// New heater temperatures; printing carries on while they change.
    Heat(Temperatures),
    /// Wait until the heaters are hot enough (`cool` false: the one at the nozzle within 2 °C
    /// below its target) or cool enough (`cool` true: every one within 2 °C above its target).
    WaitHeat { temps: Temperatures, cool: bool },
    /// The printer's speed override in % (M220): every move's speed is scaled by it.
    SpeedOverride(f64),
    /// The printer's extrusion override in % (M221): every move's extrusion is scaled by it.
    ExtrusionOverride(f64),
    /// Pull `volume` mm³ back at `speed` mm³/s (the end of a print, [`crate::finish`]); pushed
    /// out again before the next extruding move.
    Retract { volume: f64, speed: f64 },
}

/// Heater temperatures in °C for the machine events. `None` is the printer's own (its settings
/// in the app), so a recipe can go back to them without knowing them.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Temperatures {
    /// A filament printer's nozzle; also any zone of a pellet printer that isn't given.
    pub nozzle: Option<f64>,
    /// A pellet printer's upper, middle and lower extruder zones.
    pub zones: [Option<f64>; 3],
}

impl Temperatures {
    /// The pellet printer's three zones, given the printer's own.
    pub fn zones_or(&self, own: [f64; 3]) -> [f64; 3] {
        let mut out = own;
        for (k, slot) in out.iter_mut().enumerate() {
            if let Some(t) = self.zones[k].or(self.nozzle) {
                *slot = t;
            }
        }
        out
    }

    /// A filament printer's nozzle (or, for a recipe written for zones, the lower zone, the one
    /// at the nozzle), given the printer's own.
    pub fn nozzle_or(&self, own: f64) -> f64 {
        self.nozzle.or(self.zones[2]).unwrap_or(own)
    }
}

/// Print statistics shown in the app (camelCase names for JavaScript).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolpathStats {
    pub layers: usize,
    /// Height of the highest extruding move.
    pub printed_height_mm: f64,
    /// Length of the extruding moves.
    pub path_length_mm: f64,
    pub travel_length_mm: f64,
    pub bead_area_mm2: f64,
    /// Extruded volume, with ramps counted at their actual flow.
    pub volume_mm3: f64,
    pub mass_g_pla: f64,
    pub time_s: f64,
    /// Highest volumetric flow of any move.
    pub flow_mm3_s: f64,
    /// Whether speeds follow from a set volumetric flow (the first part's).
    pub by_flow: bool,
    /// Steepest outward lean between consecutive layers, in degrees from vertical.
    pub max_overhang_deg: f64,
    pub samples_per_turn: usize,
    /// The highest part-fan level the toolpath's own events set, 0–100 % (0: it sets none).
    pub max_fan_pct: f64,
    /// The most the nozzle leans from upright (`tilt`), in degrees; 0 upright everywhere.
    pub max_tilt_deg: f64,
    pub path_points: usize,
    pub width_mm: f64,
    pub layer_mm: f64,
    pub speed_mm_s: f64,
    pub bounds: Bounds,
}

/// Checks that `value` is a number within `min..=max`.
fn check(name: &str, value: f64, min: f64, max: f64, unit: &str) -> Result<(), String> {
    if !value.is_finite() || value < min || value > max {
        return Err(format!(
            "`{name}` must be between {min} and {max}{unit}, got {value}"
        ));
    }
    Ok(())
}

fn too_many(needed: usize, max_points: usize, advice: &str) -> Result<(), String> {
    if needed > max_points.min(MAX_PATH_POINTS) {
        return Err(format!(
            "this toolpath needs too many points ({needed}); {advice}"
        ));
    }
    Ok(())
}

impl Toolpath {
    pub(crate) fn empty(parts: Vec<Settings>, capacity: usize) -> Toolpath {
        Toolpath {
            points: Vec::with_capacity(capacity),
            travel: Vec::with_capacity(capacity),
            flow: Vec::with_capacity(capacity),
            turn: Vec::with_capacity(capacity),
            part: Vec::with_capacity(capacity),
            height: Vec::with_capacity(capacity),
            width: Vec::with_capacity(capacity),
            parts,
            speed: Vec::with_capacity(capacity),
            events: Vec::new(),
            layer_starts: vec![0],
            samples_per_turn: 0,
            layers: 1,
            view: None,
            fold: None,
            axis: Vec::new(),
        }
    }

    /// Curves given layer by layer (`toolpath(…, layered: true)`): a curve that starts exactly
    /// where the last one ended carries straight on (its travel there is dropped), and one that
    /// starts at least half a layer above where the current layer started begins the next.
    pub fn layered(&mut self, layer: f64) {
        let keep: Vec<bool> = (0..self.points.len())
            .map(|i| !(i > 0 && self.travel[i] && self.points[i] == self.points[i - 1]))
            .collect();
        // Where each curve starts once the dropped points are gone, and how high.
        let mut starts: Vec<(usize, f64)> = Vec::new();
        let mut kept = 0usize;
        for (i, &k) in keep.iter().enumerate() {
            if self.travel[i] {
                // A dropped start: the layer starts with the move after it, which takes its place.
                starts.push((kept, self.points[i][2]));
            }
            kept += usize::from(k);
        }
        macro_rules! retain {
            ($($v:ident),*) => {$(
                let mut it = keep.iter();
                self.$v.retain(|_| *it.next().unwrap_or(&true));
            )*};
        }
        retain!(points, travel, flow, turn, part, height, width, speed);
        if !self.axis.is_empty() {
            retain!(axis);
        }
        self.layer_starts = vec![0];
        let mut base = starts.first().map_or(0.0, |s| s.1);
        for &(i, z) in starts.iter().skip(1) {
            if z > base + 0.5 * layer {
                self.layer_starts.push(i);
                base = z;
            }
        }
        self.layers = self.layer_starts.len();
    }

    /// A steady flow through the opening ramp of a vase-mode spiral: each move of the first turn
    /// that extrudes a share of a full bead goes that much faster (1 ÷ its share), so the
    /// extruder never slows down (the G-code caps it at the printer's travel speed). For pellet
    /// extruders, which can't follow a ramp quickly. The points and extrusion stay as they are;
    /// the closing turn still ramps down at the set speed.
    pub fn steady_start(&mut self) {
        for k in 0..self.points.len() {
            if self.turn.get(k).copied().unwrap_or(f64::INFINITY) > 1.0 {
                break;
            }
            let share = self.flow.get(k).copied().unwrap_or(1.0);
            if share > 0.0 && share < 1.0 && !self.travel.get(k).copied().unwrap_or(true) {
                if let Some(f) = self.speed.get_mut(k) {
                    *f = 1.0 / share;
                }
            }
        }
    }

    /// A travel move to `p`, printed by part `part`.
    pub(crate) fn push_travel(&mut self, p: P3, part: u16) {
        self.push(p, true, 0.0, 0.0, part);
    }

    /// The first `n` points only (layers starting later dropped; events keep their points).
    pub(crate) fn truncate(&mut self, n: usize) {
        self.points.truncate(n);
        self.travel.truncate(n);
        self.flow.truncate(n);
        self.turn.truncate(n);
        self.part.truncate(n);
        self.height.truncate(n);
        self.width.truncate(n);
        self.speed.truncate(n);
        if self.axis.len() > n {
            self.axis.truncate(n);
        }
        self.layer_starts.retain(|&s| s < n);
    }

    fn push(&mut self, p: P3, travel: bool, flow: f64, turn: f64, part: u16) {
        self.push_with_height(p, travel, flow, turn, part, 0.0);
    }

    /// A move with its own layer height (`height` 0: the part's).
    fn push_with_height(
        &mut self,
        p: P3,
        travel: bool,
        flow: f64,
        turn: f64,
        part: u16,
        height: f64,
    ) {
        self.points.push(p);
        self.travel.push(travel);
        self.flow.push(if travel { 0.0 } else { flow });
        self.turn.push(turn);
        self.part.push(part);
        self.height.push(if travel { 0.0 } else { height });
        self.width.push(0.0);
        self.speed.push(1.0);
        if !self.axis.is_empty() {
            self.axis.push([0.0, 0.0, 1.0]);
        }
    }

    /// The nozzle's direction at each point, when the toolpath has one for every point (`tilt`).
    pub fn axes(&self) -> Option<&[P3]> {
        (!self.axis.is_empty() && self.axis.len() == self.points.len()).then_some(&self.axis[..])
    }

    /// EasyGCode's clearance hop (`hopTravel` in its gcode.js) from the last point towards
    /// `dest`: straight up to `clear_z` (only if that's higher than where the nozzle is), over
    /// to above `dest`, and down to it (only if it's lower). Returns whether the move down is
    /// still to come: when `dest` is at the travel height, the move over already ends on it.
    fn hop(&mut self, dest: P3, clear_z: f64, part: u16) -> bool {
        let Some(prev) = self.points.last().copied() else {
            return true;
        };
        let z = clear_z.max(prev[2]).max(dest[2]);
        if z > prev[2] + 1e-6 {
            self.push([prev[0], prev[1], z], true, 0.0, 0.0, part);
        }
        self.push([dest[0], dest[1], z], true, 0.0, 0.0, part);
        dest[2] < z - 1e-6
    }

    /// EasyGCode's wipe (`travelWipe` in its gcode.js) towards `dest`: one straight move to
    /// `height` above it; the move down onto it is still to come.
    fn wipe(&mut self, dest: P3, height: f64, part: u16) {
        self.push([dest[0], dest[1], dest[2] + height], true, 0.0, 0.0, part);
    }

    /// Copies point `i` of `other`, shifted by `dz`, with its part index moved by `part_offset`.
    fn push_from(&mut self, other: &Toolpath, i: usize, dz: f64, part_offset: u16) {
        let p = other.points.get(i).copied().unwrap_or([0.0; 3]);
        self.push_with_height(
            [p[0], p[1], p[2] + dz],
            other.travel.get(i).copied().unwrap_or(true),
            other.flow.get(i).copied().unwrap_or(0.0),
            other.turn.get(i).copied().unwrap_or(0.0),
            other.part.get(i).copied().unwrap_or(0) + part_offset,
            other.height.get(i).copied().unwrap_or(0.0),
        );
        if let (Some(slot), Some(v)) = (self.speed.last_mut(), other.speed.get(i)) {
            *slot = *v;
        }
        self.copy_width(other, i);
    }

    /// Gives the last point the line width of `other`'s point `i` (travels keep none).
    fn copy_width(&mut self, other: &Toolpath, i: usize) {
        let travel = self.travel.last().copied().unwrap_or(true);
        if let (Some(slot), Some(w)) = (self.width.last_mut(), other.width.get(i))
            && !travel
        {
            *slot = *w;
        }
    }

    /// Copies `other`'s events, their points renumbered by `map` (`None`: the point wasn't
    /// copied, so its events go after the copied point before it).
    pub(crate) fn copy_events(&mut self, other: &Toolpath, map: &dyn Fn(usize) -> Option<usize>) {
        for e in &other.events {
            let after = (0..=e.after).rev().find_map(&map);
            if let Some(after) = after {
                self.events.push(Event { after, ..*e });
            }
        }
    }

    /// The same toolpath with no points (and no events or layers): parts and the rest kept,
    /// for steps that rebuild the points.
    pub(crate) fn emptied(&self) -> Toolpath {
        let mut out = Toolpath::empty(self.parts.clone(), self.points.len());
        out.layer_starts.clear();
        out.layers = self.layers;
        out.samples_per_turn = self.samples_per_turn;
        out
    }

    /// The speed factor of move `i` (1 when not set).
    pub fn speed_factor(&self, i: usize) -> f64 {
        self.speed.get(i).copied().unwrap_or(1.0)
    }

    /// How the 3D view moves what's round point `i`: folded with its sheet (`fold`), then put in
    /// its place (`place`). `None`: shown as it prints.
    pub fn shown_frame(&self, i: usize) -> Option<Xform> {
        let folded = self.fold.as_ref().and_then(|f| {
            let p = self.points.get(i)?;
            Some(f.frame([p[0], p[1]]))
        });
        match (&self.view, folded) {
            (Some(v), Some(f)) => Some(v.after(&f)),
            (Some(v), None) => Some(*v),
            (None, f) => f,
        }
    }

    /// The points where the 3D view shows them.
    pub fn shown(&self) -> std::borrow::Cow<'_, [P3]> {
        match (&self.view, &self.fold) {
            (None, None) => std::borrow::Cow::Borrowed(&self.points),
            (Some(v), None) => self.points.iter().map(|p| v.apply(*p)).collect(),
            _ => self
                .points
                .iter()
                .enumerate()
                .map(|(i, p)| self.shown_frame(i).map_or(*p, |x| x.apply(*p)))
                .collect(),
        }
    }

    /// Whether this is `print` shown once more somewhere else: the same moves, placed (`place`)
    /// in another spot of an assembly that takes the part more than once.
    pub fn is_copy_of(&self, print: &Toolpath) -> bool {
        (self.view.is_some() || self.fold.is_some())
            && self.points == print.points
            && self.travel == print.travel
    }

    /// Whether move `i` is a print aid (a brim, a skirt: `aid`).
    pub fn is_aid(&self, i: usize) -> bool {
        let part = self.part.get(i).copied().unwrap_or(0) as usize;
        self.parts.get(part).is_some_and(|s| s.aid)
    }

    /// The settings of the part that prints move `i`.
    pub fn settings(&self, i: usize) -> Settings {
        let part = self.part.get(i).copied().unwrap_or(0) as usize;
        self.parts
            .get(part)
            .or(self.parts.first())
            .copied()
            .unwrap_or(Settings {
                width: 0.4,
                layer: 0.2,
                speed: 40.0,
                flow: None,
                aid: false,
            })
    }

    /// The bead of move `i` as (width, layer height) in mm: its own where it has them, else its
    /// part's.
    pub fn bead_of(&self, i: usize) -> (f64, f64) {
        let s = self.settings(i);
        let own = |v: &Vec<f64>| v.get(i).copied().filter(|v| *v > 0.0);
        (
            own(&self.width).unwrap_or(s.width),
            own(&self.height).unwrap_or(s.layer),
        )
    }

    /// The bead cross-section (mm²) of move `i`: its own width and layer height where it has
    /// them, else its part's.
    pub fn area(&self, i: usize) -> f64 {
        let (w, h) = self.bead_of(i);
        bead_area(w, h)
    }

    /// The layer height used for lifts between layers and parts.
    fn layer_height(&self) -> f64 {
        self.parts.iter().map(|s| s.layer).fold(0.0, f64::max)
    }

    /// Rotations, moves and scaling in X/Y. Scaling in Z would change the layer height, so it
    /// is refused: scale the shape before making the toolpath instead.
    pub fn transformed(&self, x: &Xform, z_scale: f64) -> Result<Toolpath, String> {
        if (z_scale - 1.0).abs() > 1e-12 {
            return Err("can't scale a toolpath in z (that changes the layer height); scale the shape before the toolpath instead".into());
        }
        Ok(Toolpath {
            points: self.points.iter().map(|p| x.apply(*p)).collect(),
            axis: self
                .axis
                .iter()
                .map(|v| crate::geom::unit3(x.apply_vector(*v)).unwrap_or([0.0, 0.0, 1.0]))
                .collect(),
            fold: None,
            ..self.clone()
        })
    }

    /// The whole toolpath `factor` times its size: positions (about the recipe's origin, on the
    /// bed), line widths and layer heights alike, so it prints the same moves in miniature
    /// with the same number of layers. Each move keeps its volumetric flow (mm³/s), which at
    /// the smaller bead is a faster nozzle, kept at most `max_flow` (0: no limit); moves set by
    /// speed keep theirs, slowed where their flow would pass `max_flow`. Fan, dwells and
    /// temperatures are left as they are.
    pub fn scaled(&self, factor: f64, max_flow: f64) -> Result<Toolpath, String> {
        if !(factor.is_finite() && (0.01..=100.0).contains(&factor)) {
            return Err(format!(
                "the scale must be between 1:100 and 100:1, got {factor}"
            ));
        }
        if !(max_flow.is_finite() && max_flow >= 0.0) {
            return Err(format!("the max flow must be 0 or more, got {max_flow}"));
        }
        let cap = |q: f64| if max_flow > 0.0 { q.min(max_flow) } else { q };
        let mut parts = Vec::with_capacity(self.parts.len());
        for s in &self.parts {
            let (width, layer) = (s.width * factor, s.layer * factor);
            let area = bead_area(width, layer);
            let mut part = match s.flow {
                // A small bead can't carry the full-size flow: at most the fastest move a part
                // may have (the G-code writer slows it to the travel speed after that).
                Some(q) => Settings::with_flow(width, layer, cap(q).min(area * 999.0)),
                // By speed: the same mm/s, slower where its flow would be over the limit.
                None => Settings::new(width, layer, s.speed.min(cap(s.speed * area) / area)),
            }
            .map_err(|m| format!("scaled {}: {m}", crate::gcode::scale_ratio(factor)))?;
            part.aid = s.aid;
            parts.push(part);
        }
        // Per-move speed factors scale the flow with them: never past the limit either.
        let speed = if max_flow > 0.0 {
            self.speed
                .iter()
                .enumerate()
                .map(|(i, f)| {
                    let k = self.part.get(i).copied().unwrap_or(0) as usize;
                    match parts.get(k) {
                        Some(p) if *f > 1.0 => {
                            let base = p.speed_for(bead_area(p.width, p.layer))
                                * bead_area(p.width, p.layer);
                            f.min((max_flow / base.max(1e-9)).max(1.0))
                        }
                        _ => *f,
                    }
                })
                .collect()
        } else {
            self.speed.clone()
        };
        let times = |v: &Vec<f64>| v.iter().map(|x| x * factor).collect::<Vec<f64>>();
        Ok(Toolpath {
            points: self
                .points
                .iter()
                .map(|p| [p[0] * factor, p[1] * factor, p[2] * factor])
                .collect(),
            width: times(&self.width),
            height: times(&self.height),
            parts,
            speed,
            fold: None,
            ..self.clone()
        })
    }

    pub fn stats(&self) -> ToolpathStats {
        let (mut length, mut travel, mut volume, mut time) = (0.0, 0.0, 0.0, 0.0);
        let mut flow_max: f64 = 0.0;
        let mut top = f64::NEG_INFINITY;
        let mut bounds = Bounds::empty();
        // The printer's speed and extrusion overrides (M220, M221) as they stand at each move.
        let mut events: Vec<&Event> = self.events.iter().collect();
        events.sort_by_key(|e| e.after);
        let mut pending = events.into_iter().peekable();
        let (mut speed_override, mut extrusion_override) = (1.0, 1.0);
        for (i, w) in self.points.windows(2).enumerate() {
            while let Some(e) = pending.next_if(|e| e.after <= i) {
                match e.kind {
                    EventKind::SpeedOverride(pct) => speed_override = pct / 100.0,
                    EventKind::ExtrusionOverride(pct) => extrusion_override = pct / 100.0,
                    _ => {}
                }
            }
            let d = dist3(w[0], w[1]);
            if self.travel.get(i + 1).copied().unwrap_or(false) {
                travel += d;
                time += d / (TRAVEL_SPEED_MM_S * speed_override);
            } else {
                let s = self.settings(i + 1);
                let area = self.area(i + 1);
                let speed = s.speed_for(area) * self.speed_factor(i + 1) * speed_override;
                length += d;
                volume +=
                    area * d * self.flow.get(i + 1).copied().unwrap_or(1.0) * extrusion_override;
                time += d / speed;
                let share = self.flow.get(i + 1).copied().unwrap_or(1.0);
                flow_max = flow_max.max(speed * area * share.min(1.0) * extrusion_override);
                top = top.max(w[1][2]);
                bounds.add(w[0]);
                bounds.add(w[1]);
            }
        }
        time += self
            .events
            .iter()
            .map(|e| match e.kind {
                EventKind::Dwell(s) => s,
                _ => 0.0,
            })
            .sum::<f64>();
        let first = self.parts.first().copied().unwrap_or(Settings {
            width: 0.0,
            layer: 0.0,
            speed: 0.0,
            flow: None,
            aid: false,
        });
        ToolpathStats {
            layers: self.layers,
            printed_height_mm: if top.is_finite() { top } else { 0.0 },
            path_length_mm: length,
            travel_length_mm: travel,
            bead_area_mm2: first.area(),
            volume_mm3: volume,
            mass_g_pla: volume * PLA_DENSITY_G_PER_MM3,
            time_s: time,
            flow_mm3_s: flow_max,
            by_flow: first.flow.is_some(),
            max_overhang_deg: self.max_overhang_deg(),
            samples_per_turn: self.samples_per_turn,
            max_fan_pct: self
                .events
                .iter()
                .filter_map(|e| match e.kind {
                    EventKind::Fan(level) => Some(level),
                    _ => None,
                })
                .fold(0.0, f64::max),
            max_tilt_deg: self
                .axes()
                .into_iter()
                .flatten()
                .map(|v| v[2].clamp(-1.0, 1.0).acos().to_degrees())
                .fold(0.0, f64::max),
            path_points: self.points.len(),
            width_mm: first.width,
            layer_mm: first.layer,
            speed_mm_s: first.speed,
            bounds: if bounds.is_empty() {
                Bounds::of(&self.points)
            } else {
                bounds
            },
        }
    }

    /// Steepest overhang: how far a point on one layer sticks out past the layer below, turned
    /// into an angle from vertical. Sampled on up to 24 evenly spaced layer pairs of a regular
    /// spiral. Point `j` of one turn sits right above point `j` of the turn below, so only that
    /// part of the lower ring is searched.
    fn max_overhang_deg(&self) -> f64 {
        let m = self.samples_per_turn;
        if self.layers < 2 || m < 3 {
            return 0.0;
        }
        let layer = self.settings(1).layer;
        let ring = |k: usize| -> Vec<P2> {
            self.points
                .get(k * m..(k + 1) * m)
                .map_or_else(Vec::new, |s| s.iter().map(|p| [p[0], p[1]]).collect())
        };
        let pairs = (self.layers - 1).min(24);
        let mut worst: f64 = 0.0;
        for s in 0..pairs {
            let k = s * (self.layers - 1) / pairs;
            let (lower, upper) = (ring(k), ring(k + 1));
            let ccw = signed_area_2d(&lower) >= 0.0;
            for (j, q) in upper.iter().enumerate() {
                if let Some(d) = signed_distance_near(*q, &lower, j, 16, ccw)
                    && d > 0.0
                {
                    worst = worst.max(d.atan2(layer).to_degrees());
                }
            }
        }
        worst
    }
}

fn signed_area_2d(points: &[P2]) -> f64 {
    points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
        .sum::<f64>()
        / 2.0
}

/// Extrusion of move `s` (from 1) of a ramp up over a turn of `n` moves, 0 → 100 %: each move at
/// its midpoint value, as EasyGCode does. `ramp_up(n, n)` is the move that finishes the ramp.
fn ramp_up(s: usize, n: f64) -> f64 {
    (s as f64 / n + (s as f64 - 1.0) / n) / 2.0
}

/// Extrusion of move `s` (from 1) of a closing turn of `n` moves, ramping 100 → 0 %.
fn ramp_down(s: usize, n: f64) -> f64 {
    (1.0 - ramp_up(s, n)).max(0.0)
}

/// One continuous vase-mode spiral up a wall of closed sections, refusing to make more than
/// `max_points` points.
pub fn vase_spiral(
    wall: &Surface,
    settings: Settings,
    flat_top: bool,
    max_points: usize,
) -> Result<Toolpath, String> {
    let layer = settings.layer;
    if !wall.closed {
        return Err(
            "needs a wall made of closed sections (circles, polygons, closed outlines)".into(),
        );
    }
    if wall.looped {
        return Err(crate::surface::LOOPED.into());
    }
    let n = wall.sections.len();
    let m = wall.samples();
    if n < 2 || m < 3 {
        return Err("needs a wall with at least 2 sections of 3 or more points".into());
    }
    let levels: Vec<f64> = wall
        .sections
        .iter()
        .map(|s| s.iter().map(|p| p[2]).sum::<f64>() / s.len().max(1) as f64)
        .collect();
    let (z0, z_top) = (
        levels.first().copied().unwrap_or(0.0),
        levels.last().copied().unwrap_or(0.0),
    );
    if levels.iter().any(|z| !z.is_finite()) {
        return Err("the wall has points at an invalid height".into());
    }
    if levels.iter().all(|z| (z - z0).abs() < 1e-9) {
        return Err(
            "all sections sit at the same height; move them up, e.g. `|> move(z: height * t)`"
                .into(),
        );
    }
    if let Some(i) = levels.windows(2).position(|w| w[1] <= w[0]) {
        return Err(format!(
            "the sections must be stacked upward, but section {} is not above section {}",
            i + 2,
            i + 1
        ));
    }

    let height = z_top - z0;
    let layers = (height / layer).round().max(1.0) as usize;
    let total = layers as f64 * layer;
    let needed = layers.saturating_add(1).saturating_mul(m).saturating_add(1);
    too_many(
        needed,
        max_points,
        "use a larger layer height or a simpler outline",
    )?;

    // Which section parameter `v` sits at height `z` (sections may be unevenly spaced).
    let v_at = |z: f64| -> f64 {
        let i = levels
            .partition_point(|l| *l <= z)
            .saturating_sub(1)
            .min(n - 2);
        let (lo, hi) = (
            levels.get(i).copied().unwrap_or(0.0),
            levels.get(i + 1).copied().unwrap_or(1.0),
        );
        i as f64 + ((z - lo) / (hi - lo)).clamp(0.0, 1.0)
    };
    // The wall is stretched over the snapped height so the whole surface is printed.
    let section_at = |rise: f64| v_at(z0 + height * rise / total);

    let mut path = Toolpath::empty(vec![settings], needed);
    path.samples_per_turn = m;
    path.layers = layers;
    let steps = m as f64;
    // Opening turn: holds the section the second turn starts on, climbing from the bottom to
    // one layer while extrusion ramps 0 → 100 % (each segment at its midpoint value).
    let first = section_at(layer.min(total));
    for j in 0..m {
        let u = j as f64 / steps;
        let mut p = wall.point_at(first, j);
        p[2] = z0 + layer * u;
        path.push(p, j == 0, ramp_up(j, steps), u, 0);
    }
    // The spiral: z rises one layer per turn.
    for k in 1..layers {
        for j in 0..m {
            let u = j as f64 / steps;
            let rise = layer * (k as f64 + u);
            let mut p = wall.point_at(section_at(rise), j);
            p[2] = z0 + rise;
            // The move into the first point of turn 1 still finishes the ramp.
            let flow = if k == 1 && j == 0 {
                ramp_up(m, steps)
            } else {
                1.0
            };
            path.push(p, false, flow, k as f64 + u, 0);
        }
    }
    // The fan comes on after the ramp turn.
    if layers > 1 {
        path.layer_starts.push(m + 1);
    }
    // Closing turn: flat at the top while extrusion ramps back to zero, ending on the seam so
    // the rim closes cleanly. An open top stops as the spiral reaches the top instead.
    let top = (n - 1) as f64;
    let last = if flat_top { m } else { 0 };
    for j in 0..=last {
        let u = j as f64 / steps;
        let mut p = wall.point_at(top, j % m);
        p[2] = z0 + total;
        let flow = match j {
            0 if layers == 1 => ramp_up(m, steps),
            0 => 1.0,
            _ => ramp_down(j, steps),
        };
        path.push(p, false, flow, layers as f64 + u, 0);
    }
    Ok(path)
}

/// Vase mode where every turn has its own shape (EasyGCode's coat hanger): turn `k` follows
/// `turns[k]` as drawn (x and y; its z is ignored), climbing from `k · layer` to `(k + 1) · layer`
/// in step with how far along its own length it has come, so a turn that changes shape sharply
/// (a detour through the inside) prints exactly as drawn instead of blending in over the turn
/// before. Turns beyond the last curve repeat it. The spiral starts on the bed with extrusion
/// ramping up over the first turn (its long moves cut to at most a line width, so the ramp
/// climbs smoothly) and stops on the wall at `height`, part way round if that isn't a whole
/// number of layers: an open top.
pub fn vase_turns(
    turns: &[&Curve],
    layer: f64,
    height: f64,
    width: f64,
    speed: f64,
    flow: f64,
    max_points: usize,
) -> Result<Toolpath, String> {
    if turns.is_empty() {
        return Err("needs at least one turn's curve".into());
    }
    if let Some(i) = turns.iter().position(|c| !c.closed || c.points.len() < 3) {
        return Err(format!(
            "turn {} isn't a closed curve of 3 or more points; vase mode needs closed turns",
            i + 1
        ));
    }
    if !(layer.is_finite() && layer > 0.0) {
        return Err(format!("`layer` must be more than 0, got {layer}"));
    }
    if !(height.is_finite() && height >= layer) {
        return Err(format!(
            "`height` must be at least one layer ({layer} mm), got {height}"
        ));
    }
    let settings = Settings::from_inputs(width, layer, speed, flow)?;
    let total = height / layer;
    let count = (total - 1e-9).ceil().max(1.0) as usize;
    // Each turn's points with their fraction of the way round (by length), closed.
    let shapes: Vec<(Vec<(P3, f64)>, f64)> = turns
        .iter()
        .map(|c| {
            let mut pts: Vec<P3> = c.points.clone();
            pts.push(c.points[0]);
            let mut along = vec![0.0];
            for w in pts.windows(2) {
                let d = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
                along.push(along.last().copied().unwrap_or(0.0) + d);
            }
            let len = along.last().copied().unwrap_or(0.0).max(1e-12);
            let pts = pts
                .into_iter()
                .zip(along)
                .map(|(p, a)| ([p[0], p[1], 0.0], a / len))
                .collect();
            (pts, len)
        })
        .collect();
    // The ramp turn's long moves are cut to at most this.
    let step = width.max(0.5);
    let needed: usize = (0..count)
        .map(|k| shapes[k.min(shapes.len() - 1)].0.len())
        .sum::<usize>()
        .saturating_add((shapes[0].1 / step).ceil() as usize)
        .saturating_add(count)
        .saturating_add(1);
    too_many(needed, max_points, "use fewer layers or simpler curves")?;
    let mut path = Toolpath::empty(vec![settings], needed);
    path.layers = count;
    let shape = |k: usize| &shapes[k.min(shapes.len() - 1)];
    // The fan comes on after the ramp turn.
    let mut fan_at = None;
    let at = |pts: &[(P3, f64)], f: f64| -> P3 {
        let i = pts.partition_point(|q| q.1 < f).clamp(1, pts.len() - 1);
        let ((a, fa), (b, fb)) = (pts[i - 1], pts[i]);
        let t = if fb > fa {
            ((f - fa) / (fb - fa)).clamp(0.0, 1.0)
        } else {
            1.0
        };
        lerp3(a, b, t)
    };
    for k in 0..count {
        let (pts, len) = shape(k);
        let (pts, len) = (pts.as_slice(), *len);
        let end = (total - k as f64).min(1.0);
        let z = |f: f64| (layer * (k as f64 + f)).min(height);
        let mut prev = 0.0;
        let mut emit = |path: &mut Toolpath, f: f64, travel: bool| {
            let mut p = at(pts, f);
            p[2] = z(f);
            let ramp = if k == 0 {
                ((prev + f) / 2.0).clamp(0.0, 1.0)
            } else {
                1.0
            };
            path.push(p, travel, ramp, k as f64 + f, 0);
            prev = f;
        };
        if k == 0 {
            emit(&mut path, 0.0, true);
        } else if k == 1 {
            fan_at = Some(path.points.len());
        }
        let mut last = 0.0;
        for &(_, f) in pts.iter().skip(1) {
            if f >= end - 1e-9 {
                break;
            }
            if k == 0 {
                // The ramp turn: long moves in pieces of at most a line width.
                let pieces = ((f - last) * len / step).ceil().max(1.0) as usize;
                for j in 1..pieces {
                    emit(
                        &mut path,
                        last + (f - last) * j as f64 / pieces as f64,
                        false,
                    );
                }
            }
            emit(&mut path, f, false);
            last = f;
        }
        if k == 0 {
            let pieces = ((end - last) * len / step).ceil().max(1.0) as usize;
            for j in 1..pieces {
                emit(
                    &mut path,
                    last + (end - last) * j as f64 / pieces as f64,
                    false,
                );
            }
        }
        emit(&mut path, end, false);
    }
    if let Some(i) = fan_at {
        path.layer_starts.push(i);
    }
    Ok(path)
}

/// What [`spiralize`] found out about its layers, for the step's warnings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpiralInfo {
    /// Thinnest and thickest local layer height, in mm.
    pub thinnest: f64,
    pub thickest: f64,
    /// Whether layers with fewer points were resampled to match the others.
    pub resampled: bool,
}

/// One continuous spiral through a stack of closed layer curves: vase mode for any layers, flat
/// or not. The first curve is the bottom (usually on the bed); each turn blends one layer into
/// the next, and every move is extruded for its own local layer height (the vertical gap to the
/// turn below, averaged over the move), so the thin and thick sides of a tilted layer each get
/// the right amount of plastic (and, at a set flow, the right speed). Same conventions as [`vase_spiral`]: the
/// opening turn holds layer 1's shape while it climbs from the bottom curve with extrusion
/// ramping up, and a flat closing turn on the top layer ramps it back down. Flat, evenly spaced
/// layers give exactly `vase_spiral`'s toolpath. Point `j` of every layer must be the "same"
/// point (curves made from one another by tweens and moves are). Without `ramp`, the spiral
/// carries on from something printed before (EasyGCode's flat bottom rounding into a wall): the
/// opening turn blends the bottom layer into the next like every other turn, at full extrusion.
#[allow(clippy::too_many_arguments)]
pub fn spiralize(
    layers: &[&Curve],
    width: f64,
    speed: f64,
    flow: f64,
    flat_top: bool,
    ramp: bool,
    seam_ramp: f64,
    max_points: usize,
) -> Result<(Toolpath, SpiralInfo), String> {
    if layers.len() < 2 {
        return Err("needs at least 2 layer curves: the bottom one and one above it".into());
    }
    if !(seam_ramp.is_finite() && seam_ramp >= 0.0) {
        return Err(format!(
            "`seam_ramp` must be 0 (the whole turn) or more mm, got {seam_ramp}"
        ));
    }
    if let Some(i) = layers.iter().position(|c| !c.closed) {
        return Err(format!(
            "layer {} is an open curve; vase mode needs closed layers",
            i + 1
        ));
    }
    if let Some(i) = layers.iter().position(|c| c.points.len() < 3) {
        return Err(format!("layer {} has fewer than 3 points", i + 1));
    }
    let m0 = layers.iter().map(|c| c.points.len()).max().unwrap_or(0);
    let n = layers.len() - 1;
    too_many(
        (n + 1).saturating_mul(m0).saturating_add(1),
        max_points,
        "use fewer layers or simpler curves",
    )?;
    let resampled = layers.iter().any(|c| c.points.len() != m0);
    let mut rings: Vec<Vec<P3>> = layers
        .iter()
        .map(|c| {
            if c.points.len() == m0 {
                c.points.clone()
            } else {
                c.resample(m0).points
            }
        })
        .collect();
    // With a seam ramp, each turn climbs only over its first `seam_ramp` mm (along layer 1, from
    // the seam), along an S-curve, and runs level the rest of the way; the moves there are cut
    // into pieces of at most a sixteenth of it (the same cuts in every layer, so points still
    // match), so the climb is smooth.
    let mut climb: Option<Vec<f64>> = None;
    if seam_ramp > 0.0 {
        let base = rings.get(1).cloned().unwrap_or_default();
        let mut cuts: Vec<(usize, f64)> = Vec::new();
        let mut along = 0.0;
        for j in 0..m0 {
            let (a, b) = (base[j], base[(j + 1) % m0]);
            let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
            cuts.push((j, 0.0));
            if along < seam_ramp && len > 0.0 {
                let inside = (seam_ramp - along).min(len);
                let pieces = (inside / (seam_ramp / 16.0)).ceil() as usize;
                for k in 1..pieces {
                    cuts.push((j, inside * k as f64 / pieces as f64 / len));
                }
                if inside < len - 1e-9 {
                    cuts.push((j, inside / len));
                }
            }
            along += len;
        }
        rings = rings
            .iter()
            .map(|r| {
                cuts.iter()
                    .map(|&(j, f)| lerp3(r[j], r[(j + 1) % m0], f))
                    .collect()
            })
            .collect();
        // How far up each point is, from the seam: an S-curve over the ramp, then level.
        let base = rings.get(1).cloned().unwrap_or_default();
        let mut s = 0.0;
        let mut up = Vec::with_capacity(base.len());
        for (j, p) in base.iter().enumerate() {
            if j > 0 {
                let q = base[j - 1];
                s += ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt();
            }
            let t = (s / seam_ramp).clamp(0.0, 1.0);
            up.push(t * t * (3.0 - 2.0 * t));
        }
        climb = Some(up);
    }
    let m = rings.first().map_or(0, Vec::len);
    let needed = (n + 1).saturating_mul(m).saturating_add(1);
    too_many(needed, max_points, "use fewer layers or simpler curves")?;
    // How far a turn has climbed at its point j: its share of the turn, or the ramp's S-curve.
    let rise = |j: usize| match &climb {
        Some(up) => up.get(j).copied().unwrap_or(1.0),
        None => j as f64 / m as f64,
    };

    // Local layer heights: how far layer k sits above layer k − 1 at each point.
    let mut h = vec![vec![0.0; m]; n + 1];
    let (mut thinnest, mut thickest) = (f64::INFINITY, 0.0f64);
    for (k, row) in h.iter_mut().enumerate().skip(1) {
        let (Some(top), Some(below)) = (rings.get(k), rings.get(k - 1)) else {
            continue;
        };
        for (j, (slot, (t, b))) in row.iter_mut().zip(top.iter().zip(below)).enumerate() {
            let d = t[2] - b[2];
            if !(d > 1e-6 && d.is_finite()) {
                return Err(format!(
                    "layer {} isn't above layer {} everywhere (at its point {} it's {} mm higher); the layers must stack upward",
                    k + 1,
                    k,
                    j + 1,
                    easycad_lang::format_number((d * 1000.0).round() / 1000.0)
                ));
            }
            *slot = d;
            thinnest = thinnest.min(d);
            thickest = thickest.max(d);
        }
    }
    let mean = h[1..].iter().flatten().sum::<f64>() / (n * m) as f64;
    let settings = Settings::from_inputs(width, mean, speed, flow)?;
    let mut path = Toolpath::empty(vec![settings], needed);
    path.samples_per_turn = m;
    path.layers = n;
    let steps = m as f64;
    let ring = |k: usize, j: usize| {
        rings
            .get(k)
            .and_then(|r| r.get(j))
            .copied()
            .unwrap_or([0.0; 3])
    };
    let height = |k: usize, j: usize| h.get(k).and_then(|r| r.get(j)).copied().unwrap_or(0.0);

    // Every point of the spiral: (position, extrusion factor, progress, local layer height).
    let mut moves: Vec<(P3, f64, f64, f64)> = Vec::with_capacity(needed);
    // Opening turn: layer 1's shape, climbing from the bottom curve as extrusion ramps up (each
    // segment at its midpoint value).
    for j in 0..m {
        let u = j as f64 / steps;
        let (a, b) = (ring(0, j), ring(1, j));
        let c = rise(j);
        if ramp {
            let p = [b[0], b[1], a[2] + (b[2] - a[2]) * c];
            // With a seam ramp the bead grows as the nozzle climbs (full once it's up).
            let flow = if climb.is_some() {
                (rise(j.saturating_sub(1)) + c) / 2.0
            } else {
                ramp_up(j, steps)
            };
            moves.push((p, flow, u, height(1, j)));
        } else {
            moves.push((lerp3(a, b, c), 1.0, u, height(1, j)));
        }
    }
    // The spiral: each turn blends one layer into the next.
    for k in 1..n {
        for j in 0..m {
            let u = j as f64 / steps;
            let c = rise(j);
            let p = lerp3(ring(k, j), ring(k + 1, j), c);
            // The move into the first point of turn 1 still finishes the ramp.
            let flow = if ramp && k == 1 && j == 0 {
                if climb.is_some() {
                    1.0
                } else {
                    ramp_up(m, steps)
                }
            } else {
                1.0
            };
            let local = height(k, j) + (height(k + 1, j) - height(k, j)) * c;
            moves.push((p, flow, k as f64 + u, local));
        }
    }
    // Closing turn: flat on the top layer while extrusion ramps back to zero, ending on the seam
    // (or, for an open top, just the move up onto the top layer's seam).
    // With a seam ramp the last turn already runs level on the top layer after its climb, so
    // the closing stretch only covers the climb: level over the ramp, its plastic fading out as
    // the climb under it faded in (the wedge filled), and no further.
    let closing = match &climb {
        Some(up) if flat_top => up.iter().take_while(|c| **c < 1.0 - 1e-12).count(),
        _ if flat_top => m,
        _ => 0,
    };
    for j in 0..=closing.min(m) {
        let u = j as f64 / steps;
        let flow = match j {
            0 if ramp && n == 1 && climb.is_none() => ramp_up(m, steps),
            0 => 1.0,
            _ if climb.is_some() => 1.0 - (rise(j - 1) + rise(j)) / 2.0,
            _ => ramp_down(j, steps),
        };
        moves.push((ring(n, j % m), flow, n as f64 + u, height(n, j % m)));
    }
    // Each move is extruded for the gap under it. Where layers tilt, that gap changes along the
    // move, so a move takes the mean of the local heights at its two ends.
    let mut last = moves.first().map_or(0.0, |m| m.3);
    for (i, (p, flow, t, h)) in moves.into_iter().enumerate() {
        path.push_with_height(p, i == 0, flow, t, 0, (last + h) / 2.0);
        last = h;
    }
    // The fan comes on after the ramp turn.
    if n > 1 {
        path.layer_starts.push(m + 1);
    }
    Ok((
        path,
        SpiralInfo {
            thinnest,
            thickest,
            resampled,
        },
    ))
}

/// Prints curves as they are, in order: each one starts with a travel and sits one layer height
/// above where it's drawn (a curve drawn at z = 0 is printed on the bed). Closed curves return
/// to their first point. No curves make an empty toolpath, which `join` skips (so a brim with
/// no rings is no brim).
pub fn from_curves(
    curves: &[&Curve],
    settings: Settings,
    max_points: usize,
) -> Result<Toolpath, String> {
    if curves.is_empty() {
        let mut empty = Toolpath::empty(vec![settings], 0);
        empty.layer_starts.clear();
        empty.layers = 0;
        return Ok(empty);
    }
    let needed = curves
        .iter()
        .map(|c| c.points.len() + usize::from(c.closed))
        .sum::<usize>();
    too_many(needed, max_points, "use fewer or simpler curves")?;
    // A curve's own bead: within what a toolpath's settings may be.
    for curve in curves {
        for (i, &[w, h]) in curve.bead.iter().flatten().enumerate() {
            if w != 0.0 {
                check("width", w, 0.05, 20.0, " mm")
                    .map_err(|e| format!("point {}: {e}", i + 1))?;
            }
            if h != 0.0 {
                check("layer", h, 0.02, 10.0, " mm")
                    .map_err(|e| format!("point {}: {e}", i + 1))?;
            }
        }
    }
    let mut path = Toolpath::empty(vec![settings], needed);
    for curve in curves {
        let turn = |i: usize| {
            curve
                .winding
                .as_ref()
                .and_then(|w| w.turn.get(i).copied())
                .unwrap_or(0.0)
        };
        // A curve with its own bead: each move extruded for its point's width and layer.
        let bead = |path: &mut Toolpath, i: usize| {
            if let Some([w, h]) = curve.bead.as_ref().and_then(|b| b.get(i).copied())
                && let (Some(sw), Some(sh), Some(&travel)) = (
                    path.width.last_mut(),
                    path.height.last_mut(),
                    path.travel.last(),
                )
                && !travel
            {
                *sw = if w.is_finite() && w > 0.0 { w } else { 0.0 };
                *sh = if h.is_finite() && h > 0.0 { h } else { 0.0 };
            }
        };
        for (i, p) in curve.points.iter().enumerate() {
            path.push([p[0], p[1], p[2] + settings.layer], i == 0, 1.0, turn(i), 0);
            bead(&mut path, i);
        }
        if curve.closed
            && let Some(p) = curve.points.first()
        {
            path.push([p[0], p[1], p[2] + settings.layer], false, 1.0, turn(0), 0);
            bead(&mut path, 0);
        }
    }
    if let [only] = curves
        && let Some(w) = &only.winding
    {
        path.samples_per_turn = w.per_turn;
    }
    Ok(path)
}

/// The same toolpath printed `count` times (0 is none), each copy one layer higher. Between
/// copies the nozzle travels back to the start `lift` layers above the new copy (EasyGCode's
/// clearance hop): with 1, it lifts a layer clear of the copy just printed, goes over and
/// lowers (its spiral disc); with 0, it rises to the new layer and goes straight over (its
/// spoon). With `wipe` (mm) it goes instead in one straight move to that far above the new
/// copy's start and down onto it, without stopping to lift (its bend stool).
pub fn stack(
    path: &Toolpath,
    count: usize,
    lift: f64,
    wipe: f64,
    max_points: usize,
) -> Result<Toolpath, String> {
    check("lift", lift, 0.0, 100.0, " layers")?;
    check("wipe", wipe, 0.0, 1000.0, " mm")?;
    let lh = path.layer_height();
    let needed = path.points.len().saturating_add(2).saturating_mul(count);
    too_many(needed, max_points, "use fewer layers")?;
    let mut out = Toolpath::empty(path.parts.clone(), needed);
    out.layer_starts.clear();
    if path.points.is_empty() || count == 0 {
        out.layers = 0;
        if count > 0 {
            out.events = path.events.clone();
        }
        return Ok(out);
    }
    for k in 0..count {
        let dz = lh * k as f64;
        let mut first = 0;
        match path.points.first() {
            Some(start) if !out.points.is_empty() => {
                out.layer_starts.push(out.points.len());
                let dest = [start[0], start[1], start[2] + dz];
                if wipe > 0.0 {
                    out.wipe(dest, wipe, 0);
                } else if !out.hop(dest, dest[2] + lift * lh, 0) {
                    first = 1; // the move over already ends on the copy's start
                }
            }
            _ => out.layer_starts.push(0),
        }
        let base = out.points.len();
        for i in first..path.points.len() {
            out.push_from(path, i, dz, 0);
        }
        out.copy_events(path, &|i| {
            if i >= first {
                Some(base + i - first)
            } else {
                base.checked_sub(1)
            }
        });
    }
    out.layers = path.layers * count;
    if count == 1 {
        out.samples_per_turn = path.samples_per_turn;
    }
    Ok(out)
}

/// Toolpaths printed one after another, each with its own settings. Between two parts the
/// nozzle travels clear (EasyGCode's clearance hop): straight up, over, and down to the next
/// part's start, at least `clear` mm above the bed and never lower than either end; with
/// `clear` 0, one layer (the next part's) above the higher end. With `wipe` (mm) it goes
/// instead in one straight move to that far above the next part's start and down onto it. A
/// part that starts exactly where the one before ended carries on without any travel. Empty
/// parts are skipped, but their machine events happen where they would have printed.
///
/// A part that starts no higher than a one-layer start counts as that first layer, so the part
/// fan comes on where EasyGCode turns it on: after a brim *and* the first turn of the helix
/// printed inside it (not after the first of several bottom layers), and after a first layer
/// and the primer line printed after it, before the next layer up.
///
/// With `link`, each part after the first is reached by a printed move instead (with that
/// part's bead and speed), and they all count as one layer: concentric rings stepping out from
/// one to the next, as EasyGCode prints a seat.
pub fn join(
    paths: &[&Toolpath],
    clear: f64,
    wipe: f64,
    link: bool,
    max_points: usize,
) -> Result<Toolpath, String> {
    check("clear", clear, 0.0, 1000.0, " mm")?;
    check("wipe", wipe, 0.0, 1000.0, " mm")?;
    let needed = paths.iter().map(|p| p.points.len() + 2).sum::<usize>();
    too_many(needed, max_points, "use fewer or simpler toolpaths")?;
    let mut out = Toolpath::empty(Vec::new(), needed);
    out.layer_starts.clear();
    out.layers = 0;
    let mut parts_used = 0;
    for path in paths {
        let Some(start) = path.points.first().copied() else {
            let after = out.points.len().saturating_sub(1);
            out.events
                .extend(path.events.iter().map(|e| Event { after, ..*e }));
            continue;
        };
        parts_used += 1;
        // Every part index of `path`, moved up by `offset`, must still fit.
        let offset = u16::try_from(out.parts.len())
            .ok()
            .filter(|_| out.parts.len() + path.parts.len() <= usize::from(u16::MAX) + 1)
            .ok_or("too many joined toolpaths")?;
        // Points of `path` before `first` aren't copied: its opening travel, when the nozzle is
        // already there.
        let mut first = 0;
        let mut linked = false;
        if let Some(prev) = out.points.last().copied() {
            if dist3(prev, start) <= 1e-6 {
                first = 1;
                linked = link;
            } else if link {
                linked = true;
            } else if wipe > 0.0 {
                out.wipe(start, wipe, offset);
            } else {
                let clear_z = if clear > 0.0 {
                    clear
                } else {
                    prev[2].max(start[2]) + path.layer_height()
                };
                if !out.hop(start, clear_z, offset) {
                    first = 1;
                }
            }
        }
        // A part that starts no higher than the first layer printed so far (a brim, a primer
        // line, the object inside a brim) belongs to that first layer.
        let printed = |p: &Toolpath| {
            (0..p.points.len())
                .filter(|&i| !p.travel.get(i).copied().unwrap_or(true))
                .map(|i| p.points[i][2])
                .collect::<Vec<f64>>()
        };
        let first_top = printed(&out).into_iter().fold(f64::NEG_INFINITY, f64::max);
        let starts_at = printed(path).first().copied().unwrap_or(start[2]);
        let merge = linked || (out.layer_starts.len() == 1 && starts_at <= first_top + 1e-6);
        let base = out.points.len();
        for (k, s) in path.layer_starts.iter().enumerate() {
            if k == 0 && merge {
                continue;
            }
            out.layer_starts.push(base + s.saturating_sub(first));
        }
        for i in first..path.points.len() {
            out.push_from(path, i, 0.0, offset);
            if linked && i == 0 {
                // The step out to this part is printed, with this part's bead.
                if let Some(t) = out.travel.last_mut() {
                    *t = false;
                }
                if let Some(f) = out.flow.last_mut() {
                    *f = 1.0;
                }
            }
        }
        out.copy_events(path, &|i| {
            if i >= first {
                Some(base + i - first)
            } else {
                base.checked_sub(1)
            }
        });
        out.parts.extend(path.parts.iter().copied());
        // A print aid (a brim, `aid`) isn't a layer of the object.
        let layers = if !path.parts.is_empty() && path.parts.iter().all(|s| s.aid) {
            0
        } else {
            path.layers
        };
        out.layers += layers - usize::from(merge && layers > 0);
    }
    if out.layer_starts.is_empty() && !out.points.is_empty() {
        out.layer_starts.push(0);
    }
    if parts_used == 1
        && let Some(only) = paths.iter().find(|p| !p.points.is_empty())
    {
        out.samples_per_turn = only.samples_per_turn;
    }
    Ok(out)
}

/// What [`vase_revolve`] reads once per turn, at the point of the profile at the turn's middle:
/// the turn's rise, its line width, its volumetric flow (0: by speed) and the layer height its
/// bead is extruded for (0: its rise).
pub struct PerTurn<'a> {
    pub rise: &'a dyn Fn(P3) -> Result<f64, String>,
    pub width: &'a dyn Fn(P3) -> Result<f64, String>,
    pub flow: &'a dyn Fn(P3) -> Result<f64, String>,
    /// Extrude the turn for this layer height instead of its rise (0: its rise).
    pub bead_layer: &'a dyn Fn(P3) -> Result<f64, String>,
}

/// [`vase_revolve`]'s settings that hold for the whole spiral.
#[derive(Debug, Clone, Copy)]
pub struct Revolve {
    /// Print speed in mm/s (when the flow is 0).
    pub speed: f64,
    /// How far a chord may stray from the true circle, in mm.
    pub tolerance: f64,
    /// Where each turn starts, in degrees from +X.
    pub seam: f64,
    /// A flat closing turn that ramps extrusion down (false: an open top).
    pub flat_top: bool,
    /// The first turn at the set flow throughout: each move faster by 1 ÷ its share of a full
    /// bead (the G-code caps it at the printer's travel speed).
    pub steady_start: bool,
    /// Step each turn along the profile's own length instead of its height (slicing along the
    /// surface): a turn's `layer` is then its step along the wall, which rises `cos(lean)` of it
    /// and moves out `sin(lean)` of it, and the per-turn fields read z as the distance along the
    /// profile. The profile may then run flat (a flat stretch is rings side by side at one
    /// height); off, a turn rises its `layer` in height, as EasyGCode's lampshade.
    pub along_surface: bool,
    /// The first turn ramps extrusion up 0 → 100 % at the radius the second starts at (true,
    /// EasyGCode's), or follows the profile at full extrusion from its first point (false: a
    /// wall carrying on from a printed bottom, as `spiralize`'s `ramp: false`).
    pub ramp: bool,
}

/// One turn of [`vase_revolve`]: where it starts, how far it rises and its settings.
struct Turn {
    z: f64,
    dz: f64,
    width: f64,
    /// How much of a whole turn it goes round: 1, or less for an open top's last turn, which
    /// rises at the same pitch as the others and stops where it reaches the top.
    frac: f64,
}

/// A profile of revolution: radius against height, for [`vase_revolve`].
struct Profile {
    /// (radius, height), height never decreasing.
    points: Vec<[f64; 2]>,
}

impl Profile {
    /// The distance along the profile at each of its points (0 at the first).
    fn lengths(&self) -> Vec<f64> {
        let mut out = Vec::with_capacity(self.points.len());
        let mut s = 0.0;
        for (i, p) in self.points.iter().enumerate() {
            if i > 0 {
                let q = self.points[i - 1];
                s += (p[0] - q[0]).hypot(p[1] - q[1]);
            }
            out.push(s);
        }
        out
    }

    /// The point (radius, height) at distance `s` along the profile (`lengths` from
    /// [`Profile::lengths`]): linearly between its points; the ends beyond the ends.
    fn at_length(&self, lengths: &[f64], s: f64) -> [f64; 2] {
        let pts = &self.points;
        let n = pts.len();
        if s <= 0.0 {
            return pts[0];
        }
        if s >= lengths[n - 1] {
            return pts[n - 1];
        }
        let (mut lo, mut hi) = (0, n - 1);
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if lengths[mid] <= s {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let span = lengths[hi] - lengths[lo];
        let f = if span < 1e-12 {
            1.0
        } else {
            ((s - lengths[lo]) / span).clamp(0.0, 1.0)
        };
        let (a, b) = (pts[lo], pts[hi]);
        [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f]
    }

    /// The radius at height `z` (EasyGCode's `makeLampSampler`): between the last point at or
    /// below `z` and the next, linearly; the end radii beyond the ends.
    fn r(&self, z: f64) -> f64 {
        let pts = &self.points;
        let n = pts.len();
        let (first, last) = (pts[0], pts[n - 1]);
        if z <= first[1] {
            return first[0];
        }
        if z >= last[1] {
            return last[0];
        }
        let (mut lo, mut hi) = (0, n - 1);
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if pts[mid][1] <= z {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let (a, b) = (pts[lo], pts[hi]);
        let span = b[1] - a[1];
        if span < 1e-9 {
            return b[0];
        }
        let f = ((z - a[1]) / span).clamp(0.0, 1.0);
        a[0] + (b[0] - a[0]) * f
    }
}

/// How far (mm) a profile may step down and still count as level: rounding, not a shape.
const PROFILE_ROUNDING: f64 = 1e-9;

/// Vase mode around the Z axis, following a profile of revolution: EasyGCode's lampshade
/// (`generateLamp` in its gcode.js), whose arithmetic this follows. The profile's x is the
/// radius and its z the height; it's printed from its lowest point up.
///
/// - Turn by turn: the rise and line width are read at the turn's middle (estimated from the
///   rise at its start), the flow at its middle; a turn that would overshoot the top is cut
///   short, unless that leaves less than a quarter of its rise (then the closing turn finishes).
/// - Each turn goes once round, from the seam (`seam`, degrees from +X; EasyGCode: 90, the
///   back), counter-clockwise, with enough points that no chord strays more than `tolerance`
///   from the true circle (at least 24), the radius at each point read from the profile.
/// - The first turn holds the radius the second one starts at, while extrusion ramps up
///   0 → 100 %; a flat closing turn at the top ramps it back down (with `flat_top`; without
///   it, the spiral stops at full flow as it reaches the top: an open rim).
/// - Each turn is extruded for its own line width and, with `bead_layer` 0, its rise
///   (EasyGCode's width compensation), or for `bead_layer` (its layer-height compensation:
///   a shorter rise, the full bead), read like the flow at the turn's middle, so the full
///   bead can change from turn to turn (a shade printed at another layer than its thread).
pub fn vase_revolve(
    profile: &Curve,
    per_turn: &PerTurn,
    options: &Revolve,
    max_points: usize,
) -> Result<Toolpath, String> {
    let Revolve {
        speed,
        tolerance,
        seam,
        flat_top,
        steady_start,
        along_surface,
        ramp: ramp_turn,
    } = *options;
    let mut points: Vec<[f64; 2]> = profile.points.iter().map(|p| [p[0], p[2]]).collect();
    if profile.closed {
        return Err("needs an open profile (radius against height), not a closed curve".into());
    }
    if points.len() < 2 {
        return Err("needs a profile of at least 2 points".into());
    }
    if points.iter().flatten().any(|v| !v.is_finite()) {
        return Err("the profile has a point that is not a number".into());
    }
    if points.first().map(|p| p[1]) > points.last().map(|p| p[1]) {
        points.reverse();
    }
    // By height, a step down too small to be meant (rounding: 124.99999999999999 after 125) is
    // level: lifted to the height before it. A real one is an error. Along the surface the turns
    // step along the profile, so it may come back down (a wall leaning past 90°, for a robot arm
    // that holds the nozzle along it).
    for i in 1..points.len() {
        if along_surface {
            break;
        }
        let below = points[i - 1][1] - points[i][1];
        if below > PROFILE_ROUNDING {
            return Err("the profile must rise all the way (its height may never go down); a wall leaning past 90° prints only along the surface (`surface: true`), on a robot arm".into());
        }
        if below > 0.0 {
            points[i][1] = points[i - 1][1];
        }
    }
    if points.iter().any(|p| p[0] <= 0.0) {
        return Err("the profile's radius (its x) must be more than 0 everywhere".into());
    }
    check("tolerance", tolerance, 0.001, 10.0, " mm")?;
    if !seam.is_finite() {
        return Err("`seam` must be a number".into());
    }
    let profile = Profile { points };
    let lengths = profile.lengths();
    // The turns step along q: the height, or (along the surface) the distance along the profile.
    // `pos(q)` is the profile's (radius, height) there.
    let pos = |q: f64| -> [f64; 2] {
        if along_surface {
            profile.at_length(&lengths, q)
        } else {
            [profile.r(q), q]
        }
    };
    let z_start = profile.points[0][1];
    let z_end = profile.points[profile.points.len() - 1][1];
    if (along_surface && lengths[lengths.len() - 1] < 1e-6)
        || (!along_surface && z_end - z_start < 1e-6)
    {
        return Err("the profile has no height".into());
    }
    let (z0, top) = if along_surface {
        (0.0, lengths[lengths.len() - 1])
    } else {
        (z_start, z_end)
    };
    let seam = seam.to_radians();
    // Where the per-turn fields are read: the profile's point at q, its z being q itself
    // (the height, or along the surface the distance along the profile).
    let on_profile = |q: f64| {
        let r = pos(q)[0];
        [r * seam.cos(), r * seam.sin(), q]
    };
    let positive = |what: &str, v: f64, z: f64| -> Result<f64, String> {
        if v.is_finite() && v > 0.0 {
            Ok(v)
        } else {
            Err(format!(
                "`{what}` must be more than 0, but it's {v} at height {}",
                easycad_lang::format_number((z * 100.0).round() / 100.0)
            ))
        }
    };

    // The turns.
    let mut turns: Vec<Turn> = Vec::new();
    let mut zc = z0;
    while zc < top - 1e-6 {
        let first_rise = positive("layer", (per_turn.rise)(on_profile(zc))?, zc)?;
        let mid = top.min(zc + first_rise / 2.0);
        let rise = positive("layer", (per_turn.rise)(on_profile(mid))?, mid)?;
        check("layer", rise, 0.02, 10.0, " mm")?;
        let width = positive("width", (per_turn.width)(on_profile(mid))?, mid)?;
        let mut dz = rise;
        if zc + dz > top {
            dz = top - zc;
        }
        // What's left at the top, less than a turn's rise: with a flat closing turn, a whole
        // turn that rises only that much (or nothing, under a quarter of a rise: EasyGCode's
        // whole layers); with an open top, part of a turn at the same pitch as the rest, so the
        // spiral doesn't flatten out in its last turn (not the opening turn, which ramps).
        let partial = !flat_top && !turns.is_empty() && dz < rise - 1e-9;
        if dz < rise * 0.25 && !(partial && dz > 1e-6) {
            break;
        }
        let frac = if partial { dz / rise } else { 1.0 };
        turns.push(Turn {
            z: zc,
            dz,
            width,
            frac,
        });
        zc += dz;
        too_many(turns.len(), max_points / 24, "use a larger layer height")?;
    }
    let (Some(first), Some(last)) = (turns.first(), turns.last()) else {
        return Err("the profile is shorter than one layer".into());
    };
    let steps_for = |r: f64| {
        let mut dth = 2.0 * (1.0 - tolerance / r.max(1e-6)).max(-1.0).acos();
        if !dth.is_finite() || dth <= 0.0 {
            dth = 0.2;
        }
        24.max((std::f64::consts::TAU / dth).ceil() as usize)
    };
    let r_first = pos(top.min(first.z + first.dz))[0];
    let z_first = pos(top.min(first.z + first.dz))[1];
    let q_top = last.z + last.dz;
    let [r_top, z_top] = pos(q_top);
    let counts: Vec<usize> = turns
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let whole = steps_for(if i == 0 {
                r_first
            } else {
                pos(t.z)[0].max(pos(t.z + t.dz)[0])
            });
            if t.frac < 1.0 {
                ((whole as f64 * t.frac).ceil() as usize).max(2)
            } else {
                whole
            }
        })
        .collect();
    let cap = if flat_top { steps_for(r_top) } else { 0 };
    let needed = counts
        .iter()
        .sum::<usize>()
        .saturating_add(cap)
        .saturating_add(1);
    too_many(needed, max_points, "use a larger tolerance or layer height")?;

    // Each turn's settings, and the closing turn's (the last turn's bead at the top's flow).
    let settings = |width: f64, dz: f64, at: f64| -> Result<Settings, String> {
        let bead_layer = (per_turn.bead_layer)(on_profile(at))?;
        check("bead_layer", bead_layer, 0.0, 10.0, " mm")?;
        let layer = if bead_layer > 0.0 { bead_layer } else { dz };
        let flow = (per_turn.flow)(on_profile(at))?;
        if !flow.is_finite() || flow < 0.0 {
            return Err(format!("`flow` must be 0 (by speed) or more, got {flow}"));
        }
        Settings::from_inputs(width, layer, speed, flow)
    };
    let mut path = Toolpath::empty(Vec::new(), needed);
    let part_of = |path: &mut Toolpath, s: Settings| -> Result<u16, String> {
        if path.parts.last() != Some(&s) {
            path.parts.push(s);
        }
        u16::try_from(path.parts.len() - 1)
            .map_err(|_| "too many different turns; use a larger layer height".to_string())
    };
    let tau = std::f64::consts::TAU;
    let at = |r: f64, u: f64, z: f64| {
        let a = seam + tau * u;
        [r * a.cos(), r * a.sin(), z]
    };
    let start_part = part_of(
        &mut path,
        settings(first.width, first.dz, first.z + first.dz / 2.0)?,
    )?;
    // (Without the ramp turn the wall starts on the profile's first point.)
    let start = if ramp_turn {
        [r_first, z_start]
    } else {
        pos(first.z)
    };
    path.push(at(start[0], 0.0, start[1]), true, 0.0, 0.0, start_part);
    for (i, (t, &steps)) in turns.iter().zip(&counts).enumerate() {
        // A part turn's bead is a whole turn's (it rises at the same pitch).
        let part = part_of(
            &mut path,
            settings(t.width, t.dz / t.frac, t.z + t.dz / 2.0)?,
        )?;
        let n = steps as f64;
        for s in 1..=steps {
            let u = s as f64 / n;
            // Round as far as the turn goes (a part turn stops short of the seam).
            let ua = u * t.frac;
            let qp = t.z + t.dz * u;
            let (r, zp, ramp) = if i == 0 && ramp_turn {
                // The ramp turn rises at the radius the next one starts at (by height: exactly
                // as EasyGCode's arithmetic).
                let z = if along_surface {
                    z_start + (z_first - z_start) * u
                } else {
                    qp
                };
                (r_first, z, ramp_up(s, n))
            } else {
                let [r, z] = pos(qp);
                (r, z, 1.0)
            };
            path.push(at(r, ua, zp), false, ramp, i as f64 + ua, part);
        }
        if i == 0 {
            // The fan comes on after the ramp turn.
            path.layer_starts.push(path.points.len());
        }
    }
    // The closing turn (none for an open top: the last turn ends on the rim at full flow).
    let n = cap as f64;
    if cap > 0 {
        let part = part_of(&mut path, settings(last.width, last.dz, q_top)?)?;
        for s in 1..=cap {
            let u = s as f64 / n;
            path.push(
                at(r_top, u, z_top),
                false,
                ramp_down(s, n),
                turns.len() as f64 + u,
                part,
            );
        }
    }
    path.layers = turns.len();
    if steady_start {
        path.steady_start();
    }
    Ok(path)
}

/// A helix around an exact circle: vase mode that rises exactly `pitch` per turn to exactly
/// `height`, without snapping to whole turns (EasyGCode's thread connector, `generateThread` in
/// its gcode.js, whose arithmetic this follows step by step). It starts on the circle's first
/// point, on the circle's plane, and climbs one pitch over the first turn while extrusion ramps
/// 0 → 100 % (each segment at its midpoint value); the rest rises evenly, any fraction of a turn
/// included; a flat closing turn at `height` ramps extrusion back to zero for a level top. The
/// circle's point count is the number of moves per turn, and its direction the way the helix
/// turns (counter-clockwise rising: a right-hand thread).
pub fn helix(
    base: &Curve,
    pitch: f64,
    height: f64,
    settings: Settings,
    max_points: usize,
) -> Result<Toolpath, String> {
    let Some(circle) = base.circle else {
        return Err(
            "needs a circle (from `circle`, maybe moved, turned or scaled evenly), not just any curve"
                .into(),
        );
    };
    let steps = base.points.len();
    let Some(first) = base.points.first().copied() else {
        return Err("the circle has no points".into());
    };
    if !base.closed || steps < 3 {
        return Err("the circle needs at least 3 points".into());
    }
    check("pitch", pitch, 0.02, 10.0, " mm")?;
    if !(height.is_finite() && height > pitch) {
        return Err(format!(
            "`height` must be more than one pitch ({} mm), got {height}",
            easycad_lang::format_number(pitch)
        ));
    }
    let turns = height / pitch;
    let rest = turns - 1.0;
    let rest_steps = ((rest * steps as f64).ceil() as usize).max(1);
    let needed = steps
        .saturating_mul(2)
        .saturating_add(rest_steps)
        .saturating_add(1);
    too_many(
        needed,
        max_points,
        "use a larger pitch or fewer points per turn",
    )?;

    let [cx, cy] = circle.center;
    let r = circle.r;
    let seam = (first[1] - cy).atan2(first[0] - cx);
    let dir = if base.signed_area() >= 0.0 { 1.0 } else { -1.0 };
    let z0 = first[2];
    let at = |a: f64, z: f64| [cx + r * a.cos(), cy + r * a.sin(), z];
    let n = steps as f64;
    let tau = std::f64::consts::TAU;

    let mut path = Toolpath::empty(vec![settings], needed);
    path.samples_per_turn = steps;
    path.layers = (turns.round() as usize).max(1);
    path.push(at(seam, z0), true, 0.0, 0.0, 0);
    // First turn: from the circle's plane up one pitch while extrusion ramps up.
    for s in 1..=steps {
        let u = s as f64 / n;
        path.push(
            at(seam + dir * (tau * u), z0 + pitch * u),
            false,
            ramp_up(s, n),
            u,
            0,
        );
    }
    // The fan comes on after the ramp turn.
    path.layer_starts.push(steps + 1);
    // The rest at exactly one pitch per turn, any fraction of a turn included.
    for s in 1..=rest_steps {
        let t = 1.0 + (rest * s as f64) / rest_steps as f64;
        path.push(at(seam + dir * (tau * t), z0 + pitch * t), false, 1.0, t, 0);
    }
    // Closing turn: flat at the top while extrusion ramps back to zero.
    let end = seam + dir * (tau * turns);
    for s in 1..=steps {
        let u = s as f64 / n;
        path.push(
            at(end + dir * (tau * u), z0 + height),
            false,
            ramp_down(s, n),
            turns + u,
            0,
        );
    }
    Ok(path)
}

/// Pushes points sideways by `amplitude · sin(2π · (count · s + phase))`, perpendicular to the
/// path in the XY plane, where `s` is the position along the path in turns (for a toolpath) or
/// in loops (for a curve: 0 → 1 by length), and the amplitude can vary over space. `outward` is
/// +1 for counter-clockwise loops (the right-hand side is outside) and −1 for clockwise ones.
/// A wave's shape: 0 `bump`, the plain sine (in and out); more, every half-wave a bump pushing
/// only out, `sin(π v)^bump` along it, with `gap` (a share of the half-wave, 0 to 0.9, a field
/// read at each point) flat on the line round each end: U-shaped scallops, each held on the line
/// either side. Its phase is the wave's own, so a fractional count shifts the bumps every turn.
#[derive(Clone)]
pub struct WaveShape {
    pub bump: f64,
    pub gap: Field,
}

impl Default for WaveShape {
    fn default() -> Self {
        WaveShape {
            bump: 0.0,
            gap: Field::constant(0.0),
        }
    }
}

/// The push at wave position `w` (in waves): the sine, or a bump (see [`WaveShape`]).
fn wave_at(w: f64, shape: &WaveShape, p: P3) -> f64 {
    if shape.bump <= 0.0 {
        return (std::f64::consts::TAU * w).sin();
    }
    // Where along its half-wave, 0..1, the flat gap centred on the half-wave's ends.
    let u = (2.0 * w).rem_euclid(1.0);
    let g = shape.gap.at(p).clamp(0.0, 0.9);
    let v = ((u - g / 2.0) / (1.0 - g)).clamp(0.0, 1.0);
    (std::f64::consts::PI * v).sin().max(0.0).powf(shape.bump)
}

#[allow(clippy::too_many_arguments)]
fn displace(
    points: &[P3],
    s: &[f64],
    closed: bool,
    outward: f64,
    amplitude: &Field,
    count: f64,
    phase: f64,
    shape: &WaveShape,
) -> Vec<P3> {
    let n = points.len();
    (0..n)
        .map(|i| {
            let p = points.get(i).copied().unwrap_or([0.0; 3]);
            let (prev, next) = if closed {
                (points.get((i + n - 1) % n), points.get((i + 1) % n))
            } else {
                (
                    points.get(i.saturating_sub(1)),
                    points.get((i + 1).min(n - 1)),
                )
            };
            let (Some(a), Some(b)) = (prev, next) else {
                return p;
            };
            let (tx, ty) = (b[0] - a[0], b[1] - a[1]);
            let len = tx.hypot(ty);
            if len <= 1e-12 {
                return p;
            }
            let wave = wave_at(count * s.get(i).copied().unwrap_or(0.0) + phase, shape, p);
            let d = amplitude.at(p) * wave;
            [
                p[0] + outward * d * ty / len,
                p[1] - outward * d * tx / len,
                p[2],
            ]
        })
        .collect()
}

/// Waves a toolpath. Segments are split first when needed, so each wave gets at least 12
/// points; travels, ramps and parts are kept.
pub fn wave_path(
    path: &Toolpath,
    amplitude: &Field,
    count: f64,
    phase: f64,
    shape: &WaveShape,
    max_points: usize,
) -> Result<Toolpath, String> {
    check_wave(count, phase)?;
    let m = path.samples_per_turn.max(1);
    let wanted = (12.0 * count.abs()).ceil();
    // Each move the wave reaches (its amplitude not 0 at both ends) is split into as many pieces
    // as give each wave 12 points, by how far round it turns; the rest stays as it is. A path
    // with as many samples every turn splits every one alike.
    let waved: Vec<bool> = path
        .points
        .iter()
        .map(|p| amplitude.at(*p) != 0.0)
        .collect();
    let pieces: Vec<usize> = (0..path.points.len())
        .map(|i| {
            if i == 0 || path.travel.get(i).copied().unwrap_or(false) || !(waved[i - 1] || waved[i])
            {
                return 1;
            }
            // (A move that doesn't turn, as far as the path says, is split as if a whole turn.)
            let along = (path.turn.get(i).copied().unwrap_or(0.0)
                - path.turn.get(i - 1).copied().unwrap_or(0.0))
            .abs();
            let turned = if path.samples_per_turn > 0 {
                1.0 / m as f64
            } else if along > 0.0 {
                along
            } else {
                1.0
            };
            (turned * wanted - 1e-9).ceil().clamp(1.0, 1e6) as usize
        })
        .collect();
    let total = pieces.iter().fold(0usize, |a, k| a.saturating_add(*k));
    too_many(
        total,
        max_points,
        "use fewer waves or a larger layer height",
    )?;
    let mut out = Toolpath::empty(path.parts.clone(), total);
    out.layer_starts.clear();
    let mut new_index = Vec::with_capacity(path.points.len());
    let mut starts = path.layer_starts.iter().peekable();
    for (i, &split) in pieces.iter().enumerate() {
        // A layer starts with the move into its first point, split pieces included.
        if starts.peek() == Some(&&i) {
            out.layer_starts.push(out.points.len());
            starts.next();
        }
        if split > 1 {
            let (q, p) = (path.points[i - 1], path.points[i]);
            let (tq, t) = (
                path.turn.get(i - 1).copied().unwrap_or(0.0),
                path.turn.get(i).copied().unwrap_or(0.0),
            );
            for k in 1..split {
                let a = k as f64 / split as f64;
                let flow = path.flow.get(i).copied().unwrap_or(1.0);
                out.push_with_height(
                    lerp3(q, p, a),
                    false,
                    flow,
                    tq + (t - tq) * a,
                    path.part.get(i).copied().unwrap_or(0),
                    path.height.get(i).copied().unwrap_or(0.0),
                );
                if let Some(slot) = out.speed.last_mut() {
                    *slot = path.speed_factor(i);
                }
                out.copy_width(path, i);
            }
        }
        out.push_from(path, i, 0.0, 0);
        new_index.push(out.points.len() - 1);
    }
    out.copy_events(path, &|i| new_index.get(i).copied());
    // A spiral is one long open path, but each turn is a loop that tells which side is outside.
    let t0 = out.turn.first().copied().unwrap_or(0.0);
    let in_first = out
        .turn
        .iter()
        .take_while(|t| **t - t0 <= 1.0)
        .count()
        .max(m * pieces.get(1).copied().unwrap_or(1))
        .min(out.points.len());
    let first_turn = out.points.get(..in_first).unwrap_or(&[]);
    let outward = if signed_area_xy(first_turn) >= 0.0 {
        1.0
    } else {
        -1.0
    };
    out.points = displace(
        &out.points,
        &out.turn,
        false,
        outward,
        amplitude,
        count,
        phase,
        shape,
    );
    // Every turn split alike, it still has a number of samples a turn; split in places, not.
    let split = pieces.iter().skip(1).copied().max().unwrap_or(1);
    out.samples_per_turn =
        if path.samples_per_turn > 0 && pieces.iter().skip(1).all(|k| *k == split) {
            m * split
        } else {
            0
        };
    out.layers = path.layers;
    Ok(out)
}

/// Waves a ring of points (a curve or one section of a surface), resampled first if it has
/// fewer than 12 points per wave. A winding curve (a spiral) waves per turn, like a toolpath.
pub fn wave_curve(
    curve: &Curve,
    amplitude: &Field,
    count: f64,
    phase: f64,
    shape: &WaveShape,
    max_points: usize,
) -> Result<Curve, String> {
    check_wave(count, phase)?;
    if let Some(w) = &curve.winding {
        let points = displace(
            &curve.points,
            &w.turn,
            curve.closed,
            outward(curve),
            amplitude,
            count,
            phase,
            shape,
        );
        return Ok(Curve {
            points,
            circle: None,
            ..curve.clone()
        });
    }
    let wanted = ((12.0 * count.abs()).ceil() as usize).max(curve.points.len());
    if wanted > max_points {
        return Err(format!(
            "this wave needs too many points ({wanted}); use fewer waves"
        ));
    }
    let base = if wanted > curve.points.len() {
        curve.resample(wanted)
    } else {
        Curve::new(curve.points.clone(), curve.closed)
    };
    // Position along the curve, 0 → 1 by length.
    let total = base.length().max(1e-12);
    let mut walked = 0.0;
    let mut s = Vec::with_capacity(base.points.len());
    for (i, p) in base.points.iter().enumerate() {
        if i > 0 {
            walked += dist3(base.points[i - 1], *p);
        }
        s.push(walked / total);
    }
    let points = displace(
        &base.points,
        &s,
        base.closed,
        outward(&base),
        amplitude,
        count,
        phase,
        shape,
    );
    Ok(Curve::new(points, base.closed))
}

fn outward(curve: &Curve) -> f64 {
    if signed_area_xy(&curve.points) >= 0.0 {
        1.0
    } else {
        -1.0
    }
}

pub(crate) fn check_bump(bump: f64) -> Result<(), String> {
    check("bump", bump, 0.0, 20.0, "")
}

pub(crate) fn check_wave(count: f64, phase: f64) -> Result<(), String> {
    check("count", count, -2000.0, 2000.0, "")?;
    check("phase", phase, -1e6, 1e6, "")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall(top_scale: f64, twist: f64) -> Surface {
        let outline = Curve::star(7, 45.0, 45.0 * 0.82).smooth(16).unwrap();
        let sections: Vec<Curve> = (0..32)
            .map(|i| {
                let t = i as f64 / 31.0;
                outline
                    .transformed(&Xform::scale(
                        1.0 + (top_scale - 1.0) * t,
                        1.0 + (top_scale - 1.0) * t,
                        1.0,
                    ))
                    .transformed(&Xform::rotate_z(twist * t))
                    .transformed(&Xform::translate(0.0, 0.0, 160.0 * t))
            })
            .collect();
        Surface::loft(&sections.iter().collect::<Vec<_>>()).unwrap()
    }

    fn settings(width: f64, layer: f64, speed: f64) -> Settings {
        Settings::new(width, layer, speed).unwrap()
    }

    fn constant(v: f64) -> Field {
        Field::constant(v)
    }

    /// A curve with its own bead: each move extruded for its end point's width and layer
    /// (0: the part's); the travel to the start for nothing.
    #[test]
    fn a_curve_with_its_own_bead() {
        let mut c = Curve::new(
            vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [20.0, 0.0, 0.0]],
            false,
        );
        c.bead = Some(vec![[3.0, 1.0], [3.0, 1.0], [5.0, 0.0]]);
        let p = from_curves(&[&c], settings(4.0, 2.0, 20.0), MAX_PATH_POINTS).unwrap();
        assert_eq!(p.width, vec![0.0, 3.0, 5.0]);
        assert_eq!(p.height, vec![0.0, 1.0, 0.0]);
        assert_eq!(p.bead_of(1), (3.0, 1.0));
        assert_eq!(p.bead_of(2), (5.0, 2.0));
        assert!((p.area(2) / p.area(1) - bead_area(5.0, 2.0) / bead_area(3.0, 1.0)).abs() < 1e-12);
        // Found by the fuzz test: a 100 m bead (a damaged setting) hung the checks after it;
        // it's said instead, as a toolpath's own width would be.
        c.bead = Some(vec![[3.0, 1.0], [100_000.0, 1.0], [5.0, 0.0]]);
        let e = from_curves(&[&c], settings(4.0, 2.0, 20.0), MAX_PATH_POINTS).unwrap_err();
        assert!(e.contains("point 2") && e.contains("width"), "{e}");
        c.bead = Some(vec![[3.0, f64::NAN], [3.0, 1.0], [5.0, 0.0]]);
        assert!(from_curves(&[&c], settings(4.0, 2.0, 20.0), MAX_PATH_POINTS).is_err());
    }

    #[test]
    fn spiral_snaps_to_whole_layers_and_rises_monotonically() {
        let w = wall(0.8, 90.0);
        let p = vase_spiral(&w, settings(0.6, 0.3, 40.0), true, MAX_PATH_POINTS).unwrap();
        // 160 / 0.3 = 533.3 → 533 whole layers, like EasyGCode's height snapping.
        assert_eq!(p.layers, 533);
        let z: Vec<f64> = p.points.iter().map(|q| q[2]).collect();
        assert_eq!(z.first().copied(), Some(0.0));
        assert!(z.windows(2).all(|w| w[1] >= w[0]));
        assert!((z.last().copied().unwrap() - 159.9).abs() < 1e-9);
        assert_eq!(p.points.len(), (533 + 1) * 224 + 1);
        assert_eq!(p.travel.iter().filter(|t| **t).count(), 1);
        assert_eq!(p.layer_starts, vec![0, 225]);
        // The cap ends on the top section's seam with no extrusion left.
        let (end, seam) = (*p.points.last().unwrap(), w.sections[31][0]);
        assert!((end[0] - seam[0]).hypot(end[1] - seam[1]) < 1e-9);
        assert!((p.flow.last().copied().unwrap() - 1.0 / 448.0).abs() < 1e-12);
    }

    /// Along the surface: up a wall, a turn rises its whole step; out along a flat stretch, the
    /// turns are rings side by side at one height, each a step further out. Fields read z as
    /// the distance along the profile.
    /// A profile that steps down by a rounding error (124.99999999999999 after 125, where a
    /// straight start meets its fillet) is level, not an error; a real step down still is.
    #[test]
    fn vase_revolve_takes_a_rounding_step_down_as_level() {
        let run = |dip: f64| {
            let profile = Curve::new(
                vec![
                    [20.0, 0.0, 0.0],
                    [20.0, 0.0, 125.0],
                    [20.0, 0.0, 125.0 - dip],
                    [30.0, 0.0, 140.0],
                ],
                false,
            );
            let rise = |_: P3| Ok(2.5);
            let one = |_: P3| Ok(1.0);
            let none = |_: P3| Ok(0.0);
            let per_turn = PerTurn {
                rise: &rise,
                width: &one,
                flow: &none,
                bead_layer: &none,
            };
            let options = Revolve {
                speed: 40.0,
                tolerance: 1.0,
                seam: 90.0,
                flat_top: false,
                steady_start: false,
                along_surface: false,
                ramp: true,
            };
            vase_revolve(&profile, &per_turn, &options, MAX_PATH_POINTS)
        };
        assert!(run(1.4e-14).is_ok());
        assert!(run(0.01).unwrap_err().contains("must rise"));
    }

    /// Without the ramp turn the wall starts on the profile's first point and follows it at full
    /// extrusion; with it, the first turn ramps up at the radius the second starts at.
    #[test]
    fn vase_revolve_can_start_without_the_ramp_turn() {
        // From radius 10 out to 20 over the first 5 mm, then straight up to 20 mm.
        let profile = Curve::new(
            vec![[10.0, 0.0, 0.0], [20.0, 0.0, 5.0], [20.0, 0.0, 20.0]],
            false,
        );
        let rise = |_: P3| Ok(2.5);
        let one = |_: P3| Ok(1.0);
        let none = |_: P3| Ok(0.0);
        let per_turn = PerTurn {
            rise: &rise,
            width: &one,
            flow: &none,
            bead_layer: &none,
        };
        let run = |ramp: bool| {
            let options = Revolve {
                speed: 40.0,
                tolerance: 0.1,
                seam: 0.0,
                flat_top: false,
                steady_start: false,
                along_surface: false,
                ramp,
            };
            vase_revolve(&profile, &per_turn, &options, MAX_PATH_POINTS).unwrap()
        };
        let p = run(false);
        let r = |q: P3| q[0].hypot(q[1]);
        assert!((r(p.points[0]) - 10.0).abs() < 1e-9 && p.points[0][2].abs() < 1e-9);
        assert!(p.flow.iter().skip(1).all(|f| (f - 1.0).abs() < 1e-9));
        // Its first turn steps out with the profile: half way round, a quarter of the way out.
        let half = p.points.iter().position(|q| q[2] >= 1.25).unwrap();
        assert!(
            (r(p.points[half]) - 12.5).abs() < 0.2,
            "{}",
            r(p.points[half])
        );
        // With the ramp: the first turn at one radius (the second's start), extrusion from 0.
        let q = run(true);
        assert!((r(q.points[0]) - 15.0).abs() < 1e-9);
        assert!(q.flow[1] < 0.1);
    }

    #[test]
    fn vase_revolve_steps_along_the_surface() {
        // Straight up 10 mm at radius 20, then flat out to radius 40.
        let profile = Curve::new(
            vec![[20.0, 0.0, 0.0], [20.0, 0.0, 10.0], [40.0, 0.0, 10.0]],
            false,
        );
        let read_at = std::cell::RefCell::new(Vec::new());
        let rise = |p: P3| {
            read_at.borrow_mut().push(p[2]);
            Ok(1.0)
        };
        let one = |_: P3| Ok(1.0);
        let none = |_: P3| Ok(0.0);
        let per_turn = PerTurn {
            rise: &rise,
            width: &one,
            flow: &none,
            bead_layer: &none,
        };
        let options = Revolve {
            speed: 40.0,
            tolerance: 1.0,
            seam: 90.0,
            flat_top: false,
            steady_start: false,
            along_surface: true,
            ramp: true,
        };
        let path = vase_revolve(&profile, &per_turn, &options, MAX_PATH_POINTS).unwrap();
        // 30 mm of profile, one turn per mm.
        assert_eq!(path.layers, 30);
        // The fields were read along the profile (up to 30), not by height (up to 10).
        assert!(read_at.borrow().iter().any(|&q| q > 20.0));
        let turn_end = |k: usize| {
            let i = (0..path.points.len())
                .rev()
                .find(|&i| (path.turn[i] - k as f64).abs() < 1e-9)
                .unwrap();
            path.points[i]
        };
        let radius = |p: P3| p[0].hypot(p[1]);
        // Up the wall: one millimetre a turn, at radius 20.
        let p = turn_end(5);
        assert!(
            (p[2] - 5.0).abs() < 1e-9 && (radius(p) - 20.0).abs() < 1e-9,
            "{p:?}"
        );
        // On the flat: at height 10, a millimetre further out each turn.
        for k in 12..30 {
            let (a, b) = (turn_end(k), turn_end(k + 1));
            assert!((a[2] - 10.0).abs() < 1e-9 && (b[2] - 10.0).abs() < 1e-9);
            assert!(
                (radius(b) - radius(a) - 1.0).abs() < 1e-6,
                "{k}: {} {}",
                radius(a),
                radius(b)
            );
        }
        // By height, the same flat profile can't be stepped out: it ends at the top's height.
        let by_height = vase_revolve(
            &profile,
            &per_turn,
            &Revolve {
                along_surface: false,
                ..options
            },
            MAX_PATH_POINTS,
        )
        .unwrap();
        assert_eq!(by_height.layers, 10);
    }

    #[test]
    fn an_open_top_ends_the_revolved_spiral_on_the_rim_at_full_flow() {
        // A cylinder 20 mm round and 6 mm high, 2 mm a turn: 3 turns of 24 points.
        let profile = Curve::new(vec![[20.0, 0.0, 0.0], [20.0, 0.0, 6.0]], false);
        let (rise, width, flow) = (|_| Ok(2.0), |_| Ok(3.0), |_| Ok(0.0));
        let per_turn = PerTurn {
            rise: &rise,
            width: &width,
            flow: &flow,
            bead_layer: &flow,
        };
        let options = |flat_top| Revolve {
            speed: 40.0,
            tolerance: 1.0,
            seam: 90.0,
            flat_top,
            steady_start: false,
            along_surface: false,
            ramp: true,
        };
        let flat = vase_revolve(&profile, &per_turn, &options(true), MAX_PATH_POINTS).unwrap();
        let open = vase_revolve(&profile, &per_turn, &options(false), MAX_PATH_POINTS).unwrap();
        assert_eq!((flat.layers, open.layers), (3, 3));
        // The same spiral, without the closing turn's 24 points.
        assert_eq!(flat.points.len(), 1 + 4 * 24);
        assert_eq!(open.points.len(), 1 + 3 * 24);
        assert_eq!(open.points[..], flat.points[..open.points.len()]);
        assert_eq!(open.flow[..], flat.flow[..open.points.len()]);
        // It ends on the seam at the top, still at full flow.
        let end = open.points[open.points.len() - 1];
        assert!(end[0].abs() < 1e-9 && (end[1] - 20.0).abs() < 1e-9);
        assert!((end[2] - 6.0).abs() < 1e-9);
        assert_eq!(open.flow.last().copied(), Some(1.0));
        // The closing turn ramped down to nothing.
        assert!((flat.flow[flat.flow.len() - 1] - 1.0 / 48.0).abs() < 1e-12);
        // A steady start: the same points and extrusion, but each move of the ramp turn faster
        // by 1 ÷ its share of a full bead, so the volume per second holds; from turn 2 on, and
        // in the closing turn, as before.
        let steady = vase_revolve(
            &profile,
            &per_turn,
            &Revolve {
                steady_start: true,
                ..options(true)
            },
            MAX_PATH_POINTS,
        )
        .unwrap();
        assert_eq!(steady.points, flat.points);
        assert_eq!(steady.flow, flat.flow);
        for k in 1..=24 {
            assert!(
                (steady.speed[k] * steady.flow[k] - 1.0).abs() < 1e-12,
                "move {k}"
            );
        }
        assert!(
            steady.speed[1] > 40.0,
            "the first move is fastest: {}",
            steady.speed[1]
        );
        assert!(steady.speed[25..].iter().all(|f| *f == 1.0));
    }

    #[test]
    fn ramps_average_each_segment_like_easygcode() {
        let p = vase_spiral(
            &wall(1.0, 0.0),
            settings(0.6, 0.3, 40.0),
            true,
            MAX_PATH_POINTS,
        )
        .unwrap();
        let m = 224.0;
        // Segment s of the ramp turn ends at u = s/m and extrudes (u + (s−1)/m) / 2.
        assert_eq!(p.flow[1], 1.0 / (2.0 * m));
        assert_eq!(p.flow[224], (1.0 + (m - 1.0) / m) / 2.0);
        assert_eq!(p.flow[225], 1.0);
        // The ramp turn climbs from the bed to one layer.
        assert!((p.points[112][2] - 0.15).abs() < 1e-12);
        let s = p.stats();
        let full = s.path_length_mm * s.bead_area_mm2;
        assert!(s.volume_mm3 < full && s.volume_mm3 > 0.95 * full);
    }

    #[test]
    fn overhangs() {
        let o = |top: f64| {
            vase_spiral(
                &wall(top, 0.0),
                settings(0.6, 0.3, 40.0),
                true,
                MAX_PATH_POINTS,
            )
            .unwrap()
            .stats()
            .max_overhang_deg
        };
        assert!(o(1.0) < 0.5, "{}", o(1.0));
        // Radius grows 45 mm over 160 mm of height: about atan(45/160) ≈ 15.7° at the tips.
        assert!(o(2.0) > 10.0 && o(2.0) < 25.0, "{}", o(2.0));
        assert!(o(0.5) < 0.5);
    }

    #[test]
    fn bad_walls_and_settings_are_errors() {
        let w = wall(1.0, 0.0);
        assert!(Settings::new(0.6, 0.0, 40.0).is_err());
        assert!(Settings::new(0.6, f64::NAN, 40.0).is_err());
        assert!(Settings::new(0.6, 0.3, 0.0).is_err());
        let ok = settings(0.6, 0.3, 40.0);
        let flat = Surface {
            sections: vec![w.sections[0].clone(), w.sections[0].clone()],
            closed: true,
            capped: false,
            straight: false,
            looped: false,
            revolution: None,
        };
        assert!(
            vase_spiral(&flat, ok, true, MAX_PATH_POINTS)
                .unwrap_err()
                .contains("same height")
        );
        let mut upside_down = w.clone();
        upside_down.sections.reverse();
        assert!(
            vase_spiral(&upside_down, ok, true, MAX_PATH_POINTS)
                .unwrap_err()
                .contains("stacked upward")
        );
        let tall = Surface {
            sections: vec![
                w.sections[0].clone(),
                w.sections[31]
                    .iter()
                    .map(|p| [p[0], p[1], 5000.0])
                    .collect(),
            ],
            ..w
        };
        assert!(
            vase_spiral(&tall, settings(0.6, 0.02, 40.0), true, MAX_PATH_POINTS)
                .unwrap_err()
                .contains("too many points")
        );
    }

    #[test]
    fn curves_print_one_layer_up_with_travel_between() {
        let rings = [Curve::circle(10.0, 8), Curve::circle(12.0, 8)];
        let p = from_curves(
            &rings.iter().collect::<Vec<_>>(),
            settings(2.0, 0.6, 20.0),
            MAX_PATH_POINTS,
        )
        .unwrap();
        assert_eq!(p.points.len(), 18); // 8 + closing point, twice
        assert_eq!(p.travel.iter().filter(|t| **t).count(), 2);
        assert!(p.travel[9]);
        assert!(p.points.iter().all(|q| q[2] == 0.6));
        let s = p.stats();
        assert!((s.path_length_mm - (rings[0].length() + rings[1].length())).abs() < 1e-9);
        assert!((s.travel_length_mm - 2.0).abs() < 1e-9);
    }

    #[test]
    fn stacked_layers_lift_clear_and_return_to_the_start() {
        let one = from_curves(
            &[&Curve::circle(10.0, 8)],
            settings(2.0, 0.6, 20.0),
            MAX_PATH_POINTS,
        )
        .unwrap();
        let p = stack(&one, 3, 1.0, 0.0, MAX_PATH_POINTS).unwrap();
        assert_eq!(p.points.len(), 9 * 3 + 2 * 2);
        assert_eq!(p.layer_starts, vec![0, 9, 20]);
        // Lift one layer above the next layer, over to the start, then down onto it.
        let near = |a: P3, b: P3| dist3(a, b) < 1e-9;
        assert!(near(p.points[9], [10.0, 0.0, 1.8]));
        assert!(near(p.points[10], [10.0, 0.0, 1.8]));
        assert!(near(p.points[11], [10.0, 0.0, 1.2]));
        assert!(p.travel[9] && p.travel[10] && p.travel[11] && !p.travel[12]);
        assert_eq!(p.layers, 3);

        // Lift 0 (EasyGCode's spoon): up to the new layer where the last one ended, then
        // straight over to the start; no move down.
        let open = Curve::new(vec![[0.0; 3], [10.0, 0.0, 0.0], [10.0, 5.0, 0.0]], false);
        let one = from_curves(&[&open], settings(2.0, 0.6, 20.0), MAX_PATH_POINTS).unwrap();
        let p = stack(&one, 2, 0.0, 0.0, MAX_PATH_POINTS).unwrap();
        assert_eq!(p.points.len(), 3 + 2 + 2);
        assert!(near(p.points[3], [10.0, 5.0, 1.2]) && near(p.points[4], [0.0, 0.0, 1.2]));
        assert!(p.travel[3] && p.travel[4] && !p.travel[5]);
        assert!(near(p.points[5], [10.0, 0.0, 1.2]));
        assert_eq!(p.layer_starts, vec![0, 3]);
        assert!(stack(&one, 2, -1.0, 0.0, MAX_PATH_POINTS).is_err());
    }

    #[test]
    fn joins_hop_clear_or_carry_straight_on() {
        let near = |a: P3, b: P3| dist3(a, b) < 1e-9;
        let flat = |pts: Vec<P3>, layer: f64| {
            from_curves(
                &[&Curve::new(pts, false)],
                settings(1.0, layer, 20.0),
                MAX_PATH_POINTS,
            )
            .unwrap()
        };
        let a = flat(vec![[0.0; 3], [10.0, 0.0, 0.0]], 0.8);
        let b = flat(vec![[20.0, 0.0, -0.8], [30.0, 0.0, -0.8]], 1.25); // printed at z = 0.45
        // An absolute travel height: up to 1.6, over, down (EasyGCode's 2 × brim layer).
        let j = join(&[&a, &b], 1.6, 0.0, false, MAX_PATH_POINTS).unwrap();
        assert!(near(j.points[2], [10.0, 0.0, 1.6]) && near(j.points[3], [20.0, 0.0, 1.6]));
        assert!(near(j.points[4], [20.0, 0.0, 0.45]) && j.travel[4] && !j.travel[5]);
        // Automatic: one layer of the next part above the higher end.
        let j = join(&[&a, &b], 0.0, 0.0, false, MAX_PATH_POINTS).unwrap();
        assert!(near(j.points[2], [10.0, 0.0, 0.8 + 1.25]));
        // A part that starts where the last one ended carries straight on, no travel.
        let c = flat(vec![[10.0, 0.0, 0.0], [10.0, 10.0, 0.0]], 0.8);
        let j = join(&[&a, &c], 0.0, 0.0, false, MAX_PATH_POINTS).unwrap();
        assert_eq!(j.points.len(), 3);
        assert_eq!(j.travel, vec![true, false, false]);
        assert_eq!(j.part, vec![0, 0, 1]);
        // Empty parts are skipped.
        let none = from_curves(&[], settings(1.0, 0.8, 20.0), MAX_PATH_POINTS).unwrap();
        assert!(none.points.is_empty());
        let j = join(&[&none, &a, &none], 0.0, 0.0, false, MAX_PATH_POINTS).unwrap();
        assert_eq!((j.points.len(), j.parts.len()), (2, 1));
        assert!(join(&[&a], -1.0, 0.0, false, MAX_PATH_POINTS).is_err());
    }

    #[test]
    fn a_brim_and_the_helix_inside_it_are_one_first_layer() {
        // EasyGCode turns the fan on after the helix's first turn, not after the brim.
        let ring = Curve::circle(12.0, 24);
        let brim = from_curves(&[&ring], settings(2.0, 1.25, 20.0), MAX_PATH_POINTS).unwrap();
        let h = helix(
            &Curve::circle(10.0, 24),
            1.25,
            5.0,
            settings(3.0, 1.25, 20.0),
            MAX_PATH_POINTS,
        )
        .unwrap();
        assert_eq!(h.layer_starts, vec![0, 25]);
        let j = join(&[&brim, &h], 2.5, 0.0, false, MAX_PATH_POINTS).unwrap();
        // The brim (25 points), the hop (up, over), then the helix from its first point.
        assert_eq!(j.layer_starts, vec![0, 25 + 2 + 25]);
        // Several bottom layers keep their own first layer.
        let two = stack(&brim, 2, 1.0, 0.0, MAX_PATH_POINTS).unwrap();
        let j = join(&[&two, &h], 0.0, 0.0, false, MAX_PATH_POINTS).unwrap();
        assert_eq!(j.layer_starts[..2], [0, 25]);
    }

    #[test]
    fn a_primer_after_the_first_layer_belongs_to_it_and_wipes_go_straight_over() {
        let ring = Curve::circle(10.0, 12);
        let layer = |z: f64| {
            from_curves(
                &[&ring.transformed(&Xform::translate(0.0, 0.0, z))],
                settings(1.0, 0.5, 20.0),
                MAX_PATH_POINTS,
            )
            .unwrap()
        };
        let primer = from_curves(
            &[&Curve::new(
                vec![[-30.0, -30.0, 0.0], [-20.0, -30.0, 0.0]],
                false,
            )],
            settings(1.0, 0.3, 10.0),
            MAX_PATH_POINTS,
        )
        .unwrap();
        // The primer (z = 0.3) is no higher than layer 1 (z = 0.5); layer 2 (z = 1) is.
        let j = join(
            &[&layer(0.0), &primer, &layer(0.5)],
            1.0,
            0.0,
            false,
            MAX_PATH_POINTS,
        )
        .unwrap();
        // Layer 1 (13 points), the hop to the primer (up, over, down) and its line, the hop to
        // layer 2 (up, over): layer 2 starts with the move down onto it.
        assert_eq!(j.layer_starts, vec![0, 13 + 3 + 1 + 2]);
        assert_eq!(j.layers, 2);
        // A wipe: one straight move to the wipe height above the next start, then down.
        let w = join(
            &[&layer(0.0), &layer(0.5)],
            0.0,
            1.0,
            false,
            MAX_PATH_POINTS,
        )
        .unwrap();
        assert_eq!(w.points[13], [10.0, 0.0, 2.0]);
        assert_eq!(w.points[14], [10.0, 0.0, 1.0]);
        assert!(w.travel[13] && w.travel[14] && !w.travel[15]);
        let s = stack(&layer(0.0), 3, 1.0, 1.0, MAX_PATH_POINTS).unwrap();
        assert_eq!(s.points[13], [10.0, 0.0, 2.0]);
        assert_eq!(s.points[14], [10.0, 0.0, 1.0]);
        assert_eq!(s.layer_starts, vec![0, 13, 13 + 14]);
        // No copies: an empty toolpath, which `join` skips.
        assert!(
            stack(&layer(0.0), 0, 1.0, 0.0, MAX_PATH_POINTS)
                .unwrap()
                .points
                .is_empty()
        );
    }

    #[test]
    fn helices_rise_exactly_one_pitch_per_turn() {
        let c = Curve::circle(10.0, 36).transformed(&Xform::rotate_z(90.0));
        let h = helix(&c, 1.25, 20.0, settings(3.0, 1.25, 20.0), MAX_PATH_POINTS).unwrap();
        // 16 turns: the travel, the ramp turn, 15 more turns, the closing turn.
        assert_eq!(h.points.len(), 1 + 36 + 15 * 36 + 36);
        let near = |a: P3, b: P3| dist3(a, b) < 1e-9;
        assert!(near(h.points[0], [0.0, 10.0, 0.0]) && h.travel[0]);
        assert!(near(h.points[36], [0.0, 10.0, 1.25]));
        assert!(near(h.points[36 + 15 * 36], [0.0, 10.0, 20.0]));
        assert!(h.points.iter().all(|p| p[2] <= 20.0 + 1e-12));
        assert!((h.flow[1] - 1.0 / 72.0).abs() < 1e-12); // midpoint of 0 → 1/36
        assert!(h.flow.last().is_some_and(|f| *f < 0.02));
        // A fraction of a turn is spread evenly over the moves it needs.
        let f = helix(&c, 1.25, 20.5, settings(3.0, 1.25, 20.0), MAX_PATH_POINTS).unwrap();
        let rest = ((20.5 / 1.25 - 1.0) * 36.0_f64).ceil() as usize;
        assert_eq!(f.points.len(), 1 + 36 + rest + 36);
        assert!(near(f.points[36 + rest], {
            let a = std::f64::consts::FRAC_PI_2 + std::f64::consts::TAU * 20.5 / 1.25;
            [10.0 * a.cos(), 10.0 * a.sin(), 20.5]
        }));
        // Clockwise circles make left-hand helices.
        let left = helix(
            &c.flipped(),
            1.25,
            5.0,
            settings(3.0, 1.25, 20.0),
            MAX_PATH_POINTS,
        );
        assert!(
            left.is_err(),
            "a flipped circle is no longer an exact circle"
        );
        let cw = Curve {
            circle: c.circle,
            ..c.flipped()
        };
        let left = helix(&cw, 1.25, 5.0, settings(3.0, 1.25, 20.0), MAX_PATH_POINTS).unwrap();
        assert!(left.points[1][0] > 0.0, "{:?}", left.points[1]); // clockwise from +Y
        assert!(
            helix(
                &Curve::polygon(6, 10.0),
                1.0,
                5.0,
                settings(3.0, 1.0, 20.0),
                100
            )
            .is_err()
        );
        assert!(helix(&c, 1.25, 1.0, settings(3.0, 1.25, 20.0), MAX_PATH_POINTS).is_err());
        assert!(helix(&c, 0.0, 10.0, settings(3.0, 1.25, 20.0), MAX_PATH_POINTS).is_err());
    }

    #[test]
    fn joined_paths_keep_their_own_settings() {
        let a = from_curves(
            &[&Curve::circle(10.0, 8)],
            settings(2.0, 0.6, 20.0),
            MAX_PATH_POINTS,
        )
        .unwrap();
        let b = from_curves(
            &[&Curve::circle(20.0, 8)],
            settings(1.0, 0.3, 40.0),
            MAX_PATH_POINTS,
        )
        .unwrap();
        let j = join(&[&a, &b], 0.0, 0.0, false, MAX_PATH_POINTS).unwrap();
        assert_eq!(j.parts.len(), 2);
        assert_eq!(j.settings(j.points.len() - 1).width, 1.0);
        assert_eq!(j.settings(3).width, 2.0);
        // Two one-layer parts are one layer.
        assert_eq!((j.layer_starts.clone(), j.layers), (vec![0], 1));
    }

    #[test]
    fn a_wall_of_absurd_height_is_refused_not_spiralled_forever() {
        // More layers than a number holds: counting them wrapped round to "one point needed",
        // and the spiral then ran for ever (found by tests/fuzz.rs).
        let c = Curve::circle(40.0, 96);
        let top = c.transformed(&Xform::translate(0.0, 0.0, 1e300));
        let w = Surface::loft(&[&c, &top]).unwrap();
        let err = vase_spiral(&w, settings(2.0, 0.6, 20.0), true, MAX_PATH_POINTS).unwrap_err();
        assert!(err.contains("too many points"), "{err}");
    }

    #[test]
    fn joining_more_parts_than_fit_is_refused() {
        // Part indices are 16 bits: a join whose parts wouldn't fit must say so, not wrap
        // round to another part's bead.
        let mut a = from_curves(
            &[&Curve::circle(10.0, 8)],
            settings(2.0, 0.6, 20.0),
            MAX_PATH_POINTS,
        )
        .unwrap();
        a.parts = vec![settings(2.0, 0.6, 20.0); 40_000];
        if let Some(last) = a.part.last_mut() {
            *last = 39_999;
        }
        let err = join(&[&a, &a], 0.0, 0.0, false, MAX_PATH_POINTS).unwrap_err();
        assert!(err.contains("too many joined toolpaths"), "{err}");
    }

    #[test]
    fn whole_waves_stack_and_half_waves_alternate() {
        let c = Curve::circle(40.0, 96);
        let top = c.transformed(&Xform::translate(0.0, 0.0, 30.0));
        let w = Surface::loft(&[&c, &top]).unwrap();
        let p = vase_spiral(&w, settings(0.8, 0.5, 30.0), true, MAX_PATH_POINTS).unwrap();
        let r = |q: P3| q[0].hypot(q[1]);
        let flutes = wave_path(
            &p,
            &constant(1.0),
            9.0,
            0.0,
            &WaveShape::default(),
            MAX_PATH_POINTS,
        )
        .unwrap();
        assert_eq!(flutes.samples_per_turn, 192); // 96 points < 12 × 9 → each segment split in two
        let m = flutes.samples_per_turn;
        let layer = |path: &Toolpath, k: usize| -> Vec<f64> {
            path.points[k * m..(k + 1) * m]
                .iter()
                .map(|q| r(*q))
                .collect()
        };
        // Whole waves: every layer is the same, so the bumps stack into flutes.
        let (a, b) = (layer(&flutes, 10), layer(&flutes, 11));
        assert!(a.iter().zip(&b).all(|(x, y)| (x - y).abs() < 1e-6));
        let peak = a.iter().copied().fold(0.0, f64::max);
        assert!((peak - 41.0).abs() < 0.05, "{peak}");
        // Half waves: each layer is the opposite of the one below, so they weave.
        let weave = wave_path(
            &p,
            &constant(1.0),
            9.5,
            0.0,
            &WaveShape::default(),
            MAX_PATH_POINTS,
        )
        .unwrap();
        let (a, b) = (layer(&weave, 10), layer(&weave, 11));
        let spread = a
            .iter()
            .zip(&b)
            .map(|(x, y)| (x - y).abs())
            .fold(0.0, f64::max);
        assert!(spread > 1.9, "{spread}");
        // Ramps are kept: each split segment repeats the flow of the segment it came from.
        let mut expected = Vec::new();
        for (i, x) in p.flow.iter().enumerate() {
            if i > 0 {
                expected.push(*x);
            }
            expected.push(*x);
        }
        assert_eq!(weave.flow, expected);
        assert_eq!(weave.layer_starts, vec![0, 2 * 96 + 1]);
    }

    /// Only the moves the wave reaches are split: where its amplitude is 0, the path keeps its
    /// points (a pattern on part of a shade doesn't multiply the whole print's). A path without a
    /// fixed number of samples a turn is split by how far round each move turns.
    #[test]
    fn only_waved_moves_are_split() {
        let c = Curve::circle(40.0, 96);
        let top = c.transformed(&Xform::translate(0.0, 0.0, 30.0));
        let w = Surface::loft(&[&c, &top]).unwrap();
        let p = vase_spiral(&w, settings(0.8, 0.5, 30.0), true, MAX_PATH_POINTS).unwrap();
        let above = Field::map(
            |a| Ok(if a[0] > 15.0 { 1.0 } else { 0.0 }),
            vec![std::rc::Rc::new(Field::coordinate(2))],
        )
        .unwrap();
        let half = wave_path(&p, &above, 9.0, 0.0, &WaveShape::default(), MAX_PATH_POINTS).unwrap();
        let below = |t: &Toolpath| t.points.iter().filter(|q| q[2] < 14.0).count();
        assert_eq!(below(&half), below(&p));
        assert!(half.points.len() > p.points.len() + 15 * 96 / 2);
        assert_eq!(
            half.samples_per_turn, 0,
            "split in places: no fixed count a turn"
        );
        // Without a count a turn: by how far round (here, as with one, each move in two).
        let mut loose = p.clone();
        loose.samples_per_turn = 0;
        let all = wave_path(
            &loose,
            &constant(1.0),
            9.0,
            0.0,
            &WaveShape::default(),
            MAX_PATH_POINTS,
        )
        .unwrap();
        let even = wave_path(
            &p,
            &constant(1.0),
            9.0,
            0.0,
            &WaveShape::default(),
            MAX_PATH_POINTS,
        )
        .unwrap();
        assert_eq!(all.points.len(), even.points.len());
    }

    #[test]
    fn wave_size_can_vary_over_space() {
        // Enough points that the wave needs no resampling (which would cut the circle's corners).
        let c = Curve::circle(10.0, 128);
        // A field that is 1 inside a big square covering the right half (x from 0 to 200) and 0
        // outside it.
        let square = Curve::polygon(4, 100.0 * 2f64.sqrt())
            .transformed(&Xform::rotate_z(45.0))
            .transformed(&Xform::translate(100.0, 0.0, 0.0));
        let right = Field::map(
            |a| Ok(if a[0] < 0.0 { 1.0 } else { 0.0 }),
            vec![std::rc::Rc::new(Field::distance(&square))],
        );
        let w = wave_curve(&c, &right.unwrap(), 8.0, 0.25, &WaveShape::default(), 1000).unwrap();
        let r = |q: P3| q[0].hypot(q[1]);
        assert!(
            w.points
                .iter()
                .filter(|q| q[0] < -0.5)
                .all(|q| (r(*q) - 10.0).abs() < 1e-9)
        );
        assert!(
            w.points
                .iter()
                .any(|q| q[0] > 0.5 && (r(*q) - 10.0).abs() > 0.5)
        );
    }

    #[test]
    fn wave_curve_pushes_outward() {
        let c = Curve::circle(10.0, 8);
        let w = wave_curve(&c, &constant(1.0), 4.0, 0.25, &WaveShape::default(), 1000).unwrap();
        assert_eq!(w.points.len(), 48);
        // phase 0.25 puts a peak at the seam.
        assert!((w.points[0][0].hypot(w.points[0][1]) - 11.0).abs() < 1e-9);
        let cw = Curve::new(c.points.iter().rev().copied().collect(), true);
        let w = wave_curve(&cw, &constant(1.0), 4.0, 0.25, &WaveShape::default(), 1000).unwrap();
        assert!((w.points[0][0].hypot(w.points[0][1]) - 11.0).abs() < 1e-9);
    }

    #[test]
    fn a_bumped_wave_only_pushes_out_with_flat_gaps() {
        // 4 waves round a circle of 10: 8 bumps of 2 out, never in; with a gap of 0.5, half of
        // each half-wave (round its ends) stays on the circle.
        let c = Curve::circle(10.0, 400);
        let shape = WaveShape {
            bump: 1.0,
            gap: constant(0.5),
        };
        let w = wave_curve(&c, &constant(2.0), 4.0, 0.0, &shape, 10_000).unwrap();
        let r: Vec<f64> = w.points.iter().map(|p| p[0].hypot(p[1])).collect();
        assert!(r.iter().all(|r| *r >= 10.0 - 1e-9), "never in");
        let top = r.iter().copied().fold(0.0, f64::max);
        assert!((top - 12.0).abs() < 0.01, "out by the amplitude: {top}");
        let flat = r.iter().filter(|r| (**r - 10.0).abs() < 1e-9).count() as f64;
        let share = flat / r.len() as f64;
        assert!((share - 0.5).abs() < 0.03, "half on the circle: {share}");
        // Bumps of 0 are the plain sine: in as far as out.
        let sine = wave_curve(&c, &constant(2.0), 4.0, 0.0, &WaveShape::default(), 10_000).unwrap();
        let low = sine
            .points
            .iter()
            .map(|p| p[0].hypot(p[1]))
            .fold(f64::MAX, f64::min);
        assert!((low - 8.0).abs() < 0.01);
    }
}
