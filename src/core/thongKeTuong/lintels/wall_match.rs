use super::ElementKind;
use crate::core::dwg::{Label, inside};
use crate::core::toTuong::TaggedWall;

/// Maximum perpendicular distance (mm) from a floor-plan lintel label to its wall/opening face.
const MAX_WALL_MATCH_DIST: f32 = 900.0;
/// Maximum overhang (mm) past the end of a wall/opening along its axis for a label to still belong to it.
const MAX_ALONG_OVERHANG: f32 = 250.0;
/// Maximum distance (mm) for a tiny corner/jamb quad (length <= 300mm).
const MAX_SHORT_QUAD_DIST: f32 = 450.0;

pub(super) struct PlanLabel {
    pub(super) kind: ElementKind,
    pub(super) norm_name: String,
    pub(super) at: [f32; 2],
    height: f32,
    rotation: f32,
    char_len: usize,
}

impl PlanLabel {
    pub(super) fn from_label(label: &Label, kind: ElementKind) -> Self {
        let trimmed = label.text.trim();
        Self {
            kind,
            norm_name: trimmed.to_uppercase(),
            at: label.at,
            height: label.height,
            rotation: label.rotation,
            char_len: trimmed.chars().count(),
        }
    }

    fn probes(&self) -> [[f32; 2]; 2] {
        let est_len = (self.char_len as f32 * self.height * 0.55).clamp(0.0, 2200.0);
        let mid = [
            self.at[0] + self.rotation.cos() * est_len * 0.5,
            self.at[1] + self.rotation.sin() * est_len * 0.5,
        ];
        [self.at, mid]
    }
}

fn closest_point_on_segment(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> ([f32; 2], f32) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len_sq = dx * dx + dy * dy;
    if len_sq < 1e-6 {
        return (a, (p[0] - a[0]).hypot(p[1] - a[1]));
    }
    let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len_sq).clamp(0.0, 1.0);
    let q = [a[0] + dx * t, a[1] + dy * t];
    (q, (p[0] - q[0]).hypot(p[1] - q[1]))
}

/// Distance and closest point from `p` to `quad` ONLY when `p` sits alongside the wall/opening
/// face (not far past its end over an empty balcony/facade span).
fn quad_match_dist(p: [f32; 2], quad: &[[f32; 2]; 4]) -> Option<(f32, [f32; 2])> {
    let edges = [0, 1, 2, 3].map(|i| [quad[i], quad[(i + 1) % 4]]);
    if inside(p, &edges) {
        return Some((0.0, p));
    }
    let mut best_dist = f32::MAX;
    let mut best_pt = quad[0];
    let mut longest = edges[0];
    let mut max_edge_len = 0.0_f32;
    for &[a, b] in &edges {
        let len = (b[0] - a[0]).hypot(b[1] - a[1]);
        if len > max_edge_len {
            max_edge_len = len;
            longest = [a, b];
        }
        let (q, d) = closest_point_on_segment(p, a, b);
        if d < best_dist {
            best_dist = d;
            best_pt = q;
        }
    }
    if best_dist > MAX_WALL_MATCH_DIST || max_edge_len < 1.0 {
        return None;
    }
    if max_edge_len <= 300.0 {
        return (best_dist <= MAX_SHORT_QUAD_DIST).then_some((best_dist, best_pt));
    }

    let along = [
        (longest[1][0] - longest[0][0]) / max_edge_len,
        (longest[1][1] - longest[0][1]) / max_edge_len,
    ];
    let across = [-along[1], along[0]];
    let mut u_min = f32::MAX;
    let mut u_max = f32::MIN;
    let mut v_min = f32::MAX;
    let mut v_max = f32::MIN;
    for &[x, y] in quad {
        let u = x * along[0] + y * along[1];
        let v = x * across[0] + y * across[1];
        u_min = u_min.min(u);
        u_max = u_max.max(u);
        v_min = v_min.min(v);
        v_max = v_max.max(v);
    }
    let pu = p[0] * along[0] + p[1] * along[1];
    let pv = p[0] * across[0] + p[1] * across[1];
    let along_overhang = (u_min - pu).max(pu - u_max).max(0.0);
    let across_offset = (v_min - pv).max(pv - v_max).max(0.0);
    if along_overhang > MAX_ALONG_OVERHANG || across_offset > MAX_WALL_MATCH_DIST {
        return None;
    }
    Some((best_dist, best_pt))
}

/// Maximum side length (mm) of a tiny pilaster hatch (`100x200`, `200x200`) that sits
/// embedded inside a masonry wall and should not block a pilaster label from snapping to its wall.
const MAX_EMBEDDED_PILASTER_SIDE: f32 = 260.0;

fn blocked_by_column(
    p: [f32; 2],
    q: [f32; 2],
    columns: &[(Vec<[[f32; 2]; 2]>, [f32; 4])],
    ignore_small_pilaster_hatch: bool,
) -> bool {
    if columns.is_empty() || (p[0] - q[0]).hypot(p[1] - q[1]) < 10.0 {
        return false;
    }
    let min_x = p[0].min(q[0]);
    let max_x = p[0].max(q[0]);
    let min_y = p[1].min(q[1]);
    let max_y = p[1].max(q[1]);
    for (edges, [l, b, r, t]) in columns {
        if *r < min_x || *l > max_x || *t < min_y || *b > max_y {
            continue;
        }
        if ignore_small_pilaster_hatch
            && (*r - *l) <= MAX_EMBEDDED_PILASTER_SIDE
            && (*t - *b) <= MAX_EMBEDDED_PILASTER_SIDE
        {
            continue;
        }
        for frac in [0.2_f32, 0.4, 0.6, 0.8] {
            let sample = [p[0] + (q[0] - p[0]) * frac, p[1] + (q[1] - p[1]) * frac];
            if inside(sample, edges) {
                return true;
            }
        }
    }
    false
}

pub(super) fn match_wall_kh(
    label: &PlanLabel,
    expected_width: Option<u32>,
    walls: &[TaggedWall],
    columns: &[(Vec<[[f32; 2]; 2]>, [f32; 4])],
) -> Option<String> {
    let probes = label.probes();
    let ignore_small_pilaster = label.kind == ElementKind::Pilaster;
    let find_best = |require_width: Option<u32>| -> Option<String> {
        let mut best: Option<(f32, String)> = None;
        for wall in walls {
            if let Some(w) = require_width {
                if wall.width != w {
                    continue;
                }
            }
            for quad in &wall.quads {
                for &probe in &probes {
                    let Some((dist, closest)) = quad_match_dist(probe, quad) else {
                        continue;
                    };
                    if blocked_by_column(probe, closest, columns, ignore_small_pilaster) {
                        continue;
                    }
                    // Lintels span openings (mild priority for openings); pilasters sit in solid
                    // masonry walls (mild priority for solid strips).
                    let score = match label.kind {
                        ElementKind::Lintel => if wall.opening { dist * 0.75 } else { dist },
                        ElementKind::Pilaster => if !wall.opening { dist * 0.85 } else { dist },
                    };
                    if best.as_ref().is_none_or(|(b, _)| score < *b) {
                        best = Some((score, format!("{}{}", wall.code, wall.width)));
                    }
                }
            }
        }
        best.map(|(_, kh)| kh)
    };

    if expected_width.is_some() {
        if let Some(kh) = find_best(expected_width) {
            return Some(kh);
        }
    }
    find_best(None)
}
