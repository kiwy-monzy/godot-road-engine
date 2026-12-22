//! Mesh containers shared between the generator (`godot-script-run`) and the
//! renderer (`godot-render`).

use crate::color::Color;
use crate::vec3::Vector3;

/// Indexed triangle mesh with per-vertex colors (albedo).
#[derive(Debug, Clone, Default)]
pub struct Mesh {
    pub vertices: Vec<Vector3>,
    pub colors: Vec<Color>,
    pub triangles: Vec<[usize; 3]>,
}

impl Mesh {
    pub fn new() -> Self {
        Self::default()
    }

    /// Push a triangle (adds 3 vertices, no sharing).
    pub fn push_tri(&mut self, a: Vector3, b: Vector3, c: Vector3, color: Color) {
        let i = self.vertices.len();
        self.vertices.extend_from_slice(&[a, b, c]);
        self.colors.extend_from_slice(&[color, color, color]);
        self.triangles.push([i, i + 1, i + 2]);
    }

    /// Push a quad as two triangles (a,b,c,d in winding order).
    pub fn push_quad(&mut self, a: Vector3, b: Vector3, c: Vector3, d: Vector3, color: Color) {
        self.push_tri(a, b, c, color);
        self.push_tri(a, c, d, color);
    }

    pub fn vertex_count(&self) -> usize {
        self.vertices.len()
    }

    pub fn triangle_count(&self) -> usize {
        self.triangles.len()
    }

    /// Append `other` into `self`.
    pub fn extend(&mut self, other: &Mesh) {
        let base = self.vertices.len();
        self.vertices.extend_from_slice(&other.vertices);
        self.colors.extend_from_slice(&other.colors);
        self.triangles.extend(
            other
                .triangles
                .iter()
                .map(|t| [t[0] + base, t[1] + base, t[2] + base]),
        );
    }
}

/// A list of colored 3D line segments.
#[derive(Debug, Clone, Default)]
pub struct LineList {
    pub segments: Vec<(Vector3, Vector3)>,
    pub color: Color,
}

impl LineList {
    pub fn new(color: Color) -> Self {
        Self {
            segments: Vec::new(),
            color,
        }
    }

    pub fn push(&mut self, a: Vector3, b: Vector3) {
        self.segments.push((a, b));
    }

    pub fn len(&self) -> usize {
        self.segments.len()
    }

    pub fn is_empty(&self) -> bool {
        self.segments.is_empty()
    }
}
