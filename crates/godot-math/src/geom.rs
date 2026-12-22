//! Simple geometric types: plane, AABB and near-plane line clipping.

use crate::vec3::Vector3;

#[derive(Debug, Clone, Copy)]
pub struct Plane {
    pub normal: Vector3,
    pub d: f32,
}

impl Plane {
    /// Plane through `origin` with `normal`.
    pub fn from_normal(origin: Vector3, normal: Vector3) -> Self {
        Self {
            normal,
            d: -normal.dot(origin),
        }
    }

    /// Signed distance (positive = along normal).
    pub fn distance(&self, p: Vector3) -> f32 {
        self.normal.dot(p) + self.d
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Aabb {
    pub position: Vector3,
    pub size: Vector3,
}

impl Aabb {
    pub fn from_points(points: &[Vector3]) -> Option<Self> {
        if points.is_empty() {
            return None;
        }
        let mut mn = points[0];
        let mut mx = points[0];
        for p in points {
            mn.x = mn.x.min(p.x);
            mn.y = mn.y.min(p.y);
            mn.z = mn.z.min(p.z);
            mx.x = mx.x.max(p.x);
            mx.y = mx.y.max(p.y);
            mx.z = mx.z.max(p.z);
        }
        Some(Self {
            position: mn,
            size: mx - mn,
        })
    }

    pub fn center(&self) -> Vector3 {
        self.position + self.size * 0.5
    }
}
