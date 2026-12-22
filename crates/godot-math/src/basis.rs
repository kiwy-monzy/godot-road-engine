//! 3x3 orientation matrix, Godot-style: the columns are the local
//! X, Y and Z axis vectors of the transform.

use crate::vec3::Vector3;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Basis {
    /// Local X axis (column 0).
    pub x: Vector3,
    /// Local Y axis (column 1).
    pub y: Vector3,
    /// Local Z axis (column 2). For cameras this is `-forward`.
    pub z: Vector3,
}

impl Basis {
    pub const IDENTITY: Self = Self {
        x: Vector3::RIGHT,
        y: Vector3::UP,
        z: Vector3::BACK,
    };

    #[inline]
    pub const fn from_axes(x: Vector3, y: Vector3, z: Vector3) -> Self {
        Self { x, y, z }
    }

    /// Transform a direction/point by the basis (columns are axes).
    #[inline]
    pub fn xform(&self, v: Vector3) -> Vector3 {
        self.x * v.x + self.y * v.y + self.z * v.z
    }

    /// Transpose (== inverse for an orthonormal basis).
    #[inline]
    pub fn transposed(&self) -> Self {
        Self {
            x: Vector3::new(self.x.x, self.y.x, self.z.x),
            y: Vector3::new(self.x.y, self.y.y, self.z.y),
            z: Vector3::new(self.x.z, self.y.z, self.z.z),
        }
    }

    /// Inverse of an orthonormal basis (transpose). Panics in debug if not orthonormal.
    pub fn inverse(&self) -> Self {
        debug_assert!(
            self.x.length_squared() - 1.0 < 1e-4
                && self.y.length_squared() - 1.0 < 1e-4
                && self.z.length_squared() - 1.0 < 1e-4,
            "inverse() expects an orthonormal basis"
        );
        self.transposed()
    }

    /// Camera-style basis: local `-Z` points from `from` toward `to`
    /// (equivalent of Godot's `Basis::looking_at`).
    pub fn looking_at(from: Vector3, to: Vector3, up: Vector3) -> Self {
        let dir = (to - from).normalized();
        // degenerate when looking straight along the up axis
        let up_hint = if dir.dot(up).abs() > 0.9999 {
            Vector3::RIGHT
        } else {
            up
        };
        let z = -dir; // camera looks down -Z
        let x = up_hint.cross(z).normalized();
        let y = z.cross(x).normalized();
        Self::from_axes(x, y, z)
    }

    /// Is the basis orthonormal (within tolerance)?
    pub fn is_orthonormal(&self) -> bool {
        self.x.is_normalized()
            && self.y.is_normalized()
            && self.z.is_normalized()
            && self.x.dot(self.y).abs() < 1e-4
            && self.x.dot(self.z).abs() < 1e-4
            && self.y.dot(self.z).abs() < 1e-4
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looking_at_orthonormal() {
        let b = Basis::looking_at(
            Vector3::new(0.0, 5.0, 10.0),
            Vector3::ZERO,
            Vector3::UP,
        );
        assert!(b.is_orthonormal());
        // -Z faces the target
        let forward = -b.z;
        let dir = (Vector3::ZERO - Vector3::new(0.0, 5.0, 10.0)).normalized();
        assert!((forward - dir).length() < 1e-4);
        // y roughly up for a downward view
        assert!(b.y.y > 0.5);
    }

    #[test]
    fn identity_roundtrip() {
        let v = Vector3::new(1.5, -2.0, 3.25);
        assert_eq!(Basis::IDENTITY.xform(v), v);
        assert_eq!(Basis::IDENTITY.inverse().xform(v), v);
    }
}
