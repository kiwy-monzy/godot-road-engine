//! The 2D drawing interface both backends implement.
//!
//! Keeping this free of egui types means the core renderer has no GUI
//! dependency and can rasterize headlessly.

use godot_math::Color;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Pos2 {
    pub x: f32,
    pub y: f32,
}

impl Pos2 {
    #[inline]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

impl core::ops::Add for Pos2 {
    type Output = Self;
    #[inline]
    fn add(self, rhs: Self) -> Self {
        Self::new(self.x + rhs.x, self.y + rhs.y)
    }
}
impl core::ops::Sub for Pos2 {
    type Output = Self;
    #[inline]
    fn sub(self, rhs: Self) -> Self {
        Self::new(self.x - rhs.x, self.y - rhs.y)
    }
}
impl core::ops::Mul<f32> for Pos2 {
    type Output = Self;
    #[inline]
    fn mul(self, s: f32) -> Self {
        Self::new(self.x * s, self.y * s)
    }
}

/// Drawing interface for the viewport renderer.
pub trait Painter {
    /// Canvas size in pixels.
    fn size(&self) -> (f32, f32);

    /// Fill a rectangle (x, y, w, h).
    fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color);

    /// Anti-aliased line with the given width in pixels.
    fn line(&mut self, a: Pos2, b: Pos2, color: Color, width: f32);

    /// Filled triangle with per-vertex view-space depths (used for the
    /// z-buffer in the software rasterizer; backends without a z-buffer
    /// receive triangles back-to-front instead).
    fn triangle(
        &mut self,
        a: Pos2,
        depth_a: f32,
        b: Pos2,
        depth_b: f32,
        c: Pos2,
        depth_c: f32,
        color: Color,
    );

    /// Circle with optional fill and outline (outline width in pixels).
    fn circle(
        &mut self,
        center: Pos2,
        radius: f32,
        fill: Option<Color>,
        outline: Option<(f32, Color)>,
    );

    /// Text. `anchor` in [0..1] x [0..1] relative to the text block.
    fn text(&mut self, pos: Pos2, anchor: (f32, f32), text: &str, color: Color, size_px: f32);
}

/// Helper: draw a filled arrow (used by the nav gizmo and point gizmos).
pub fn arrow(
    p: &mut dyn Painter,
    from: Pos2,
    to: Pos2,
    color: Color,
    width: f32,
    head_len: f32,
) {
    p.line(from, to, color, width);
    let dir = to - from;
    let len = (dir.x * dir.x + dir.y * dir.y).sqrt();
    if len < 1e-4 || head_len <= 0.0 {
        return;
    }
    let d = dir * (1.0 / len);
    let perp = Pos2::new(-d.y, d.x);
    let head = head_len.min(len * 0.5);
    let left = to - d * head + perp * head * 0.45;
    let right = to - d * head - perp * head * 0.45;
    p.triangle(to, 0.0, left, 0.0, right, 0.0, color);
    p.triangle(to, 0.0, right, 0.0, left, 0.0, color);
}
