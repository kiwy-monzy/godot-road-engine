//! `godot-script-run` — the "runtime" layer of the engine, modeled after the
//! node structure of the godot-road-generator addon:
//!
//! * `RoadContainer` (a road polyline, the addon's `RoadContainer` node)
//! * `RoadPoint` (a control point with the addon's inspector properties:
//!   `lanes_count`, `lane_width`, `flow`, `texture_length`, ...)
//!
//! The crate does three jobs:
//! 1. **Load** a JSON scene definition into a node tree (like a .tscn).
//! 2. **Generate** the road surface / markings / junction meshes
//!    (the procedural logic the addon implements in GDScript).
//! 3. **Run scripts**: load-time steps and per-frame behaviours such as a
//!    camera that drives along a road.

pub mod demo;
pub mod json;
pub mod road;
pub mod scene;
pub mod script;

pub use json::{CameraDef, GridDef, MarkingsDef, NetworkDef, RoadDef, ScriptStepDef};
pub use road::{build_network, build_road_geometry, NetworkGeometry, PointGizmo, RoadGeometry};
pub use scene::{CameraSetup, CenterMarking, Flow, GridSetup, Markings, RoadContainer, RoadPoint, RoadScene};
pub use script::{ScriptEngine, ScriptStep};

use std::fmt;

/// Errors produced while loading a JSON scene.
#[derive(Debug)]
pub enum SceneError {
    Parse(String),
    Validation(String),
}

impl fmt::Display for SceneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SceneError::Parse(m) => write!(f, "JSON parse error: {m}"),
            SceneError::Validation(m) => write!(f, "scene validation error: {m}"),
        }
    }
}

impl std::str::FromStr for SceneError {
    type Err = std::convert::Infallible;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(SceneError::Parse(s.to_string()))
    }
}
