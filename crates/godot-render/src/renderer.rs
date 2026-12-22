//! The Godot-editor-style viewport renderer: calibrated against the
//! godot-road-generator demo screenshots (dark no-environment viewport,
//! faded 1 m / 10 m grid, red X / green Y / blue Z axis lines, solid
//! shaded road meshes, pink RoadPoint markers, RGB nav gizmo).

use crate::nav_gizmo;
use crate::painter::{arrow, Painter, Pos2};
use godot_math::{
    smoothstep, Camera, Color, ProjectedPoint, Vector2, Vector3,
};
use godot_script_run::scene::{GridSetup, RoadScene};
use godot_script_run::{NetworkGeometry, RoadGeometry};

/// Visual parameters of the viewport (Godot editor calibration).
#[derive(Debug, Clone)]
pub struct ViewportStyle {
    /// Viewport clear color (Godot 4 dark editor, no WorldEnvironment).
    pub bg: Color,
    /// Grid minor line alpha (1 m lines).
    pub grid_minor_alpha: f32,
    /// Grid major line alpha (10 m lines).
    pub grid_major_alpha: f32,
    /// Distance from the camera where the grid starts fading (m).
    pub grid_fade_start: f32,
    /// Distance from the camera where the grid is fully gone (m).
    pub grid_fade_end: f32,
    /// Axis line alpha (the X/Z lines through the origin).
    pub axis_alpha: f32,
    /// Godot axis colors.
    pub axis_x: Color,
    pub axis_y: Color,
    pub axis_z: Color,
    /// Direction the scene light travels (normalized).
    pub light_dir: Vector3,
    /// Ambient + sun intensities (flat Lambert on +Y normals).
    pub ambient: f32,
    pub sun: f32,
    /// RoadPoint marker color (the addon's pink/salmon points).
    pub point_color: Color,
    /// Selected RoadPoint highlight.
    pub selected_color: Color,
}

impl Default for ViewportStyle {
    fn default() -> Self {
        Self {
            // #262B30 — dark slate, matching the editor demos
            bg: Color::rgb(0.149, 0.169, 0.192),
            grid_minor_alpha: 0.085,
            grid_major_alpha: 0.18,
            grid_fade_start: 45.0,
            grid_fade_end: 95.0,
            axis_alpha: 0.62,
            axis_x: Color::rgb(0.753, 0.224, 0.224), // #C03939-ish
            axis_y: Color::rgb(0.588, 0.765, 0.180), // #96C32E-ish
            axis_z: Color::rgb(0.240, 0.384, 0.720), // #3D62B8-ish
            light_dir: Vector3::new(-0.35, -0.82, -0.45).normalized(),
            ambient: 0.62,
            sun: 0.45,
            point_color: Color::rgb(0.910, 0.608, 0.694), // #E89BB1
            selected_color: Color::rgb(1.0, 1.0, 1.0),
        }
    }
}

/// Editor camera state (orbit parameters like the Godot editor).
#[derive(Debug, Clone)]
pub struct CameraState {
    pub azimuth: f32,
    pub elevation: f32,
    pub distance: f32,
    pub fov: f32,
    pub target: Vector3,
    pub follow_eye: Option<Vector3>,
    pub follow_target: Option<Vector3>,
}

impl From<&godot_script_run::scene::CameraSetup> for CameraState {
    fn from(c: &godot_script_run::scene::CameraSetup) -> Self {
        Self {
            azimuth: c.azimuth,
            elevation: c.elevation,
            distance: c.distance,
            fov: c.fov,
            target: c.target,
            follow_eye: c.follow_eye,
            follow_target: c.follow_target,
        }
    }
}

impl CameraState {
    /// Build the actual camera for a viewport of the given aspect.
    pub fn to_camera(&self, aspect: f32) -> Camera {
        match (self.follow_eye, self.follow_target) {
            (Some(eye), Some(target)) => Camera {
                eye,
                target,
                fov_y: self.fov.to_radians(),
                aspect,
                near: 0.05,
                far: 4000.0,
            },
            _ => Camera::orbit(
                self.target,
                self.azimuth,
                self.elevation,
                self.distance,
                self.fov,
                aspect,
            ),
        }
    }

    /// Orbit from mouse deltas (pixels).
    pub fn orbit_delta(&mut self, dx: f32, dy: f32) {
        self.azimuth += dx * 0.25;
        self.elevation = (self.elevation + dy * 0.2).clamp(2.0, 89.0);
    }

    /// Zoom by a multiplicative factor.
    pub fn zoom(&mut self, factor: f32) {
        self.distance = (self.distance * factor).clamp(3.0, 400.0);
    }

    /// Pan the target along camera right/up (pixel deltas scaled by distance).
    pub fn pan(&mut self, dx: f32, dy: f32, aspect: f32) {
        let cam = Camera::orbit(
            self.target,
            self.azimuth,
            self.elevation,
            self.distance,
            self.fov,
            aspect,
        );
        let b = cam.basis();
        let s = self.distance * 0.0016;
        self.target = self.target - b.x * (dx * s) + b.y * (dy * s);
        // keep the target near the ground plane like the editor
        self.target.y = self.target.y.clamp(-2.0, 25.0);
    }
}

/// Toggleable viewport layers.
#[derive(Debug, Clone, Copy)]
pub struct RenderFlags {
    pub grid: bool,
    pub axes: bool,
    pub nav_gizmo: bool,
    pub road_points: bool,
    pub markings: bool,
    pub outline: bool,
    pub wireframe: bool,
}

impl Default for RenderFlags {
    fn default() -> Self {
        Self {
            grid: true,
            axes: true,
            nav_gizmo: true,
            road_points: true,
            markings: true,
            outline: true,
            wireframe: false,
        }
    }
}

/// Screen position of a drawn RoadPoint marker (for mouse picking).
#[derive(Debug, Clone, Copy)]
pub struct GizmoPick {
    pub x: f32,
    pub y: f32,
    pub depth: f32,
    pub road: usize,
    pub point: usize,
}

/// Result of a viewport render: pickable marker positions.
#[derive(Debug, Clone, Default)]
pub struct RenderInfo {
    pub picks: Vec<GizmoPick>,
}

// ---------------------------------------------------------------------------
// projection helpers
// ---------------------------------------------------------------------------

struct Projector<'a> {
    cam: &'a Camera,
    w: f32,
    h: f32,
}

impl<'a> Projector<'a> {
    fn new(cam: &'a Camera, w: f32, h: f32) -> Self {
        Self { cam, w, h }
    }

    fn to_screen(&self, pp: &ProjectedPoint) -> Pos2 {
        Pos2::new(
            (pp.ndc_x * 0.5 + 0.5) * self.w,
            (0.5 - pp.ndc_y * 0.5) * self.h,
        )
    }

    /// Project a point; `None` if behind the near plane.
    fn project(&self, p: Vector3) -> Option<(Pos2, f32)> {
        self.cam.project(p).map(|pp| {
            let s = self.to_screen(&pp);
            (s, pp.depth)
        })
    }

    /// Camera-space coordinates (x, y, forward-distance).
    fn cam_space(&self, p: Vector3) -> Vector3 {
        let b = self.cam.basis();
        let rel = p - self.cam.eye;
        Vector3::new(rel.dot(b.x), rel.dot(b.y), -rel.dot(b.z))
    }

    /// Project a 3D segment, clipping it against the near plane.
    fn segment(&self, a: Vector3, b: Vector3) -> Option<(Pos2, Pos2)> {
        let near = self.cam.near + 0.01;
        let ca = self.cam_space(a);
        let cb = self.cam_space(b);
        let (a, b) = if ca.z < near && cb.z >= near {
            let t = (near - ca.z) / (cb.z - ca.z);
            (a.lerp(b, t), b)
        } else if cb.z < near && ca.z >= near {
            let t = (near - cb.z) / (ca.z - cb.z);
            (a, a.lerp(b, t))
        } else if ca.z < near && cb.z < near {
            return None;
        } else {
            (a, b)
        };
        let pa = self.cam.project(a)?;
        let pb = self.cam.project(b)?;
        Some((self.to_screen(&pa), self.to_screen(&pb)))
    }
}

// ---------------------------------------------------------------------------
// main entry
// ---------------------------------------------------------------------------

/// Render the whole viewport: background, grid, axes, roads, markers and
/// the navigation gizmo. Returns marker screen positions for picking.
pub fn render_viewport(
    p: &mut dyn Painter,
    cam: &Camera,
    scene: &RoadScene,
    net: &NetworkGeometry,
    style: &ViewportStyle,
    flags: &RenderFlags,
    selected: Option<(usize, Option<usize>)>,
) -> RenderInfo {
    let (w, h) = p.size();
    // background
    p.fill_rect(0.0, 0.0, w, h, style.bg);

    let proj = Projector::new(cam, w, h);

    // 1) grid + axes
    if flags.grid || flags.axes {
        draw_grid(p, &proj, &scene.grid, style, flags);
    }

    // 2) roads, far-to-far ordering by average depth
    let mut order: Vec<(f32, usize)> = net
        .roads
        .iter()
        .enumerate()
        .map(|(i, road)| {
            let mid = *road.center_line.get(road.center_line.len() / 2).unwrap_or(&Vector3::ZERO);
            let depth = cam.project(mid).map(|pp| pp.depth).unwrap_or(f32::MAX);
            (depth, i)
        })
        .collect();
    order.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

    for (_, ri) in order {
        draw_road(p, &proj, &net.roads[ri], style, flags);
    }

    // 3) RoadPoint markers
    let mut info = RenderInfo::default();
    if flags.road_points {
        for (ri, road) in net.roads.iter().enumerate() {
            let is_selected_road = selected.map(|s| s.0 == ri).unwrap_or(false);
            for g in &road.gizmo_points {
                if !is_selected_road && flags.road_points {
                    draw_point_marker(p, &proj, g.position, g.tangent, style, false);
                }
            }
        }
        // selected marker + translate gizmo drawn on top
        if let Some((ri, Some(pi))) = selected {
            if let Some(road) = net.roads.get(ri) {
                if let Some(g) = road.gizmo_points.get(pi) {
                    draw_point_marker(p, &proj, g.position, g.tangent, style, false);
                    draw_selection_gizmo(p, &proj, g.position, style);
                }
            }
        } else if let Some((ri, None)) = selected {
            // whole-road selection: markers highlighted
            if let Some(road) = net.roads.get(ri) {
                for g in &road.gizmo_points {
                    draw_point_marker(p, &proj, g.position, g.tangent, style, false);
                }
            }
        }
    }

    // collect picks for every point regardless of selection
    for (ri, road) in net.roads.iter().enumerate() {
        for g in &road.gizmo_points {
            if let Some((pos, depth)) = proj.project(g.position) {
                info.picks.push(GizmoPick {
                    x: pos.x,
                    y: pos.y,
                    depth,
                    road: ri,
                    point: g.index,
                });
            }
        }
    }

    // 4) navigation gizmo (top-right corner widget)
    if flags.nav_gizmo {
        nav_gizmo::draw(p, cam, Pos2::new(w - 64.0, 64.0), 40.0);
    }

    info
}

// ---------------------------------------------------------------------------
// grid
// ---------------------------------------------------------------------------

fn draw_grid(p: &mut dyn Painter, proj: &Projector, grid: &GridSetup, style: &ViewportStyle, flags: &RenderFlags) {
    let extent = grid.extent;
    let major = grid.major.max(0.5);
    let minor = grid.minor.max(0.25).min(major);
    // chunk length along each line (fade granularity); also used for culling
    let chunk = 10.0_f32.max(major);
    let eye = proj.cam.eye;
    let white = Color::rgb(1.0, 1.0, 1.0);

    // `along_z` = lines at constant x running along Z (x=0 is the Z axis);
    // the other family runs along X at constant z (z=0 is the X axis).
    let mut draw_pass = |along_z: bool, axis_color: Option<Color>| {
        let n_steps = (extent / minor).round() as i64;
        for k in -n_steps..=n_steps {
            let pos = k as f32 * minor;
            let is_major = (pos / major).fract().abs() < 1e-3;
            let is_axis = pos.abs() < 1e-3;
            // cull whole lines whose nearest point to the eye is beyond the fade
            let nearest = if along_z {
                Vector3::new(pos, 0.0, eye.z.clamp(-extent, extent))
            } else {
                Vector3::new(eye.x.clamp(-extent, extent), 0.0, pos)
            };
            if nearest.distance_to(eye) > style.grid_fade_end + chunk {
                continue;
            }
            let base_alpha = if is_axis {
                style.axis_alpha
            } else if is_major {
                style.grid_major_alpha
            } else {
                style.grid_minor_alpha
            };
            if base_alpha <= 0.0 {
                continue;
            }
            let color = if is_axis {
                axis_color.unwrap_or(white).with_alpha(style.axis_alpha)
            } else {
                white.with_alpha(base_alpha)
            };
            let width = if is_axis { 1.6 } else if is_major { 1.1 } else { 0.9 };
            // walk the line in chunks for distance fade
            let mut z = -extent;
            while z < extent {
                let z2 = (z + chunk).min(extent);
                let a = if along_z {
                    Vector3::new(pos, 0.0, z)
                } else {
                    Vector3::new(z, 0.0, pos)
                };
                let b = if along_z {
                    Vector3::new(pos, 0.0, z2)
                } else {
                    Vector3::new(z2, 0.0, pos)
                };
                let mid = (a + b) * 0.5;
                let dist = mid.distance_to(eye);
                let fade = smoothstep(style.grid_fade_end, style.grid_fade_start, dist);
                let alpha = color.a * fade;
                if alpha > 0.01 {
                    if let Some((sa, sb)) = proj.segment(a, b) {
                        p.line(sa, sb, Color { a: alpha, ..color }, width);
                    }
                }
                z = z2;
            }
        }
    };

    if flags.grid {
        // constant-x family: the x=0 line is the Z axis (blue)
        draw_pass(true, Some(style.axis_z));
        // constant-z family: the z=0 line is the X axis (red)
        draw_pass(false, Some(style.axis_x));
    } else {
        // axes only
        for (along_x, col) in [(true, style.axis_x), (false, style.axis_z)] {
            let a = if along_x { Vector3::new(-extent, 0.0, 0.0) } else { Vector3::new(0.0, 0.0, -extent) };
            let b = if along_x { Vector3::new(extent, 0.0, 0.0) } else { Vector3::new(0.0, 0.0, extent) };
            if let Some((sa, sb)) = proj.segment(a, b) {
                p.line(sa, sb, col.with_alpha(0.55), 1.8);
            }
        }
    }

    // green Y axis (short vertical tick at the origin, Godot-style)
    if flags.axes {
        if let Some((sa, sb)) = proj.segment(Vector3::ZERO, Vector3::new(0.0, 2.0, 0.0)) {
            p.line(sa, sb, style.axis_y.with_alpha(0.62), 1.6);
        }
    }
}

// ---------------------------------------------------------------------------
// roads
// ---------------------------------------------------------------------------

fn lit_color(albedo: Color, style: &ViewportStyle) -> Color {
    // flat +Y normals on the road plane
    let n = Vector3::UP;
    let l = -style.light_dir;
    let ndl = n.dot(l).max(0.0);
    let f = (style.ambient + style.sun * ndl).min(1.4);
    albedo.scaled(f)
}

fn draw_road(p: &mut dyn Painter, proj: &Projector, road: &RoadGeometry, style: &ViewportStyle, flags: &RenderFlags) {
    // --- surface ---------------------------------------------------------
    let mesh = &road.surface;
    let verts: Vec<Option<(Pos2, f32)>> = mesh
        .vertices
        .iter()
        .map(|v| proj.project(*v))
        .collect();

    // any visible?
    let any_visible = verts.iter().any(|v| v.is_some());
    if !any_visible {
        return;
    }

    if flags.wireframe {
        let line_col = Color::rgb(0.55, 0.58, 0.62).with_alpha(0.85);
        for t in &mesh.triangles {
            let pts: Vec<Option<(Pos2, f32)>> = t.iter().map(|i| verts[*i]).collect();
            for w in pts.windows(2) {
                if let (Some(a), Some(b)) = (&w[0], &w[1]) {
                    p.line(a.0, b.0, line_col, 1.0);
                }
            }
            if let (Some(a), Some(b)) = (&pts[2], &pts[0]) {
                p.line(a.0, b.0, line_col, 1.0);
            }
        }
    } else {
        // painter's algorithm for backends without a z-buffer
        let mut sorted: Vec<(f32, &[usize; 3])> = mesh
            .triangles
            .iter()
            .filter_map(|t| {
                let d0 = verts[t[0]].map(|v| v.1);
                let d1 = verts[t[1]].map(|v| v.1);
                let d2 = verts[t[2]].map(|v| v.1);
                match (d0, d1, d2) {
                    (Some(a), Some(b), Some(c)) => Some(((a + b + c) / 3.0, t)),
                    _ => None,
                }
            })
            .collect();
        sorted.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        let color = lit_color(mesh.colors.first().copied().unwrap_or(Color::gray(0.25)), style);
        for (_, t) in sorted {
            let (a, b, c) = (verts[t[0]].unwrap(), verts[t[1]].unwrap(), verts[t[2]].unwrap());
            p.triangle(a.0, a.1, b.0, b.1, c.0, c.1, color);
        }
    }

    // --- markings ---------------------------------------------------------
    if flags.markings && !road.markings.triangles.is_empty() {
        let mm = &road.markings;
        let mverts: Vec<Option<(Pos2, f32)>> = mm.vertices.iter().map(|v| proj.project(*v)).collect();
        let mut sorted: Vec<(f32, &[usize; 3])> = mm
            .triangles
            .iter()
            .filter_map(|t| {
                let ds: Option<f32> = [0, 1, 2]
                    .iter()
                    .map(|k| mverts[t[*k]].map(|v| v.1))
                    .collect::<Option<Vec<f32>>>()
                    .map(|v| (v[0] + v[1] + v[2]) / 3.0);
                ds.map(|d| (d, t))
            })
            .collect();
        sorted.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        // group by color (markings have per-vertex colors)
        for (_, t) in sorted {
            let (a, b, c) = (mverts[t[0]].unwrap(), mverts[t[1]].unwrap(), mverts[t[2]].unwrap());
            let col = lit_color(mm.colors[t[0]], style);
            // pull markings toward the camera to avoid z-fighting with the
            // road surface (a no-op for painters without a z-buffer)
            p.triangle(a.0, a.1 - 0.15, b.0, b.1 - 0.15, c.0, c.1 - 0.15, col);
        }
    }

    // --- edge outline --------------------------------------------------------
    if flags.outline {
        let col = road.outline.color.with_alpha(0.9);
        for (a, b) in &road.outline.segments {
            if let Some((sa, sb)) = proj.segment(*a, *b) {
                p.line(sa, sb, col, 1.0);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// markers
// ---------------------------------------------------------------------------

fn draw_point_marker(
    p: &mut dyn Painter,
    proj: &Projector,
    pos: Vector3,
    tangent: Vector3,
    style: &ViewportStyle,
    selected: bool,
) {
    let Some((screen, _depth)) = proj.project(pos) else { return };
    if selected {
        p.circle(screen, 6.0, None, Some((2.0, style.selected_color)));
    } else {
        // the addon's pink/salmon RoadPoint handles
        p.circle(
            screen,
            4.5,
            Some(style.point_color.with_alpha(0.55)),
            Some((1.6, style.point_color.with_alpha(1.0))),
        );
        // direction tick (flow of the road)
        let tip = pos + tangent * 1.4;
        if let Some((sa, sb)) = proj.segment(pos + tangent * 0.4, tip) {
            p.line(sa, sb, style.point_color.with_alpha(0.7), 1.2);
        }
    }
}

/// Godot-style RGB translate gizmo on the selected RoadPoint.
fn draw_selection_gizmo(p: &mut dyn Painter, proj: &Projector, pos: Vector3, style: &ViewportStyle) {
    let len = 2.2;
    let axes = [
        (Vector3::RIGHT, style.axis_x),
        (Vector3::UP, style.axis_y),
        (Vector3::BACK, style.axis_z),
    ];
    // draw far axes first: order by camera-space z
    let mut ordered: Vec<_> = axes
        .iter()
        .map(|(a, col)| {
            let z = proj.cam_space(pos + *a * len).z;
            (z, a, col)
        })
        .collect();
    ordered.sort_by(|x, y| y.0.partial_cmp(&x.0).unwrap_or(std::cmp::Ordering::Equal));

    for (_, a, col) in ordered {
        let end = pos + *a * len;
        let (sa, sb) = match (proj.project(pos), proj.project(end)) {
            (Some(x), Some(y)) => (x.0, y.0),
            _ => continue,
        };
        let col = col.with_alpha(0.95);
        p.line(sa, sb, col, 2.8);
        // cone head in screen space
        let dir = sb - sa;
        let dl = (dir.x * dir.x + dir.y * dir.y).sqrt();
        if dl > 6.0 {
            let d = Vector2::new(dir.x / dl, dir.y / dl);
            let perp = Vector2::new(-d.y, d.x);
            let head = 11.0_f32.min(dl * 0.45);
            let l = sb - Pos2::new(d.x, d.y) * head + Pos2::new(perp.x, perp.y) * head * 0.35;
            let r = sb - Pos2::new(d.x, d.y) * head - Pos2::new(perp.x, perp.y) * head * 0.35;
            p.triangle(sb, 0.0, l, 0.0, r, 0.0, col);
        }
    }
}

/// Filled marker + RGB arrows helper kept public for reuse.
pub fn draw_translate_arrows(p: &mut dyn Painter, from: Pos2, to: Pos2, color: Color) {
    arrow(p, from, to, color, 2.0, 9.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use godot_script_run::RoadScene;

    #[test]
    fn viewport_renders_network() {
        let scene = RoadScene::from_json_str(godot_script_run::demo::DEMO_JSON).unwrap();
        let net = godot_script_run::build_network(&scene);
        let mut p = crate::ImagePainter::new(480, 300);
        let cam = CameraState::from(&scene.camera).to_camera(480.0 / 300.0);
        let style = ViewportStyle::default();
        let flags = RenderFlags::default();
        let info = render_viewport(&mut p, &cam, &scene, &net, &style, &flags, scene.camera.selected);
        // markers projected
        assert!(!info.picks.is_empty());
        // non-background pixels exist
        let colored = p
            .debug_pixels()
            .iter()
            .filter(|px| (px[0] - 0.133).abs() + (px[1] - 0.153).abs() + (px[2] - 0.173).abs() > 0.06)
            .count();
        assert!(colored > 200, "only {colored} non-bg pixels");
    }
}