//! `godot-render` binary.
//!
//! * `godot-render` — launch the interactive Godot-style editor viewer
//!   (scene dock, inspector, 3D viewport).
//! * `godot-render --screenshot out.png` — headless render of the same
//!   viewport through the software rasterizer (no window required).
//!
//! Common flags: `--json <path>` (scene file; built-in demo by default),
//! `--size 1280x720`, `--azimuth -42 --elevation 28 --distance 62 --fov 70`,
//! `--select MainStreet.4`, and layer toggles `--no-grid --no-markings
//! --no-points --no-gizmo --wireframe`.

use godot_render::{CameraState, ImagePainter, RenderFlags, ViewportStyle};
use godot_script_run::{RoadScene, ScriptEngine, SceneError};

#[derive(Debug, Default)]
struct Cli {
    json: Option<String>,
    screenshot: Option<String>,
    width: usize,
    height: usize,
    azimuth: Option<f32>,
    elevation: Option<f32>,
    distance: Option<f32>,
    fov: Option<f32>,
    select: Option<String>,
    no_grid: bool,
    no_axes: bool,
    no_markings: bool,
    no_points: bool,
    no_gizmo: bool,
    no_outline: bool,
    wireframe: bool,
}

fn parse_args() -> Cli {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut cli = Cli {
        width: 1280,
        height: 720,
        ..Default::default()
    };
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        let next = |i: &mut usize| -> String {
            if *i + 1 < args.len() {
                *i += 1;
                args[*i].clone()
            } else {
                String::new()
            }
        };
        match a.as_str() {
            "--json" => cli.json = Some(next(&mut i)),
            "--screenshot" | "--png" => cli.screenshot = Some(next(&mut i)),
            "--size" => {
                let s = next(&mut i);
                let parts: Vec<&str> = s.split('x').collect();
                if parts.len() == 2 {
                    if let (Ok(w), Ok(h)) = (parts[0].parse(), parts[1].parse()) {
                        cli.width = w;
                        cli.height = h;
                    }
                }
            }
            "--azimuth" => cli.azimuth = next(&mut i).parse().ok(),
            "--elevation" => cli.elevation = next(&mut i).parse().ok(),
            "--distance" => cli.distance = next(&mut i).parse().ok(),
            "--fov" => cli.fov = next(&mut i).parse().ok(),
            "--select" => cli.select = Some(next(&mut i)),
            "--no-grid" => cli.no_grid = true,
            "--no-axes" => cli.no_axes = true,
            "--no-markings" => cli.no_markings = true,
            "--no-points" => cli.no_points = true,
            "--no-gizmo" => cli.no_gizmo = true,
            "--no-outline" => cli.no_outline = true,
            "--wireframe" => cli.wireframe = true,
            "--help" | "-h" => {
                println!(
                    "godot-render {} — Godot-style road network viewport\n\
                     \nUSAGE:\n  \
                     godot-render [--json scene.json]                 interactive egui viewer\n  \
                     godot-render --screenshot out.png [options]     headless render\n\
                     \nOPTIONS:\n  \
                     --size WxH      viewport size (default 1280x720)\n  \
                     --azimuth A     camera azimuth degrees\n  \
                     --elevation E   camera elevation degrees\n  \
                     --distance D    camera distance\n  \
                     --fov F         vertical FOV degrees\n  \
                     --select R.I    select road.point (e.g. MainStreet.4)\n  \
                     --no-grid --no-axes --no-markings --no-points --no-gizmo --no-outline --wireframe\n",
                    godot_render::VERSION
                );
                std::process::exit(0);
            }
            other => {
                eprintln!("unknown argument: {other} (try --help)");
            }
        }
        i += 1;
    }
    cli
}

fn load_scene(json_path: Option<&str>) -> Result<RoadScene, SceneError> {
    match json_path {
        Some(path) => {
            let text = std::fs::read_to_string(path).map_err(|e| {
                SceneError::Parse(format!("cannot read {path}: {e}"))
            })?;
            RoadScene::from_json_str(&text)
        }
        None => RoadScene::from_json_str(godot_script_run::demo::DEMO_JSON),
    }
}

fn main() {
    let cli = parse_args();

    match cli.screenshot.as_deref() {
        Some(path) => run_screenshot(&cli, path),
        None => {
            #[cfg(feature = "viewer")]
            {
                godot_render::viewer::run_app(cli.json.clone(), cli.select.clone());
            }
            #[cfg(not(feature = "viewer"))]
            {
                eprintln!(
                    "this build has no viewer feature; pass --screenshot out.png\n\
                     (build with --features viewer for the interactive egui app)"
                );
                std::process::exit(2);
            }
        }
    }
}

fn run_screenshot(cli: &Cli, out: &str) {
    match render_screenshot(cli, out) {
        Ok(stats) => {
            println!("wrote {out} ({stats})");
        }
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}

fn render_screenshot(cli: &Cli, out: &str) -> Result<String, String> {
    let mut scene = load_scene(cli.json.as_deref()).map_err(|e| e.to_string())?;
    // load-time script steps
    let steps = scene.script.clone();
    ScriptEngine::run_load_steps(&mut scene, &steps);

    // CLI camera overrides
    if let Some(a) = cli.azimuth {
        scene.camera.azimuth = a;
    }
    if let Some(e) = cli.elevation {
        scene.camera.elevation = e.clamp(2.0, 89.0);
    }
    if let Some(d) = cli.distance {
        scene.camera.distance = d.clamp(3.0, 400.0);
    }
    if let Some(f) = cli.fov {
        scene.camera.fov = f.clamp(20.0, 120.0);
    }
    if let Some(sel) = cli.select.as_deref() {
        scene.camera.selected = resolve_select(&scene, sel);
    }

    let net = godot_script_run::build_network(&scene);
    let mut p = ImagePainter::new(cli.width, cli.height);
    let aspect = cli.width as f32 / cli.height as f32;
    let cam = CameraState::from(&scene.camera).to_camera(aspect);
    let style = ViewportStyle::default();
    let flags = RenderFlags {
        grid: !cli.no_grid,
        axes: !cli.no_axes,
        nav_gizmo: !cli.no_gizmo,
        road_points: !cli.no_points,
        markings: !cli.no_markings,
        outline: !cli.no_outline,
        wireframe: cli.wireframe,
    };
    let info = godot_render::renderer::render_viewport(
        &mut p, &cam, &scene, &net, &style, &flags, scene.camera.selected,
    );
    let _ = info;
    let path = std::path::Path::new(out);
    if let Some(dir) = path.parent() {
        if !dir.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(dir);
        }
    }
    p.write_png(path)?;
    Ok(format!(
        "{}x{} px, {} roads, {} road points",
        cli.width,
        cli.height,
        scene.containers.len(),
        scene.total_points()
    ))
}

fn resolve_select(scene: &RoadScene, sel: &str) -> Option<(usize, Option<usize>)> {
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
