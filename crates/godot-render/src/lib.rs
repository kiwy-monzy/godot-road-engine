//! `godot-render` — a Godot-editor-style 3D viewport renderer.
//!
//! The renderer is backend-agnostic: it draws through the [`Painter`] trait,
//! which has two implementations:
//!
//! * [`ImagePainter`] — pure-software rasterizer with supersampling and a
//!   z-buffer, used for headless PNG screenshots (and tests).
//! * `EguiPainter` (behind the `viewer` feature) — draws into an egui
//!   central panel, giving the interactive editor-like application.
//!
//! Everything that makes the image look like the Godot editor lives in
//! [`renderer`] (viewport style + drawing order) and [`nav_gizmo`].

pub mod image_painter;
pub mod nav_gizmo;
pub mod painter;
pub mod renderer;

#[cfg(feature = "viewer")]
pub mod viewer;

pub use image_painter::ImagePainter;
pub use painter::{Painter, Pos2};
pub use renderer::{CameraState, RenderFlags, RenderInfo, ViewportStyle};

/// Version string of the engine, shown in the viewer UI.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
