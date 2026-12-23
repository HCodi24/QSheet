//! Doors and windows: a wall is built over them too, so the colouring runs across the gap.

use super::{Edge, Wall, width_class};
use crate::core::dwg::{self, Segment};
use std::collections::HashMap;

/// Millimetres: a longer gap is a passage, not a door or window.
const MAX_OPENING: f32 = 6_000.0;
/// How far a frame line may sit outside the wall's faces.
const SLACK: f32 = 20.0;
/// Nearby parallel runs count as one line of a frame.
const LINE_OFFSET_TOLERANCE: f32 = 10.0;
/// Side of the squares that gaps are filed under, so each line only meets those near it.
const CELL: f32 = 2_000.0;

/// A gap past the end of a wall: `from` is a corner of the end, `across` the unit vector along the
/// end, `ahead` the way the wall runs.
struct Gap {
    from: [f32; 2],
    across: [f32; 2],
    ahead: [f32; 2],
    thickness: f32,
    length: f32,
    /// Another painted wall's end of the same thickness faces this one.
    facing: bool,
    /// The gap stops at an end of its own thickness (wall or column), not at the side of a wall.
    closed: bool,
}

impl Gap {
    fn at(&self, side: f32, along: f32) -> [f32; 2] {
        [0, 1].map(|i| self.from[i] + self.across[i] * side + self.ahead[i] * along)
    }

    fn quad(&self) -> [[f32; 2]; 4] {
        let (t, l) = (self.thickness, self.length);
        [self.at(0.0, 0.0), self.at(t, 0.0), self.at(t, l), self.at(0.0, l)]
    }

    fn local(&self, p: [f32; 2]) -> (f32, f32) {
        let (x, y) = (p[0] - self.from[0], p[1] - self.from[1]);
        (x * self.across[0] + y * self.across[1], x * self.ahead[0] + y * self.ahead[1])
    }

    /// The offset and extent of a possible frame line confined to the gap.
    fn covered_by(&self, (s0, a0): (f32, f32), (s1, a1): (f32, f32)) -> Option<(f32, f32, f32)> {
        let level = (s1 - s0).abs() <= 0.02 * (a1 - a0).abs();
        let within = [s0, s1].into_iter().all(|side| (-SLACK..=self.thickness + SLACK).contains(&side));
        let (start, end) = (a0.min(a1), a0.max(a1));
        // A line continuing well past a jamb is part of the surrounding drawing.
        let ends_at_gap = start >= -self.thickness && end <= self.length + self.thickness;
        let (low, high) = (start.max(0.0), end.min(self.length));
        (level && within && ends_at_gap && high > low).then_some(((s0 + s1) * 0.5, low, high))
    }

    fn floor_crossing(&self, (s0, a0): (f32, f32), (s1, a1): (f32, f32), layer: u16) -> Option<FloorCrossing> {
        let (low, high) = (s0.min(s1), s0.max(s1));
        let along = (a0 + a1) * 0.5;
        let transverse = (a0 - a1).abs() <= 0.02 * (high - low);
        let extends_outside = low < -SLACK || high > self.thickness + SLACK;
        (transverse && extends_outside && along > SLACK && along < self.length - SLACK
            && high >= -SLACK && low <= self.thickness + SLACK)
            .then_some(FloorCrossing { layer, along, low, high })
    }
}

struct FloorCrossing {
    layer: u16,
    along: f32,
    low: f32,
    high: f32,
}

/// Tile joints cross a floor line at repeated positions and continue outside the wall band.
fn on_floor_grid(layer: u16, offset: f32, crossings: &[FloorCrossing]) -> bool {
    let mut positions = crossings.iter()
        .filter(|c| c.layer == layer && (c.low - SLACK..=c.high + SLACK).contains(&offset))
        .map(|c| c.along);
    let Some(first) = positions.next() else { return false };
    let Some(second) = positions.clone().find(|&along| (along - first).abs() > SLACK) else { return false };
    positions.any(|along| (along - first).abs() > SLACK && (along - second).abs() > SLACK)
}

fn is_floor_layer(name: &str) -> bool {
    name.to_lowercase().split(|c: char| !c.is_alphanumeric())
        .any(|word| matches!(word, "sàn" | "san" | "floor"))
}

/// Joins edges that carry straight on (including across each closed loop's closing corner),
/// so a wall end split in two still counts as one.
fn straightened(area: &[Edge]) -> Vec<Edge> {
    let is_collinear_continuation = |prev: Edge, next: Edge| {
        let u = [prev[1][0] - prev[0][0], prev[1][1] - prev[0][1]];
        let v = [next[1][0] - next[0][0], next[1][1] - next[0][1]];
        let joined = (prev[1][0] - next[0][0]).hypot(prev[1][1] - next[0][1]) < 1.0;
        let straight = (u[0] * v[1] - u[1] * v[0]).abs() <= 0.01 * u[0].hypot(u[1]) * v[0].hypot(v[1]);
        joined && straight && u[0] * v[0] + u[1] * v[1] > 0.0
    };
    let close_loop = |out: &mut Vec<Edge>, loop_start: usize| {
        if out.len() - loop_start >= 2 {
            let last = *out.last().unwrap();
            if is_collinear_continuation(last, out[loop_start]) {
                out[loop_start][0] = last[0];
                out.pop();
            }
        }
    };
    let mut out: Vec<Edge> = Vec::with_capacity(area.len());
    let mut loop_start = 0;
    for &[a, b] in area {
        if let Some(last) = out.last_mut() {
            let joined = (last[1][0] - a[0]).hypot(last[1][1] - a[1]) < 1.0;
            if joined {
                if is_collinear_continuation(*last, [a, b]) {
                    last[1] = b;
                    continue;
                }
            } else {
                close_loop(&mut out, loop_start);
                loop_start = out.len();
            }
        }
        out.push([a, b]);
    }
    close_loop(&mut out, loop_start);
    out
}

/// Whether the edge closes the end of a wall: a face runs back from each of its corners.
fn is_end(edges: &[Edge], [a, b]: Edge, ahead: [f32; 2]) -> bool {
    [a, b].into_iter().all(|corner| {
        edges.iter().any(|&[p, q]| {
            let other = if (p[0] - corner[0]).hypot(p[1] - corner[1]) < 1.0 {
                q
            } else if (q[0] - corner[0]).hypot(q[1] - corner[1]) < 1.0 {
                p
            } else {
                return false;
            };
            let (x, y) = (other[0] - corner[0], other[1] - corner[1]);
            x * ahead[0] + y * ahead[1] < -0.95 * x.hypot(y)
        })
    })
}

/// Whether any of the gap already lies on a painted wall: an opening is empty, and a ray that
/// runs on through a thicker wall must not colour a strip of it.
fn over_a_wall(gap: &Gap, areas: &[Vec<Edge>]) -> bool {
    let along = [25.0, gap.length * 0.25, gap.length * 0.5, gap.length * 0.75, gap.length - 25.0];
    let points: Vec<[f32; 2]> = along
        .into_iter()
        .flat_map(|a| [0.25, 0.75].map(|side| gap.at(gap.thickness * side, a)))
        .collect();
    areas.iter().any(|area| points.iter().any(|&p| dwg::inside(p, area)))
}

fn area_bounds(area: &[Edge]) -> [f32; 4] {
    area.iter().flatten().fold(
        [f32::MAX, f32::MAX, f32::MIN, f32::MIN],
        |[l, b, r, t], &[x, y]| [l.min(x), b.min(y), r.max(x), t.max(y)],
    )
}

/// Whether a substantial stretch of wall, column, or facing opening lies flush along either side
/// of the gap. No real door or window is plastered flat against a wall along its face; such a gap
/// is a false strip shot alongside a wall (even when that wall has its own door or window).
fn beside_a_wall(gap: &Gap, barriers: &[(&[Edge], [f32; 4])]) -> bool {
    const SAMPLES: usize = 19;
    let contains = |p: [f32; 2]| {
        barriers.iter().any(|&(edges, [l, b, r, t])| {
            p[0] >= l && p[0] <= r && p[1] >= b && p[1] <= t && dwg::inside(p, edges)
        })
    };
    [-25.0, gap.thickness + 25.0].into_iter().any(|side| {
        let hits = (1..=SAMPLES)
            .filter(|&k| contains(gap.at(side, gap.length * (k as f32 / (SAMPLES + 1) as f32))))
            .count();
        let ratio = hits as f32 / SAMPLES as f32;
        let covered_len = ratio * gap.length;
        ratio >= 0.5 || (ratio >= 0.25 && covered_len >= 260.0)
    })
}

/// Every place where a ray out of a painted wall's end meets another painted wall, or one of the
/// `others`: columns and walls of other patterns, which a door may close against.
fn gaps(areas: &[Vec<Edge>], others: &[Vec<Edge>]) -> Vec<(u32, Gap)> {
    let targets: Vec<&Vec<Edge>> = areas.iter().chain(others).collect();
    let bounds: Vec<[f32; 4]> = targets
        .iter()
        .map(|area| {
            area.iter().flatten().fold(
                [f32::MAX, f32::MAX, f32::MIN, f32::MIN],
                |[l, b, r, t], &[x, y]| [l.min(x), b.min(y), r.max(x), t.max(y)],
            )
        })
        .collect();
    // Middle of every wall end, the way it looks and how thick it is.
    let mut ends = Vec::new();
    let mut found = Vec::new();
    for area in areas {
        let edges = straightened(area);
        for &[a, b] in &edges {
            let thickness = (b[0] - a[0]).hypot(b[1] - a[1]);
            // Openings only span real walls (>= 70 mm), not 50 mm cladding strips or reveals.
            if thickness < 70.0 {
                continue;
            }
            let Some(width) = width_class(thickness) else { continue };
            let across = [(b[0] - a[0]) / thickness, (b[1] - a[1]) / thickness];
            let middle = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
            let mut ahead = [-across[1], across[0]];
            if dwg::inside([middle[0] + ahead[0], middle[1] + ahead[1]], area) {
                ahead = [-ahead[0], -ahead[1]];
            }
            if !is_end(&edges, [a, b], ahead) {
                continue;
            }
            let reach = [middle[0] + ahead[0] * MAX_OPENING, middle[1] + ahead[1] * MAX_OPENING];
            let near = bounds.iter().enumerate().filter(|(_, [l, bottom, r, t])| {
                middle[0].max(reach[0]) >= *l
                    && middle[0].min(reach[0]) <= *r
                    && middle[1].max(reach[1]) >= *bottom
                    && middle[1].min(reach[1]) <= *t
            });
            // A hatch lying over this very wall end is not something the door closes against.
            let length = near
                .filter(|&(i, _)| i < areas.len() || !dwg::inside(middle, targets[i]))
                .flat_map(|(i, _)| targets[i])
                .filter_map(|&[c, d]| {
                    let (ex, ey) = (d[0] - c[0], d[1] - c[1]);
                    let cross = ahead[0] * ey - ahead[1] * ex;
                    if cross.abs() < 1e-6 {
                        return None;
                    }
                    let (wx, wy) = (c[0] - middle[0], c[1] - middle[1]);
                    let t = (wx * ey - wy * ex) / cross;
                    let u = (wx * ahead[1] - wy * ahead[0]) / cross;
                    (t > 1.0 && (0.0..=1.0).contains(&u)).then_some(t)
                })
                .fold(f32::MAX, f32::min);
            ends.push((middle, ahead, thickness));
            // Under 50 mm the walls already touch.
            if !(50.0..=MAX_OPENING).contains(&length) {
                continue;
            }
            let gap = Gap { from: a, across, ahead, thickness, length, facing: false, closed: false };
            // Whatever it closes against must take its whole thickness, or a thick wall would run
            // on as a band beside a thinner one.
            let backed = [0.2, 0.8].into_iter().all(|side| {
                let point = gap.at(thickness * side, length + 10.0);
                targets.iter().any(|&target| dwg::inside(point, target))
            });
            if backed {
                found.push((width, gap));
            }
        }
    }
    for (_, gap) in &mut found {
        let far = gap.at(gap.thickness / 2.0, gap.length);
        gap.facing = ends.iter().any(|&(middle, ahead, thickness): &([f32; 2], [f32; 2], f32)| {
            (middle[0] - far[0]).hypot(middle[1] - far[1]) < 30.0
                && (thickness - gap.thickness).abs() < 30.0
                && ahead[0] * gap.ahead[0] + ahead[1] * gap.ahead[1] < -0.99
        });
        gap.closed = gap.facing
            || others.iter().any(|area| {
                straightened(area).iter().any(|&[a, b]| {
                    let middle = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
                    let (x, y) = (b[0] - a[0], b[1] - a[1]);
                    (middle[0] - far[0]).hypot(middle[1] - far[1]) < 30.0
                        && (x.hypot(y) - gap.thickness).abs() < 30.0
                        && (x * gap.ahead[0] + y * gap.ahead[1]).abs() < 0.1 * x.hypot(y)
                })
            });
    }
    found
}

fn cells(a: [f32; 2], b: [f32; 2]) -> impl Iterator<Item = (i32, i32)> {
    let span = |i: usize| {
        let at = |v: f32| (v / CELL).floor() as i32;
        at(a[i].min(b[i]) - SLACK)..=at(a[i].max(b[i]) + SLACK)
    };
    let rows = span(1);
    span(0).flat_map(move |x| rows.clone().map(move |y| (x, y)))
}

/// The offsets of the drawn lines that each run along most of the gap, as the frame or sill of a
/// door or window does.
fn frame_lines(mut runs: Vec<(f32, f32, f32)>, length: f32) -> Vec<f32> {
    runs.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut lines = Vec::new();
    let mut i = 0;
    while i < runs.len() {
        let offset = runs[i].0;
        let group = i + runs[i..].iter().take_while(|r| r.0 - offset <= LINE_OFFSET_TOLERANCE).count();
        let mut run: Vec<(f32, f32)> = runs[i..group].iter().map(|r| (r.1, r.2)).collect();
        run.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut covered, mut end) = (0.0, 0.0_f32);
        for (low, high) in run {
            covered += (high - low.max(end)).max(0.0);
            end = end.max(high);
        }
        if covered >= 0.8 * length {
            lines.push(offset);
        }
        i = group;
    }
    lines
}

/// Whether the lines across a gap say it is a door or window. Two wall ends facing each other need
/// one; anything else needs two, as one stray line (a floor joint) proves little. Running into the
/// side of a wall needs a line inside the thickness (glass, leaf, frame).
fn is_opening(gap: &Gap, lines: &[f32]) -> bool {
    let has_inner_line = lines.iter().any(|&offset| offset > SLACK && offset < gap.thickness - SLACK);
    let minimum = if gap.facing { 1 } else { 2 };
    lines.len() >= minimum && (gap.closed || has_inner_line)
}

/// The openings between painted walls: gaps with a door or window frame drawn across them. A
/// passage has none, and a gap filled by a column (`blocked`) is not an opening.
pub(super) fn openings(
    areas: &[Vec<Edge>],
    others: &[Vec<Edge>],
    segments: &[Segment],
    layers: &[String],
    floor_spans: &mut Vec<[[f32; 2]; 4]>,
    blocked: impl Fn([f32; 2]) -> bool,
) -> Vec<(u32, [[f32; 2]; 4])> {
    let gaps = gaps(areas, others);
    let floor_layers: Vec<_> = layers.iter().map(|name| is_floor_layer(name)).collect();
    let mut filed: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (i, (_, gap)) in gaps.iter().enumerate() {
        let [p, _, q, _] = gap.quad();
        for cell in cells(p, q) {
            filed.entry(cell).or_default().push(i);
        }
    }
    let mut runs = vec![Vec::new(); gaps.len()];
    let mut crossings: Vec<Vec<FloorCrossing>> = (0..gaps.len()).map(|_| Vec::new()).collect();
    let mut near = Vec::new();
    // Hatch strokes are not frames, and a line too long to file is a grid axis.
    for line in segments.iter().filter(|s| s.gap == 0.0) {
        let size = (line.to[0] - line.from[0]).abs().max((line.to[1] - line.from[1]).abs());
        if !(50.0..=50.0 * CELL).contains(&size) {
            continue;
        }
        near.clear();
        near.extend(cells(line.from, line.to).filter_map(|c| filed.get(&c)).flatten().copied());
        near.sort_unstable();
        near.dedup();
        for &i in &near {
            let gap = &gaps[i].1;
            let from = gap.local(line.from);
            let to = gap.local(line.to);
            if let Some(run) = gap.covered_by(from, to) {
                runs[i].push((line.layer, run));
            }
            crossings[i].extend(gap.floor_crossing(from, to, line.layer));
        }
    }
    let solid_barriers: Vec<(&[Edge], [f32; 4])> = areas
        .iter()
        .chain(others)
        .map(|area| (area.as_slice(), area_bounds(area)))
        .collect();
    let candidates: Vec<(u32, &Gap)> = gaps
        .iter()
        .zip(runs.into_iter().zip(crossings))
        .filter_map(|(&(width, ref gap), (runs, crossings))| {
            let mut floor_runs = Vec::new();
            let mut named_floor_runs = Vec::new();
            let mut frame_runs = Vec::new();
            for (layer, run) in runs {
                if floor_layers.get(usize::from(layer)) == Some(&true) {
                    named_floor_runs.push(run);
                    floor_runs.push(run);
                } else if on_floor_grid(layer, run.0, &crossings) {
                    floor_runs.push(run);
                } else {
                    frame_runs.push(run);
                }
            }
            // A floor outline can also be duplicated on a wall layer.
            let floor_offsets = frame_lines(floor_runs, gap.length);
            frame_runs.retain(|&(offset, _, _)| {
                !floor_offsets.iter().any(|&floor| (offset - floor).abs() <= LINE_OFFSET_TOLERANCE)
            });
            let is_opening = is_opening(gap, &frame_lines(frame_runs, gap.length));
            let clear = ![0.25, 0.5, 0.75]
                    .into_iter()
                    .any(|part| blocked(gap.at(gap.thickness / 2.0, gap.length * part)))
                && !over_a_wall(gap, areas)
                && !beside_a_wall(gap, &solid_barriers);
            if clear && !is_opening && !frame_lines(named_floor_runs, gap.length).is_empty() {
                floor_spans.push(gap.quad());
            }
            (clear && is_opening).then_some((width, gap))
        })
        .collect();
    // Real wall-end-to-wall-end openings also form part of a wall line: a false strip beside a wall
    // whose span is mostly a wide window or door must still be rejected.
    let facing_outlines: Vec<[Edge; 4]> = candidates
        .iter()
        .filter(|(_, gap)| gap.facing)
        .map(|(_, gap)| {
            let q = gap.quad();
            [0, 1, 2, 3].map(|i| [q[i], q[(i + 1) % 4]])
        })
        .collect();
    let mut all_barriers = solid_barriers;
    all_barriers.extend(
        facing_outlines
            .iter()
            .map(|outline| (outline.as_slice(), area_bounds(outline))),
    );
    let mut kept: Vec<(u32, [[f32; 2]; 4])> = Vec::new();
    for (width, gap) in candidates {
        if beside_a_wall(gap, &all_barriers) {
            continue;
        }
        // The wall on the other side finds the same opening.
        let middle = gap.at(gap.thickness / 2.0, gap.length / 2.0);
        let done = kept.iter().any(|(_, q)| {
            let outline = [0, 1, 2, 3].map(|i| [q[i], q[(i + 1) % 4]]);
            dwg::inside(middle, &outline)
        });
        if !done {
            kept.push((width, gap.quad()));
        }
    }
    kept
}

/// A jamb shorter than the wall is thick measures as the thinner wall. It stands at the end of an
/// opening and is as thick as it, so it takes the opening's width.
pub(super) fn widen_jambs(walls: &mut [Wall]) {
    let openings: Vec<(u32, [[f32; 2]; 4])> = walls
        .iter()
        .filter(|w| w.opening)
        .filter_map(|w| w.quads.first().map(|&q| (w.width, q)))
        .collect();
    for (width, [origin, right, _, far]) in openings {
        let (thickness, length) = (
            (right[0] - origin[0]).hypot(right[1] - origin[1]),
            (far[0] - origin[0]).hypot(far[1] - origin[1]),
        );
        let across = [(right[0] - origin[0]) / thickness, (right[1] - origin[1]) / thickness];
        let ahead = [(far[0] - origin[0]) / length, (far[1] - origin[1]) / length];
        for wall in walls.iter_mut().filter(|w| !w.opening && w.width < width) {
            let (mut low, mut high, mut touches, mut within) = (f32::MAX, f32::MIN, false, true);
            for &[x, y] in wall.quads.iter().flatten() {
                let (x, y) = (x - origin[0], y - origin[1]);
                let side = x * across[0] + y * across[1];
                let along = x * ahead[0] + y * ahead[1];
                within &= (-SLACK..=thickness + SLACK).contains(&side);
                touches |= along.abs() <= SLACK || (along - length).abs() <= SLACK;
                (low, high) = (low.min(side), high.max(side));
            }
            if within && touches && high - low >= 0.9 * thickness {
                wall.width = width;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn openings(
        areas: &[Vec<Edge>],
        others: &[Vec<Edge>],
        segments: &[Segment],
        blocked: impl Fn([f32; 2]) -> bool,
    ) -> Vec<(u32, [[f32; 2]; 4])> {
        super::openings(areas, others, segments, &[], &mut Vec::new(), blocked)
    }

    fn wall(x: f32, length: f32, y: f32) -> Vec<Edge> {
        let p = [[x, y], [x + length, y], [x + length, y + 200.0], [x, y + 200.0]];
        (0..4).map(|i| [p[i], p[(i + 1) % 4]]).collect()
    }

    #[test]
    fn short_jambs_take_the_width_of_their_opening() {
        let piece = |width, opening, x: f32, length: f32, y: f32, thickness: f32| Wall {
            width,
            opening,
            quads: vec![[[x, y], [x + length, y], [x + length, y + thickness], [x, y + thickness]]],
            height_mm: None,
        };
        // The opening's quad starts across the wall, then runs along it.
        let door = Wall {
            width: 200,
            opening: true,
            quads: vec![[[100.0, 0.0], [100.0, 200.0], [1100.0, 200.0], [1100.0, 0.0]]],
            height_mm: None,
        };
        let mut walls = [
            door,
            piece(100, false, 0.0, 100.0, 0.0, 200.0),     // left jamb
            piece(100, false, 1100.0, 100.0, 0.0, 200.0),  // right jamb
            piece(100, false, 1100.0, 900.0, 0.0, 100.0),  // a real 100 wall beside the opening
            piece(100, false, 3000.0, 100.0, 0.0, 200.0),  // away from any opening
        ];
        widen_jambs(&mut walls);
        assert_eq!(walls.map(|w| w.width), [200, 200, 200, 100, 100]);
    }

    #[test]
    fn a_thin_wall_does_not_run_on_through_a_thicker_one() {
        let line = |from, to| Segment { from, to, layer: 0, gap: 0.0 };
        let thin = vec![[0.0, 100.0], [1000.0, 100.0], [1000.0, 200.0], [0.0, 200.0]];
        let thin: Vec<Edge> = (0..4).map(|i| [thin[i], thin[(i + 1) % 4]]).collect();
        // A 200 wall carries straight on from its end, with a further wall beyond.
        let areas = [thin, wall(1000.0, 2000.0, 0.0), wall(4000.0, 1000.0, 0.0)];
        let faces = [line([1000.0, 100.0], [4000.0, 100.0]), line([1000.0, 200.0], [4000.0, 200.0])];
        assert!(openings(&areas, &[], &faces, |_| false).iter().all(|(width, _)| *width == 200));
    }

    #[test]
    fn a_stub_does_not_paint_a_strip_up_the_side_of_a_wall() {
        let line = |from, to| Segment { from, to, layer: 0, gap: 0.0 };
        let square = |x0: f32, y0: f32, x1: f32, y1: f32| -> Vec<Edge> {
            let p = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
            (0..4).map(|i| [p[i], p[(i + 1) % 4]]).collect()
        };
        // A 200 wall runs up the left, a 100 stub sits at its foot and a column at its head.
        let areas = [square(0.0, 0.0, 200.0, 3000.0), square(200.0, 0.0, 300.0, 100.0)];
        let column = [square(200.0, 2900.0, 600.0, 3100.0)];
        let lines = [line([200.0, 100.0], [200.0, 2900.0]), line([250.0, 100.0], [250.0, 2900.0])];
        assert!(openings(&areas, &column, &lines, |_| false).is_empty());
    }

    #[test]
    fn face_lines_into_the_side_of_a_wall_are_not_a_door() {
        let line = |y: f32| Segment { from: [1000.0, y], to: [3000.0, y], layer: 0, gap: 0.0 };
        // A wall running across, its side facing the end of the first one.
        let across: Vec<Edge> = {
            let p = [[3000.0, -1000.0], [3200.0, -1000.0], [3200.0, 1000.0], [3000.0, 1000.0]];
            (0..4).map(|i| [p[i], p[(i + 1) % 4]]).collect()
        };
        let areas = [wall(0.0, 1000.0, 0.0), across];
        assert!(openings(&areas, &[], &[line(0.0), line(200.0)], |_| false).is_empty());
        assert_eq!(openings(&areas, &[], &[line(0.0), line(100.0)], |_| false).len(), 1);
    }

    #[test]
    fn a_thick_wall_does_not_run_on_into_the_end_of_a_thin_one() {
        let line = |y: f32| Segment { from: [1000.0, y], to: [3000.0, y], layer: 0, gap: 0.0 };
        let thin: Vec<Edge> = {
            let p = [[3000.0, 100.0], [4000.0, 100.0], [4000.0, 200.0], [3000.0, 200.0]];
            (0..4).map(|i| [p[i], p[(i + 1) % 4]]).collect()
        };
        let areas = [wall(0.0, 1000.0, 0.0), thin];
        let found = openings(&areas, &[], &[line(100.0), line(200.0)], |_| false);
        assert!(found.iter().all(|(width, _)| *width == 100));
    }

    #[test]
    fn colour_runs_across_a_window_but_not_a_passage() {
        let line = |from, to| Segment { from, to, layer: 0, gap: 0.0 };
        // Two rows of two walls with a 1500 gap; only the lower gap has a frame drawn in it.
        let areas = [wall(0.0, 1000.0, 0.0), wall(2500.0, 1000.0, 0.0), wall(0.0, 1000.0, 5000.0), wall(2500.0, 1000.0, 5000.0)];
        let frames = [line([1000.0, 0.0], [2500.0, 0.0]), line([1000.0, 200.0], [2500.0, 200.0])];
        let found = openings(&areas, &[], &frames, |_| false);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0, 200);
        let xs = found[0].1.map(|p| p[0]);
        // Facing ends need only one line, such as a double door drawn with just its sill.
        assert_eq!(openings(&areas, &[], &frames[..1], |_| false).len(), 1);
        // Against a column, which is not painted, two lines are needed.
        let column = [wall(2500.0, 400.0, 0.0)];
        assert_eq!(openings(&areas[..1], &column, &frames, |_| false).len(), 1);
        assert!(openings(&areas[..1], &column, &frames[..1], |_| false).is_empty());
        assert!(openings(&areas, &[], &frames, |_| true).is_empty());
        assert_eq!((xs.iter().copied().fold(f32::MAX, f32::min), xs.iter().copied().fold(f32::MIN, f32::max)), (1000.0, 2500.0));
    }

    #[test]
    fn wall_end_split_across_loop_closure_still_detects_opening() {
        let line = |from, to| Segment { from, to, layer: 0, gap: 0.0 };
        // Left wall's right end at x = 1000 is split across the last edge and first edge of the loop.
        let left_pts = [
            [1000.0, 100.0],
            [1000.0, 200.0],
            [0.0, 200.0],
            [0.0, 0.0],
            [1000.0, 0.0],
        ];
        let left: Vec<Edge> = (0..left_pts.len())
            .map(|i| [left_pts[i], left_pts[(i + 1) % left_pts.len()]])
            .collect();
        let right = wall(2500.0, 1000.0, 0.0);
        let frames = [line([1000.0, 0.0], [2500.0, 0.0]), line([1000.0, 200.0], [2500.0, 200.0])];
        let found = openings(&[left, right], &[], &frames, |_| false);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0, 200);
    }

    #[test]
    fn strip_beside_wall_with_window_or_door_is_not_an_opening() {
        let line = |from, to| Segment { from, to, layer: 0, gap: 0.0 };
        let rect = |x0: f32, y0: f32, x1: f32, y1: f32| -> Vec<Edge> {
            let p = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
            (0..4).map(|i| [p[i], p[(i + 1) % 4]]).collect()
        };
        // Mirrors the real bathroom corner:
        // - Left vertical 200 wall split above window: [0..200, 1400..1600] (200x200 box) and [0..200, 0..600],
        //   with a real 200 window between y=600..1400.
        // - Top horizontal 100 wall: tiny jamb [200..300, 1600..1700] + real 100 door (x=300..1000) +
        //   solid wall [1000..2600, 1600..1700].
        // - Right vertical 100 wall [2600..2700, 0..1700] and bottom 100 wall [200..2600, -100..0].
        let areas = [
            rect(0.0, 1400.0, 200.0, 1600.0),   // left 200 upper box
            rect(0.0, 0.0, 200.0, 600.0),       // left 200 lower wall
            rect(200.0, 1600.0, 300.0, 1700.0), // top-left 100 jamb
            rect(1000.0, 1600.0, 2600.0, 1700.0), // top 100 wall
            rect(2600.0, 0.0, 2700.0, 1700.0),  // right 100 wall
            rect(200.0, -100.0, 2600.0, 0.0),   // bottom 100 wall
        ];
        // Real window frame lines (left 200 wall) + real door frame lines (top 100 wall)
        // + bathroom floor tile border inset 30 mm from the top & left walls.
        let lines = [
            line([0.0, 600.0], [0.0, 1400.0]),
            line([100.0, 600.0], [100.0, 1400.0]),
            line([200.0, 0.0], [200.0, 1600.0]),
            line([300.0, 1600.0], [1000.0, 1600.0]),
            line([300.0, 1700.0], [1000.0, 1700.0]),
            // Top wall bottom face + green floor border 30 mm below top wall & 30 mm right of left wall
            line([200.0, 1600.0], [2600.0, 1600.0]),
            line([230.0, 1570.0], [2570.0, 1570.0]),
            line([230.0, 30.0], [230.0, 1570.0]),
        ];
        let found = openings(&areas, &[], &lines, |_| false);
        // Only the 2 real openings must be detected: the left 200 window and the top 100 door.
        let mut widths: Vec<u32> = found.iter().map(|(w, _)| *w).collect();
        widths.sort_unstable();
        assert_eq!(widths, vec![100, 200], "unexpected false openings: {found:?}");
    }

    #[test]
    fn perpendicular_partition_meeting_window_still_keeps_the_window() {
        let line = |from, to| Segment { from, to, layer: 0, gap: 0.0 };
        let rect = |x0: f32, y0: f32, x1: f32, y1: f32| -> Vec<Edge> {
            let p = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
            (0..4).map(|i| [p[i], p[(i + 1) % 4]]).collect()
        };
        // A 2000 mm ribbon window in a 200 wall, with a 100 mm perpendicular partition butt-glazing its middle.
        let areas = [
            wall(0.0, 1000.0, 0.0),
            wall(3000.0, 1000.0, 0.0),
            rect(1950.0, 200.0, 2050.0, 1500.0),
        ];
        let frames = [line([1000.0, 0.0], [3000.0, 0.0]), line([1000.0, 200.0], [3000.0, 200.0])];
        let found = openings(&areas, &[], &frames, |_| false);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0, 200);
    }
}
