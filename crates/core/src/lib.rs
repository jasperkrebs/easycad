//! EasyCAD engine core: runs `.easycad` recipes.
//!
//! A recipe (parsed by `easycad-lang`) is a small dataflow program. [`eval::evaluate`] runs its
//! steps in dependency order through the node library ([`nodes`]): curves ([`curve`],
//! [`spiral`]), values that vary over space ([`field`]), lofted surfaces ([`surface`]) and
//! toolpaths with EasyGCode's conventions and bead model ([`toolpath`], [`bead`]). The result is
//! a drawing for the 3D view, print statistics, the settings window's contents and diagnostics.
//! [`files`] turns it into files to save: G-code ([`gcode`]), STL ([`stl`]) and STEP ([`step`]).
//!
//! Rules (see `CLAUDE.md`): no UI, no I/O, no panics. Bad input of any kind becomes a message.

pub mod across;
pub mod around;
pub mod assembly;
pub mod bambu;
pub mod bead;
pub mod beads;
pub mod cooling;
pub mod copies;
pub mod curve;
pub mod curve_ops;
pub mod deposit;
pub mod eval;
pub mod field;
pub mod files;
pub mod fill;
pub mod finish;
pub mod gcode;
pub mod geom;
pub mod glass;
pub mod krl;
pub mod kuka;
pub mod legs;
pub mod nodes;
pub mod pendant;
pub mod purge_snap;
pub mod region;
pub mod rings;
pub mod scatter;
pub mod sheet;
pub mod spiral;
pub mod step;
pub mod stl;
pub mod surface;
pub mod tilt;
pub mod toolpath;
pub mod toolpath_ops;
pub mod value;
pub mod wall;
pub mod weave;
pub mod zip;

pub use eval::{
    Diagnostic, Evaluation, Export, ExportKind, ParamInfo, PrintInfo, Quality, Severity, StepInfo,
    evaluate,
};

#[cfg(test)]
mod ampersand_tests;
#[cfg(test)]
mod blocks_tests;
#[cfg(test)]
mod coat_hanger_tests;
#[cfg(test)]
mod coil_tests;
#[cfg(test)]
mod eval_tests;
#[cfg(test)]
mod folding_tests;
#[cfg(test)]
mod fruit_bowl_tests;
#[cfg(test)]
mod golden_tests;
#[cfg(test)]
mod lamp_tests;
#[cfg(test)]
mod nutcracker_tests;
#[cfg(test)]
mod patterns_tests;
#[cfg(test)]
mod pedestal_table_tests;
#[cfg(test)]
mod pendant_tests;
#[cfg(test)]
mod spaghetti_bowl_tests;
#[cfg(test)]
mod stacking_pendant_tests;
#[cfg(test)]
mod templates_tests;
#[cfg(test)]
mod toolbox_tests;
#[cfg(test)]
mod vessel_tests;
