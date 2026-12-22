//! `godot-math` — a zero-dependency 3D math library mirroring Godot's core
//! math types (Vector2/3, Basis, Transform3D) plus the camera/projection
//! machinery needed to render a Godot-style editor viewport.
//!
//! Conventions follow Godot:
//! * Y is up.
//! * A camera looks down its local `-Z` axis (Basis column `z == -forward`).
//! * `Basis` columns are the local X/Y/Z axis vectors, like Godot's `Basis`.

pub mod basis;
pub mod camera;
pub mod color;
pub mod curve;
pub mod geom;
pub mod mesh;
pub mod transform;
pub mod vec2;
pub mod vec3;

pub use basis::Basis;
pub use camera::{Camera, ProjectedPoint};
pub use color::Color;
pub use mesh::{LineList, Mesh};
pub use transform::Transform3D;
pub use vec2::Vector2;
pub use vec3::Vector3;

/// Constant used for fuzzy float comparisons.
pub const EPSILON: f32 = 1e-6;

/// Degree to radian conversion.
pub fn deg_to_rad(deg: f32) -> f32 {
    deg * core::f32::consts::PI / 180.0
}

/// Radian to degree conversion.
pub fn deg(rad: f32) -> f32 {
    rad * 180.0 / core::f32::consts::PI
}

/// Smooth Hermite interpolation between `edge0` and `edge1`
/// (the GLSL `smoothstep`, used for the viewport grid fade).
pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Linear interpolation.
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoothstep_bounds() {
        assert!(smoothstep(35.0, 70.0, 0.0) < 1e-6);
        assert!((smoothstep(35.0, 70.0, 100.0) - 1.0).abs() < 1e-6);
        assert!((smoothstep(35.0, 70.0, 52.5) - 0.5).abs() < 0.01);
    }
}
