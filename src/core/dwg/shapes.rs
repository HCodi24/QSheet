//! Where blocks put things, and the lines and curves every entity is cut into.

use super::entities::Builder;
use super::{MAX_SEGMENTS, Segment};

/// x' = a·x + c·y + tx, y' = b·x + d·y + ty
#[derive(Clone, Copy)]
pub(super) struct Map(pub(super) [f64; 6]);

impl Map {
    pub(super) const IDENTITY: Map = Map([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    pub(super) fn apply(&self, x: f64, y: f64) -> [f64; 2] {
        let m = &self.0;
        [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]]
    }

    /// `inner` applied first, then `self`.
    pub(super) fn after(&self, inner: &Map) -> Map {
        let (o, i) = (&self.0, &inner.0);
        Map([
            o[0] * i[0] + o[2] * i[1],
            o[1] * i[0] + o[3] * i[1],
            o[0] * i[2] + o[2] * i[3],
            o[1] * i[2] + o[3] * i[3],
            o[0] * i[4] + o[2] * i[5] + o[4],
            o[1] * i[4] + o[3] * i[5] + o[5],
        ])
    }
}

impl Builder {
    pub(super) fn layer(&mut self, name: &str) -> u16 {
        let found = self.out.layers.iter().position(|l| l == name);
        found.unwrap_or_else(|| {
            self.out.layers.push(name.to_string());
            self.out.layers.len() - 1
        }) as u16
    }

    pub(super) fn line(&mut self, map: &Map, layer: u16, a: [f64; 2], b: [f64; 2]) {
        if self.out.segments.len() >= MAX_SEGMENTS {
            self.out.truncated = true;
            return;
        }
        let (a, b) = (map.apply(a[0], a[1]), map.apply(b[0], b[1]));
        self.out.segments.push(Segment {
            from: [a[0] as f32, a[1] as f32],
            to: [b[0] as f32, b[1] as f32],
            layer,
            gap: 0.0,
        });
    }

    pub(super) fn path(&mut self, map: &Map, layer: u16, points: &[[f64; 2]], closed: bool) {
        let n = points.len();
        for i in 0..if closed { n } else { n.saturating_sub(1) } {
            self.line(map, layer, points[i], points[(i + 1) % n]);
        }
    }

    /// A polyline whose vertices carry bulges: each curved span is cut into short chords.
    pub(super) fn bulged(&mut self, map: &Map, layer: u16, vertices: &[([f64; 2], f64)], closed: bool) {
        let n = vertices.len();
        for i in 0..if closed { n } else { n.saturating_sub(1) } {
            let ((a, bulge), (b, _)) = (vertices[i], vertices[(i + 1) % n]);
            let angle = 4.0 * bulge.atan();
            let chord = (b[0] - a[0]).hypot(b[1] - a[1]);
            if bulge.abs() < 1e-9 || chord < 1e-12 {
                self.line(map, layer, a, b);
                continue;
            }
            let radius = chord / (2.0 * (angle / 2.0).sin());
            let (mx, my) = ((a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0);
            let (nx, ny) = (-(b[1] - a[1]) / chord, (b[0] - a[0]) / chord);
            let lift = chord / 2.0 / (angle / 2.0).tan();
            let c = [mx + nx * lift, my + ny * lift];
            let start = (a[1] - c[1]).atan2(a[0] - c[0]);
            let steps = ((angle.abs() / std::f64::consts::TAU * 48.0).ceil() as usize).max(2);
            let at = |k: usize| {
                let t = start + angle * k as f64 / steps as f64;
                [c[0] + radius.abs() * t.cos(), c[1] + radius.abs() * t.sin()]
            };
            for k in 0..steps {
                self.line(map, layer, at(k), at(k + 1));
            }
        }
    }

    pub(super) fn arc(&mut self, map: &Map, layer: u16, c: [f64; 2], r: f64, from: f64, to: f64) {
        let sweep = (to - from).rem_euclid(std::f64::consts::TAU);
        let steps = ((sweep / std::f64::consts::TAU * 48.0).ceil() as usize).max(2);
        let at = |i: usize| {
            let t = from + sweep * i as f64 / steps as f64;
            [c[0] + r * t.cos(), c[1] + r * t.sin()]
        };
        for i in 0..steps {
            self.line(map, layer, at(i), at(i + 1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_nested_map_scales_then_moves() {
        let outer = Map([1.0, 0.0, 0.0, 1.0, 100.0, 0.0]);
        let inner = Map([2.0, 0.0, 0.0, 2.0, 0.0, 5.0]);
        assert_eq!(outer.after(&inner).apply(1.0, 1.0), [102.0, 7.0]);
    }
}
