//! Hatches: their outline, then the pattern lines or the solid fill inside it.

use super::entities::Builder;
use super::shapes::Map;
use super::{Fill, HatchArea, MAX_SEGMENTS, Segment};

type Edge = ([f64; 2], [f64; 2]);

/// Millimetres: hatch lines closer than this are shown as a fill.
const MIN_HATCH_GAP: f64 = 20.0;

/// Larger hatches than this are left as outlines, to keep opening quick.
const MAX_HATCH_EDGES: usize = 4_000;

const MAX_HATCH_LINES: f64 = 4_000.0;

impl Builder {
    pub(super) fn boundary(&mut self, map: &Map, layer: u16, path: &acadrust::entities::BoundaryPath) {
        use acadrust::entities::BoundaryEdge as E;
        for edge in &path.edges {
            match edge {
                E::Line(l) => self.line(map, layer, [l.start.x, l.start.y], [l.end.x, l.end.y]),
                E::CircularArc(a) => self.arc(map, layer, [a.center.x, a.center.y], a.radius, a.start_angle, a.end_angle),
                E::Polyline(p) => {
                    let v: Vec<_> = p.vertices.iter().map(|v| ([v.x, v.y], v.z)).collect();
                    self.bulged(map, layer, &v, p.is_closed);
                }
                E::EllipticArc(e) => {
                    let (ax, ay) = (e.major_axis_endpoint.x, e.major_axis_endpoint.y);
                    let turn = if e.counter_clockwise { 1.0 } else { -1.0 };
                    let sweep = (e.end_angle - e.start_angle).rem_euclid(std::f64::consts::TAU);
                    let sweep = if sweep == 0.0 { std::f64::consts::TAU } else { sweep };
                    let p: Vec<_> = (0..=48)
                        .map(|k| {
                            let t = turn * (e.start_angle + sweep * f64::from(k) / 48.0);
                            let (x, y) = (t.cos(), e.minor_axis_ratio * t.sin());
                            [e.center.x + ax * x - ay * y, e.center.y + ay * x + ax * y]
                        })
                        .collect();
                    self.path(map, layer, &p, false);
                }
                E::Spline(sp) => {
                    let p: Vec<[f64; 2]> = if sp.fit_points.is_empty() {
                        sp.control_points.iter().map(|v| [v.x, v.y]).collect()
                    } else {
                        sp.fit_points.iter().map(|v| [v.x, v.y]).collect()
                    };
                    self.path(map, layer, &p, false);
                }
            }
        }
    }

    /// Draws the outline of a hatch, then its pattern lines or its solid fill.
    pub(super) fn hatch(&mut self, map: &Map, layer: u16, hatch: &acadrust::entities::Hatch) {
        // Hatches are stored in their own plane, which is seen from behind when mirrored.
        let map = if hatch.normal.z < 0.0 {
            map.after(&Map([-1.0, 0.0, 0.0, 1.0, 0.0, 0.0]))
        } else {
            *map
        };
        let first = self.out.segments.len();
        let mut loops = Vec::new();
        for path in &hatch.paths {
            let start = self.out.segments.len();
            self.boundary(&map, layer, path);
            loops.push(self.out.segments[start..].iter().map(|s| [s.from, s.to]).collect());
        }
        self.out.hatches.push(HatchArea { layer, pattern: hatch.pattern.name.clone(), loops });
        let edges: Vec<Edge> = self.out.segments[first..]
            .iter()
            .map(|s| (s.from.map(f64::from), s.to.map(f64::from)))
            .collect();
        // Very fine patterns (sand, concrete) are millions of strokes that only read as a tint.
        let fine = hatch.pattern.lines.iter().any(|l| {
            let gap = l.offset.y * l.angle.cos() - l.offset.x * l.angle.sin();
            gap.abs() * (map.0[0].hypot(map.0[1])) < MIN_HATCH_GAP
        });
        if hatch.is_solid || fine {
            for corners in trapeziums(&edges) {
                let corners = corners.map(|p| p.map(|v| v as f32));
                self.out.fills.push(Fill { corners, layer });
            }
            return;
        }
        let m = &map.0;
        let turn = |x: f64, y: f64| [m[0] * x + m[2] * y, m[1] * x + m[3] * y];
        for line in &hatch.pattern.lines {
            let along = turn(line.angle.cos(), line.angle.sin());
            let stretch = along[0].hypot(along[1]);
            if stretch < 1e-12 {
                continue;
            }
            let direction = [along[0] / stretch, along[1] / stretch];
            let base = map.apply(line.base_point.x, line.base_point.y);
            let offset = turn(line.offset.x, line.offset.y);
            let dashes: Vec<f64> = line.dash_lengths.iter().map(|d| d * stretch).collect();
            let gap = (offset[1] * direction[0] - offset[0] * direction[1]).abs() as f32;
            for (a, b) in pattern_lines(&edges, base, direction, offset, &dashes) {
                if self.out.segments.len() >= MAX_SEGMENTS {
                    self.out.truncated = true;
                    return;
                }
                self.out.segments.push(Segment {
                    from: a.map(|v| v as f32),
                    to: b.map(|v| v as f32),
                    layer,
                    gap,
                });
            }
        }
    }
}

/// Where the edges cross height `v`, as (position along, edge index), left to right. Inside and
/// outside alternate between crossings, so holes come out right.
fn crossings(edges: &[Edge], v: f64) -> Vec<(f64, usize)> {
    let mut found: Vec<(f64, usize)> = edges
        .iter()
        .enumerate()
        .filter(|(_, (a, b))| (a[1] <= v) != (b[1] <= v))
        .map(|(i, (a, b))| (a[0] + (b[0] - a[0]) * (v - a[1]) / (b[1] - a[1]), i))
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found
}

/// One family of hatch lines: parallel to `direction`, one every `offset`, clipped to the edges.
fn pattern_lines(
    edges: &[Edge],
    base: [f64; 2],
    direction: [f64; 2],
    offset: [f64; 2],
    dashes: &[f64],
) -> Vec<Edge> {
    let [dx, dy] = direction;
    // Into a frame where the hatch lines are horizontal and the first one is at height 0.
    let into = |p: [f64; 2]| {
        let (x, y) = (p[0] - base[0], p[1] - base[1]);
        [x * dx + y * dy, y * dx - x * dy]
    };
    let back = |u: f64, v: f64| [base[0] + u * dx - v * dy, base[1] + u * dy + v * dx];
    let local: Vec<Edge> = edges.iter().map(|&(a, b)| (into(a), into(b))).collect();
    let (shift, spacing) = (offset[0] * dx + offset[1] * dy, offset[1] * dx - offset[0] * dy);
    let low = local.iter().map(|e| e.0[1].min(e.1[1])).fold(f64::MAX, f64::min);
    let high = local.iter().map(|e| e.0[1].max(e.1[1])).fold(f64::MIN, f64::max);
    let mut out = Vec::new();
    // Without edges the height range is empty and the line numbers below would span all of i64.
    if edges.is_empty()
        || edges.len() > MAX_HATCH_EDGES
        || spacing.abs() < 1e-6
        || !((high - low) / spacing.abs() <= MAX_HATCH_LINES)
    {
        return out;
    }
    let (from, to) = (low / spacing, high / spacing);
    let period: f64 = dashes.iter().map(|d| d.abs()).sum();
    for k in from.min(to).ceil() as i64..=from.max(to).floor() as i64 {
        let v = k as f64 * spacing;
        for pair in crossings(&local, v).chunks_exact(2) {
            let (start, end) = (pair[0].0, pair[1].0);
            let mut draw = |a: f64, b: f64| {
                let (a, b) = (a.max(start), b.min(end));
                if b > a {
                    out.push((back(a, v), back(b, v)));
                }
            };
            if period < 1e-9 {
                draw(start, end);
                continue;
            }
            // Dashes repeat from the line's own origin, which moves by `shift` each line.
            let phase = k as f64 * shift;
            let mut u = phase + ((start - phase) / period).floor() * period;
            if (end - u) / period > MAX_HATCH_LINES {
                draw(start, end);
                continue;
            }
            while u < end {
                for dash in dashes {
                    if *dash > 0.0 {
                        draw(u, u + dash);
                    }
                    u += dash.abs();
                }
            }
        }
    }
    out
}

/// The area inside the edges, cut into horizontal slabs.
pub(super) fn trapeziums(edges: &[Edge]) -> Vec<[[f64; 2]; 4]> {
    if edges.len() > MAX_HATCH_EDGES {
        return Vec::new();
    }
    let mut heights: Vec<f64> = edges.iter().flat_map(|(a, b)| [a[1], b[1]]).collect();
    heights.sort_by(f64::total_cmp);
    heights.dedup();
    let mut out = Vec::new();
    for slab in heights.windows(2) {
        let (y0, y1) = (slab[0], slab[1]);
        for pair in crossings(edges, (y0 + y1) / 2.0).chunks_exact(2) {
            let at = |edge: usize, y: f64| {
                let (a, b) = edges[edge];
                a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1])
            };
            let (left, right) = (pair[0].1, pair[1].1);
            out.push([[at(left, y0), y0], [at(right, y0), y0], [at(right, y1), y1], [at(left, y1), y1]]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hatching_stays_inside_and_skips_holes() {
        let square = |lo: f64, hi: f64| {
            let p = [[lo, lo], [hi, lo], [hi, hi], [lo, hi]];
            (0..4).map(move |i| (p[i], p[(i + 1) % 4]))
        };
        let edges: Vec<Edge> = square(0.0, 10.0).chain(square(4.0, 6.0)).collect();
        let lines = pattern_lines(&edges, [0.0, 0.5], [1.0, 0.0], [0.0, 1.0], &[]);
        let total: f64 = lines.iter().map(|(a, b)| b[0] - a[0]).sum();
        assert_eq!((lines.len(), total), (12, 96.0));
        let dashed = pattern_lines(&edges, [0.0, 0.5], [1.0, 0.0], [0.0, 1.0], &[1.0, -1.0]);
        assert!(dashed.iter().all(|(a, b)| b[0] - a[0] <= 1.0));
        let area: f64 = trapeziums(&edges)
            .iter()
            .map(|c| (c[1][0] - c[0][0]) * (c[2][1] - c[1][1]))
            .sum();
        assert_eq!(area, 96.0);
    }

    #[test]
    fn a_hatch_without_edges_draws_nothing() {
        assert!(pattern_lines(&[], [0.0, 0.0], [1.0, 0.0], [0.0, 1.0], &[]).is_empty());
    }
}
