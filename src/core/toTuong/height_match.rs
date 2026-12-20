//! Wall heights: a label such as `D2(200x650)` names a width and a height, and the wall it lies on
//! or beside takes that height. The painted shapes, widths and openings stay as `paint` makes them.

use super::height_labels::parse_wall_height;
use super::{Edge, Painted, Symbol, Wall, paint, pieces, reaches, symbol};
use crate::core::dwg::{self, Drawing, Label};

/// How far a label may sit from a wall's painted area and still count as beside it, in millimetres.
const SIDE_REACH: f32 = 400.0;
/// How far a label may sit past the end of a wall along its length, in millimetres.
const END_OVERSHOOT: f32 = 300.0;
/// A label this close to a painted area lies on the wall, in millimetres.
const ON_MARGIN: f32 = 1.0;
/// Two candidates whose scores differ by no more than this are a tie, in millimetres.
const TIE_EPSILON: f32 = 5.0;
/// How nearly parallel the text must run to the wall: the cosine of the widest angle allowed (30°).
const ALIGN_COS: f32 = 0.866;
/// How close a wall piece must come to an opening's jamb to touch it, in millimetres.
const JAMB_TOLERANCE: f32 = 1.0;
/// A wall piece must overlap a jamb by more than rounding noise to count, in millimetres.
const MIN_JAMB_OVERLAP: f32 = 1e-3;

/// A wall that could carry a label, and how well it fits: 0 for a label lying on it, more for one
/// beside it, further away or hanging past its end.
struct Fit {
    wall: usize,
    score: f32,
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
fn fit(at: [f32; 2], rotation: f32, wall: &Wall, index: usize, width: u32) -> Option<Fit> {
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
    if (along_text[0] * axis[0] + along_text[1] * axis[1]).abs() < ALIGN_COS {
        return None;
    }
    if distance > SIDE_REACH {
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
fn outside_fit(at: [f32; 2], rotation: f32, outside: &Outside) -> Option<f32> {
    let distance = area_distance(at, &outside.area);
    if distance <= ON_MARGIN {
        return Some(0.0);
    }
    let axis = outside.axis?;
    let along_text = [rotation.cos(), rotation.sin()];
    if (along_text[0] * axis[0] + along_text[1] * axis[1]).abs() < ALIGN_COS {
        return None;
    }
    if distance > SIDE_REACH {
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
        low_along >= length - JAMB_TOLERANCE
    } else {
        high_along <= JAMB_TOLERANCE
    };
    if !outside {
        return false;
    }
    // An edge of the piece must run along the jamb: both ends within tolerance of the jamb line,
    // and its projection onto the jamb must overlap with positive length.
    let jamb = if far { length } else { 0.0 };
    (0..4).any(|i| {
        let (side_a, along_a) = points[i];
        let (side_b, along_b) = points[(i + 1) % 4];
        if (along_a - jamb).abs() > JAMB_TOLERANCE || (along_b - jamb).abs() > JAMB_TOLERANCE {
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
        let quad = opening.quads.first()?;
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
fn opening_height(opening: &Wall, walls: &[Wall]) -> Option<u32> {
    let frame = JambFrame::of(opening)?;
    let mut height = None;
    for wall in walls.iter().filter(|w| !w.opening && w.width == opening.width) {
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

/// Whether two edges lie on the same line within `JAMB_TOLERANCE` and overlap with positive length.
fn edges_meet(a: [[f32; 2]; 2], b: [[f32; 2]; 2]) -> bool {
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
    if off_line(p, r, dir) > JAMB_TOLERANCE || off_line(q, r, dir) > JAMB_TOLERANCE {
        return false;
    }
    let (ex, ey) = (q[0] - p[0], q[1] - p[1]);
    let elength = ex.hypot(ey);
    if elength < 1e-6 {
        return false;
    }
    let edir = [ex / elength, ey / elength];
    if off_line(r, p, edir) > JAMB_TOLERANCE || off_line(s, p, edir) > JAMB_TOLERANCE {
        return false;
    }
    let along = |point: [f32; 2]| (point[0] - r[0]) * dir[0] + (point[1] - r[1]) * dir[1];
    let (a0, a1) = (along(p), along(q));
    let overlap = a0.max(a1).min(length) - a0.min(a1).max(0.0);
    overlap > MIN_JAMB_OVERLAP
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

/// Whether two wall quads meet end to end: an end edge of each lies on the same line within
/// `JAMB_TOLERANCE`, overlaps with positive length, and the two quads' material lies on opposite
/// sides of that line.
fn joins_end_to_end(a: &[[f32; 2]; 4], b: &[[f32; 2]; 4]) -> bool {
    let ends_a = end_edges(a);
    let ends_b = end_edges(b);
    ends_a.iter().any(|&edge_a| {
        ends_b.iter().any(|&edge_b| {
            if !edges_meet(edge_a, edge_b) {
                return false;
            }
            let [r, s] = edge_b;
            let (dx, dy) = (s[0] - r[0], s[1] - r[1]);
            let length = dx.hypot(dy);
            if length < 1e-6 {
                return false;
            }
            let dir = [dx / length, dy / length];
            match (material_side(a, r, dir), material_side(b, r, dir)) {
                (Some(side_a), Some(side_b)) => side_a != side_b,
                _ => false,
            }
        })
    })
}

/// The height a wall piece without a label inherits from the same-width pieces it joins end to
/// end or across a painted opening: the one height they agree on, or the only height found;
/// `None` when they disagree or none has a height.
fn inherited_height(index: usize, walls: &[Wall], snapshot: &[Option<u32>]) -> Option<u32> {
    let wall = &walls[index];
    let mut sources = Vec::new();
    // Direct end-to-end joins.
    for (j, (other, &source)) in walls.iter().zip(snapshot).enumerate() {
        if j == index || other.opening || other.width != wall.width {
            continue;
        }
        let Some(h) = source else { continue };
        if wall.quads.iter().any(|a| other.quads.iter().any(|b| joins_end_to_end(a, b))) {
            sources.push(h);
        }
    }
    // Across a painted opening: the piece touches one jamb, the source touches the other.
    for opening in walls.iter().filter(|w| w.opening && w.width == wall.width) {
        let Some(frame) = JambFrame::of(opening) else { continue };
        let start = wall.quads.iter().any(|quad| frame.touches(quad, false));
        let far = wall.quads.iter().any(|quad| frame.touches(quad, true));
        if !start && !far {
            continue;
        }
        for (j, (other, &source)) in walls.iter().zip(snapshot).enumerate() {
            if j == index || other.opening || other.width != wall.width {
                continue;
            }
            let Some(h) = source else { continue };
            let opposite = (start && other.quads.iter().any(|quad| frame.touches(quad, true)))
                || (far && other.quads.iter().any(|quad| frame.touches(quad, false)));
            if opposite {
                sources.push(h);
            }
        }
    }
    let first = *sources.first()?;
    sources.iter().all(|&h| h == first).then_some(first)
}

/// The walls of `region` painted as `paint` does, each also carrying the height its label gives it.
/// A label lying on a wall settles it, whatever way its text runs; one lying on a wall of another
/// width is dropped rather than given to a nearby wall. A label beside a wall within `SIDE_REACH`
/// and `END_OVERSHOOT` does too, unless a wall outside the region fits it as well or better. When
/// the start of the text has no candidate, the middle of the text is tried as well. A label with
/// two near-tied candidates, or two labels giving one wall different heights, leave it undetermined
/// (`None`). A wall piece without a label inherits the height of the same-width pieces it joins end
/// to end or across a painted opening, when they agree on one height or only one has a height.
/// Openings keep the width flow and inherit the height of the walls of their own width that touch
/// their two ends, when those ends agree on one height or only one has a height.
pub fn paint_by_height(drawing: &Drawing, region: &[[f32; 2]], symbols: &[Symbol]) -> Painted {
    let mut painted = paint(drawing, region, symbols);
    let outside = outside_walls(drawing, region, symbols);
    let mut found: Vec<Vec<u32>> = vec![Vec::new(); painted.walls.len()];
    for label in &drawing.labels {
        let Some((width, height)) = parse_wall_height(&label.text) else { continue };
        for at in label_probes(label) {
            if outside.iter().any(|area| area.contains(at)) {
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
                    found[matching[0]].push(height);
                }
                // No matching width: the label lies on another wall, so it is not this wall's label.
                // More than one matching wall: ambiguous, leave undetermined.
                break;
            }
            let fits: Vec<Fit> = painted
                .walls
                .iter()
                .enumerate()
                .filter_map(|(i, wall)| fit(at, label.rotation, wall, i, width))
                .collect();
            let Some(best) = fits.iter().min_by(|a, b| a.score.total_cmp(&b.score)) else { continue };
            let tied = fits
                .iter()
                .any(|other| other.wall != best.wall && (other.score - best.score).abs() <= TIE_EPSILON);
            if tied {
                break;
            }
            // A wall outside the region that fits as well or better takes the label instead.
            if outside.iter().filter_map(|area| outside_fit(at, label.rotation, area)).any(|score| score <= best.score + TIE_EPSILON) {
                break;
            }
            found[best.wall].push(height);
            break;
        }
    }
    // Snapshot of the label-matching result: `None` for a wall with no label, `Some(Some(h))` for
    // one whose labels agree on `h`, and `Some(None)` for one whose own labels conflict.
    let own: Vec<Option<Option<u32>>> = found
        .into_iter()
        .map(|heights| {
            if heights.is_empty() {
                None
            } else {
                Some(heights.first().copied().filter(|first| heights.iter().all(|h| h == first)))
            }
        })
        .collect();
    for (wall, own) in painted.walls.iter_mut().zip(&own) {
        wall.height_mm = (*own).flatten();
    }
    let snapshot: Vec<Option<u32>> = painted.walls.iter().map(|wall| wall.height_mm).collect();
    let inherited: Vec<Option<u32>> = painted
        .walls
        .iter()
        .enumerate()
        .map(|(i, wall)| {
            if wall.opening {
                opening_height(wall, &painted.walls)
            } else if own[i].is_none() {
                inherited_height(i, &painted.walls, &snapshot)
            } else {
                wall.height_mm
            }
        })
        .collect();
    for (wall, height) in painted.walls.iter_mut().zip(inherited) {
        wall.height_mm = height;
    }
    painted
}

#[cfg(test)]
mod tests {
    use super::*;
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
    fn a_label_of_another_width_is_not_matched() {
        let d = drawing(
            vec![hatch(vec![rectangle(0.0, 0.0, 3000.0, 200.0), rectangle(0.0, 1000.0, 3000.0, 100.0)])],
            vec![label([1500.0, 100.0], 0.0, "D1(100x900)"), label([1500.0, 1050.0], 0.0, "D2(200x650)")],
            Vec::new(),
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(painted.walls.iter().map(|w| w.width).collect::<Vec<_>>(), [200, 100]);
        assert_eq!(heights(&painted), [None, None]);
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
    fn a_label_on_a_wall_of_another_width_is_dropped() {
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
        assert_eq!(heights(&painted), [None, None]);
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
    fn a_thin_strip_before_a_wall_does_not_give_its_height_to_the_opening() {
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
        assert_eq!(opening.height_mm, None);
        let walls: Vec<Option<u32>> = painted.walls.iter().filter(|w| !w.opening).map(|w| w.height_mm).collect();
        assert_eq!(walls, [None, Some(650)]);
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
        assert_eq!(opening_height(&opening, &[corner]), None);
        // Its projections on both axes cross the jamb, but no edge touches it.
        let crossing = wall([[1400.0, 240.0], [1500.0, 140.0], [1700.0, 340.0], [1600.0, 440.0]]);
        assert_eq!(opening_height(&opening, &[crossing]), None);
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
    fn a_wall_piece_of_another_width_does_not_inherit_the_height() {
        let d = drawing(
            vec![hatch(vec![rectangle(0.0, 0.0, 1000.0, 200.0), rectangle(1000.0, 0.0, 1000.0, 100.0)])],
            vec![label([500.0, 100.0], 0.0, "D10(200x650)")],
            Vec::new(),
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(painted.walls.iter().map(|w| w.width).collect::<Vec<_>>(), [200, 100]);
        assert_eq!(heights(&painted), [Some(650), None]);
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
    fn a_wall_piece_within_a_millimetre_gap_inherits_the_height() {
        let d = drawing(
            vec![hatch(vec![rectangle(0.0, 0.0, 1000.0, 200.0), rectangle(1000.5, 0.0, 1000.0, 200.0)])],
            vec![label([500.0, 100.0], 0.0, "D10(200x650)")],
            Vec::new(),
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        assert_eq!(heights(&painted), [Some(650), Some(650)]);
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
    fn an_inherited_height_does_not_propagate_through_a_second_opening() {
        let d = drawing(
            vec![hatch(vec![
                rectangle(0.0, 0.0, 1000.0, 200.0),
                rectangle(1400.0, 0.0, 1000.0, 200.0),
                rectangle(2800.0, 0.0, 1000.0, 200.0),
            ])],
            vec![label([500.0, 100.0], 0.0, "D10(200x650)")],
            vec![
                Segment { from: [1000.0, 100.0], to: [1400.0, 100.0], layer: 0, gap: 0.0 },
                Segment { from: [2400.0, 100.0], to: [2800.0, 100.0], layer: 0, gap: 0.0 },
            ],
        );
        let painted = paint_by_height(&d, &REGION, &[symbol()]);
        let openings: Vec<Option<u32>> = painted.walls.iter().filter(|w| w.opening).map(|w| w.height_mm).collect();
        assert_eq!(openings, [Some(650), None]);
        let walls: Vec<Option<u32>> = painted.walls.iter().filter(|w| !w.opening).map(|w| w.height_mm).collect();
        assert_eq!(walls, [Some(650), Some(650), None]);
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
        let d = drawing(
            vec![
                hatch(vec![rectangle(0.0, 0.0, 200.0, 1000.0)]),
                hatch(vec![rectangle(0.0, 1000.0, 200.0, 200.0)]),
            ],
            vec![label([100.0, 500.0], 0.0, "D10(200x650)")],
            Vec::new(),
        );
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
