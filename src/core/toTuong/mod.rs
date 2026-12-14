//! Tô tường: colouring the walls of a drawing. A wall is a hatch; the user points at one to say
//! which pattern marks a wall, and each such wall is coloured by how thick it is.

pub mod export;
mod openings;

use crate::core::dwg::{self, Drawing, HatchArea};

type Edge = [[f32; 2]; 2];

/// What marks a wall: hatches of this pattern on this layer.
#[derive(Clone, Debug, PartialEq)]
pub struct Symbol {
    pub layer: String,
    pub pattern: String,
}

/// The part of one connected piece of a wall hatch that has one width.
pub struct Wall {
    /// 100 or 200 millimetres.
    pub width: u32,
    /// The stretch over a door or window.
    pub opening: bool,
    pub quads: Vec<[[f32; 2]; 4]>,
}

pub struct Painted {
    pub walls: Vec<Wall>,
    /// Pieces that carry a symbol but are neither 100 nor 200 thick, so were left uncoloured.
    pub other: usize,
}

fn edges(hatch: &HatchArea) -> impl Iterator<Item = &Edge> {
    hatch.loops.iter().flatten()
}

fn symbol(drawing: &Drawing, hatch: &HatchArea) -> Symbol {
    Symbol {
        layer: drawing.layers.get(usize::from(hatch.layer)).cloned().unwrap_or_default(),
        pattern: hatch.pattern.clone(),
    }
}

/// The symbol of the hatch under `point`; the smallest one where hatches overlap.
pub fn pick(drawing: &Drawing, point: [f32; 2]) -> Option<Symbol> {
    let size = |hatch: &HatchArea| {
        let [l, b, r, t] = edges(hatch).flatten().fold(
            [f32::MAX, f32::MAX, f32::MIN, f32::MIN],
            |[l, b, r, t], &[x, y]| [l.min(x), b.min(y), r.max(x), t.max(y)],
        );
        (r - l) * (t - b)
    };
    drawing
        .hatches
        .iter()
        .filter(|h| dwg::inside(point, edges(h)))
        .min_by(|a, b| size(a).total_cmp(&size(b)))
        .map(|h| symbol(drawing, h))
}

/// Splits a hatch into its separate areas: each outline with the holes directly inside it.
fn pieces(hatch: &HatchArea) -> Vec<Vec<Edge>> {
    let loops: Vec<&Vec<Edge>> = hatch.loops.iter().filter(|l| l.len() > 2).collect();
    let around: Vec<Vec<usize>> = loops
        .iter()
        .enumerate()
        .map(|(i, one)| {
            // A point just off the first edge's middle, so shared corners do not confuse the test.
            let [a, b] = one[0];
            let middle = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
            (0..loops.len()).filter(|&j| j != i && dwg::inside(middle, loops[j])).collect()
        })
        .collect();
    (0..loops.len())
        .filter(|&i| around[i].len() % 2 == 0)
        .map(|outer| {
            let holes = (0..loops.len())
                .filter(|&j| around[j].len() == around[outer].len() + 1 && around[j].contains(&outer));
            std::iter::once(outer).chain(holes).flat_map(|i| loops[i].iter().copied()).collect()
        })
        .collect()
}

/// How thick a wall-shaped area is: from the middle of every edge, the distance across the area,
/// taking the value that half of the outline's length stays under.
fn thickness(area: &[Edge]) -> Option<f32> {
    let mut across: Vec<(f32, f32)> = area
        .iter()
        .filter_map(|&[a, b]| {
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let length = dx.hypot(dy);
            if length < 1.0 {
                return None;
            }
            let middle = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
            let mut normal = [-dy / length, dx / length];
            if !dwg::inside([middle[0] + normal[0], middle[1] + normal[1]], area) {
                normal = [-normal[0], -normal[1]];
            }
            let distance = area
                .iter()
                .filter_map(|&[c, d]| {
                    let (ex, ey) = (d[0] - c[0], d[1] - c[1]);
                    let cross = normal[0] * ey - normal[1] * ex;
                    if cross.abs() < 1e-6 {
                        return None;
                    }
                    let (wx, wy) = (c[0] - middle[0], c[1] - middle[1]);
                    let t = (wx * ey - wy * ex) / cross;
                    let u = (wx * normal[1] - wy * normal[0]) / cross;
                    (t > 1.0 && (0.0..=1.0).contains(&u)).then_some(t)
                })
                .fold(f32::MAX, f32::min);
            (distance < f32::MAX).then_some((distance, length))
        })
        .collect();
    across.sort_by(|a, b| a.0.total_cmp(&b.0));
    let half: f32 = across.iter().map(|(_, length)| length).sum::<f32>() / 2.0;
    let mut seen = 0.0;
    across.iter().find(|(_, length)| {
        seen += length;
        seen >= half
    })
    .map(|&(distance, _)| distance)
}

/// Whether a hatch is as narrow as a wall or column: twice its area over its outline is the
/// thickness of a long strip, and half the side of a square.
// shortcut: a floor hatch of a room under 1 m wide also counts, go by layer if that bites
fn is_slim(edges: &[Edge]) -> bool {
    let Some(&[origin, _]) = edges.first() else { return false };
    let (mut area, mut outline) = (0.0, 0.0);
    for &[a, b] in edges {
        area += (a[0] - origin[0]) * (b[1] - origin[1]) - (b[0] - origin[0]) * (a[1] - origin[1]);
        outline += (b[0] - a[0]).hypot(b[1] - a[1]);
    }
    f32::abs(area) <= 500.0 * outline
}

fn width_class(thickness: f32) -> Option<u32> {
    match thickness {
        t if (70.0..=150.0).contains(&t) => Some(100),
        t if (170.0..=260.0).contains(&t) => Some(200),
        _ => None,
    }
}

/// A slab cut to the columns between `left` and `right`.
fn clip(slab: &[[f32; 2]; 4], left: f32, right: f32) -> [[f32; 2]; 4] {
    slab.map(|[u, v]| [u.clamp(left, right), v])
}

/// Where two 100 walls meet, the corner reads as 200 thick. A real 200 wall is at least 170 both
/// ways, so a smaller patch of "200" is such a corner.
fn narrow_corners(width: &mut [u32], us: &[f32], vs: &[f32]) {
    let columns = us.len() - 1;
    let mut seen = vec![false; width.len()];
    for start in 0..width.len() {
        if seen[start] || width[start] != 200 {
            continue;
        }
        seen[start] = true;
        let mut patch = vec![start];
        let mut next = 0;
        while let Some(&i) = patch.get(next) {
            next += 1;
            let c = i % columns;
            let beside = [
                (c > 0).then(|| i - 1),
                (c + 1 < columns).then(|| i + 1),
                i.checked_sub(columns),
                Some(i + columns),
            ];
            for j in beside.into_iter().flatten() {
                if width.get(j) == Some(&200) && !seen[j] {
                    seen[j] = true;
                    patch.push(j);
                }
            }
        }
        let span = |at: &[f32], cell: &dyn Fn(usize) -> usize| {
            let low = patch.iter().map(|&i| at[cell(i)]).fold(f32::MAX, f32::min);
            patch.iter().map(|&i| at[cell(i) + 1]).fold(f32::MIN, f32::max) - low
        };
        if span(us, &|i| i % columns) < 170.0 || span(vs, &|i| i / columns) < 170.0 {
            for i in patch {
                width[i] = 100;
            }
        }
    }
}

/// Larger grids than this are not cut up, to keep painting quick.
const MAX_CELLS: usize = 250_000;

/// Cuts a mostly right-angled outline into the grid through its corners and gives every cell the width of
/// the wall it lies in: the shorter of the two straight runs through it. Where walls cross, both
/// runs are long, and the cell takes the widest wall beside it. `None` if much of the outline is
/// slanted or curved; chamfers and jambs are fine.
fn split(area: &[Edge]) -> Option<Vec<(u32, Vec<[[f32; 2]; 4]>)>> {
    let length = |[a, b]: &Edge| (b[0] - a[0]).hypot(b[1] - a[1]);
    let [a, b] = *area.iter().max_by(|a, b| length(a).total_cmp(&length(b)))?;
    // Work in the frame of the longest edge, so turned walls are cut square too.
    let (sin, cos) = ((b[1] - a[1]) / length(&[a, b]), (b[0] - a[0]) / length(&[a, b]));
    let turn = |[x, y]: [f32; 2]| {
        let (x, y) = (x - a[0], y - a[1]);
        [x * cos + y * sin, y * cos - x * sin]
    };
    let back = |u: f32, v: f32| [a[0] + u * cos - v * sin, a[1] + u * sin + v * cos];
    let turned: Vec<Edge> = area.iter().map(|&[p, q]| [turn(p), turn(q)]).collect();
    let slanted: f32 = turned
        .iter()
        .filter(|[p, q]| (q[0] - p[0]).abs().min((q[1] - p[1]).abs()) > 2.0)
        .map(length)
        .sum();
    if slanted > 0.2 * turned.iter().map(length).sum::<f32>() {
        return None;
    }
    let lines = |axis: usize| {
        let mut at: Vec<f32> = turned.iter().flatten().map(|p| p[axis]).collect();
        at.sort_by(f32::total_cmp);
        at.dedup_by(|a, b| (*a - *b).abs() < 2.0);
        at
    };
    let (us, vs) = (lines(0), lines(1));
    let (columns, rows) = (us.len().checked_sub(1)?, vs.len().checked_sub(1)?);
    if columns * rows > MAX_CELLS {
        return None;
    }
    // The area as level slabs, to know how much of each cell it covers and to clip the paint.
    let slabs = dwg::fill(&turned);
    let mut covered = vec![0.0_f32; columns * rows];
    let mut in_row = vec![Vec::new(); rows];
    for slab in &slabs {
        let [low, high] = [slab[0][1], slab[2][1]];
        let r = vs.partition_point(|&v| v <= (low + high) / 2.0).saturating_sub(1).min(rows - 1);
        in_row[r].push(*slab);
        for c in 0..columns {
            let [p, q, t, u] = clip(slab, us[c], us[c + 1]);
            covered[r * columns + c] += (q[0] - p[0] + t[0] - u[0]) / 2.0 * (high - low);
        }
    }
    let cells: Vec<bool> = (0..columns * rows)
        .map(|i| {
            let (c, r) = (i % columns, i / columns);
            covered[i] > 0.25 * (us[c + 1] - us[c]) * (vs[r + 1] - vs[r])
        })
        .collect();

    // The length of the unbroken run of inside cells through each cell, along one axis.
    let run = |outer: usize, inner: usize, at: &[f32], index: &dyn Fn(usize, usize) -> usize| {
        let mut length = vec![0.0_f32; columns * rows];
        for o in 0..outer {
            let mut i = 0;
            while i < inner {
                let start = i;
                while i < inner && cells[index(o, i)] {
                    i += 1;
                }
                for k in start..i {
                    length[index(o, k)] = at[i] - at[start];
                }
                i += 1;
            }
        }
        length
    };
    let along = run(rows, columns, &us, &|r, c| r * columns + c);
    let across = run(columns, rows, &vs, &|c, r| r * columns + c);
    let mut width: Vec<u32> = (0..cells.len())
        .map(|i| if cells[i] { width_class(along[i].min(across[i])).unwrap_or(0) } else { 0 })
        .collect();
    // Crossings: long both ways, so borrow from the neighbours until nothing changes.
    let junction: Vec<usize> =
        (0..cells.len()).filter(|&i| cells[i] && along[i].min(across[i]) > 260.0).collect();
    loop {
        let found: Vec<(usize, u32)> = junction
            .iter()
            .filter(|&&i| width[i] == 0)
            .filter_map(|&i| {
                let (c, r) = (i % columns, i / columns);
                let beside = [
                    (c > 0).then(|| i - 1),
                    (c + 1 < columns).then(|| i + 1),
                    (r > 0).then(|| i - columns),
                    (r + 1 < rows).then(|| i + columns),
                ];
                let widest = beside.into_iter().flatten().map(|j| width[j]).max()?;
                (widest > 0).then_some((i, widest))
            })
            .collect();
        if found.is_empty() {
            break;
        }
        for (i, w) in found {
            width[i] = w;
        }
    }

    narrow_corners(&mut width, &us, &vs);

    let quads = |wanted: u32| {
        // Rectangles as (first column, past column, first row, past row), grown row by row.
        let mut blocks: Vec<(usize, usize, usize, usize)> = Vec::new();
        for r in 0..rows {
            let mut c = 0;
            while c < columns {
                let start = c;
                while c < columns && width[r * columns + c] == wanted {
                    c += 1;
                }
                if c == start {
                    c += 1;
                    continue;
                }
                match blocks.iter_mut().find(|b| b.0 == start && b.1 == c && b.3 == r) {
                    Some(block) => block.3 += 1,
                    None => blocks.push((start, c, r, r + 1)),
                }
            }
        }
        blocks
            .into_iter()
            .flat_map(|(c0, c1, r0, r1)| in_row[r0..r1].iter().flatten().map(move |slab| (c0, c1, slab)))
            .map(|(c0, c1, slab)| clip(slab, us[c0], us[c1]))
            .filter(|[p, q, t, u]| q[0] - p[0] + t[0] - u[0] > 1.0 && t[1] - p[1] > 0.1)
            .map(|quad| quad.map(|[u, v]| back(u, v)))
            .collect::<Vec<_>>()
    };
    Some([100, 200].into_iter().map(|w| (w, quads(w))).filter(|(_, q)| !q.is_empty()).collect())
}

/// The walls marked by `symbols` that reach into `region` (drawing coordinates).
pub fn paint(drawing: &Drawing, region: &[[f32; 2]], symbols: &[Symbol]) -> Painted {
    let mut painted = Painted { walls: Vec::new(), other: 0 };
    let mut coloured = Vec::new();
    for hatch in drawing.hatches.iter().filter(|h| symbols.contains(&symbol(drawing, h))) {
        for area in pieces(hatch) {
            let outline: Vec<dwg::Segment> = area
                .iter()
                .map(|&[from, to]| dwg::Segment { from, to, layer: 0, gap: 0.0 })
                .collect();
            let surrounds = region.first().is_some_and(|&corner| dwg::inside(corner, &area));
            if !surrounds && dwg::within(&outline, region).next().is_none() {
                continue;
            }
            // shortcut: slanted or curved outlines get one width for the whole piece.
            let parts = split(&area).unwrap_or_else(|| {
                thickness(&area)
                    .and_then(width_class)
                    .map(|width| vec![(width, dwg::fill(&area))])
                    .unwrap_or_default()
            });
            if parts.is_empty() {
                painted.other += 1;
                continue;
            }
            painted.walls.extend(parts.into_iter().map(|(width, quads)| Wall { width, opening: false, quads }));
            coloured.push(area);
        }
    }
    // Columns, concrete and walls of other patterns: a door may close against one, and where one
    // fills the gap there is no door. Floor hatches are broad, and say nothing either way.
    let others: Vec<Vec<Edge>> = drawing
        .hatches
        .iter()
        .filter(|h| !symbols.contains(&symbol(drawing, h)))
        .map(|h| edges(h).copied().collect())
        .filter(|h: &Vec<Edge>| is_slim(h))
        .collect();
    let column_at = |point| others.iter().any(|h| dwg::inside(point, h));
    let across = openings::openings(&coloured, &others, &drawing.segments, column_at);
    painted.walls.extend(across.into_iter().map(|(width, quad)| Wall { width, opening: true, quads: vec![quad] }));
    openings::widen_jambs(&mut painted.walls);
    painted
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rectangle(x: f32, y: f32, w: f32, h: f32) -> Vec<Edge> {
        let p = [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
        (0..4).map(|i| [p[i], p[(i + 1) % 4]]).collect()
    }

    #[test]
    fn one_outline_with_two_widths_is_cut_apart() {
        // A 100 wall along the top, a 200 wall down from it, a 200 wall along the bottom; turned.
        let corners = [
            [0.0, 2000.0], [1100.0, 2000.0], [1100.0, 200.0], [1800.0, 200.0],
            [1800.0, 0.0], [900.0, 0.0], [900.0, 1900.0], [0.0, 1900.0],
        ];
        let (sin, cos) = 0.3_f32.sin_cos();
        let p = corners.map(|[x, y]: [f32; 2]| [x * cos - y * sin, x * sin + y * cos]);
        let area: Vec<Edge> = (0..p.len()).map(|i| [p[i], p[(i + 1) % p.len()]]).collect();
        let parts = split(&area).unwrap();
        // Top arm 900 x 100; the rest, corners included, is 200 wide.

        assert!((surface(&parts, 100) - 90_000.0).abs() < 100.0, "{}", surface(&parts, 100));
        assert!((surface(&parts, 200) - 540_000.0).abs() < 100.0, "{}", surface(&parts, 200));
    }

    fn outline(corners: &[[f32; 2]]) -> Vec<Edge> {
        (0..corners.len()).map(|i| [corners[i], corners[(i + 1) % corners.len()]]).collect()
    }

    fn surface(parts: &[(u32, Vec<[[f32; 2]; 4]>)], width: u32) -> f32 {
        let quads = parts.iter().filter(|(w, _)| *w == width).flat_map(|(_, q)| q);
        quads
            .map(|q| {
                (0..4).map(|i| q[i][0] * q[(i + 1) % 4][1] - q[(i + 1) % 4][0] * q[i][1]).sum::<f32>().abs() / 2.0
            })
            .sum()
    }

    #[test]
    fn a_corner_of_two_100_walls_stays_100() {
        // A long 100 wall with a stub as short as it is wide turning down.
        let parts = split(&outline(&[
            [0.0, 100.0], [2000.0, 100.0], [2000.0, 200.0], [0.0, 200.0],
        ]));
        assert_eq!(surface(&parts.unwrap(), 200), 0.0);
        let parts = split(&outline(&[
            [0.0, 200.0], [2000.0, 200.0], [2000.0, 0.0], [1900.0, 0.0], [1900.0, 100.0], [0.0, 100.0],
        ]))
        .unwrap();
        assert_eq!(surface(&parts, 200), 0.0);
        assert!((surface(&parts, 100) - 210_000.0).abs() < 10.0);
    }

    #[test]
    fn a_chamfer_does_not_stop_the_cut() {
        // A 100 wall on top and a 200 wall going down, the outer corner cut off.
        let parts = split(&outline(&[
            [100.0, 2000.0], [1500.0, 2000.0], [1500.0, 1900.0], [200.0, 1900.0], [200.0, 0.0],
            [0.0, 0.0], [0.0, 1900.0],
        ]))
        .unwrap();
        assert!((surface(&parts, 100) - 130_000.0).abs() < 100.0, "{}", surface(&parts, 100));
        // 200 x 1900 below, plus the corner less its cut-off triangle.
        assert!((surface(&parts, 200) - 395_000.0).abs() < 100.0, "{}", surface(&parts, 200));
    }

    #[test]
    fn walls_in_the_region_are_coloured_by_width() {
        let loops = vec![
            rectangle(0.0, 0.0, 3000.0, 100.0),
            rectangle(0.0, 1000.0, 200.0, 300.0), // short stub of a 200 wall
            rectangle(0.0, 2000.0, 900.0, 900.0), // not a wall
            rectangle(50_000.0, 0.0, 3000.0, 200.0), // outside the region
        ];
        let drawing = Drawing {
            paint: Vec::new(),
            hatches: vec![HatchArea { layer: 0, pattern: "ANSI31".into(), loops }],
            segments: Vec::new(),
            labels: Vec::new(),
            fills: Vec::new(),
            layers: vec!["TUONG".into()],
            bounds: [0.0; 4],
            skipped: 0,
            truncated: false,
            missing: Vec::new(),
        };
        let symbol = pick(&drawing, [1500.0, 50.0]).unwrap();
        assert_eq!(symbol, Symbol { layer: "TUONG".into(), pattern: "ANSI31".into() });
        let region = [[-100.0, -100.0], [4000.0, -100.0], [4000.0, 4000.0], [-100.0, 4000.0]];
        let painted = paint(&drawing, &region, &[symbol]);
        assert_eq!(painted.walls.iter().map(|w| w.width).collect::<Vec<_>>(), [100, 200]);
        assert_eq!(painted.other, 1);
    }
}
