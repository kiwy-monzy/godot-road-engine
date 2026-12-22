//! Affine 3D transform: `Basis` + origin, like Godot's `Transform3D`.

use crate::basis::Basis;
use crate::vec3::Vector3;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform3D {
    pub basis: Basis,
    pub origin: Vector3,
}

impl Transform3D {
    pub const IDENTITY: Self = Self {
        basis: Basis::IDENTITY,
        origin: Vector3::ZERO,
    };

    #[inline]
    pub const fn new(basis: Basis, origin: Vector3) -> Self {
        Self { basis, origin }
    }

    #[inline]
    pub fn from_origin(origin: Vector3) -> Self {
        Self::new(Basis::IDENTITY, origin)
    }

    /// Transform a point.
    #[inline]
    pub fn xform(&self, p: Vector3) -> Vector3 {
        self.basis.xform(p) + self.origin
    }

    /// Transform a direction (no translation).
    #[inline]
    pub fn xform_dir(&self, d: Vector3) -> Vector3 {
        self.basis.xform(d)
    }

    /// Inverse (orthonormal basis assumed).
    pub fn inverse(&self) -> Self {
        let binv = self.basis.inverse();
        Self::new(binv, binv.xform(-self.origin))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translate_roundtrip() {
        let t = Transform3D::from_origin(Vector3::new(10.0, -2.0, 5.0));
        let p = Vector3::new(1.0, 2.0, 3.0);
        let q = t.xform(p);
        assert_eq!(t.inverse().xform(q), p);
    }
}
