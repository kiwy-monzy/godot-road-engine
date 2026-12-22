//! The Godot editor's viewport navigation gizmo: the ball-tipped X/Y/Z axis
//! widget pinned to the viewport's top-right corner, with negative-axis
//! dots and axis letters.

use crate::painter::{Painter, Pos2};
use godot_math::{Camera, Color, Vector3};

/// Godot's axis colors (X red / Y green / Z blue).
const AXIS_X: Color = Color::rgb(0.878, 0.271, 0.271); // #E04545
const AXIS_Y: Color = Color::rgb(0.549, 0.796, 0.290); // #8CBD4A
const AXIS_Z: Color = Color::rgb(0.290, 0.435, 0.878); // #4A6FE0
const LABEL: Color = Color::rgb(0.95, 0.95, 0.96);

/// Draw the navigation gizmo centered at `center` with reach `radius`.
pub fn draw(p: &mut dyn Painter, cam: &Camera, center: Pos2, radius: f32) {
    let b = cam.basis();

    // world axis -> camera-space direction (x right, y up, z toward viewer's back)
    let axes = [
        (Vector3::RIGHT, AXIS_X, "X"),
        (Vector3::UP, AXIS_Y, "Y"),
        (Vector3::BACK, AXIS_Z, "Z"),
    ];

    let mut items: Vec<(f32, Vector3, Color, &'static str)> = axes
        .iter()
        .map(|(a, col, label)| {
            let d = Vector3::new(a.dot(b.x), a.dot(b.y), a.dot(b.z));
            (d.z, d, *col, *label)
        })
        .collect();
    // draw axes pointing away from the viewer first (dimmed)
    items.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

    // hub
    p.circle(center, 3.2, Some(Color::rgb(0.70, 0.70, 0.75)), None);

    for (zc, d, col, label) in items {
        let front = zc < 0.0; // camera looks down local -Z
        let alpha = if front { 1.0 } else { 0.35 };
        let sx = d.x;
        let sy = -d.y; // screen y is inverted
        let tip = center + Pos2::new(sx, sy) * radius;

        // negative axis dot
        let neg = center - Pos2::new(sx, sy) * radius * 0.52;
        p.circle(neg, 2.8, Some(col.with_alpha(alpha * 0.8)), None);

        // stalk
        p.line(center, tip, col.with_alpha(alpha), 2.2);

        // ball tip with a lighter core, like Godot's shaded spheres
        p.circle(tip, 5.4, Some(col.with_alpha(alpha)), None);
        p.circle(
            tip - Pos2::new(0.0, 1.2),
            2.0,
            Some(LABEL.with_alpha(alpha * 0.55)),
            None,
        );

        // label just past the tip
        let label_pos = center + Pos2::new(sx, sy) * (radius + 12.0);
        p.text(label_pos, (0.5, 0.5), label, LABEL.with_alpha(alpha * 0.95), 11.0);
    }
}
