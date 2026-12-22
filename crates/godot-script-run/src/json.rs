//! Serde definitions for the JSON scene format.
//!
//! ```json
//! {
//!   "project": "Road Network Demo",
//!   "camera": { "azimuth": -40, "elevation": 30, "distance": 60,
//!               "fov": 70, "target": [0,0,0], "selected": "MainStreet.4" },
//!   "grid": { "extent": 80, "minor": 1, "major": 10 },
//!   "roads": [
//!     {
//!       "name": "MainStreet",
//!       "lanes_count": 2,          // lanes per direction (2 => "2x2 road")
//!       "lane_width": 3.5,
//!       "markings": { "center": "yellow_double", "edges": true,
//!                     "dividers": true, "dash_len": 3.0, "gap": 3.0 },
//!       "cap_start": false, "cap_end": true, "closed": false,
//!       "points": [ [-32,0,-14], [-24,0,-10] ]
//!     }
//!   ],
//!   "script": [ { "action": "follow_road", "road": "MainStreet", "speed": 5.0 } ]
//! }
//! ```

use serde::Deserialize;

fn default_azimuth() -> f32 { -40.0 }
fn default_elevation() -> f32 { 30.0 }
fn default_camera_distance() -> f32 { 60.0 }
fn default_fov() -> f32 { 70.0 }
fn default_grid_extent() -> f32 { 80.0 }
fn default_grid_minor() -> f32 { 1.0 }
fn default_grid_major() -> f32 { 10.0 }
fn default_dash() -> f32 { 3.0 }
fn default_true() -> bool { true }
fn default_false() -> bool { false }
fn default_lanes() -> usize { 2 }
fn default_lane_width() -> f32 { 3.5 }

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NetworkDef {
    #[serde(default = "default_project")]
    pub project: String,
    #[serde(default)]
    pub camera: CameraDef,
    #[serde(default)]
    pub grid: GridDef,
    pub roads: Vec<RoadDef>,
    #[serde(default)]
    pub script: Vec<ScriptStepDef>,
}

fn default_project() -> String {
    "Road Network".to_string()
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CameraDef {
    #[serde(default = "default_azimuth")]
    pub azimuth: f32,
    #[serde(default = "default_elevation")]
    pub elevation: f32,
    #[serde(default = "default_camera_distance")]
    pub distance: f32,
    #[serde(default = "default_fov")]
    pub fov: f32,
    #[serde(default = "default_target")]
    pub target: [f32; 3],
    /// Selected node as "RoadName.PointIndex" or "RoadName" (container).
    #[serde(default)]
    pub selected: Option<String>,
}

fn default_target() -> [f32; 3] {
    [0.0, 0.0, 0.0]
}

impl Default for CameraDef {
    fn default() -> Self {
        Self {
            azimuth: -40.0,
            elevation: 30.0,
            distance: 60.0,
            fov: 70.0,
            target: [0.0, 0.0, 0.0],
            selected: None,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GridDef {
    #[serde(default = "default_grid_extent")]
    pub extent: f32,
    #[serde(default = "default_grid_minor")]
    pub minor: f32,
    #[serde(default = "default_grid_major")]
    pub major: f32,
}

impl Default for GridDef {
    fn default() -> Self {
        Self {
            extent: 80.0,
            minor: 1.0,
            major: 10.0,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarkingsDef {
    /// "yellow_double" | "yellow_single" | "white_dashed" | "none"
    #[serde(default = "default_center")]
    pub center: String,
    #[serde(default = "default_true")]
    pub edges: bool,
    #[serde(default = "default_true")]
    pub dividers: bool,
    #[serde(default = "default_dash")]
    pub dash_len: f32,
    #[serde(default = "default_dash")]
    pub gap: f32,
}

fn default_center() -> String {
    "yellow_double".to_string()
}

impl Default for MarkingsDef {
    fn default() -> Self {
        Self {
            center: "yellow_double".to_string(),
            edges: true,
            dividers: true,
            dash_len: 3.0,
            gap: 3.0,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoadDef {
    pub name: String,
    /// Lanes **per direction** (mirrored on the other side), like the addon.
    #[serde(default = "default_lanes")]
    pub lanes_count: usize,
    #[serde(default = "default_lane_width")]
    pub lane_width: f32,
    #[serde(default)]
    pub markings: MarkingsDef,
    #[serde(default = "default_false")]
    pub cap_start: bool,
    #[serde(default = "default_false")]
    pub cap_end: bool,
    #[serde(default = "default_false")]
    pub closed: bool,
    /// Control points [[x, y, z], ...]. Y is height above the grid (usually 0).
    pub points: Vec<[f32; 3]>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScriptStepDef {
    /// "follow_road" | "set_camera" | "set_lanes"
    pub action: String,
    #[serde(default)]
    pub road: Option<String>,
    #[serde(default)]
    pub speed: Option<f32>,
    #[serde(default)]
    pub lanes: Option<usize>,
    #[serde(default)]
    pub azimuth: Option<f32>,
    #[serde(default)]
    pub elevation: Option<f32>,
    #[serde(default)]
    pub distance: Option<f32>,
}
