//! Wall heights: a label such as `D2(200x650)` names a width and a height, and the wall it lies on
//! or beside takes that height. The painted shapes, widths and openings stay as `paint` makes them.

use super::height_labels::parse_wall_height;
use super::{Edge, Painted, Symbol, Wall, paint_with_floor_spans, pieces, reaches, symbol};
use crate::core::dwg::{self, Drawing, Label};
use std::collections::VecDeque;

/// Clearance between a wall and a label, before allowing for text height, in millimetres.
const SIDE_REACH: f32 = 600.0;
/// How far a label may sit past the end of a wall along its length, in millimetres.
const END_OVERSHOOT: f32 = 300.0;
/// A label this close to a painted area lies on the wall, in millimetres.
const ON_MARGIN: f32 = 1.0;
/// Two candidates whose scores differ by no more than this are a tie, in millimetres.
const TIE_EPSILON: f32 = 5.0;
/// How nearly parallel the text must run to the wall: the cosine of the widest angle allowed (30°).
const ALIGN_COS: f32 = 0.866;
/// Tolerance for comparing jamb faces and classifying near-square pieces, in millimetres.
const JAMB_TOLERANCE: f32 = 1.0;
/// A wall piece must overlap a jamb by more than rounding noise to count, in millimetres.
const MIN_JAMB_OVERLAP: f32 = 1e-3;
/// A shorter break separates two walls (a separator); a height does not jump it.
const MIN_LINE_GAP: f32 = 100.0;
/// The longest break (balcony, column) a height jumps to reach the next wall of the same line.
const MAX_LINE_GAP: f32 = 6_000.0;

/// A wall that could carry a label, and how well it fits: 0 for a label lying on it, more for one
/// beside it, further away or hanging past its end.
struct Fit {
    wall: usize,
    score: f32,
}

fn aligned(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] * b[0] + a[1] * b[1]).abs() >= ALIGN_COS
}

/// Independently cut edges can round differently at large DWG coordinates.
fn contact_rounding(points: impl IntoIterator<Item = [f32; 2]>) -> f32 {
    let coordinate = points.into_iter().flatten().map(f32::abs).fold(0.0_f32, f32::max);
    (coordinate * f32::EPSILON).clamp(1e-3, JAMB_TOLERANCE)
}

/// The direction a painted piece runs in: its longest edge.
fn quad_axis(quad: &[[f32; 2]; 4]) -> Option<[f32; 2]> {
    let mut best = (0.0_f32, [0.0, 0.0]);
    for i in 0..4 {
        let (a, b) = (quad[i], quad[(i + 1) % 4]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let length = dx.hypot(dy);
        if length > best.0 {
            best = (length, [dx / length, dy / length]);
        }
    }
    (best.0 > 0.0).then_some(best.1)
}

/// How far `point` is from a painted piece: 0 inside it, else the nearest edge.
fn quad_distance(point: [f32; 2], quad: &[[f32; 2]; 4]) -> f32 {
    let outline = [0, 1, 2, 3].map(|i| [quad[i], quad[(i + 1) % 4]]);
    if dwg::inside(point, &outline) {
        return 0.0;
    }
    outline
        .iter()
        .map(|&[a, b]| super::point_to_segment_dist_sq(point, a, b).sqrt())
        .fold(f32::MAX, f32::min)
}

/// How well a label read at `at` with text direction `rotation` fits `wall` as a wall of `width`:
/// `None` when the wall is an opening, another width, turned away from the text, or too far from
/// the point.
fn fit(at: [f32; 2], rotation: f32, side_reach: f32, wall: &Wall, index: usize, width: u32) -> Option<Fit> {
    if wall.opening || wall.width != width {
        return None;
    }
    let (distance, nearest) = wall
        .quads
        .iter()
        .map(|quad| (quad_distance(at, quad), quad))
        .min_by(|a, b| a.0.total_cmp(&b.0))?;
    if distance <= ON_MARGIN {
        return Some(Fit { wall: index, score: 0.0 });
    }
    let axis = quad_axis(nearest)?;
    let along_text = [rotation.cos(), rotation.sin()];
    if !aligned(along_text, axis) {
        return None;
    }
    if distance > side_reach {
        return None;
    }
    let (low, high) = wall.quads.iter().flatten().fold((f32::MAX, f32::MIN), |(low, high), &p| {
        let along = p[0] * axis[0] + p[1] * axis[1];
        (low.min(along), high.max(along))
    });
    let along = at[0] * axis[0] + at[1] * axis[1];
    let overshoot = (low - along).max(along - high).max(0.0);
    (overshoot <= END_OVERSHOOT).then_some(Fit { wall: index, score: distance + overshoot })
}

/// A wall hatch wholly outside the region, with the direction and extent its longest edge gives it.
struct Outside {
    area: Vec<Edge>,
    axis: Option<[f32; 2]>,
    low: f32,
    high: f32,
}

impl Outside {
    fn new(area: Vec<Edge>) -> Self {
        let axis = area_axis(&area);
        let (low, high) = match axis {
            Some(axis) => area.iter().flatten().fold((f32::MAX, f32::MIN), |(low, high), &p| {
                let along = p[0] * axis[0] + p[1] * axis[1];
                (low.min(along), high.max(along))
            }),
            None => (0.0, 0.0),
        };
        Self { area, axis, low, high }
    }

    fn contains(&self, point: [f32; 2]) -> bool {
        dwg::inside(point, &self.area)
    }
}

/// The direction an area runs in: its longest edge.
fn area_axis(area: &[Edge]) -> Option<[f32; 2]> {
    let mut best = (0.0_f32, [0.0, 0.0]);
    for &[a, b] in area {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let length = dx.hypot(dy);
        if length > best.0 {
            best = (length, [dx / length, dy / length]);
        }
    }
    (best.0 > 0.0).then_some(best.1)
}

/// How far `point` is from an area: 0 inside it, else the nearest edge.
fn area_distance(point: [f32; 2], area: &[Edge]) -> f32 {
    if dwg::inside(point, area) {
        return 0.0;
    }
    area.iter()
        .map(|&[a, b]| super::point_to_segment_dist_sq(point, a, b).sqrt())
        .fold(f32::MAX, f32::min)
}

/// Whether a label read at `at` lies on `wall`: within `ON_MARGIN` of one of its painted pieces.
fn on_wall(at: [f32; 2], wall: &Wall) -> bool {
    wall.quads.iter().any(|quad| quad_distance(at, quad) <= ON_MARGIN)
}

/// How well a label read at `at` with text direction `rotation` fits a wall outside the region:
/// `None` when the wall is turned away from the text or too far from the point.
fn outside_fit(at: [f32; 2], rotation: f32, side_reach: f32, outside: &Outside) -> Option<f32> {
    let distance = area_distance(at, &outside.area);
    if distance <= ON_MARGIN {
        return Some(0.0);
    }
    let axis = outside.axis?;
    let along_text = [rotation.cos(), rotation.sin()];
    if !aligned(along_text, axis) {
        return None;
    }
    if distance > side_reach {
        return None;
    }
    let along = at[0] * axis[0] + at[1] * axis[1];
    let overshoot = (outside.low - along).max(along - outside.high).max(0.0);
    (overshoot <= END_OVERSHOOT).then_some(distance + overshoot)
}

/// The points a label is read at: its start, then the middle of the text estimated from the text
/// height, character count and rotation, as `lintels/wall_match.rs` does.
fn label_probes(label: &Label) -> [[f32; 2]; 2] {
    let chars = label.text.trim().chars().count() as f32;
    let length = (chars * label.height * 0.55).clamp(0.0, 2200.0);
    let mid = [
        label.at[0] + label.rotation.cos() * length * 0.5,
        label.at[1] + label.rotation.sin() * length * 0.5,
    ];
    [label.at, mid]
}

/// Wall hatches that lie wholly outside `region`: a label sitting on one of them belongs to that
/// other wall, not to any wall painted here.
fn outside_walls(drawing: &Drawing, region: &[[f32; 2]], symbols: &[Symbol]) -> Vec<Outside> {
    let mut out = Vec::new();
    for hatch in drawing.hatches.iter().filter(|h| symbols.contains(&symbol(drawing, h))) {
        for area in pieces(hatch) {
            if !reaches(&area, region) {
                out.push(Outside::new(area));
            }
        }
    }
    out
}

/// Whether `quad` touches the jamb edge of an opening from outside the opening cell: the piece
/// lies wholly on the outer side of the jamb, and one of its edges runs along the jamb within
/// tolerance and overlaps it with positive length. `far` picks the jamb at `length` ([2]-[3]);
/// otherwise the jamb at 0 ([0]-[1]).
fn touches_jamb(
    quad: &[[f32; 2]; 4],
    origin: [f32; 2],
    across: [f32; 2],
    ahead: [f32; 2],
    thickness: f32,
    length: f32,
    far: bool,
) -> bool {
    let rounding = contact_rounding(quad.iter().copied().chain([origin]));
    let local = |p: [f32; 2]| {
        let (x, y) = (p[0] - origin[0], p[1] - origin[1]);
        (x * across[0] + y * across[1], x * ahead[0] + y * ahead[1])
    };
    let points = quad.map(local);
    let (mut low_along, mut high_along) = (f32::MAX, f32::MIN);
    for &(_, along) in &points {
        low_along = low_along.min(along);
        high_along = high_along.max(along);
    }
    // The piece must lie wholly on the outer side of the opening cell.
    let outside = if far {
        low_along >= length - rounding
    } else {
        high_along <= rounding
    };
    if !outside {
        return false;
    }
    // A short jamb can be wider across the opening than it is long along the wall.
    let within_faces = points.iter().all(|&(side, _)| (-JAMB_TOLERANCE..=thickness + JAMB_TOLERANCE).contains(&side));
    if !within_faces && !quad_axis(quad).is_some_and(|axis| aligned(axis, ahead)) {
        return false;
    }
    // An edge of the piece must run along the jamb: both ends within tolerance of the jamb line,
    // and its projection onto the jamb must overlap with positive length.
    let jamb = if far { length } else { 0.0 };
    (0..4).any(|i| {
        let (side_a, along_a) = points[i];
        let (side_b, along_b) = points[(i + 1) % 4];
        if (along_a - jamb).abs() > rounding || (along_b - jamb).abs() > rounding {
            return false;
        }
        let (low_side, high_side) = (side_a.min(side_b), side_a.max(side_b));
        high_side.min(thickness) - low_side.max(0.0) > MIN_JAMB_OVERLAP
    })
}

/// The frame of an opening quad: its origin, across and ahead directions, thickness and length.
struct JambFrame {
    origin: [f32; 2],
    across: [f32; 2],
    ahead: [f32; 2],
    thickness: f32,
    length: f32,
}

impl JambFrame {
    fn of(opening: &Wall) -> Option<Self> {
        Self::from_quad(opening.quads.first()?)
    }

    fn from_quad(quad: &[[f32; 2]; 4]) -> Option<Self> {
        // `openings::Gap::quad` lays out [at(0,0), at(t,0), at(t,l), at(0,l)],
        // so [0]-[1] is the start jamb and [2]-[3] is the far jamb.
        let origin = quad[0];
        let (ax, ay) = (quad[1][0] - quad[0][0], quad[1][1] - quad[0][1]);
        let thickness = ax.hypot(ay);
        let end0 = [(quad[0][0] + quad[1][0]) * 0.5, (quad[0][1] + quad[1][1]) * 0.5];
        let end1 = [(quad[2][0] + quad[3][0]) * 0.5, (quad[2][1] + quad[3][1]) * 0.5];
        let (dx, dy) = (end1[0] - end0[0], end1[1] - end0[1]);
        let length = dx.hypot(dy);
        if thickness <= 0.0 || length <= 0.0 {
            return None;
        }
        Some(Self {
            origin,
            across: [ax / thickness, ay / thickness],
            ahead: [dx / length, dy / length],
            thickness,
            length,
        })
    }

    fn touches(&self, quad: &[[f32; 2]; 4], far: bool) -> bool {
        touches_jamb(quad, self.origin, self.across, self.ahead, self.thickness, self.length, far)
    }
}

/// The height an opening inherits from the walls of its own width that touch its two ends: the one
/// height they agree on, or the only height found; `None` when the ends disagree or none has one.
fn opening_height(opening: &Wall, walls: &[Wall], directions: &[Vec<[f32; 2]>]) -> Option<u32> {
    let frame = JambFrame::of(opening)?;
    let mut height = None;
    for (wall, axes) in walls.iter().zip(directions).filter(|(w, _)| !w.opening && w.width == opening.width) {
        if !axes.iter().any(|&axis| aligned(axis, frame.ahead)) {
            continue;
        }
        let touches = wall.quads.iter().any(|quad| frame.touches(quad, false) || frame.touches(quad, true));
        if !touches {
            continue;
        }
        let Some(h) = wall.height_mm else { continue };
        match height {
            None => height = Some(h),
            Some(existing) if existing != h => return None,
            Some(_) => {}
        }
    }
    height
}

/// The edges of a wall quad that can be its end edges: for a long piece, the edges across its
/// length; for a square or near-square piece, every edge, since the joint itself decides which way
/// it runs. Edge lengths within `JAMB_TOLERANCE` count as equal, so rotation, translation and f32
/// rounding do not change which edges are considered.
fn end_edges(quad: &[[f32; 2]; 4]) -> Vec<[[f32; 2]; 2]> {
    let edges: Vec<[[f32; 2]; 2]> = (0..4).map(|i| [quad[i], quad[(i + 1) % 4]]).collect();
    let length = |[a, b]: [[f32; 2]; 2]| (b[0] - a[0]).hypot(b[1] - a[1]);
    let max = edges.iter().map(|&e| length(e)).fold(0.0_f32, f32::max);
    if max < 1e-6 {
        return Vec::new();
    }
    let longest: Vec<[[f32; 2]; 2]> =
        edges.iter().copied().filter(|&e| length(e) >= max - JAMB_TOLERANCE).collect();
    // A square (or any quad whose longest edges are not all parallel) has no single length
    // direction: every edge can be an end edge, and the joint's material sides decide.
    let square = longest.len() > 2
        || longest.iter().enumerate().any(|(i, &[a, b])| {
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            longest.iter().skip(i + 1).any(|&[c, d]| {
                let (ex, ey) = (d[0] - c[0], d[1] - c[1]);
                let adjacent = [a, b]
                    .iter()
                    .any(|p| [c, d].iter().any(|q| (p[0] - q[0]).hypot(p[1] - q[1]) < JAMB_TOLERANCE));
                adjacent && (dx * ex + dy * ey).abs() < 0.5 * length([a, b]) * length([c, d])
            })
        });
    if square {
        return edges.into_iter().filter(|&e| length(e) >= 1e-6).collect();
    }
    let Some(axis) = quad_axis(quad) else { return Vec::new() };
    edges
        .into_iter()
        .filter(|&[a, b]| {
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let len = dx.hypot(dy);
            len >= 1e-6 && (dx * axis[0] + dy * axis[1]).abs() / len < 0.5
        })
        .collect()
}

/// Whether two edges share a line up to coordinate rounding and overlap with positive length.
fn edges_meet(a: [[f32; 2]; 2], b: [[f32; 2]; 2], different_widths: bool) -> bool {
    let rounding = contact_rounding(a.into_iter().chain(b));
    let [p, q] = a;
    let [r, s] = b;
    let (dx, dy) = (s[0] - r[0], s[1] - r[1]);
    let length = dx.hypot(dy);
    if length < 1e-6 {
        return false;
    }
    let dir = [dx / length, dy / length];
    let off_line = |point: [f32; 2], origin: [f32; 2], dir: [f32; 2]| {
        ((point[0] - origin[0]) * dir[1] - (point[1] - origin[1]) * dir[0]).abs()
    };
    if off_line(p, r, dir) > rounding || off_line(q, r, dir) > rounding {
        return false;
    }
    let (ex, ey) = (q[0] - p[0], q[1] - p[1]);
    let elength = ex.hypot(ey);
    if elength < 1e-6 {
        return false;
    }
    let edir = [ex / elength, ey / elength];
    if off_line(r, p, edir) > rounding || off_line(s, p, edir) > rounding {
        return false;
    }
    let along = |point: [f32; 2]| (point[0] - r[0]) * dir[0] + (point[1] - r[1]) * dir[1];
    let (a0, a1) = (along(p), along(q));
    let overlap = a0.max(a1).min(length) - a0.min(a1).max(0.0);
    overlap > MIN_JAMB_OVERLAP && (!different_widths || overlap + rounding >= length.min(elength))
}

/// Which side of the line through `origin` along `dir` the material of `quad` lies on: `Some(1)`
/// or `Some(-1)` when every corner more than `JAMB_TOLERANCE` off the line is on that side, `None`
/// when the quad straddles the line or has no material that far from it.
fn material_side(quad: &[[f32; 2]; 4], origin: [f32; 2], dir: [f32; 2]) -> Option<i8> {
    let normal = [-dir[1], dir[0]];
    let mut side = 0_i8;
    for &p in quad {
        let distance = (p[0] - origin[0]) * normal[0] + (p[1] - origin[1]) * normal[1];
        if distance.abs() <= JAMB_TOLERANCE {
            continue;
        }
        let sign = if distance > 0.0 { 1 } else { -1 };
        if side != 0 && side != sign {
            return None;
        }
        side = sign;
    }
    (side != 0).then_some(side)
}

/// Whether two wall quads meet end to end: an end edge of each shares a line up to rounding,
/// overlaps with positive length, and the two quads' material lies on opposite
/// sides of that line.
fn joint_axis(a: &[[f32; 2]; 4], b: &[[f32; 2]; 4], different_widths: bool) -> Option<[f32; 2]> {
    let ends_a = end_edges(a);
    let ends_b = end_edges(b);
    ends_a.iter().find_map(|&edge_a| {
        ends_b.iter().find_map(|&edge_b| {
            if !edges_meet(edge_a, edge_b, different_widths) {
                return None;
            }
            let [r, s] = edge_b;
            let (dx, dy) = (s[0] - r[0], s[1] - r[1]);
            let length = dx.hypot(dy);
            if length < 1e-6 {
                return None;
            }
            let dir = [dx / length, dy / length];
            match (material_side(a, r, dir), material_side(b, r, dir)) {
                (Some(side_a), Some(side_b)) if side_a != side_b => Some([-dir[1], dir[0]]),
                _ => None,
            }
        })
    })
}

struct WallLink {
    wall: usize,
    axis: [f32; 2],
    crosses_break: bool,
}

/// How far a piece reaches along `axis`.
fn span(quad: &[[f32; 2]; 4], [x, y]: [f32; 2]) -> (f32, f32) {
    quad.iter()
        .map(|p| p[0] * x + p[1] * y)
        .fold((f32::MAX, f32::MIN), |(low, high), v| (low.min(v), high.max(v)))
}

/// Whether a piece runs along `axis`: at least as long that way as it is across.
fn runs_along(quad: &[[f32; 2]; 4], axis: [f32; 2]) -> bool {
    let (along, side) = (span(quad, axis), span(quad, [-axis[1], axis[0]]));
    along.1 - along.0 >= side.1 - side.0 - JAMB_TOLERANCE
}

/// The direction two pieces lie along when they are on one line with a break between them: both run
/// that way, their thicknesses overlap by at least half, the break is `MIN_LINE_GAP` to
/// `MAX_LINE_GAP`, and no other wall of that line stands in it. Walls crossing the line do not count.
fn line_axis(a: &[[f32; 2]; 4], b: &[[f32; 2]; 4], walls: &[Wall]) -> Option<[f32; 2]> {
    [quad_axis(a), quad_axis(b)].into_iter().flatten().find(|&axis| {
        if !runs_along(a, axis) || !runs_along(b, axis) {
            return false;
        }
        let normal = [-axis[1], axis[0]];
        let (along_a, along_b) = (span(a, axis), span(b, axis));
        let (side_a, side_b) = (span(a, normal), span(b, normal));
        let thickness = (side_a.1 - side_a.0).min(side_b.1 - side_b.0);
        let side = (side_a.0.max(side_b.0), side_a.1.min(side_b.1));
        let gap = (along_a.1.min(along_b.1), along_a.0.max(along_b.0));
        side.1 - side.0 >= thickness / 2.0
            && (MIN_LINE_GAP..=MAX_LINE_GAP).contains(&(gap.1 - gap.0))
            && !walls.iter().filter(|wall| !wall.opening).flat_map(|wall| &wall.quads).any(|quad| {
                let (along, across) = (span(quad, axis), span(quad, normal));
                along.0 < gap.1 - JAMB_TOLERANCE
                    && along.1 > gap.0 + JAMB_TOLERANCE
                    && across.0 < side.1 - JAMB_TOLERANCE
                    && across.1 > side.0 + JAMB_TOLERANCE
                    && runs_along(quad, axis)
            })
    })
}

fn wall_neighbours(walls: &[Wall], floor_spans: &[[[f32; 2]; 4]]) -> Vec<Vec<WallLink>> {
    let mut neighbours: Vec<Vec<_>> = (0..walls.len()).map(|_| Vec::new()).collect();
    let mut link = |a: usize, b: usize, axis, crosses_break| {
        neighbours[a].push(WallLink { wall: b, axis, crosses_break });
        neighbours[b].push(WallLink { wall: a, axis, crosses_break });
    };
    let solids: Vec<_> = walls.iter().enumerate().filter(|(_, wall)| !wall.opening).collect();
    for (i, &(a, wall)) in solids.iter().enumerate() {
        for &(b, other) in &solids[i + 1..] {
            let different_widths = wall.width != other.width;
            for axis in wall.quads.iter().flat_map(|a| other.quads.iter().filter_map(|b| joint_axis(a, b, different_widths))) {
                link(a, b, axis, false);
            }
            // Ranked like a floor span, so a source reached without a break wins.
            for axis in wall.quads.iter().flat_map(|a| other.quads.iter().filter_map(|b| line_axis(a, b, walls))) {
                link(a, b, axis, true);
            }
        }
    }
    let openings = walls.iter().filter(|wall| wall.opening)
        .filter_map(|wall| JambFrame::of(wall).map(|frame| (frame, Some(wall.width))));
    let floors = floor_spans.iter().filter_map(JambFrame::from_quad).map(|frame| (frame, None));
    for (frame, width) in openings.chain(floors) {
        let mut near = Vec::new();
        let mut far = Vec::new();
        for &(i, wall) in solids.iter().filter(|(_, wall)| width.is_none_or(|w| wall.width == w)) {
            if wall.quads.iter().any(|quad| frame.touches(quad, false)) {
                near.push(i);
            }
            if wall.quads.iter().any(|quad| frame.touches(quad, true)) {
                far.push(i);
            }
        }
        for &a in &near {
            for &b in &far {
                if a != b {
                    link(a, b, frame.ahead, width.is_none());
                }
            }
        }
    }
    neighbours
}

/// Each label can reach unlabeled walls along its axis, stopping at the next labeled wall.
fn inherit_wall_heights(
    walls: &mut [Wall], labels: &[Vec<(u32, [f32; 2])>], floor_spans: &[[[f32; 2]; 4]],
) -> Vec<Vec<[f32; 2]>> {
    let neighbours = wall_neighbours(walls, floor_spans);
    let mut received = vec![Vec::new(); walls.len()];
    let mut best = vec![usize::MAX; walls.len()];
    let mut visited = vec![(0, 0); walls.len()];
    let mut pass = 0;
    for (start, own) in labels.iter().enumerate() {
        let Some(&(height, _)) = own.first() else { continue };
        if own.iter().any(|&(other, _)| other != height) {
            continue;
        }
        for &(height, direction) in own {
            pass += 1;
            let mut pending = VecDeque::from([(start, 0)]);
            visited[start] = (pass, 0);
            while let Some((current, floors)) = pending.pop_front() {
                if visited[current] != (pass, floors) {
                    continue;
                }
                // Prefer a source on the same wall run to a code across a break.
                if floors < best[current] {
                    best[current] = floors;
                    received[current].clear();
                }
                if floors == best[current] {
                    received[current].push((height, direction));
                }
                for edge in &neighbours[current] {
                    let next = edge.wall;
                    let count = floors + usize::from(edge.crosses_break);
                    let (seen, previous) = visited[next];
                    if (seen == pass && previous <= count) || !labels[next].is_empty() || !aligned(direction, edge.axis) {
                        continue;
                    }
                    visited[next] = (pass, count);
                    if edge.crosses_break {
                        pending.push_back((next, count));
                    } else {
                        pending.push_front((next, count));
                    }
                }
            }
        }
    }
    walls.iter_mut().zip(received).map(|(wall, sources)| {
        wall.height_mm = sources.first().map(|&(height, _)| height)
            .filter(|&first| sources.iter().all(|&(height, _)| height == first));
        sources.into_iter().map(|(_, direction)| direction).collect()
    }).collect()
}

/// Width painting can group both arms of an elbow into one wall. Give those arms separate heights.
fn crosses_directions(wall: &Wall) -> bool {
    if wall.opening || wall.quads.len() < 2 {
        return false;
    }
    let mut axes = wall.quads.iter().filter_map(quad_axis);
    axes.next().is_some_and(|first| axes.any(|axis| !aligned(first, axis)))
}

/// The wall a label is written against when no wall of its width takes it: a 100 wall can carry a
/// code such as `D8(200x400)`. The wall must run with the text, within the text height of it, and
/// be the only best one.
fn other_width_wall(label: &Label, walls: &[Wall]) -> Option<usize> {
    for at in label_probes(label) {
        let fits: Vec<Fit> = walls
            .iter()
            .enumerate()
            .filter_map(|(i, wall)| fit(at, label.rotation, label.height.max(0.0), wall, i, wall.width))
            .collect();
        if let Some(best) = fits.iter().min_by(|a, b| a.score.total_cmp(&b.score)) {
            let tied = fits.iter().any(|f| f.wall != best.wall && (f.score - best.score).abs() <= TIE_EPSILON);
            return (!tied).then_some(best.wall);
        }
    }
    None
}

/// The extents of a piece along and across `axis`, if it is a rectangle turned that way.
fn rect(quad: &[[f32; 2]; 4], axis: [f32; 2]) -> Option<((f32, f32), (f32, f32))> {
    let (along, side) = (span(quad, axis), span(quad, [-axis[1], axis[0]]));
    let on_end = |v: f32, (low, high): (f32, f32)| (v - low).abs() <= JAMB_TOLERANCE || (v - high).abs() <= JAMB_TOLERANCE;
    quad.iter()
        .all(|p| on_end(p[0] * axis[0] + p[1] * axis[1], along) && on_end(p[1] * axis[0] - p[0] * axis[1], side))
        .then_some((along, side))
}

/// The rectangle with these extents along and across `axis`.
fn rect_quad([x, y]: [f32; 2], along: (f32, f32), side: (f32, f32)) -> [[f32; 2]; 4] {
    [(along.0, side.0), (along.1, side.0), (along.1, side.1), (along.0, side.1)]
        .map(|(a, s)| [a * x - s * y, a * y + s * x])
}

/// Rejoins rectangles that share a whole edge: cutting a hatch into slabs must not leave the end
/// of a leg as a piece of its own, which would read as running the other way.
fn rejoin(mut quads: Vec<[[f32; 2]; 4]>) -> Vec<[[f32; 2]; 4]> {
    let same = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() <= JAMB_TOLERANCE && (a.1 - b.1).abs() <= JAMB_TOLERANCE;
    let next = |a: (f32, f32), b: (f32, f32)| (a.1 - b.0).abs() <= JAMB_TOLERANCE || (b.1 - a.0).abs() <= JAMB_TOLERANCE;
    let join = |a: &[[f32; 2]; 4], b: &[[f32; 2]; 4]| {
        let axis = quad_axis(a)?;
        let ((a_along, a_side), (b_along, b_side)) = (rect(a, axis)?, rect(b, axis)?);
        let cover = |a: (f32, f32), b: (f32, f32)| (a.0.min(b.0), a.1.max(b.1));
        ((same(a_along, b_along) && next(a_side, b_side)) || (same(a_side, b_side) && next(a_along, b_along)))
            .then(|| rect_quad(axis, cover(a_along, b_along), cover(a_side, b_side)))
    };
    let mut i = 0;
    while i < quads.len() {
        match (i + 1..quads.len()).find_map(|j| join(&quads[i], &quads[j]).map(|quad| (j, quad))) {
            Some((j, quad)) => {
                quads[i] = quad;
                quads.remove(j);
                i = 0;
            }
            None => i += 1,
        }
    }
    quads
}

/// At an L corner the split gives the corner square to one leg. Where that leg has no height and
/// no hatch outline is drawn between the square and the other leg, the other leg's colour runs on
/// to the outer corner.
fn fill_corners(walls: &mut [Wall], areas: &[Vec<Edge>]) {
    let solid = |wall: &Wall| !wall.opening;
    for i in 0..walls.len() {
        if !solid(&walls[i]) || walls[i].height_mm.is_none() {
            continue;
        }
        for piece in walls[i].quads.clone() {
            let Some(axis) = quad_axis(&piece) else { continue };
            let Some((along, side)) = rect(&piece, axis) else { continue };
            if along.1 - along.0 <= side.1 - side.0 + JAMB_TOLERANCE {
                continue;
            }
            for j in 0..walls.len() {
                if j == i || !solid(&walls[j]) || walls[j].height_mm.is_some() {
                    continue;
                }
                for k in 0..walls[j].quads.len() {
                    let Some((leg_along, leg_side)) = rect(&walls[j].quads[k], axis) else { continue };
                    if leg_side.1 - leg_side.0 <= leg_along.1 - leg_along.0 + JAMB_TOLERANCE {
                        continue;
                    }
                    // The end of the run that meets the leg's side, and the way out through it.
                    let (end, out) = if (along.1 - leg_along.0).abs() <= JAMB_TOLERANCE {
                        (along.1, 1.0)
                    } else if (along.0 - leg_along.1).abs() <= JAMB_TOLERANCE {
                        (along.0, -1.0)
                    } else {
                        continue;
                    };
                    // The leg ends level with one face of the run and carries on past the other.
                    let rest = if (leg_side.0 - side.0).abs() <= JAMB_TOLERANCE && leg_side.1 > side.1 + JAMB_TOLERANCE {
                        (side.1, leg_side.1)
                    } else if (leg_side.1 - side.1).abs() <= JAMB_TOLERANCE && leg_side.0 < side.0 - JAMB_TOLERANCE {
                        (leg_side.0, side.0)
                    } else {
                        continue;
                    };
                    let middle = (side.0 + side.1) / 2.0;
                    let at = |a: f32| [a * axis[0] - middle * axis[1], a * axis[1] + middle * axis[0]];
                    let (inside, beyond) = (at(end - out), at(end + out));
                    if !areas.iter().any(|area| dwg::inside(inside, area) && dwg::inside(beyond, area)) {
                        continue;
                    }
                    walls[j].quads[k] = rect_quad(axis, leg_along, rest);
                    walls[i].quads.push(rect_quad(axis, leg_along, side));
                }
            }
        }
    }
}

/// The walls of `region` painted as `paint` does, each also carrying the height its label gives it.
/// A label lying on a wall settles it, whatever way its text runs. A wall of the label's width is
/// preferred; with none, the label goes to the wall it is written against (`other_width_wall`). A label beside a wall within `SIDE_REACH`
/// plus its text height, and within `END_OVERSHOOT`, does too, unless a wall outside the region
/// fits it as well or better. When
/// the start of the text has no candidate, the middle of the text is tried as well. A label with
/// two near-tied candidates, or two labels giving one wall different heights, leave it undetermined
/// (`None`). Unlabeled pieces inherit along the label direction through end-to-end joins and
/// successive openings. A floor span can pass a height while all of its geometry stays unpainted,
/// and so can any other break up to `MAX_LINE_GAP` in one straight line of wall.
/// Openings keep the width flow and inherit the height of the walls of their own width that touch
/// their two ends, when those ends agree on one height or only one has a height.
pub fn paint_by_height(drawing: &Drawing, region: &[[f32; 2]], symbols: &[Symbol]) -> Painted {
    let mut floor_spans = Vec::new();
    let mut painted = paint_with_floor_spans(drawing, region, symbols, &mut floor_spans);
    let mut groups = Vec::with_capacity(painted.walls.len());
    for wall in std::mem::take(&mut painted.walls) {
        if crosses_directions(&wall) {
            let quads = rejoin(wall.quads);
            groups.push(quads.len());
            painted.walls.extend(quads.into_iter().map(|quad| Wall { quads: vec![quad], width: wall.width, opening: wall.opening, height_mm: None }));
        } else {
            groups.push(1);
            painted.walls.push(wall);
        }
    }
    let outside = outside_walls(drawing, region, symbols);
    let mut found = vec![Vec::new(); painted.walls.len()];
    for label in &drawing.labels {
        let Some((width, height)) = parse_wall_height(&label.text) else { continue };
        let source = (height, [label.rotation.cos(), label.rotation.sin()]);
        let side_reach = SIDE_REACH + label.height.max(0.0);
        // Set once the label has a wall, or is ambiguous or another wall's: no second try then.
        let mut settled = false;
        for at in label_probes(label) {
            if outside.iter().any(|area| area.contains(at)) {
                settled = true;
                break;
            }
            // A label lying on a painted wall belongs to that wall, before text direction or neighbours.
            let direct: Vec<usize> = painted
                .walls
                .iter()
                .enumerate()
                .filter(|(_, wall)| !wall.opening && on_wall(at, wall))
                .map(|(i, _)| i)
                .collect();
            if !direct.is_empty() {
                let matching: Vec<usize> = direct
                    .into_iter()
                    .filter(|&i| painted.walls[i].width == width)
                    .collect();
                if matching.len() == 1 {
                    found[matching[0]].push(source);
                }
                settled = !matching.is_empty();
                // No matching width: left to the second try below.
                // More than one matching wall: ambiguous, leave undetermined.
                break;
            }
            let fits: Vec<Fit> = painted
                .walls
                .iter()
                .enumerate()
                .filter_map(|(i, wall)| fit(at, label.rotation, side_reach, wall, i, width))
                .collect();
            let Some(best) = fits.iter().min_by(|a, b| a.score.total_cmp(&b.score)) else { continue };
            let tied = fits
                .iter()
                .any(|other| other.wall != best.wall && (other.score - best.score).abs() <= TIE_EPSILON);
            if tied {
                settled = true;
                break;
            }
            // A wall outside the region that fits as well or better takes the label instead.
            if outside
                .iter()
                .filter_map(|area| outside_fit(at, label.rotation, side_reach, area))
                .any(|score| score <= best.score + TIE_EPSILON)
            {
                settled = true;
                break;
            }
            found[best.wall].push(source);
            settled = true;
            break;
        }
        if !settled {
            if let Some(wall) = other_width_wall(label, &painted.walls) {
                found[wall].push(source);
            }
        }
    }
    let directions = inherit_wall_heights(&mut painted.walls, &found, &floor_spans);
    for i in 0..painted.walls.len() {
        if painted.walls[i].opening {
            painted.walls[i].height_mm = opening_height(&painted.walls[i], &painted.walls, &directions);
        }
    }
    let areas: Vec<Vec<Edge>> = drawing
        .hatches
        .iter()
        .filter(|hatch| symbols.contains(&symbol(drawing, hatch)))
        .flat_map(pieces)
        .collect();
    fill_corners(&mut painted.walls, &areas);
    // Keep the original width grouping wherever all of its pieces take the same height.
    let mut walls = std::mem::take(&mut painted.walls).into_iter();
    for count in groups {
        let mut first = walls.next().expect("first piece in each group");
        let rest = count - 1;
        if walls.as_slice()[..rest].iter().all(|part| part.height_mm == first.height_mm) {
            first.quads.extend(walls.by_ref().take(rest).flat_map(|part| part.quads));
            painted.walls.push(first);
        } else {
            painted.walls.push(first);
            painted.walls.extend(walls.by_ref().take(rest));
        }
    }
    painted
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::toTuong::paint;
    use crate::core::dwg::{HatchArea, Segment};

    const REGION: [[f32; 2]; 4] = [[-500.0, -500.0], [5000.0, -500.0], [5000.0, 5000.0], [-500.0, 5000.0]];

    fn rectangle(x: f32, y: f32, w: f32, h: f32) -> Vec<Edge> {
        let p = [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
        (0..4).map(|i| [p[i], p[(i + 1) % 4]]).collect()
    }

    fn hatch(loops: Vec<Vec<Edge>>) -> HatchArea {
        HatchArea { layer: 0, pattern: "ANSI31".into(), loops }
    }

    fn symbol() -> Symbol {
        Symbol { layer: "TUONG".into(), pattern: "ANSI31".into() }
    }

    fn label(at: [f32; 2], rotation: f32, text: &str) -> Label {
        Label { at, height: 200.0, rotation, text: text.into(), layer: 0 }
    }

    fn drawing(hatches: Vec<HatchArea>, labels: Vec<Label>, segments: Vec<Segment>) -> Drawing {
        Drawing {
            paint: Vec::new(),
            hatches,
            segments,
            labels,
            fills: Vec::new(),
            layers: vec!["TUONG".into()],
            bounds: [0.0; 4],
            skipped: 0,
            truncated: false,
            missing: Vec::new(),
            xrefs: Vec::new(),
            layer_colours: Vec::new(),
        }
    }

    fn heights(painted: &Painted) -> Vec<Option<u32>> {
        painted.walls.iter().map(|w| w.height_mm).collect()
    }

    #[test]
    fn a_height_follows_the_label_direction_and_stops_at_a_corner() {
        let corners = [[0.0, 0.0], [1600.0, 0.0], [1600.0, 1400.0], [1400.0, 1400.0], [1400.0, 200.0], [0.0, 200.0]];
        for rotation in [0.0_f32, std::f32::consts::FRAC_PI_2] {
            let turn = |[x, y]: [f32; 2]| {
                [2000.0 + x * rotation.cos() - y * rotation.sin(), 500.0 + x * rotation.sin() + y * rotation.cos()]
            };
            let elbow = (0..corners.len()).map(|i| [turn(corners[i]), turn(corners[(i + 1) % corners.len()])]).collect();
            let preceding = rectangle(-1400.0, 0.0, 1000.0, 200.0).into_iter().map(|edge| edge.map(turn)).collect();
            let d = drawing(
                vec![hatch(vec![preceding]), hatch(vec![elbow])],
                vec![label(turn([-900.0, 100.0]), rotation, "D1(200x650)")],
                vec![Segment { from: turn([-400.0, 100.0]), to: turn([0.0, 100.0]), layer: 0, gap: 0.0 }],
            );
            let painted = paint_by_height(&d, &REGION, &[symbol()]);
            for (point, expected) in [([-200.0, 100.0], Some(650)), ([500.0, 100.0], Some(650)), ([1500.0, 900.0], None)] {
                let wall = painted.walls.iter().find(|w| on_wall(turn(point), w)).expect("painted piece");
                assert_eq!(wall.height_mm, expected, "point {point:?}, rotation {rotation}");
            }
        }
    }

    #[test]
    fn a_corner_piece_does_not_pass_its_inherited_height_to_a_perpendicular_opening() {
        let d = drawing(
            vec![
                hatch(vec![rectangle(0.0, 0.0, 1000.0, 200.0)]),
                hatch(vec![rectangle(1000.0, 0.0, 200.0, 200.0)]),
                hatch(vec![rectangle(1000.0, 900.0, 200.0, 1000.0)]),
            ],
            vec![label([500.0, -100.0], 0.0, "D1(200x650)")],
            vec![Segment { from: [1100.0, 200.0], to: [1100.0, 900.0], layer: 0, gap: 0.0 }],
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(painted.walls.iter().filter(|wall| wall.opening).count(), 1);
        assert_eq!(heights(&painted), [Some(650), Some(650), None, None]);
    }

    #[test]
    fn a_short_jamb_inherits_across_an_opening_in_the_same_direction() {
        let d = drawing(
            vec![
                hatch(vec![rectangle(0.0, 0.0, 1000.0, 200.0)]),
                hatch(vec![rectangle(1400.0, 0.0, 100.0, 200.0)]),
            ],
            vec![label([500.0, 100.0], 0.0, "D1(200x650)")],
            vec![Segment { from: [1000.0, 100.0], to: [1400.0, 100.0], layer: 0, gap: 0.0 }],
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(painted.walls.iter().filter(|wall| wall.opening).count(), 1);
        assert_eq!(heights(&painted), [Some(650), Some(650), Some(650)]);
    }

    #[test]
    fn a_label_on_a_200_wall_gives_its_height() {
        let d = drawing(
            vec![hatch(vec![rectangle(0.0, 0.0, 3000.0, 200.0)])],
            vec![label([1500.0, 100.0], 0.0, "D2(200x650)")],
            Vec::new(),
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(painted.walls.len(), 1);
        assert_eq!(painted.walls[0].width, 200);
        assert_eq!(painted.walls[0].height_mm, Some(650));
    }

    #[test]
    fn two_200_segments_keep_their_own_heights() {
        let d = drawing(
            vec![hatch(vec![rectangle(0.0, 0.0, 3000.0, 200.0), rectangle(0.0, 1000.0, 3000.0, 200.0)])],
            vec![label([1500.0, 100.0], 0.0, "D2(200x650)"), label([1500.0, 1100.0], 0.0, "D2(200x900)")],
            Vec::new(),
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(heights(&painted), [Some(650), Some(900)]);
    }

    #[test]
    fn a_rotated_label_matches_the_wall_it_runs_along() {
        let (sin, cos) = 0.5_f32.sin_cos();
        let turn = |[x, y]: [f32; 2]| [x * cos - y * sin, x * sin + y * cos];
        let turned: Vec<Edge> = rectangle(0.0, 0.0, 3000.0, 200.0)
            .into_iter()
            .map(|[a, b]| [turn(a), turn(b)])
            .collect();
        let d = drawing(
            vec![hatch(vec![rectangle(0.0, 0.0, 200.0, 3000.0), turned])],
            vec![
                label([100.0, 1500.0], std::f32::consts::FRAC_PI_2, "D2(200x650)"),
                label(turn([1500.0, 100.0]), 0.5, "D2(200x900)"),
            ],
            Vec::new(),
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(heights(&painted), [Some(650), Some(900)]);
    }

    #[test]
    fn a_label_below_a_wall_can_match_within_its_text_height_allowance() {
        let d = drawing(
            vec![hatch(vec![rectangle(0.0, 0.0, 4000.0, 200.0)])],
            vec![label([1400.0, -770.0], 0.0, "D1(200x650)")],
            Vec::new(),
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(heights(&painted), [Some(650)]);
    }

    #[test]
    fn a_far_label_is_not_matched() {
        let d = drawing(
            vec![hatch(vec![rectangle(0.0, 0.0, 3000.0, 200.0)])],
            vec![label([1500.0, 2000.0], 0.0, "D2(200x650)"), label([6000.0, 100.0], 0.0, "D2(200x650)")],
            Vec::new(),
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(heights(&painted), [None]);
    }

    #[test]
    fn a_label_against_a_wall_of_another_width_gives_its_height() {
        let d = drawing(
            vec![hatch(vec![rectangle(0.0, 0.0, 3000.0, 200.0), rectangle(0.0, 1000.0, 3000.0, 100.0)])],
            vec![label([1500.0, 100.0], 0.0, "D1(100x900)"), label([1500.0, 1050.0], 0.0, "D2(200x650)")],
            Vec::new(),
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(painted.walls.iter().map(|w| w.width).collect::<Vec<_>>(), [200, 100]);
        assert_eq!(heights(&painted), [Some(900), Some(650)]);
    }

    #[test]
    fn two_adjacent_candidates_leave_the_height_undetermined() {
        let d = drawing(
            vec![hatch(vec![rectangle(0.0, 0.0, 3000.0, 200.0), rectangle(0.0, 600.0, 3000.0, 200.0)])],
            vec![label([1500.0, 400.0], 0.0, "D2(200x650)")],
            Vec::new(),
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(heights(&painted), [None, None]);
    }

    #[test]
    fn a_label_on_a_wall_outside_the_region_is_not_matched() {
        let region = [[-500.0, -500.0], [5000.0, -500.0], [5000.0, 300.0], [-500.0, 300.0]];
        let loops = || vec![rectangle(0.0, 0.0, 3000.0, 200.0), rectangle(0.0, 400.0, 3000.0, 200.0)];
        // The label sits on the wall outside the region, 300 mm from the one inside it.
        let d = drawing(vec![hatch(loops())], vec![label([1500.0, 500.0], 0.0, "D2(200x650)")], Vec::new());
        let painted = paint_by_height(&d, &region, &[symbol()]);
        assert_eq!(painted.walls.len(), 1);
        assert_eq!(painted.walls[0].height_mm, None);
        // The same label on the wall inside the region is read.
        let d = drawing(vec![hatch(loops())], vec![label([1500.0, 100.0], 0.0, "D2(200x650)")], Vec::new());
        let painted = paint_by_height(&d, &region, &[symbol()]);
        assert_eq!(painted.walls.len(), 1);
        assert_eq!(painted.walls[0].height_mm, Some(650));
    }

    #[test]
    fn two_conflicting_heights_on_one_segment_leave_it_undetermined() {
        let d = drawing(
            vec![hatch(vec![rectangle(0.0, 0.0, 3000.0, 200.0)])],
            vec![label([500.0, 100.0], 0.0, "D2(200x650)"), label([2500.0, 100.0], 0.0, "D2(200x900)")],
            Vec::new(),
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(heights(&painted), [None]);
        // The same height twice settles it.
        let d = drawing(
            vec![hatch(vec![rectangle(0.0, 0.0, 3000.0, 200.0)])],
            vec![label([500.0, 100.0], 0.0, "D2(200x650)"), label([2500.0, 100.0], 0.0, "D2(200x650)")],
            Vec::new(),
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(heights(&painted), [Some(650)]);
    }

    #[test]
    fn openings_keep_the_width_flow_and_inherit_the_adjacent_height() {
        let d = drawing(
            vec![hatch(vec![rectangle(0.0, 0.0, 1000.0, 200.0), rectangle(1400.0, 0.0, 1000.0, 200.0)])],
            vec![label([500.0, 100.0], 0.0, "D2(200x650)"), label([1200.0, 100.0], 0.0, "D2(200x900)")],
            vec![Segment { from: [1000.0, 100.0], to: [1400.0, 100.0], layer: 0, gap: 0.0 }],
        );
        let by_width = paint(&d, &REGION, &[symbol()]);
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        let shape = |p: &Painted| -> Vec<(u32, bool, Vec<[[f32; 2]; 4]>)> {
            p.walls.iter().map(|w| (w.width, w.opening, w.quads.clone())).collect()
        };
        assert_eq!(shape(&painted), shape(&by_width));
        assert_eq!(painted.other, by_width.other);
        assert!(by_width.walls.iter().all(|w| w.height_mm.is_none()));
        let opening = painted.walls.iter().find(|w| w.opening).expect("door opening");
        assert_eq!(opening.width, 200);
        // The opening takes the height of the left wall it touches; the right wall inherits it
        // across the opening. The label over the door is between the two walls, so neither wall
        // takes it.
        assert_eq!(opening.height_mm, Some(650));
        let walls: Vec<Option<u32>> = painted.walls.iter().filter(|w| !w.opening).map(|w| w.height_mm).collect();
        assert_eq!(walls, [Some(650), Some(650)]);
    }

    #[test]
    fn an_opening_inherits_a_height_both_ends_agree_on() {
        let d = drawing(
            vec![hatch(vec![rectangle(0.0, 0.0, 1000.0, 200.0), rectangle(1400.0, 0.0, 1000.0, 200.0)])],
            vec![label([500.0, 100.0], 0.0, "D2(200x650)"), label([1900.0, 100.0], 0.0, "D2(200x650)")],
            vec![Segment { from: [1000.0, 100.0], to: [1400.0, 100.0], layer: 0, gap: 0.0 }],
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        let opening = painted.walls.iter().find(|w| w.opening).expect("door opening");
        assert_eq!(opening.height_mm, Some(650));
        let walls: Vec<Option<u32>> = painted.walls.iter().filter(|w| !w.opening).map(|w| w.height_mm).collect();
        assert_eq!(walls, [Some(650), Some(650)]);
    }

    #[test]
    fn an_opening_whose_ends_disagree_keeps_no_height() {
        let d = drawing(
            vec![hatch(vec![rectangle(0.0, 0.0, 1000.0, 200.0), rectangle(1400.0, 0.0, 1000.0, 200.0)])],
            vec![label([500.0, 100.0], 0.0, "D2(200x650)"), label([1900.0, 100.0], 0.0, "D2(200x900)")],
            vec![Segment { from: [1000.0, 100.0], to: [1400.0, 100.0], layer: 0, gap: 0.0 }],
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        let opening = painted.walls.iter().find(|w| w.opening).expect("door opening");
        assert_eq!(opening.height_mm, None);
        let walls: Vec<Option<u32>> = painted.walls.iter().filter(|w| !w.opening).map(|w| w.height_mm).collect();
        assert_eq!(walls, [Some(650), Some(900)]);
    }

    #[test]
    fn a_nearby_wall_of_the_same_width_does_not_give_its_height_to_the_opening() {
        let d = drawing(
            vec![hatch(vec![
                rectangle(0.0, 0.0, 1000.0, 200.0),
                rectangle(1400.0, 0.0, 1000.0, 200.0),
                rectangle(1400.0, 400.0, 1000.0, 200.0),
            ])],
            vec![label([1900.0, 500.0], 0.0, "D2(200x650)")],
            vec![Segment { from: [1000.0, 100.0], to: [1400.0, 100.0], layer: 0, gap: 0.0 }],
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        let opening = painted.walls.iter().find(|w| w.opening).expect("door opening");
        assert_eq!(opening.height_mm, None);
        let walls: Vec<Option<u32>> = painted.walls.iter().filter(|w| !w.opening).map(|w| w.height_mm).collect();
        assert_eq!(walls, [None, None, Some(650)]);
    }

    #[test]
    fn a_label_on_a_crossing_wall_stays_with_the_wall_it_lies_on() {
        let d = drawing(
            vec![hatch(vec![
                rectangle(0.0, 0.0, 3000.0, 200.0),
                rectangle(800.0, 250.0, 200.0, 2500.0),
            ])],
            vec![label([900.0, 400.0], 0.0, "D2(200x650)")],
            Vec::new(),
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(painted.walls.len(), 2);
        assert_eq!(heights(&painted), [None, Some(650)]);
    }

    #[test]
    fn a_label_on_a_wall_of_another_width_stays_with_that_wall() {
        let d = drawing(
            vec![hatch(vec![
                rectangle(0.0, 0.0, 3000.0, 200.0),
                rectangle(0.0, 300.0, 3000.0, 100.0),
            ])],
            vec![label([1500.0, 350.0], 0.0, "D2(200x650)")],
            Vec::new(),
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(painted.walls.len(), 2);
        assert_eq!(heights(&painted), [None, Some(650)]);
    }

    #[test]
    fn a_label_beside_a_wall_outside_the_region_is_not_given_to_the_wall_inside() {
        let region = [[-500.0, -500.0], [5000.0, -500.0], [5000.0, 300.0], [-500.0, 300.0]];
        let loops = || vec![rectangle(0.0, 0.0, 3000.0, 200.0), rectangle(0.0, 400.0, 3000.0, 200.0)];
        // The label sits 20 mm below the wall outside the region, 180 mm above the one inside it.
        let d = drawing(vec![hatch(loops())], vec![label([1500.0, 380.0], 0.0, "D2(200x650)")], Vec::new());
        let painted = paint_by_height(&d, &region, &[symbol()]);
        assert_eq!(painted.walls.len(), 1);
        assert_eq!(painted.walls[0].height_mm, None);
        // A label just outside the region but clearly nearer the painted wall still matches it.
        let d = drawing(
            vec![hatch(vec![rectangle(0.0, 0.0, 3000.0, 200.0), rectangle(0.0, 500.0, 3000.0, 200.0)])],
            vec![label([1500.0, 320.0], 0.0, "D2(200x650)")],
            Vec::new(),
        );
        let painted = paint_by_height(&d, &region, &[symbol()]);
        assert_eq!(painted.walls.len(), 1);
        assert_eq!(painted.walls[0].height_mm, Some(650));
    }

    #[test]
    fn a_label_between_two_walls_matches_the_wall_under_its_middle() {
        let d = drawing(
            vec![hatch(vec![rectangle(0.0, 0.0, 1000.0, 200.0), rectangle(2200.0, 0.0, 1200.0, 200.0)])],
            vec![Label { height: 250.0, ..label([1600.0, 205.0], 0.0, "D2(200x650)") }],
            vec![Segment { from: [1000.0, 100.0], to: [2200.0, 100.0], layer: 0, gap: 0.0 }],
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        let walls: Vec<(u32, bool, Option<u32>)> =
            painted.walls.iter().map(|w| (w.width, w.opening, w.height_mm)).collect();
        assert_eq!(walls, [(200, false, Some(650)), (200, false, Some(650)), (200, true, Some(650))]);
    }

    #[test]
    fn a_label_offset_above_an_opening_sets_the_height_of_the_adjacent_walls() {
        let d = drawing(
            vec![hatch(vec![
                rectangle(0.0, 0.0, 1000.0, 200.0),
                rectangle(2160.0, 0.0, 1200.0, 200.0),
            ])],
            vec![Label { height: 180.0, ..label([1400.0, 700.0], 0.0, "D2(200x650)") }],
            vec![Segment { from: [1000.0, 100.0], to: [2160.0, 100.0], layer: 0, gap: 0.0 }],
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(painted.walls.iter().filter(|wall| wall.opening).count(), 1);
        assert_eq!(heights(&painted), [Some(650), Some(650), Some(650)]);
    }

    #[test]
    fn a_rotated_label_matches_the_wall_under_its_middle() {
        let d = drawing(
            vec![hatch(vec![rectangle(0.0, 0.0, 200.0, 1000.0)])],
            vec![label([300.0, -450.0], std::f32::consts::FRAC_PI_2, "D2(200x650)")],
            Vec::new(),
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(heights(&painted), [Some(650)]);
    }

    #[test]
    fn a_middle_point_near_a_wall_outside_the_region_is_not_given_to_the_wall_inside() {
        let region = [[-500.0, -500.0], [5000.0, -500.0], [5000.0, 300.0], [-500.0, 300.0]];
        let d = drawing(
            vec![hatch(vec![rectangle(2200.0, 0.0, 1200.0, 200.0), rectangle(2200.0, 400.0, 1200.0, 200.0)])],
            vec![Label { height: 250.0, ..label([1600.0, 395.0], 0.0, "D2(200x650)") }],
            Vec::new(),
        );
        let painted = paint_by_height(&d, &region, &[symbol()]);
        assert_eq!(painted.walls.len(), 1);
        assert_eq!(painted.walls[0].height_mm, None);
    }

    #[test]
    fn a_thin_strip_before_a_wall_keeps_one_height_on_the_line() {
        let d = drawing(
            vec![
                hatch(vec![rectangle(0.0, 0.0, 1000.0, 200.0), rectangle(1412.0, 0.0, 1000.0, 200.0)]),
                HatchArea {
                    layer: 0,
                    pattern: "SOLID".into(),
                    loops: vec![rectangle(1400.0, 0.0, 12.0, 200.0)],
                },
            ],
            vec![label([1900.0, 100.0], 0.0, "D2(200x650)")],
            vec![
                Segment { from: [1000.0, 50.0], to: [1400.0, 50.0], layer: 0, gap: 0.0 },
                Segment { from: [1000.0, 150.0], to: [1400.0, 150.0], layer: 0, gap: 0.0 },
            ],
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        let opening = painted.walls.iter().find(|w| w.opening).expect("door opening");
        assert_eq!(opening.height_mm, Some(650));
        let walls: Vec<Option<u32>> = painted.walls.iter().filter(|w| !w.opening).map(|w| w.height_mm).collect();
        assert_eq!(walls, [Some(650), Some(650)]);
    }

    #[test]
    fn an_opening_inherits_the_height_of_a_wall_touching_its_right_end() {
        let d = drawing(
            vec![hatch(vec![rectangle(0.0, 0.0, 1000.0, 200.0), rectangle(1400.0, 0.0, 1000.0, 200.0)])],
            vec![label([1900.0, 100.0], 0.0, "D2(200x650)")],
            vec![Segment { from: [1000.0, 100.0], to: [1400.0, 100.0], layer: 0, gap: 0.0 }],
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        let opening = painted.walls.iter().find(|w| w.opening).expect("door opening");
        assert_eq!(opening.height_mm, Some(650));
        let walls: Vec<Option<u32>> = painted.walls.iter().filter(|w| !w.opening).map(|w| w.height_mm).collect();
        assert_eq!(walls, [Some(650), Some(650)]);
    }

    #[test]
    fn a_wall_touching_only_a_corner_does_not_give_its_height_to_the_opening() {
        let d = drawing(
            vec![hatch(vec![
                rectangle(0.0, 0.0, 1000.0, 200.0),
                rectangle(1400.0, 0.0, 1000.0, 200.0),
                rectangle(1400.0, 200.0, 200.0, 1000.0),
            ])],
            vec![label([1500.0, 700.0], 0.0, "D2(200x650)")],
            vec![Segment { from: [1000.0, 100.0], to: [1400.0, 100.0], layer: 0, gap: 0.0 }],
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        let opening = painted.walls.iter().find(|w| w.opening).expect("door opening");
        assert_eq!(opening.height_mm, None);
        let walls: Vec<Option<u32>> = painted.walls.iter().filter(|w| !w.opening).map(|w| w.height_mm).collect();
        assert_eq!(walls, [None, None, Some(650)]);
    }

    #[test]
    fn a_wall_beside_the_side_face_of_an_opening_does_not_give_its_height() {
        let d = drawing(
            vec![hatch(vec![
                rectangle(0.0, 0.0, 1000.0, 200.0),
                rectangle(2000.0, 0.0, 1000.0, 200.0),
                rectangle(1000.0, 200.0, 200.0, 200.0),
            ])],
            vec![label([1100.0, 300.0], 0.0, "D2(200x650)")],
            vec![Segment { from: [1000.0, 100.0], to: [2000.0, 100.0], layer: 0, gap: 0.0 }],
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        let opening = painted.walls.iter().find(|w| w.opening).expect("door opening");
        assert_eq!(opening.height_mm, None);
        let walls: Vec<Option<u32>> = painted.walls.iter().filter(|w| !w.opening).map(|w| w.height_mm).collect();
        assert_eq!(walls, [None, None, Some(650)]);
    }

    #[test]
    fn a_slanted_wall_touching_only_a_corner_does_not_give_its_height_to_the_opening() {
        let opening = Wall {
            width: 200,
            opening: true,
            quads: vec![[[1000.0, 0.0], [1000.0, 200.0], [1400.0, 200.0], [1400.0, 0.0]]],
            height_mm: None,
        };
        let wall = |quad: [[f32; 2]; 4]| Wall {
            width: 200,
            opening: false,
            quads: vec![quad],
            height_mm: Some(650),
        };
        // The quad touches the far jamb only at [1400, 100].
        let corner = wall([[1400.0, 100.0], [1500.0, 0.0], [1700.0, 200.0], [1600.0, 300.0]]);
        assert_eq!(opening_height(&opening, &[corner], &[vec![[1.0, 0.0]]]), None);
        // Its projections on both axes cross the jamb, but no edge touches it.
        let crossing = wall([[1400.0, 240.0], [1500.0, 140.0], [1700.0, 340.0], [1600.0, 440.0]]);
        assert_eq!(opening_height(&opening, &[crossing], &[vec![[1.0, 0.0]]]), None);
    }

    #[test]
    fn a_wall_piece_without_a_label_inherits_the_height_of_the_piece_it_joins() {
        let d = drawing(
            vec![hatch(vec![rectangle(0.0, 0.0, 1000.0, 200.0), rectangle(1000.0, 0.0, 1000.0, 200.0)])],
            vec![label([1500.0, 100.0], 0.0, "D10(200x650)")],
            Vec::new(),
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(heights(&painted), [Some(650), Some(650)]);
    }

    #[test]
    fn a_wall_piece_with_its_own_label_keeps_its_height_when_joined() {
        let d = drawing(
            vec![hatch(vec![rectangle(0.0, 0.0, 1000.0, 200.0), rectangle(1000.0, 0.0, 1000.0, 200.0)])],
            vec![label([500.0, 100.0], 0.0, "D10(200x650)"), label([1500.0, 100.0], 0.0, "D10(200x900)")],
            Vec::new(),
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(heights(&painted), [Some(650), Some(900)]);
    }

    #[test]
    fn a_wall_piece_with_conflicting_labels_does_not_inherit() {
        let d = drawing(
            vec![hatch(vec![
                rectangle(0.0, 0.0, 1000.0, 200.0),
                rectangle(1000.0, 0.0, 1000.0, 200.0),
                rectangle(2000.0, 0.0, 1000.0, 200.0),
            ])],
            vec![
                label([500.0, 100.0], 0.0, "D10(200x650)"),
                label([1500.0, 100.0], 0.0, "D10(200x650)"),
                label([1500.0, 100.0], 0.0, "D10(200x900)"),
            ],
            Vec::new(),
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(heights(&painted), [Some(650), None, None]);
    }

    #[test]
    fn a_wall_piece_with_two_inheritance_sources_of_different_heights_stays_undetermined() {
        let d = drawing(
            vec![hatch(vec![
                rectangle(0.0, 0.0, 1000.0, 200.0),
                rectangle(1000.0, 0.0, 1000.0, 200.0),
                rectangle(2000.0, 0.0, 1000.0, 200.0),
            ])],
            vec![label([500.0, 100.0], 0.0, "D10(200x650)"), label([2500.0, 100.0], 0.0, "D10(200x900)")],
            Vec::new(),
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(heights(&painted), [Some(650), None, Some(900)]);
    }

    #[test]
    fn a_wall_piece_with_two_inheritance_sources_of_the_same_height_takes_it() {
        let d = drawing(
            vec![hatch(vec![
                rectangle(0.0, 0.0, 1000.0, 200.0),
                rectangle(1000.0, 0.0, 1000.0, 200.0),
                rectangle(2000.0, 0.0, 1000.0, 200.0),
            ])],
            vec![label([500.0, 100.0], 0.0, "D10(200x650)"), label([2500.0, 100.0], 0.0, "D10(200x650)")],
            Vec::new(),
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(heights(&painted), [Some(650), Some(650), Some(650)]);
    }

    #[test]
    fn a_wall_piece_inherits_the_height_and_keeps_its_width() {
        let d = drawing(
            vec![hatch(vec![rectangle(0.0, 0.0, 1000.0, 200.0), rectangle(1000.0, 0.0, 1000.0, 100.0)])],
            vec![label([500.0, 100.0], 0.0, "D10(200x650)")],
            Vec::new(),
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(painted.walls.iter().map(|w| w.width).collect::<Vec<_>>(), [200, 100]);
        assert_eq!(heights(&painted), [Some(650), Some(650)]);
    }

    #[test]
    fn a_wall_piece_touching_only_a_corner_does_not_inherit_the_height() {
        let d = drawing(
            vec![hatch(vec![rectangle(0.0, 0.0, 1000.0, 200.0), rectangle(1000.0, 200.0, 1000.0, 200.0)])],
            vec![label([500.0, 100.0], 0.0, "D10(200x650)")],
            Vec::new(),
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(heights(&painted), [Some(650), None]);
    }

    #[test]
    fn a_wall_piece_along_the_side_face_does_not_inherit_the_height() {
        let d = drawing(
            vec![hatch(vec![rectangle(0.0, 0.0, 1000.0, 200.0), rectangle(0.0, 200.0, 1000.0, 200.0)])],
            vec![label([500.0, 100.0], 0.0, "D10(200x650)")],
            Vec::new(),
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(heights(&painted), [Some(650), None]);
    }

    #[test]
    fn a_wall_piece_across_a_12_mm_gap_does_not_inherit_the_height() {
        let d = drawing(
            vec![hatch(vec![rectangle(0.0, 0.0, 1000.0, 200.0), rectangle(1012.0, 0.0, 1000.0, 200.0)])],
            vec![label([500.0, 100.0], 0.0, "D10(200x650)")],
            Vec::new(),
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(heights(&painted), [Some(650), None]);
    }

    #[test]
    fn a_height_jumps_a_break_but_not_a_separator() {
        for gap in [0.5, 1200.0] {
            let d = drawing(
                vec![hatch(vec![rectangle(0.0, 0.0, 1000.0, 200.0), rectangle(1000.0 + gap, 0.0, 1000.0, 200.0)])],
                vec![label([500.0, 100.0], 0.0, "D10(200x650)")],
                Vec::new(),
            );
            let by_width = paint(&d, &REGION, &[symbol()]);
            let by_height = paint_by_height(&d, &REGION, &[symbol()]);
            assert_eq!(by_width.walls.len(), 2);
            assert!(by_width.walls.iter().all(|wall| !wall.opening));
            assert_eq!(by_height.walls.len(), by_width.walls.len());
            for (width, height) in by_width.walls.iter().zip(&by_height.walls) {
                assert_eq!((&width.quads, width.opening), (&height.quads, height.opening));
            }
            let next = (gap >= MIN_LINE_GAP).then_some(650);
            assert_eq!(heights(&by_height), [Some(650), next], "gap {gap} mm");
        }
    }

    #[test]
    fn a_tiled_passage_stays_empty_in_both_paint_modes() {
        let line = |from, to, layer| Segment { from, to, layer, gap: 0.0 };
        let mut d = drawing(
            vec![hatch(vec![rectangle(0.0, 0.0, 1000.0, 200.0), rectangle(3500.0, 0.0, 1000.0, 200.0)])],
            vec![label([500.0, 100.0], 0.0, "D1(200x650)")],
            vec![
                line([600.0, 0.0], [4000.0, 0.0], 1),
                line([1000.0, 100.0], [3500.0, 100.0], 2),
                line([1600.0, 100.0], [1600.0, 1000.0], 2),
                line([2200.0, 100.0], [2200.0, 1000.0], 2),
                line([2800.0, 100.0], [2800.0, 1000.0], 2),
            ],
        );
        let by_width = paint(&d, &REGION, &[symbol()]);
        let by_height = paint_by_height(&d, &REGION, &[symbol()]);
        assert!(by_width.walls.iter().all(|wall| !wall.opening));
        // The passage stays unpainted; the wall past it is on the same line.
        assert_eq!(heights(&by_height), [Some(650), Some(650)]);

        // A single sill on the wall face must still work when floor joints are drawn nearby.
        for sill in [0.0, 50.0] {
            d.segments[0] = line([1000.0, sill], [3500.0, sill], 1);
            let by_width = paint(&d, &REGION, &[symbol()]);
            let by_height = paint_by_height(&d, &REGION, &[symbol()]);
            assert_eq!(by_width.walls.iter().filter(|wall| wall.opening).count(), 1, "sill at {sill}");
            assert_eq!(heights(&by_height), [Some(650), Some(650), Some(650)]);
        }
    }

    #[test]
    fn a_floor_edge_duplicated_on_a_wall_layer_is_not_an_opening() {
        let line = |y, layer| Segment { from: [1000.0, y], to: [3500.0, y], layer, gap: 0.0 };
        let mut d = drawing(
            vec![hatch(vec![rectangle(0.0, 0.0, 1000.0, 200.0), rectangle(3500.0, 0.0, 1000.0, 200.0)])],
            vec![label([500.0, 100.0], 0.0, "D1(200x650)")],
            vec![line(0.0, 1), line(100.0, 1), line(100.0, 2), line(0.0, 3)],
        );
        d.layers.extend(["2. NÉT THẤY SÀN", "hatch san", "TT200_S180"].map(str::to_owned));
        assert!(paint(&d, &REGION, &[symbol()]).walls.iter().all(|wall| !wall.opening));
        assert_eq!(heights(&paint_by_height(&d, &REGION, &[symbol()])), [Some(650), Some(650)]);

        d.segments.push(line(50.0, 0));
        assert_eq!(heights(&paint_by_height(&d, &REGION, &[symbol()])), [Some(650), Some(650), Some(650)]);
    }

    #[test]
    fn a_floor_span_leaves_a_gap_and_passes_height_to_both_wall_widths() {
        let mut d = drawing(
            vec![hatch(vec![
                rectangle(0.0, 0.0, 1000.0, 200.0),
                rectangle(3500.0, 0.0, 400.0, 100.0),
                rectangle(3900.0, 0.0, 800.0, 200.0),
            ])],
            vec![label([500.0, 100.0], 0.0, "D1(200x650)")],
            vec![Segment { from: [1000.0, 50.0], to: [3500.0, 50.0], layer: 1, gap: 0.0 }],
        );
        d.layers.push("2. NÉT THẤY SÀN".into());
        let base = paint(&d, &REGION, &[symbol()]);
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(base.walls.len(), 3);
        assert_eq!(painted.walls.iter().map(|w| w.width).collect::<Vec<_>>(), [200, 100, 200]);
        assert_eq!(heights(&painted), [Some(650), Some(650), Some(650)]);
        for (width, height) in base.walls.iter().zip(&painted.walls) {
            assert_eq!(width.quads, height.quads);
            assert!(!height.opening);
        }

        d.labels.push(label([4400.0, 100.0], 0.0, "D2(200x900)"));
        assert_eq!(heights(&paint_by_height(&d, &REGION, &[symbol()])), [Some(650), Some(900), Some(900)]);
    }

    #[test]
    fn a_wall_piece_inherits_across_an_opening_from_the_opposite_jamb() {
        let d = drawing(
            vec![hatch(vec![
                rectangle(0.0, 0.0, 1000.0, 200.0),
                rectangle(1400.0, 0.0, 1000.0, 200.0),
                rectangle(2800.0, 0.0, 1000.0, 200.0),
            ])],
            vec![label([1900.0, 100.0], 0.0, "D10(200x650)")],
            vec![
                Segment { from: [1000.0, 100.0], to: [1400.0, 100.0], layer: 0, gap: 0.0 },
                Segment { from: [2400.0, 100.0], to: [2800.0, 100.0], layer: 0, gap: 0.0 },
            ],
        );
        let by_width = paint(&d, &REGION, &[symbol()]);
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        let shape = |p: &Painted| -> Vec<(u32, bool, Vec<[[f32; 2]; 4]>)> {
            p.walls.iter().map(|w| (w.width, w.opening, w.quads.clone())).collect()
        };
        assert_eq!(shape(&painted), shape(&by_width));
        assert_eq!(painted.other, by_width.other);
        assert!(by_width.walls.iter().all(|w| w.height_mm.is_none()));
        let openings: Vec<Option<u32>> = painted.walls.iter().filter(|w| w.opening).map(|w| w.height_mm).collect();
        assert_eq!(openings, [Some(650), Some(650)]);
        let walls: Vec<Option<u32>> = painted.walls.iter().filter(|w| !w.opening).map(|w| w.height_mm).collect();
        assert_eq!(walls, [Some(650), Some(650), Some(650)]);
    }

    #[test]
    fn an_opening_between_different_codes_keeps_no_height_and_the_walls_keep_theirs() {
        let d = drawing(
            vec![hatch(vec![rectangle(0.0, 0.0, 1000.0, 200.0), rectangle(1400.0, 0.0, 1000.0, 200.0)])],
            vec![label([500.0, 100.0], 0.0, "D10(200x650)"), label([1900.0, 100.0], 0.0, "D10(200x900)")],
            vec![Segment { from: [1000.0, 100.0], to: [1400.0, 100.0], layer: 0, gap: 0.0 }],
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        let opening = painted.walls.iter().find(|w| w.opening).expect("door opening");
        assert_eq!(opening.height_mm, None);
        let walls: Vec<Option<u32>> = painted.walls.iter().filter(|w| !w.opening).map(|w| w.height_mm).collect();
        assert_eq!(walls, [Some(650), Some(900)]);
    }

    #[test]
    fn a_wall_piece_with_conflicting_direct_and_opening_sources_stays_undetermined() {
        let d = drawing(
            vec![hatch(vec![
                rectangle(0.0, 0.0, 1000.0, 200.0),
                rectangle(1000.0, 0.0, 1000.0, 200.0),
                rectangle(2400.0, 0.0, 1000.0, 200.0),
            ])],
            vec![label([500.0, 100.0], 0.0, "D10(200x900)"), label([2900.0, 100.0], 0.0, "D10(200x650)")],
            vec![Segment { from: [2000.0, 100.0], to: [2400.0, 100.0], layer: 0, gap: 0.0 }],
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        let opening = painted.walls.iter().find(|w| w.opening).expect("door opening");
        assert_eq!(opening.height_mm, Some(650));
        let walls: Vec<Option<u32>> = painted.walls.iter().filter(|w| !w.opening).map(|w| w.height_mm).collect();
        assert_eq!(walls, [Some(900), None, Some(650)]);
    }

    #[test]
    fn a_vertical_wall_run_keeps_its_height_through_two_openings() {
        let mut d = drawing(
            vec![hatch(vec![
                rectangle(0.0, 0.0, 200.0, 1000.0),
                rectangle(0.0, 1400.0, 200.0, 1000.0),
                rectangle(0.0, 2800.0, 200.0, 1000.0),
            ])],
            vec![label([100.0, 500.0], std::f32::consts::FRAC_PI_2, "D4(200x650)")],
            vec![
                Segment { from: [100.0, 1000.0], to: [100.0, 1400.0], layer: 0, gap: 0.0 },
                Segment { from: [100.0, 2400.0], to: [100.0, 2800.0], layer: 0, gap: 0.0 },
            ],
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(painted.walls.iter().filter(|w| w.opening).count(), 2);
        assert_eq!(heights(&painted), [Some(650); 5]);

        d.labels.push(label([100.0, 3300.0], std::f32::consts::FRAC_PI_2, "D5(200x900)"));
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        let walls: Vec<Option<u32>> = painted.walls.iter().filter(|w| !w.opening).map(|w| w.height_mm).collect();
        assert_eq!(walls, [Some(650), None, Some(900)]);
    }

    #[test]
    fn a_height_jumps_a_break_to_the_next_wall_of_the_same_line() {
        // A balcony: nothing drawn between the walls. The third wall is on another line.
        let d = drawing(
            vec![hatch(vec![
                rectangle(0.0, 0.0, 1000.0, 200.0),
                rectangle(4000.0, 0.0, 1000.0, 100.0),
                rectangle(4000.0, 1500.0, 1000.0, 200.0),
            ])],
            vec![label([500.0, 100.0], 0.0, "D1(200x650)")],
            Vec::new(),
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(heights(&painted), [Some(650), Some(650), None]);
    }

    #[test]
    fn a_height_does_not_jump_a_break_longer_than_the_limit() {
        let d = drawing(
            vec![hatch(vec![rectangle(0.0, 0.0, 1000.0, 200.0), rectangle(7500.0, 0.0, 1000.0, 200.0)])],
            vec![label([500.0, 100.0], 0.0, "D1(200x650)")],
            Vec::new(),
        );
        let wide = [[-500.0, -500.0], [10000.0, -500.0], [10000.0, 500.0], [-500.0, 500.0]];
        let painted = paint_by_height(&d, &wide, &[symbol()]);
        assert_eq!(heights(&painted), [Some(650), None]);
    }

    #[test]
    fn a_label_of_another_width_away_from_the_wall_is_not_matched() {
        let d = drawing(
            vec![hatch(vec![rectangle(0.0, 0.0, 2000.0, 100.0)])],
            vec![label([800.0, 500.0], 0.0, "D8(200x400)")],
            Vec::new(),
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(heights(&painted), [None]);
    }

    /// The painted rectangles that end up with `height`.
    fn painted_with(painted: &Painted, height: Option<u32>) -> Vec<[f32; 4]> {
        let mut found: Vec<[f32; 4]> = painted
            .walls
            .iter()
            .filter(|w| w.height_mm == height)
            .flat_map(|w| &w.quads)
            .map(|q| {
                let x = span(q, [1.0, 0.0]);
                let y = span(q, [0.0, 1.0]);
                [x.0, x.1, y.0, y.1].map(f32::round)
            })
            .collect();
        found.sort_by(|a, b| a.partial_cmp(b).unwrap());
        found
    }

    #[test]
    fn a_height_runs_to_the_outer_corner_of_an_l_drawn_as_one_hatch() {
        let l_shape = [[0.0, 0.0], [700.0, 0.0], [700.0, 1200.0], [500.0, 1200.0], [500.0, 200.0], [0.0, 200.0]];
        let outline = (0..6).map(|i| [l_shape[i], l_shape[(i + 1) % 6]]).collect();
        let d = drawing(vec![hatch(vec![outline])], vec![label([250.0, 100.0], 0.0, "D1(200x650)")], Vec::new());
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(painted_with(&painted, Some(650)), [[0.0, 500.0, 0.0, 200.0], [500.0, 700.0, 0.0, 200.0]]);
        assert_eq!(painted_with(&painted, None), [[500.0, 700.0, 200.0, 1200.0]]);
    }

    #[test]
    fn a_height_stops_at_the_outline_of_a_leg_drawn_as_its_own_hatch() {
        // The leg owns the corner; the vertex at y 100 makes the split cut the corner in two.
        let leg = [[1800.0, -600.0], [3000.0, -600.0], [3000.0, -500.0], [2000.0, -500.0], [2000.0, 200.0], [1800.0, 200.0]];
        let outline = (0..6).map(|i| [leg[i], leg[(i + 1) % 6]]).collect();
        let d = drawing(
            vec![hatch(vec![rectangle(0.0, 0.0, 1800.0, 200.0)]), hatch(vec![outline])],
            vec![label([800.0, 100.0], 0.0, "D1(200x650)")],
            Vec::new(),
        );
        let wide = [[-500.0, -900.0], [5000.0, -900.0], [5000.0, 900.0], [-500.0, 900.0]];
        let painted = paint_by_height(&d, &wide, &[symbol()]);
        assert_eq!(painted_with(&painted, Some(650)), [[0.0, 1800.0, 0.0, 200.0]]);
    }

    #[test]
    fn a_square_piece_inherits_the_height_of_the_long_piece_it_joins() {
        let d = drawing(
            vec![
                hatch(vec![rectangle(0.0, 0.0, 1000.0, 200.0)]),
                hatch(vec![rectangle(1000.0, 0.0, 200.0, 200.0)]),
            ],
            vec![label([500.0, 100.0], 0.0, "D10(200x650)")],
            Vec::new(),
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(heights(&painted), [Some(650), Some(650)]);
        // The same joint turned upright gives the same result.
        let mut d = drawing(
            vec![
                hatch(vec![rectangle(0.0, 0.0, 200.0, 1000.0)]),
                hatch(vec![rectangle(0.0, 1000.0, 200.0, 200.0)]),
            ],
            vec![label([100.0, 500.0], 0.0, "D10(200x650)")],
            Vec::new(),
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(heights(&painted), [Some(650), None]);

        d.labels[0].rotation = std::f32::consts::FRAC_PI_2;
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(heights(&painted), [Some(650), Some(650)]);
    }

    #[test]
    fn an_overlapping_piece_on_the_same_side_does_not_inherit_the_height() {
        let d = drawing(
            vec![
                hatch(vec![rectangle(0.0, 0.0, 1000.0, 200.0)]),
                hatch(vec![rectangle(0.0, 0.0, 450.0, 200.0)]),
            ],
            vec![label([750.0, 100.0], 0.0, "D10(200x650)")],
            Vec::new(),
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(heights(&painted), [Some(650), None]);
    }

    #[test]
    fn a_near_square_piece_inherits_the_height_of_the_long_piece_it_joins() {
        let d = drawing(
            vec![
                hatch(vec![rectangle(0.0, 0.0, 1000.0, 200.0)]),
                hatch(vec![rectangle(1000.0, 0.0, 199.9, 200.0)]),
            ],
            vec![label([500.0, 100.0], 0.0, "D10(200x650)")],
            Vec::new(),
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(painted.walls.iter().map(|w| w.width).collect::<Vec<_>>(), [200, 200]);
        assert_eq!(heights(&painted), [Some(650), Some(650)]);
    }

    #[test]
    fn a_rotated_and_translated_square_piece_inherits_the_height_of_the_long_piece_it_joins() {
        let (sin, cos) = 0.37_f32.sin_cos();
        let turn = |[x, y]: [f32; 2]| [100000.0 + x * cos - y * sin, 100000.0 + x * sin + y * cos];
        let turned = |loops: Vec<Vec<Edge>>| -> Vec<Vec<Edge>> {
            loops
                .into_iter()
                .map(|edges| edges.into_iter().map(|[a, b]| [turn(a), turn(b)]).collect())
                .collect()
        };
        let region: Vec<[f32; 2]> = REGION.iter().map(|&p| turn(p)).collect();
        let d = drawing(
            vec![
                hatch(turned(vec![rectangle(0.0, 0.0, 1000.0, 200.0)])),
                hatch(turned(vec![rectangle(1000.0, 0.0, 200.0, 200.0)])),
            ],
            vec![label(turn([500.0, 100.0]), 0.37, "D10(200x650)")],
            Vec::new(),
        );
        let painted = paint_by_height(&d, &region, &[symbol()]);
        assert_eq!(heights(&painted), [Some(650), Some(650)]);
    }
}
