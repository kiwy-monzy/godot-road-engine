//! Color in linear RGBA floats (mirrors how Godot materials carry color).

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const TRANSPARENT: Self = Self {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    };

    #[inline]
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    #[inline]
    pub const fn rgb(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b, a: 1.0 }
    }

    #[inline]
    pub fn gray(v: f32) -> Self {
        Self::rgb(v, v, v)
    }

    #[inline]
    pub fn from_u8(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self::rgb(
            r as f32 / 255.0,
            g as f32 / 255.0,
            b as f32 / 255.0,
        )
        .with_alpha(a as f32 / 255.0)
    }

    #[inline]
    pub fn with_alpha(&self, a: f32) -> Self {
        Self {
            r: self.r,
            g: self.g,
            b: self.b,
            a,
        }
    }

    /// Component-wise multiply (used for lighting).
    #[inline]
    pub fn modulate(&self, o: Self) -> Self {
        Self {
            r: self.r * o.r,
            g: self.g * o.g,
            b: self.b * o.b,
            a: self.a * o.a,
        }
    }

    /// Multiply RGB by a scalar (light intensity).
    #[inline]
    pub fn scaled(&self, s: f32) -> Self {
        Self {
            r: (self.r * s).min(1.0),
            g: (self.g * s).min(1.0),
            b: (self.b * s).min(1.0),
            a: self.a,
        }
    }

    #[inline]
    pub fn lerp(&self, o: Self, t: f32) -> Self {
        Self::new(
            self.r + (o.r - self.r) * t,
            self.g + (o.g - self.g) * t,
            self.b + (o.b - self.b) * t,
            self.a + (o.a - self.a) * t,
        )
    }

    #[inline]
    pub fn to_rgba8(&self) -> [u8; 4] {
        fn c(v: f32) -> u8 {
            ((v.clamp(0.0, 1.0) * 255.0).round()) as u8
        }
        [c(self.r), c(self.g), c(self.b), c(self.a)]
    }
}
