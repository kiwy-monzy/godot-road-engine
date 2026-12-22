//! Perspective camera + projection, matching Godot's Camera3D conventions
//! (Y-up world, camera looks down local -Z, `fov` is the vertical FOV).

use crate::basis::Basis;
use crate::vec3::Vector3;

#[derive(Debug, Clone, Copy)]
pub struct Camera {
    pub eye: Vector3,
    pub target: Vector3,
    /// Vertical field of view in radians.
    pub fov_y: f32,
    pub aspect: f32,
    pub near: f32,
    pub far: f32,
}

/// Result of projecting a world point that lies in front of the camera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProjectedPoint {
    /// Normalized device coordinates, X right, Y up, both in [-1, 1].
    pub ndc_x: f32,
    pub ndc_y: f32,
    /// View-space depth (distance in front of the camera, in world units).
    pub depth: f32,
    /// Clip-space w (== depth for a standard perspective projection).
    pub w: f32,
}

impl Camera {
    /// Godot-editor-style orbit camera around `target`.
    ///
    /// * `azimuth_deg` — rotation around +Y, 0 = looking from +Z toward origin.
    /// * `elevation_deg` — 0 = horizon level, 90 = straight down.
    pub fn orbit(
        target: Vector3,
        azimuth_deg: f32,
        elevation_deg: f32,
        distance: f32,
        fov_y_deg: f32,
        aspect: f32,
    ) -> Self {
        let az = azimuth_deg.to_radians();
        let el = elevation_deg.to_radians();
        let dir = Vector3::new(
            el.cos() * az.sin(),
            el.sin(),
            el.cos() * az.cos(),
        );
        Self {
            eye: target + dir * distance,
            target,
            fov_y: fov_y_deg.to_radians(),
            aspect,
            near: 0.05,
            far: 4000.0,
        }
    }

    /// Unit vector from eye toward target.
    pub fn forward(&self) -> Vector3 {
        (self.target - self.eye).normalized()
    }

    /// Camera world basis: `x` = right, `y` = up, `z` = -forward.
    pub fn basis(&self) -> Basis {
        Basis::looking_at(self.eye, self.target, Vector3::UP)
    }

    /// Project a world point. Returns `None` if the point is behind the near
    /// plane; callers must clip geometry themselves.
    pub fn project(&self, p: Vector3) -> Option<ProjectedPoint> {
        let b = self.basis();
        let rel = p - self.eye;
        let cx = rel.dot(b.x);
        let cy = rel.dot(b.y);
        let cz = -rel.dot(b.z); // = rel . forward
        if cz <= self.near {
            return None;
        }
        let f = 1.0 / (self.fov_y / 2.0).tan();
        Some(ProjectedPoint {
            ndc_x: cx * f / (self.aspect * cz),
            ndc_y: cy * f / cz,
            depth: cz,
            w: cz,
        })
    }

    /// View-space depth of a point (`None` if behind the eye).
    pub fn view_z(&self, p: Vector3) -> Option<f32> {
        let b = self.basis();
        let rel = p - self.eye;
        let cz = -rel.dot(b.z);
        if cz > 0.0 {
            Some(cz)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn center_point_projects_to_center() {
        let cam = Camera::orbit(
            Vector3::ZERO,
            0.0,
            20.0,
            10.0,
            70.0,
            16.0 / 9.0,
        );
        let p = cam.project(Vector3::ZERO).unwrap();
        assert!(p.ndc_x.abs() < 1e-4 && p.ndc_y.abs() < 1e-4);
        assert!((p.depth - 10.0).abs() < 1e-3);
    }

    #[test]
    fn point_behind_camera_is_none() {
        let cam = Camera::orbit(
            Vector3::ZERO,
            0.0,
            0.0,
            10.0,
            70.0,
            1.0,
        );
        // eye sits at (0,0,10) looking toward origin; (0,0,50) is behind it
        let eye = cam.eye;
        assert!(cam.project(eye + (cam.forward() * -1.0) * 5.0).is_none());
    }

    #[test]
    fn horizontal_fov_spans_aspect() {
        let cam = Camera::orbit(Vector3::ZERO, 0.0, 0.0, 10.0, 90.0, 2.0);
        // with vfov 90 and aspect 2: half-width at z=10 is tan(45)*10*2=20
        let p = cam
            .project(Vector3::new(20.0, 0.0, 0.0))
            .unwrap();
        assert!((p.ndc_x - 1.0).abs() < 1e-3);
    }
}
