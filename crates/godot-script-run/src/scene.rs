//! The runtime scene: a node tree mirroring the addon's design
//! (`RoadContainer` nodes holding `RoadPoint` children) plus camera/grid
//! setup, built from the JSON definition.

use crate::json::NetworkDef;
use crate::{SceneError, ScriptStep};
use godot_math::Vector3;

/// Road flow direction (the addon's `flow` property).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    Forward,
    Backward,
}

impl Flow {
    pub fn as_str(&self) -> &'static str {
        match self {
            Flow::Forward => "FORWARD",
            Flow::Backward => "BACKWARD",
        }
    }
}

/// Center-line marking style.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CenterMarking {
    /// Two parallel solid yellow lines (US-style divided road).
    YellowDouble,
    /// One solid yellow line.
    YellowSingle,
    /// Dashed white center line.
    WhiteDashed,
    None,
}

impl CenterMarking {
    pub fn from_str_loose(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "yellow_double" | "double_yellow" | "yellowdouble" => CenterMarking::YellowDouble,
            "yellow_single" | "yellow" => CenterMarking::YellowSingle,
            "white_dashed" | "dashed" | "white" => CenterMarking::WhiteDashed,
            _ => CenterMarking::None,
        }
    }
    pub fn as_str(&self) -> &'static str {
        match self {
            CenterMarking::YellowDouble => "YELLOW_DOUBLE",
            CenterMarking::YellowSingle => "YELLOW_SINGLE",
            CenterMarking::WhiteDashed => "WHITE_DASHED",
            CenterMarking::None => "NONE",
        }
    }
}

/// Lane markings configuration (the addon's material/texture options).
#[derive(Debug, Clone, Copy)]
pub struct Markings {
    pub center: CenterMarking,
    pub edges: bool,
    pub dividers: bool,
    pub dash_len: f32,
    pub gap: f32,
}

impl Default for Markings {
    fn default() -> Self {
        Self {
            center: CenterMarking::YellowDouble,
            edges: true,
            dividers: true,
            dash_len: 3.0,
            gap: 3.0,
        }
    }
}

/// One control point on a road — mirrors the addon's `RoadPoint` node and
/// its inspector properties.
#[derive(Debug, Clone)]
pub struct RoadPoint {
    pub name: String,
    pub position: Vector3,
    /// Per-point override of the container `lanes_count`.
    pub lanes_count: Option<usize>,
    /// Per-point override of the container `lane_width`.
    pub lane_width: Option<f32>,
    pub flow: Flow,
    /// Texture repeat length (addon's `texture_length`).
    pub texture_length: f32,
}

impl RoadPoint {
    /// Effective lanes per direction (override, else container value).
    pub fn effective_lanes(&self, container_lanes: usize) -> usize {
        self.lanes_count.unwrap_or(container_lanes).max(1)
    }

    /// Effective lane width.
    pub fn effective_lane_width(&self, container_width: f32) -> f32 {
        self.lane_width.unwrap_or(container_width).max(0.5)
    }

    /// Half of the total road width at this point
    /// (lanes mirrored on both sides: total = 2 * lanes * lane_width).
    pub fn half_width(&self, container_lanes: usize, container_width: f32) -> f32 {
        let lanes = self.effective_lanes(container_lanes) as f32;
        lanes * self.effective_lane_width(container_width)
    }
}

/// A road polyline: the addon's `RoadContainer`.
#[derive(Debug, Clone)]
pub struct RoadContainer {
    pub name: String,
    pub lanes_count: usize,
    pub lane_width: f32,
    pub markings: Markings,
    pub cap_start: bool,
    pub cap_end: bool,
    pub closed: bool,
    pub points: Vec<RoadPoint>,
}

impl RoadContainer {
    pub fn point_count(&self) -> usize {
        self.points.len()
    }

    pub fn total_lanes(&self) -> usize {
        self.lanes_count * 2
    }

    pub fn length(&self) -> f32 {
        let pts: Vec<Vector3> = self.points.iter().map(|p| p.position).collect();
        if self.closed {
            let mut chain = pts.clone();
            if let Some(first) = chain.first().copied() {
                chain.push(first);
            }
            godot_math::curve::arc_length(&chain)
        } else {
            godot_math::curve::arc_length(&pts)
        }
    }
}

/// Camera setup (editor-style orbit parameters).
#[derive(Debug, Clone)]
pub struct CameraSetup {
    pub azimuth: f32,
    pub elevation: f32,
    pub distance: f32,
    pub fov: f32,
    pub target: Vector3,
    /// Selected node: (container index, Some(point index)) or (index, None).
    pub selected: Option<(usize, Option<usize>)>,
    /// Optional scripted override of eye/target (e.g. follow-road camera).
    pub follow_eye: Option<Vector3>,
    pub follow_target: Option<Vector3>,
}

impl Default for CameraSetup {
    fn default() -> Self {
        Self {
            azimuth: -40.0,
            elevation: 30.0,
            distance: 60.0,
            fov: 70.0,
            target: Vector3::ZERO,
            selected: None,
            follow_eye: None,
            follow_target: None,
        }
    }
}

/// Grid setup.
#[derive(Debug, Clone, Copy)]
pub struct GridSetup {
    pub extent: f32,
    pub minor: f32,
    pub major: f32,
}

impl Default for GridSetup {
    fn default() -> Self {
        Self {
            extent: 80.0,
            minor: 1.0,
            major: 10.0,
        }
    }
}

/// The whole scene: all roads + view state.
#[derive(Debug, Clone)]
pub struct RoadScene {
    pub project: String,
    pub camera: CameraSetup,
    pub grid: GridSetup,
    pub containers: Vec<RoadContainer>,
    pub script: Vec<ScriptStep>,
}

impl RoadScene {
    /// Parse from JSON text.
    pub fn from_json_str(text: &str) -> Result<Self, SceneError> {
        let def: NetworkDef = serde_json::from_str(text)
            .map_err(|e| SceneError::Parse(e.to_string()))?;
        Self::from_def(def)
    }

    pub fn from_def(def: NetworkDef) -> Result<Self, SceneError> {
        if def.roads.is_empty() {
            return Err(SceneError::Validation(
                "scene must define at least one road".to_string(),
            ));
        }
        let mut containers = Vec::with_capacity(def.roads.len());
        for rd in &def.roads {
            if rd.points.len() < 2 {
                return Err(SceneError::Validation(format!(
                    "road '{}' needs at least 2 points",
                    rd.name
                )));
            }
            let markings = Markings {
                center: CenterMarking::from_str_loose(&rd.markings.center),
                edges: rd.markings.edges,
                dividers: rd.markings.dividers,
                dash_len: rd.markings.dash_len.max(0.5),
                gap: rd.markings.gap.max(0.5),
            };
            let points = rd
                .points
                .iter()
                .enumerate()
                .map(|(i, p)| RoadPoint {
                    name: format!("P{}", i),
                    position: Vector3::from_array(*p),
                    lanes_count: None,
                    lane_width: None,
                    flow: Flow::Forward,
                    texture_length: 10.0,
                })
                .collect();
            containers.push(RoadContainer {
                name: rd.name.clone(),
                lanes_count: rd.lanes_count.max(1),
                lane_width: rd.lane_width.max(0.5),
                markings,
                cap_start: rd.cap_start,
                cap_end: rd.cap_end,
                closed: rd.closed,
                points,
            });
        }
        let selected = def
            .camera
            .selected
            .as_deref()
            .and_then(|s| resolve_selected(&containers, s));
        let camera = CameraSetup {
            azimuth: def.camera.azimuth,
            elevation: def.camera.elevation,
            distance: def.camera.distance.max(1.0),
            fov: def.camera.fov.clamp(20.0, 120.0),
            target: Vector3::from_array(def.camera.target),
            selected,
            follow_eye: None,
            follow_target: None,
        };
        let script = def
            .script
            .iter()
            .map(ScriptStep::from_def)
            .collect();
        Ok(Self {
            project: def.project,
            camera,
            grid: GridSetup {
                extent: def.grid.extent.max(10.0),
                minor: def.grid.minor.max(0.25),
                major: def.grid.major.max(1.0),
            },
            containers,
            script,
        })
    }

    /// Total number of RoadPoints in the network.
    pub fn total_points(&self) -> usize {
        self.containers.iter().map(|c| c.points.len()).sum()
    }

    /// Find a container by name.
    pub fn container_index(&self, name: &str) -> Option<usize> {
        self.containers.iter().position(|c| c.name == name)
    }
}

/// Parse "MainStreet" or "MainStreet.4" into (container idx, point idx).
fn resolve_selected(containers: &[RoadContainer], s: &str) -> Option<(usize, Option<usize>)> {
    let (name, idx) = match s.rfind('.') {
        Some(pos) => (&s[..pos], s[pos + 1..].parse::<usize>().ok()),
        None => (s, None),
    };
    let ci = containers.iter().position(|c| c.name == name)?;
    match idx {
        Some(pi) => {
            if pi < containers[ci].points.len() {
                Some((ci, Some(pi)))
            } else {
                Some((ci, None))
            }
        }
        None => Some((ci, None)),
    }
}
