//! The interactive egui viewer: a Godot-editor-style shell around the shared
//! viewport renderer — left "Scene" dock (node tree), right "Inspector"
//! dock (the addon's RoadPoint/RoadContainer properties, live-editable),
//! and the central 3D viewport with orbit / pan / zoom camera controls.

use crate::painter::{Painter, Pos2};
use crate::renderer::{self, RenderInfo};
use crate::{CameraState, RenderFlags, ViewportStyle};
use egui::{Align2, Color32, FontId, Pos2 as EPos2, Sense, Stroke};
use godot_math::{Color, Vector3};
use godot_script_run::scene::{CenterMarking, Flow, RoadScene};
use godot_script_run::{NetworkGeometry, ScriptEngine};

/// Launch the viewer application.
pub fn run_app(json_path: Option<String>, select: Option<String>) {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1440.0, 860.0])
            .with_min_inner_size([960.0, 560.0]),
        ..Default::default()
    };
    let app = ViewerApp::new(json_path, select);
    eframe::run_native(
        "godot-road-engine viewer",
        options,
        Box::new(|_cc| Ok(Box::new(app))),
    )
    .expect("egui window");
}

struct ViewerApp {
    scene: RoadScene,
    net: NetworkGeometry,
    /// selection: (road idx, Some(point idx)) or (road idx, None) for container
    sel: Option<(usize, Option<usize>)>,
    flags: RenderFlags,
    style: ViewportStyle,
    script: ScriptEngine,
    play: bool,
    last_info: RenderInfo,
    dirty: bool,
    last_instant: std::time::Instant,
    frame_times: std::collections::VecDeque<f32>,
}

impl ViewerApp {
    fn new(json_path: Option<String>, select: Option<String>) -> Self {
        let scene = match json_path.as_deref() {
            Some(path) => std::fs::read_to_string(path)
                .map_err(|e| e.to_string())
                .and_then(|t| RoadScene::from_json_str(&t).map_err(|e| e.to_string()))
                .unwrap_or_else(|e| {
                    eprintln!("failed to load {path}: {e}; using built-in demo");
                    RoadScene::from_json_str(godot_script_run::demo::DEMO_JSON).unwrap()
                }),
            None => RoadScene::from_json_str(godot_script_run::demo::DEMO_JSON).unwrap(),
        };
        let mut scene = scene;
        let steps = scene.script.clone();
        ScriptEngine::run_load_steps(&mut scene, &steps);
        if let Some(sel) = select.as_deref() {
            scene.camera.selected = resolve_sel(&scene, sel);
        }
        let script = ScriptEngine::new(&steps);
        let sel = scene.camera.selected;
        let net = godot_script_run::build_network(&scene);
        Self {
            scene,
            net,
            sel,
            flags: RenderFlags::default(),
            style: ViewportStyle::default(),
            script,
            play: false,
            last_info: RenderInfo::default(),
            dirty: false,
            last_instant: std::time::Instant::now(),
            frame_times: Default::default(),
        }
    }

    fn rebuild(&mut self) {
        self.net = godot_script_run::build_network(&self.scene);
        self.dirty = false;
    }
}

impl eframe::App for ViewerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = std::time::Instant::now();
        let dt = (now - self.last_instant).as_secs_f32().min(0.1);
        self.last_instant = now;
        self.frame_times.push_back(dt);
        while self.frame_times.len() > 30 {
            self.frame_times.pop_front();
        }

        // scripted follow camera
        if self.play {
            self.script.playing = true;
            let scene = self.scene.clone();
            let net = self.net.clone();
            let mut cam = self.scene.camera.clone();
            self.script.tick(&scene, &net, &mut cam, dt);
            self.scene.camera.follow_eye = cam.follow_eye;
            self.scene.camera.follow_target = cam.follow_target;
            ctx.request_repaint();
        } else {
            self.script.playing = false;
            self.scene.camera.follow_eye = None;
            self.scene.camera.follow_target = None;
        }

        self.apply_dark_godot_theme(ctx);

        // ---- top toolbar -------------------------------------------------
        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong(format!("godot-road-engine v{}", crate::VERSION));
                ui.separator();
                ui.checkbox(&mut self.flags.grid, "Grid");
                ui.checkbox(&mut self.flags.markings, "Markings");
                ui.checkbox(&mut self.flags.road_points, "RoadPoints");
                ui.checkbox(&mut self.flags.nav_gizmo, "Gizmo");
                ui.checkbox(&mut self.flags.outline, "Outline");
                ui.checkbox(&mut self.flags.wireframe, "Wireframe");
                ui.separator();
                let play_label = if self.play { "Stop" } else { "Play" };
                if ui.button(play_label).clicked() {
                    self.play = !self.play;
                }
                ui.label(
                    egui::RichText::new(format!(
                        "{} | {} roads / {} points",
                        self.scene.project,
                        self.scene.containers.len(),
                        self.scene.total_points()
                    ))
                    .weak(),
                );
            });
        });

        // ---- bottom status bar --------------------------------------------
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                let c = &self.scene.camera;
                let follow = if c.follow_eye.is_some() { "follow-road" } else { "editor orbit" };
                let fps = self.frame_times.iter().sum::<f32>() / self.frame_times.len().max(1) as f32;
                ui.label(
                    egui::RichText::new(format!(
                        "Perspective {:.0}deg | az {:.0} | el {:.0} | dist {:.0} | {} | {:.0} fps",
                        c.fov,
                        c.azimuth,
                        c.elevation,
                        c.distance,
                        follow,
                        if fps > 0.0 { 1.0 / fps } else { 0.0 },
                    ))
                    .small()
                    .weak(),
                );
            });
        });

        // ---- scene dock (left) ----------------------------------------------
        egui::SidePanel::left("scene_dock")
            .resizable(true)
            .default_width(240.0)
            .show(ctx, |ui| {
                ui.heading("Scene");
                ui.separator();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (ri, cont) in self.scene.containers.iter().enumerate() {
                        let is_sel = self.sel == Some((ri, None));
                        let label = format!("{} (RoadContainer)", cont.name);
                        if ui
                            .selectable_label(is_sel, egui::RichText::new(label).strong())
                            .clicked()
                        {
                            self.sel = Some((ri, None));
                        }
                        for (pi, p) in cont.points.iter().enumerate() {
                            let is_sel = self.sel == Some((ri, Some(pi)));
                            let sub = format!(
                                "    {} (RoadPoint)  [{:.0}, {:.0}, {:.0}]",
                                p.name,
                                p.position.x,
                                p.position.y,
                                p.position.z
                            );
                            if ui.selectable_label(is_sel, &sub).clicked() {
                                self.sel = Some((ri, Some(pi)));
                            }
                        }
                        ui.separator();
                    }
                });
            });

        // ---- inspector dock (right) ------------------------------------------
        egui::SidePanel::right("inspector")
            .resizable(true)
            .default_width(280.0)
            .show(ctx, |ui| {
                ui.heading("Inspector");
                ui.separator();
                self.inspector(ui);
            });

        // ---- viewport (center) ------------------------------------------------
        egui::CentralPanel::default().show(ctx, |ui| {
            self.viewport(ui);
        });

        if self.dirty {
            self.rebuild();
        }
    }
}

impl ViewerApp {
    fn viewport(&mut self, ui: &mut egui::Ui) {
        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let w = response.rect.width();
        let h = response.rect.height();
        let aspect = w / h;

        // --- camera controls (Godot editor style) -------------------------
        let mut cam_changed = false;
        if let Some(pos) = response.hover_pos() {
            let in_vp = response.rect.contains(pos);
            // wheel zoom
            if in_vp {
                let scroll = ui.input(|i| i.raw_scroll_delta.y);
                if scroll.abs() > 0.0 {
                    self.scene.camera.distance = (self.scene.camera.distance * (1.0 - scroll * 0.0012))
                        .clamp(3.0, 400.0);
                    cam_changed = true;
                }
            }
        }
        // orbit with any drag
        if response.dragged_by(egui::PointerButton::Primary)
            || response.dragged_by(egui::PointerButton::Middle)
        {
            let d = response.drag_delta();
            let mut st = CameraState::from(&self.scene.camera);
            st.orbit_delta(d.x, d.y);
            self.scene.camera.azimuth = st.azimuth;
            self.scene.camera.elevation = st.elevation;
            cam_changed = true;
        }
        // pan with right button
        if response.dragged_by(egui::PointerButton::Secondary) {
            let d = response.drag_delta();
            let mut st = CameraState::from(&self.scene.camera);
            st.pan(-d.x, -d.y, aspect);
            self.scene.camera.target = st.target;
            cam_changed = true;
        }
        // pick a road point on click
        if response.clicked() {
            if let Some(pos) = response.interact_pointer_pos() {
                let mut best: Option<(f32, (usize, usize))> = None;
                for pick in &self.last_info.picks {
                    let d = ((pick.x - pos.x).powi(2) + (pick.y - pos.y).powi(2)).sqrt();
                    if d < 12.0 {
                        if best.is_none() || d < best.as_ref().unwrap().0 {
                            best = Some((d, (pick.road, pick.point)));
                        }
                    }
                }
                if let Some((_, (ri, pi))) = best {
                    self.sel = Some((ri, Some(pi)));
                }
            }
        }
        if cam_changed {
            self.scene.camera.follow_eye = None;
            self.scene.camera.follow_target = None;
            self.play = false;
        }

        // --- render -------------------------------------------------------
        let scene = &self.scene;
        let net = &self.net;
        let style = &self.style;
        let flags = self.flags;
        let sel = self.sel;
        let mut ep = EguiPainter {
            painter: &painter,
            origin: (response.rect.left(), response.rect.top()),
            w,
            h,
        };
        let cam = CameraState::from(&scene.camera).to_camera(aspect);
        let info = renderer::render_viewport(&mut ep, &cam, scene, net, style, &flags, sel);
        self.last_info = info;
    }

    fn inspector(&mut self, ui: &mut egui::Ui) {
        let Some((ri, pi)) = self.sel else {
            ui.label(egui::RichText::new("Select a node in the Scene dock").weak());
            return;
        };
        if ri >= self.scene.containers.len() {
            return;
        }
        match pi {
            None => self.container_inspector(ui, ri),
            Some(pi) => self.point_inspector(ui, ri, pi),
        }
    }

    fn container_inspector(&mut self, ui: &mut egui::Ui, ri: usize) {
        let cont = &mut self.scene.containers[ri];
        ui.label(egui::RichText::new(cont.name.clone()).strong());
        ui.label(egui::RichText::new("RoadContainer").weak());
        ui.separator();

        ui.collapsing("Road", |ui| {
            let mut lanes = cont.lanes_count as i32;
            ui.add(egui::DragValue::new(&mut lanes).range(1..=8).speed(0.25).prefix("lanes "));
            if lanes != cont.lanes_count as i32 {
                cont.lanes_count = lanes.max(1) as usize;
                self.dirty = true;
            }
            let mut lw = cont.lane_width;
            ui.add(egui::DragValue::new(&mut lw).range(1.5..=7.0).speed(0.05).prefix("lane_width "));
            if (lw - cont.lane_width).abs() > 1e-4 {
                cont.lane_width = lw;
                self.dirty = true;
            }
            ui.label(
                egui::RichText::new(format!("total width: {:.1} m", cont.lanes_count as f32 * cont.lane_width * 2.0))
                    .weak(),
            );
        });

        ui.collapsing("Markings", |ui| {
            let centers = [
                ("yellow_double", CenterMarking::YellowDouble),
                ("yellow_single", CenterMarking::YellowSingle),
                ("white_dashed", CenterMarking::WhiteDashed),
                ("none", CenterMarking::None),
            ];
            egui::ComboBox::from_label("center")
                .selected_text(cont.markings.center.as_str().to_lowercase())
                .show_ui(ui, |ui| {
                    for (label, mk) in centers {
                        ui.selectable_value(&mut cont.markings.center, mk, label);
                    }
                });
            let mut edges = cont.markings.edges;
            if ui.checkbox(&mut edges, "edges").changed() {
                cont.markings.edges = edges;
                self.dirty = true;
            }
            let mut dividers = cont.markings.dividers;
            if ui.checkbox(&mut dividers, "dividers").changed() {
                cont.markings.dividers = dividers;
                self.dirty = true;
            }
        });

        ui.collapsing("Junction", |ui| {
            let mut cap_start = cont.cap_start;
            if ui.checkbox(&mut cap_start, "cap_start").changed() {
                cont.cap_start = cap_start;
                self.dirty = true;
            }
            let mut cap_end = cont.cap_end;
            if ui.checkbox(&mut cap_end, "cap_end").changed() {
                cont.cap_end = cap_end;
                self.dirty = true;
            }
            let mut closed = cont.closed;
            if ui.checkbox(&mut closed, "closed").changed() {
                cont.closed = closed;
                self.dirty = true;
            }
        });

        ui.separator();
        ui.label(egui::RichText::new(format!("points: {}", cont.points.len())).weak());
        if ui.button("Add RoadPoint").clicked() {
            let n = cont.points.len();
            let last = cont.points[n - 1].position;
            let prev = cont.points[n.saturating_sub(2)].position;
            let dir = (last - prev).normalized();
            let dir = if dir.length() < 0.1 { Vector3::FORWARD } else { dir };
            let pos = last + dir * 6.0;
            let template = cont.points[n - 1].clone();
            cont.points.push(godot_script_run::scene::RoadPoint {
                name: format!("P{}", n),
                position: pos,
                lanes_count: template.lanes_count,
                lane_width: template.lane_width,
                flow: template.flow,
                texture_length: template.texture_length,
            });
            self.dirty = true;
        }
    }

    fn point_inspector(&mut self, ui: &mut egui::Ui, ri: usize, pi: usize) {
        let cont = &mut self.scene.containers[ri];
        let total = cont.points.len();
        let Some(point) = cont.points.get_mut(pi) else {
            return;
        };
        ui.label(egui::RichText::new(format!("{} (RoadPoint)", point.name)).strong());
        ui.label(egui::RichText::new(format!("parent: {}", cont.name)).weak());
        ui.separator();

        ui.collapsing("Transform", |ui| {
            let mut pos = point.position;
            egui::Grid::new("pos_grid").num_columns(3).show(ui, |ui| {
                ui.label("x");
                ui.add(egui::DragValue::new(&mut pos.x).speed(0.1));
                ui.end_row();
                ui.label("y");
                ui.add(egui::DragValue::new(&mut pos.y).speed(0.1));
                ui.end_row();
                ui.label("z");
                ui.add(egui::DragValue::new(&mut pos.z).speed(0.1));
                ui.end_row();
            });
            if pos != point.position {
                point.position = pos;
                self.dirty = true;
            }
        });

        ui.collapsing("RoadPoint", |ui| {
            // lanes override (None = inherit container)
            let mut lanes = point.lanes_count.unwrap_or(cont.lanes_count) as i32;
            ui.add(egui::DragValue::new(&mut lanes).range(1..=8).speed(0.25).prefix("lanes "));
            let new_lanes = Some(lanes.max(1) as usize);
            if new_lanes != point.lanes_count && new_lanes != Some(cont.lanes_count) {
                point.lanes_count = new_lanes;
                self.dirty = true;
            } else if new_lanes == Some(cont.lanes_count) && point.lanes_count.is_some() {
                point.lanes_count = None; // back to inherit
                self.dirty = true;
            }
            let mut lw = point.lane_width.unwrap_or(cont.lane_width);
            ui.add(egui::DragValue::new(&mut lw).range(1.5..=7.0).speed(0.05).prefix("lane_width "));
            if (lw - cont.lane_width).abs() > 1e-4 && point.lane_width != Some(lw) {
                point.lane_width = Some(lw);
                self.dirty = true;
            } else if (lw - cont.lane_width).abs() <= 1e-4 {
                point.lane_width = None;
            }
            let flow_options = [(Flow::Forward, "FORWARD"), (Flow::Backward, "BACKWARD")];
            egui::ComboBox::from_label("flow")
                .selected_text(point.flow.as_str())
                .show_ui(ui, |ui| {
                    for (f, label) in flow_options {
                        ui.selectable_value(&mut point.flow, f, label);
                    }
                });
            let mut tl = point.texture_length;
            ui.add(egui::DragValue::new(&mut tl).range(2.0..=50.0).speed(0.2).prefix("texture_length "));
            if (tl - point.texture_length).abs() > 1e-4 {
                point.texture_length = tl;
                self.dirty = true;
            }
        });

        ui.separator();
        if total > 2 && ui.button(format!("Delete {}", point.name)).clicked() {
            self.scene.containers[ri].points.remove(pi);
            for (k, p) in self.scene.containers[ri].points.iter_mut().enumerate() {
                p.name = format!("P{k}");
            }
            self.sel = Some((ri, None));
            self.dirty = true;
        }
    }

    fn apply_dark_godot_theme(&self, ctx: &egui::Context) {
        let mut style = (*ctx.style()).clone();
        let v = &mut style.visuals;
        v.dark_mode = true;
        v.panel_fill = Color32::from_rgb(0x23, 0x26, 0x2B);
        v.extreme_bg_color = Color32::from_rgb(0x1A, 0x1D, 0x21);
        v.faint_bg_color = Color32::from_rgb(0x2A, 0x2E, 0x35);
        v.selection.bg_fill = Color32::from_rgb(0x6B, 0x9C, 0xE8);
        v.selection.stroke = egui::Stroke::new(1.0f32, Color32::from_rgb(0x8B, 0xB8, 0xF0));
        v.widgets.inactive.bg_fill = Color32::from_rgb(0x30, 0x34, 0x3A);
        v.widgets.hovered.bg_fill = Color32::from_rgb(0x3A, 0x40, 0x48);
        v.widgets.active.bg_fill = Color32::from_rgb(0x44, 0x4C, 0x56);
        ctx.set_style(style);
    }
}


fn resolve_sel(scene: &RoadScene, sel: &str) -> Option<(usize, Option<usize>)> {
    let (name, idx) = match sel.rfind('.') {
        Some(pos) => (&sel[..pos], sel[pos + 1..].parse::<usize>().ok()),
        None => (sel, None),
    };
    let ci = scene.containers.iter().position(|c| c.name == name)?;
    match idx {
        Some(pi) if pi < scene.containers[ci].points.len() => Some((ci, Some(pi))),
        _ => Some((ci, None)),
    }
}

// ---------------------------------------------------------------------------
// egui Painter implementation
// ---------------------------------------------------------------------------

struct EguiPainter<'a> {
    painter: &'a egui::Painter,
    origin: (f32, f32),
    w: f32,
    h: f32,
}

impl<'a> EguiPainter<'a> {
    fn pos(&self, p: Pos2) -> EPos2 {
        EPos2::new(self.origin.0 + p.x, self.origin.1 + p.y)
    }
    fn c32(&self, c: Color) -> Color32 {
        let [r, g, b, a] = c.to_rgba8();
        Color32::from_rgba_unmultiplied(r, g, b, a)
    }
}

impl Painter for EguiPainter<'_> {
    fn size(&self) -> (f32, f32) {
        (self.w, self.h)
    }

    fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color) {
        let rect = egui::Rect::from_min_size(
            EPos2::new(self.origin.0 + x, self.origin.1 + y),
            egui::Vec2::new(w, h),
        );
        self.painter.rect_filled(rect, 0.0, self.c32(color));
    }

    fn line(&mut self, a: Pos2, b: Pos2, color: Color, width: f32) {
        self.painter.line_segment(
            [self.pos(a), self.pos(b)],
            Stroke::new(width, self.c32(color)),
        );
    }

    fn triangle(
        &mut self,
        a: Pos2,
        _da: f32,
        b: Pos2,
        _db: f32,
        c: Pos2,
        _dc: f32,
        color: Color,
    ) {
        let pts = vec![self.pos(a), self.pos(b), self.pos(c)];
        self.painter.add(egui::Shape::convex_polygon(
            pts,
            self.c32(color),
            Stroke::NONE,
        ));
    }

    fn circle(
        &mut self,
        center: Pos2,
        radius: f32,
        fill: Option<Color>,
        outline: Option<(f32, Color)>,
    ) {
        let fill_c = fill.map(|c| self.c32(c)).unwrap_or(Color32::TRANSPARENT);
        let stroke = outline
            .map(|(w, c)| Stroke::new(w, self.c32(c)))
            .unwrap_or(Stroke::NONE);
        self.painter.circle(self.pos(center), radius, fill_c, stroke);
    }

    fn text(&mut self, pos: Pos2, anchor: (f32, f32), text: &str, color: Color, size_px: f32) {
        let a2 = match (anchor.0, anchor.1) {
            (0.0, 0.0) => Align2::LEFT_TOP,
            (0.5, 0.0) => Align2::CENTER_TOP,
            (1.0, 0.0) => Align2::RIGHT_TOP,
            (0.0, 0.5) => Align2::LEFT_CENTER,
            (0.5, 0.5) => Align2::CENTER_CENTER,
            (1.0, 0.5) => Align2::RIGHT_CENTER,
            (0.0, 1.0) => Align2::LEFT_BOTTOM,
            (0.5, 1.0) => Align2::CENTER_BOTTOM,
            (1.0, 1.0) => Align2::RIGHT_BOTTOM,
            _ => Align2::CENTER_CENTER,
        };
        self.painter.text(
            self.pos(pos),
            a2,
            text,
            FontId::monospace(size_px),
            self.c32(color),
        );
    }
}

