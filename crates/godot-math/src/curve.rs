//! Curve interpolation used by the road generator
//! (uniform Catmull-Rom, matching the smooth-through-points look of the
//! godot-road-generator addon, plus cubic Bézier for completeness).

use crate::vec3::Vector3;

/// Uniform Catmull-Rom interpolation. Pass the 4 surrounding control
/// points; `t` in [0, 1] interpolates between `p1` and `p2`.
pub fn catmull_rom(p0: Vector3, p1: Vector3, p2: Vector3, p3: Vector3, t: f32) -> Vector3 {
    let t2 = t * t;
    let t3 = t2 * t;
    0.5 * ((2.0 * p1)
        + (-p0 + p2) * t
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3)
}

/// Sample a polyline of control points with Catmull-Rom interpolation.
/// `samples_per_segment` subdivisions are emitted per span.
pub fn catmull_rom_chain(points: &[Vector3], samples_per_segment: usize, closed: bool) -> Vec<Vector3> {
    let n = points.len();
    let mut out = Vec::with_capacity(if closed { n * samples_per_segment } else { (n - 1) * samples_per_segment + 1 });
    if n < 2 {
        return points.to_vec();
    }
    let at = |i: i32| -> Vector3 {
        let idx = if closed {
            (i.rem_euclid(n as i32)) as usize
        } else {
            i.clamp(0, (n - 1) as i32) as usize
        };
        points[idx]
    };
    let spans = if closed { n } else { n - 1 };
    for s in 0..spans {
        let i = s as i32;
        let p0 = at(i - 1);
        let p1 = at(i);
        let p2 = at(i + 1);
        let p3 = at(i + 2);
        for k in 0..samples_per_segment {
            let t = k as f32 / samples_per_segment as f32;
            out.push(catmull_rom(p0, p1, p2, p3, t));
        }
    }
    if !closed {
        out.push(*points.last().unwrap());
    }
    out
}

/// Cubic Bézier.
pub fn cubic_bezier(p0: Vector3, c1: Vector3, c2: Vector3, p3: Vector3, t: f32) -> Vector3 {
    let t2 = t * t;
    let t3 = t2 * t;
    let mt = 1.0 - t;
    let mt2 = mt * mt;
    let mt3 = mt2 * mt;
    p0 * mt3 + c1 * (3.0 * mt2 * t) + c2 * (3.0 * mt * t2) + p3 * t3
}

/// Unit tangent of a sampled chain at index `i` (finite difference).
pub fn chain_tangent(chain: &[Vector3], i: usize, closed: bool) -> Vector3 {
    let n = chain.len();
    let a = if i == 0 {
        if closed && n > 1 {
            chain[n - 2]
        } else {
            chain[0]
        }
    } else {
        chain[i - 1]
    };
    let b = if i + 1 == n {
        if closed && n > 1 {
            chain[1]
        } else {
            chain[n - 1]
        }
    } else {
        chain[i + 1]
    };
    (b - a).normalized()
}

/// Total arc length of a polyline.
pub fn arc_length(chain: &[Vector3]) -> f32 {
    chain.windows(2).map(|w| w[0].distance_to(w[1])).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catmull_passes_through_controls() {
        let pts = [
            Vector3::new(0.0, 0.0, 0.0),
            Vector3::new(2.0, 0.0, 0.0),
            Vector3::new(4.0, 1.0, 0.0),
            Vector3::new(8.0, 3.0, 0.0),
        ];
        // t=0 on span0 gives p1
        assert_eq!(catmull_rom(pts[0], pts[1], pts[2], pts[3], 0.0), pts[1]);
        // t=1 on span0 gives p2
        assert_eq!(catmull_rom(pts[0], pts[1], pts[2], pts[3], 1.0), pts[2]);
    }

    #[test]
    fn chain_open_includes_both_ends() {
        let pts = [
            Vector3::ZERO,
            Vector3::new(1.0, 0.0, 0.0),
            Vector3::new(2.0, 0.0, 0.0),
        ];
        let chain = catmull_rom_chain(&pts, 8, false);
        assert_eq!(*chain.first().unwrap(), pts[0]);
        assert_eq!(*chain.last().unwrap(), pts[2]);
        assert_eq!(chain.len(), 2 * 8 + 1);
    }

    #[test]
    fn chain_closed_wraps() {
        let pts = [
            Vector3::ZERO,
            Vector3::new(1.0, 0.0, 0.0),
            Vector3::new(1.0, 0.0, 1.0),
        ];
        let chain = catmull_rom_chain(&pts, 10, true);
        assert_eq!(chain.len(), 3 * 10);
        // near-wrap: first and ~last sample should be close to p0
        let first = chain[0];
        let last = chain[chain.len() - 1];
        assert!(first.distance_to(last) < 1.0);
    }

    #[test]
    fn arc_length_straight_line() {
        let chain = [
            Vector3::ZERO,
            Vector3::new(1.0, 0.0, 0.0),
            Vector3::new(3.0, 0.0, 0.0),
        ];
        assert!((arc_length(&chain) - 3.0).abs() < 1e-5);
    }
}
