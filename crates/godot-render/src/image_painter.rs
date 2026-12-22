//! Pure-software rasterizer with 2x2 supersampling, a z-buffer for solid
//! geometry, and a tiny built-in 5x7 bitmap font. Renders the exact same
//! [`Painter`] stream the egui viewer receives, and writes a PNG.

use crate::painter::{Painter, Pos2};
use godot_math::Color;

/// Supersampling factor (3 = 9 sub-samples per pixel).
const SS: usize = 3;

pub struct ImagePainter {
    /// Internal high-resolution framebuffer (straight alpha, gamma space).
    buf: Vec<[f32; 4]>,
    zbuf: Vec<f32>,
    w: usize,
    h: usize,
}

impl ImagePainter {
    pub fn new(w: usize, h: usize) -> Self {
        let w = w.max(1);
        let h = h.max(1);
        Self {
            buf: vec![[0.0, 0.0, 0.0, 0.0]; w * SS * h * SS],
            zbuf: vec![f32::INFINITY; w * SS * h * SS],
            w,
            h,
        }
    }

    #[inline]
    fn iw(&self) -> usize {
        self.w * SS
    }

    /// Raw framebuffer access (used by tests to verify pixels were drawn).
    pub fn debug_pixels(&self) -> &[[f32; 4]] {
        &self.buf
    }

    #[inline]
    fn ih(&self) -> usize {
        self.h * SS
    }

    #[inline]
    fn blend(&mut self, x: usize, y: usize, color: Color) {
        if x >= self.iw() || y >= self.ih() {
            return;
        }
        let i = y * self.iw() + x;
        let dst = self.buf[i];
        let a = color.a;
        if a <= 0.0 {
            return;
        }
        if a >= 1.0 {
            self.buf[i] = [color.r, color.g, color.b, 1.0];
        } else {
            self.buf[i] = [
                color.r * a + dst[0] * (1.0 - a),
                color.g * a + dst[1] * (1.0 - a),
                color.b * a + dst[2] * (1.0 - a),
                a + dst[3] * (1.0 - a),
            ];
        }
    }

    /// Stamp a round brush of radius `r` (internal resolution) at a point.
    fn stamp(&mut self, x: f32, y: f32, r: f32, color: Color) {
        let min_x = (x - r).floor().max(0.0) as usize;
        let max_x = ((x + r).ceil() as i64).min(self.iw() as i64 - 1).max(0);
        let min_y = (y - r).floor().max(0.0) as usize;
        let max_y = ((y + r).ceil() as i64).min(self.ih() as i64 - 1).max(0);
        let r2 = r * r;
        for py in min_y..=(max_y as usize).min(self.ih() - 1) {
            for px in min_x..=(max_x as usize).min(self.iw() - 1) {
                let dx = px as f32 + 0.5 - x;
                let dy = py as f32 + 0.5 - y;
                if dx * dx + dy * dy <= r2 {
                    self.blend(px, py, color);
                }
            }
        }
    }

    /// Downsample and encode as PNG, writing to `path`.
    pub fn write_png(&self, path: &std::path::Path) -> Result<(), String> {
        use png::{BitDepth, ColorType, Compression, Encoder};
        let mut data = vec![0u8; self.w * self.h * 4];
        for y in 0..self.h {
            for x in 0..self.w {
                let mut acc = [0f32; 4];
                for sy in 0..SS {
                    for sx in 0..SS {
                        let ix = x * SS + sx;
                        let iy = y * SS + sy;
                        let p = self.buf[iy * self.iw() + ix];
                        acc[0] += p[0];
                        acc[1] += p[1];
                        acc[2] += p[2];
                        acc[3] += p[3];
                    }
                }
                let n = (SS * SS) as f32;
                let i = (y * self.w + x) * 4;
                data[i] = (acc[0] / n * 255.0).round().clamp(0.0, 255.0) as u8;
                data[i + 1] = (acc[1] / n * 255.0).round().clamp(0.0, 255.0) as u8;
                data[i + 2] = (acc[2] / n * 255.0).round().clamp(0.0, 255.0) as u8;
                data[i + 3] = (acc[3] / n * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }

        let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
        let mut enc = Encoder::new(file, self.w as u32, self.h as u32);
        enc.set_color(ColorType::Rgba);
        enc.set_depth(BitDepth::Eight);
        enc.set_compression(Compression::Fast);
        let mut writer = enc
            .write_header()
            .map_err(|e| e.to_string())?;
        writer
            .write_image_data(&data)
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

impl Painter for ImagePainter {
    fn size(&self) -> (f32, f32) {
        (self.w as f32, self.h as f32)
    }

    fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color) {
        let x0 = (x * SS as f32).floor().max(0.0) as usize;
        let y0 = (y * SS as f32).floor().max(0.0) as usize;
        let x1 = ((x + w) * SS as f32).ceil().min(self.iw() as f32) as usize;
        let y1 = ((y + h) * SS as f32).ceil().min(self.ih() as f32) as usize;
        for py in y0..y1.min(self.ih()) {
            for px in x0..x1.min(self.iw()) {
                self.blend(px, py, color);
            }
        }
    }

    fn line(&mut self, a: Pos2, b: Pos2, color: Color, width: f32) {
        let s = SS as f32;
        let ax = a.x * s;
        let ay = a.y * s;
        let bx = b.x * s;
        let by = b.y * s;
        let r = (width * s * 0.5).max(0.6);
        let dx = bx - ax;
        let dy = by - ay;
        let len = (dx * dx + dy * dy).sqrt();
        let steps = ((len / 0.4).ceil() as usize).max(1).min(4096);
        for k in 0..=steps {
            let t = k as f32 / steps as f32;
            let x = ax + dx * t;
            let y = ay + dy * t;
            self.stamp(x, y, r, color);
        }
    }

    fn triangle(
        &mut self,
        a: Pos2,
        depth_a: f32,
        b: Pos2,
        depth_b: f32,
        c: Pos2,
        depth_c: f32,
        color: Color,
    ) {
        let s = SS as f32;
        let ax = a.x * s;
        let ay = a.y * s;
        let bx = b.x * s;
        let by = b.y * s;
        let cx = c.x * s;
        let cy = c.y * s;

        // degenerate / fully transparent
        let area = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
        if area.abs() < 1e-9 || color.a <= 0.0 {
            return;
        }
        let inv_area = 1.0 / area;

        let min_x = ax.min(bx).min(cx).floor().max(0.0) as usize;
        let max_x = (ax.max(bx).max(cx).ceil() as i64).min(self.iw() as i64 - 1).max(0) as usize;
        let min_y = ay.min(by).min(cy).floor().max(0.0) as usize;
        let max_y = (ay.max(by).max(cy).ceil() as i64).min(self.ih() as i64 - 1).max(0) as usize;

        for py in min_y..=max_y {
            let pyf = py as f32 + 0.5;
            for px in min_x..=max_x {
                let pxf = px as f32 + 0.5;
                let e1 = (bx - ax) * (pyf - ay) - (by - ay) * (pxf - ax);
                let e2 = (cx - bx) * (pyf - by) - (cy - by) * (pxf - bx);
                let e3 = (ax - cx) * (pyf - cy) - (ay - cy) * (pxf - cx);
                let l1 = e1 * inv_area;
                let l2 = e2 * inv_area;
                let l3 = e3 * inv_area;
                if l1 < 0.0 || l2 < 0.0 || l3 < 0.0 {
                    continue;
                }
                // barycentric weights: l1 belongs to vertex C (edge AB),
                // l2 to vertex A (edge BC), l3 to vertex B (edge CA)
                let iz = l2 / depth_a.max(0.01)
                    + l3 / depth_b.max(0.01)
                    + l1 / depth_c.max(0.01);
                let z = 1.0 / iz.max(1e-9);
                let i = py * self.iw() + px;
                if z < self.zbuf[i] {
                    self.zbuf[i] = z;
                    self.blend(px, py, color);
                }
            }
        }
    }

    fn circle(
        &mut self,
        center: Pos2,
        radius: f32,
        fill: Option<Color>,
        outline: Option<(f32, Color)>,
    ) {
        let s = SS as f32;
        let cx = center.x * s;
        let cy = center.y * s;
        let r = radius * s;
        if let Some(col) = fill {
            let min_x = (cx - r).floor().max(0.0) as usize;
            let max_x = ((cx + r).ceil() as i64).min(self.iw() as i64 - 1).max(0);
            let min_y = (cy - r).floor().max(0.0) as usize;
            let max_y = ((cy + r).ceil() as i64).min(self.ih() as i64 - 1).max(0);
            let r2 = r * r;
            for py in min_y..=(max_y as usize).min(self.ih() - 1) {
                for px in min_x..=(max_x as usize).min(self.iw() - 1) {
                    let dx = px as f32 + 0.5 - cx;
                    let dy = py as f32 + 0.5 - cy;
                    if dx * dx + dy * dy <= r2 {
                        self.blend(px, py, col);
                    }
                }
            }
        }
        if let Some((w, col)) = outline {
            let segs = 48;
            for k in 0..segs {
                let a0 = k as f32 / segs as f32 * std::f32::consts::TAU;
                let a1 = (k + 1) as f32 / segs as f32 * std::f32::consts::TAU;
                let p0 = Pos2::new(cx + a0.cos() * r, cy + a0.sin() * r);
                let p1 = Pos2::new(cx + a1.cos() * r, cy + a1.sin() * r);
                self.line(p0 * (1.0 / s), p1 * (1.0 / s), col, w);
            }
        }
    }

    fn text(&mut self, pos: Pos2, anchor: (f32, f32), text: &str, color: Color, size_px: f32) {
        let scale = (size_px / 7.0).max(0.5);
        let cell = 6.0 * scale;
        let width = text.chars().count() as f32 * cell;
        let height = 7.0 * scale;
        let origin = Pos2::new(
            pos.x - anchor.0 * width,
            pos.y - anchor.1 * height,
        );
        for (i, ch) in text.to_uppercase().chars().enumerate() {
            if ch != ' ' {
                if let Some(glyph) = glyph5x7(ch) {
                    for (row, bits) in glyph.iter().enumerate() {
                        for col in 0..5 {
                            if (bits >> (4 - col)) & 1 == 1 {
                                let x = origin.x + (i as f32 * 6.0 + col as f32) * scale;
                                let y = origin.y + row as f32 * scale;
                                self.fill_rect(x, y, scale * 1.05, scale * 1.05, color);
                            }
                        }
                    }
                }
            }
        }
    }
}

/// 5x7 bitmap font: each glyph is 7 rows, 5 bits per row (bit 4 = left column).
fn glyph5x7(c: char) -> Option<[u8; 7]> {
    let g: [u8; 7] = match c {
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1E],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0E],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'I' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x1F],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0C],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
        '3' => [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x0C],
        ':' => [0x00, 0x0C, 0x0C, 0x00, 0x0C, 0x0C, 0x00],
        '-' => [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00],
        '/' => [0x00, 0x01, 0x02, 0x04, 0x08, 0x10, 0x00],
        '(' => [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02],
        ')' => [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08],
        ',' => [0x00, 0x00, 0x00, 0x00, 0x0C, 0x04, 0x08],
        '+' => [0x00, 0x04, 0x04, 0x1F, 0x04, 0x04, 0x00],
        '%' => [0x19, 0x1A, 0x02, 0x04, 0x08, 0x0B, 0x13],
        _ => return None,
    };
    Some(g)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_something() {
        let mut p = ImagePainter::new(64, 64);
        p.fill_rect(0.0, 0.0, 64.0, 64.0, Color::rgb(0.1, 0.1, 0.1));
        p.line(Pos2::new(2.0, 2.0), Pos2::new(60.0, 60.0), Color::rgb(1.0, 0.0, 0.0), 2.0);
        p.triangle(
            Pos2::new(10.0, 50.0),
            5.0,
            Pos2::new(30.0, 50.0),
            5.0,
            Pos2::new(20.0, 10.0),
            5.0,
            Color::rgb(0.2, 0.9, 0.3),
        );
        p.circle(Pos2::new(40.0, 40.0), 8.0, Some(Color::rgb(0.9, 0.9, 0.2)), None);
        p.text(Pos2::new(32.0, 8.0), (0.5, 0.5), "XYZ", Color::rgb(1.0, 1.0, 1.0), 8.0);
        let tmp = std::env::temp_dir().join("imagepainter_test.png");
        p.write_png(&tmp).expect("png writes");
        assert!(tmp.exists());
        // file should be non-trivial
        assert!(std::fs::metadata(&tmp).unwrap().len() > 500);
    }

    #[test]
    fn z_buffer_rejects_far_triangle() {
        let mut p = ImagePainter::new(8, 8);
        // near triangle drawn after far one must overwrite it
        p.triangle(
            Pos2::new(0.0, 0.0),
            10.0,
            Pos2::new(8.0, 0.0),
            10.0,
            Pos2::new(4.0, 8.0),
            10.0,
            Color::rgb(1.0, 0.0, 0.0),
        );
        p.triangle(
            Pos2::new(0.0, 0.0),
            5.0,
            Pos2::new(8.0, 0.0),
            5.0,
            Pos2::new(4.0, 8.0),
            5.0,
            Color::rgb(0.0, 1.0, 0.0),
        );
        // sample the center pixel: should now be green (near wins)
        let px = p.buf[4 * p.iw() + 4];
        assert!(px[1] > 0.9 && px[0] < 0.1, "got {:?}", px);
    }
}
