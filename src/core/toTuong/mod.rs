//! Tô tường: colouring the walls of a drawing. A wall is a hatch; the user points at one to say
//! which pattern marks a wall, and each such wall is coloured by how thick it is.

pub mod export;
mod height_labels;
mod height_match;
mod openings;

pub use height_match::paint_by_height;

use crate::core::dwg::{self, Drawing, HatchArea};
use std::collections::VecDeque;

type Edge = [[f32; 2]; 2];

/// What marks a wall: hatches of this pattern on this layer.
#[derive(Clone, Debug, PartialEq)]
pub struct Symbol {
    pub layer: String,
    pub pattern: String,
}

/// A user-defined wall code group (e.g. `TNN`, `TNT`, `TVS`) and the hatch symbols marking it.
#[derive(Clone, Debug, PartialEq)]
pub struct WallCodeGroup {
    pub code: String,
    pub symbols: Vec<Symbol>,
}

/// One detected wall strip or opening with its resolved wall code prefix (e.g. `TNN`) and thickness.
#[derive(Clone, Debug, PartialEq)]
pub struct TaggedWall {
    pub code: String,
    pub width: u32,
    pub opening: bool,
    pub quads: Vec<[[f32; 2]; 4]>,
}

/// Result of scanning walls for lintel matching: tagged wall strips/openings plus slim non-wall
/// hatches (columns / concrete shear walls) that block line-of-sight across spans without walls.
#[derive(Clone, Debug)]
pub struct WallScan {
    pub walls: Vec<TaggedWall>,
    pub columns: Vec<Vec<Edge>>,
}

/// The part of one connected piece of a wall hatch that has one width.
pub struct Wall {
    /// 100 or 200 millimetres.
    pub width: u32,
    /// The stretch over a door or window.
    pub opening: bool,
    pub quads: Vec<[[f32; 2]; 4]>,
    /// Height in millimetres read from a wall label; `None` when no label settles it.
    pub height_mm: Option<u32>,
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

/// A point strictly inside `loop_edges`, nudged inward from an edge's middle so loops that share
/// an edge or corner do not produce boundary ambiguity in `dwg::inside`.
fn interior_point(loop_edges: &[Edge]) -> [f32; 2] {
    for &[a, b] in loop_edges {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = dx.hypot(dy);
        if len < 1e-3 {
            continue;
        }
        let mid = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
        let normal = [-dy / len, dx / len];
        let step = (len * 0.05).clamp(1e-2, 0.5);
        for eps in [step, 1e-2_f32] {
            for sign in [1.0_f32, -1.0_f32] {
                let candidate = [mid[0] + normal[0] * eps * sign, mid[1] + normal[1] * eps * sign];
                if dwg::inside(candidate, loop_edges) {
                    return candidate;
                }
            }
        }
    }
    let [a, b] = loop_edges[0];
    [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5]
}

/// Splits a hatch into its separate areas: each outline with the holes directly inside it.
fn pieces(hatch: &HatchArea) -> Vec<Vec<Edge>> {
    let loops: Vec<&Vec<Edge>> = hatch.loops.iter().filter(|l| l.len() > 2).collect();
    let around: Vec<Vec<usize>> = loops
        .iter()
        .enumerate()
        .map(|(i, one)| {
            let probe = interior_point(one);
            (0..loops.len()).filter(|&j| j != i && dwg::inside(probe, loops[j])).collect()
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

pub fn width_class(thickness: f32) -> Option<u32> {
    match thickness {
        t if (45.0..=150.0).contains(&t) => Some(100),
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

    // The length of the unbroken run of masked cells through each cell, along one axis.
    let run = |mask: &[bool], outer: usize, inner: usize, at: &[f32], index: &dyn Fn(usize, usize) -> usize| {
        let mut length = vec![0.0_f32; columns * rows];
        for o in 0..outer {
            let mut i = 0;
            while i < inner {
                let start = i;
                while i < inner && mask[index(o, i)] {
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
    let along = run(&cells, rows, columns, &us, &|r, c| r * columns + c);
    let across = run(&cells, columns, rows, &vs, &|c, r| r * columns + c);
    let mut width: Vec<u32> = (0..cells.len())
        .map(|i| if cells[i] { width_class(along[i].min(across[i])).unwrap_or(0) } else { 0 })
        .collect();
    // Mark cells lying on the straight continuation of an initial 200 mm wall (stopping at 100 walls),
    // so a 100 mm protrusion tucked beside a 200 wall corner isn't swallowed as a 200 junction.
    let mut on_200 = vec![false; cells.len()];
    let mut mark_200 =
        |outer: usize, inner: usize, thickness_axis: &[f32], index: &dyn Fn(usize, usize) -> usize| {
            for o in 0..outer {
                let mut i = 0;
                while i < inner {
                    let start = i;
                    let mut has_200 = false;
                    while i < inner {
                        let idx = index(o, i);
                        if !cells[idx] || width[idx] == 100 {
                            break;
                        }
                        if width[idx] == 200 && width_class(thickness_axis[idx]) == Some(200) {
                            has_200 = true;
                        }
                        i += 1;
                    }
                    if has_200 {
                        for k in start..i {
                            on_200[index(o, k)] = true;
                        }
                    }
                    i += 1;
                }
            }
        };
    mark_200(rows, columns, &across, &|r, c| r * columns + c);
    mark_200(columns, rows, &along, &|c, r| r * columns + c);

    let residual: Vec<bool> = (0..cells.len()).map(|i| cells[i] && !on_200[i]).collect();
    let res_along = run(&residual, rows, columns, &us, &|r, c| r * columns + c);
    let res_across = run(&residual, columns, rows, &vs, &|c, r| r * columns + c);
    for i in 0..cells.len() {
        if cells[i] && width[i] == 0 && along[i].min(across[i]) > 150.0 {
            if on_200[i] {
                width[i] = 200;
            } else if residual[i] {
                let (c, r) = (i % columns, i / columns);
                let cell_area = (us[c + 1] - us[c]) * (vs[r + 1] - vs[r]);
                let res_thickness = res_along[i].min(res_across[i]);
                if covered[i] > 0.75 * cell_area
                    && res_thickness >= 70.0
                    && width_class(res_thickness) == Some(100)
                {
                    width[i] = 100;
                }
            }
        }
    }
    // Crossings and 150–170 mm transitions: wider than a 100 wall without matching 200,
    // so borrow from adjacent wall cells until nothing changes.
    let junction: Vec<usize> = (0..cells.len())
        .filter(|&i| cells[i] && width[i] == 0 && along[i].min(across[i]) > 150.0)
        .collect();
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

    let mut parts: Vec<(u32, Vec<[[f32; 2]; 4]>)> = Vec::new();
    let mut visited = vec![false; width.len()];
    for start in 0..width.len() {
        let wanted = width[start];
        if wanted == 0 || visited[start] {
            continue;
        }
        visited[start] = true;
        let mut component = vec![start];
        let mut head = 0;
        while let Some(&i) = component.get(head) {
            head += 1;
            let (c, r) = (i % columns, i / columns);
            let beside = [
                (c > 0).then(|| i - 1),
                (c + 1 < columns).then(|| i + 1),
                (r > 0).then(|| i - columns),
                (r + 1 < rows).then(|| i + columns),
            ];
            for j in beside.into_iter().flatten() {
                if !visited[j] && width[j] == wanted {
                    visited[j] = true;
                    component.push(j);
                }
            }
        }
        // Rectangles as (first column, past column, first row, past row), grown row by row.
        component.sort_unstable();
        let mut blocks: Vec<(usize, usize, usize, usize)> = Vec::new();
        let mut idx = 0;
        while idx < component.len() {
            let r = component[idx] / columns;
            let c_start = component[idx] % columns;
            let mut c_end = c_start + 1;
            idx += 1;
            while idx < component.len()
                && component[idx] / columns == r
                && component[idx] % columns == c_end
            {
                c_end += 1;
                idx += 1;
            }
            match blocks.iter_mut().find(|b| b.0 == c_start && b.1 == c_end && b.3 == r) {
                Some(block) => block.3 += 1,
                None => blocks.push((c_start, c_end, r, r + 1)),
            }
        }
        let comp_quads: Vec<[[f32; 2]; 4]> = blocks
            .into_iter()
            .flat_map(|(c0, c1, r0, r1)| in_row[r0..r1].iter().flatten().map(move |slab| (c0, c1, slab)))
            .map(|(c0, c1, slab)| clip(slab, us[c0], us[c1]))
            .filter(|[p, q, t, u]| q[0] - p[0] + t[0] - u[0] > 1.0 && t[1] - p[1] > 0.1)
            .map(|quad| quad.map(|[u, v]| back(u, v)))
            .collect();
        if !comp_quads.is_empty() {
            parts.push((wanted, comp_quads));
        }
    }
    Some(parts)
}

fn fallback_parts(area: &[Edge]) -> Vec<(u32, Vec<[[f32; 2]; 4]>)> {
    let Some(width) = thickness(area).and_then(width_class) else {
        return Vec::new();
    };
    let quads = dwg::fill(area);
    if quads.is_empty() { Vec::new() } else { vec![(width, quads)] }
}

/// Whether a hatch area reaches into `region`: a corner of the region lies inside it, or one of its
/// edges does.
fn reaches(area: &[Edge], region: &[[f32; 2]]) -> bool {
    let outline: Vec<dwg::Segment> = area
        .iter()
        .map(|&[from, to]| dwg::Segment { from, to, layer: 0, gap: 0.0 })
        .collect();
    let surrounds = region.first().is_some_and(|&corner| dwg::inside(corner, area));
    surrounds || dwg::within(&outline, region).next().is_some()
}

/// The walls marked by `symbols` that reach into `region` (drawing coordinates).
pub fn paint(drawing: &Drawing, region: &[[f32; 2]], symbols: &[Symbol]) -> Painted {
    paint_with_floor_spans(drawing, region, symbols, &mut Vec::new())
}

fn paint_with_floor_spans(
    drawing: &Drawing,
    region: &[[f32; 2]],
    symbols: &[Symbol],
    floor_spans: &mut Vec<[[f32; 2]; 4]>,
) -> Painted {
    let mut painted = Painted { walls: Vec::new(), other: 0 };
    let mut coloured = Vec::new();
    for hatch in drawing.hatches.iter().filter(|h| symbols.contains(&symbol(drawing, h))) {
        for area in pieces(hatch) {
            if !reaches(&area, region) {
                continue;
            }
            // shortcut: slanted or curved outlines get one width for the whole piece.
            let parts = split(&area).unwrap_or_else(|| fallback_parts(&area));
            if parts.is_empty() {
                painted.other += 1;
                continue;
            }
            painted
                .walls
                .extend(parts.into_iter().map(|(width, quads)| Wall { width, opening: false, quads, height_mm: None }));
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
    let across = openings::openings(&coloured, &others, &drawing.segments, &drawing.layers, floor_spans, column_at);
    painted.walls.extend(across.into_iter().map(|(width, quad)| Wall { width, opening: true, quads: vec![quad], height_mm: None }));
    openings::widen_jambs(&mut painted.walls);
    painted
}

#[derive(Clone, Debug, PartialEq)]
enum WallTag {
    Single(String),
    Shared { outer: String, inner: String },
}

fn pick_outer_inner(codes: &[String]) -> (String, String) {
    if let Some(outer_idx) = codes
        .iter()
        .position(|c| c.trim().to_ascii_uppercase().starts_with("TNN"))
    {
        let outer = codes[outer_idx].clone();
        let inner = codes
            .iter()
            .enumerate()
            .find(|(i, _)| *i != outer_idx)
            .map(|(_, c)| c.clone())
            .unwrap_or_else(|| outer.clone());
        return (outer, inner);
    }
    (codes[0].clone(), codes[1].clone())
}

fn tag_for_symbol(sym: &Symbol, groups: &[(String, Vec<Symbol>)]) -> Option<WallTag> {
    let mut matched: Vec<String> = Vec::new();
    for (code, syms) in groups {
        if syms.contains(sym) && !matched.iter().any(|c| c == code) {
            matched.push(code.clone());
        }
    }
    match matched.len() {
        0 => None,
        1 => Some(WallTag::Single(matched.into_iter().next().unwrap())),
        _ => {
            let (outer, inner) = pick_outer_inner(&matched);
            Some(WallTag::Shared { outer, inner })
        }
    }
}

fn point_to_segment_dist_sq(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len_sq = dx * dx + dy * dy;
    if len_sq < 1e-6 {
        let (ex, ey) = (p[0] - a[0], p[1] - a[1]);
        return ex * ex + ey * ey;
    }
    let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len_sq).clamp(0.0, 1.0);
    let (qx, qy) = (a[0] + dx * t, a[1] + dy * t);
    let (ex, ey) = (p[0] - qx, p[1] - qy);
    ex * ex + ey * ey
}

fn tag_for_opening(quad: &[[f32; 2]; 4], coloured: &[(Vec<Edge>, WallTag)]) -> Option<WallTag> {
    if coloured.is_empty() {
        return None;
    }
    // `openings::Gap::quad` lays out [at(0,0), at(t,0), at(t,l), at(0,l)],
    // so [0]-[1] is the start jamb and [2]-[3] is the far jamb.
    let end0 = [(quad[0][0] + quad[1][0]) * 0.5, (quad[0][1] + quad[1][1]) * 0.5];
    let end1 = [(quad[2][0] + quad[3][0]) * 0.5, (quad[2][1] + quad[3][1]) * 0.5];
    let (dx, dy) = (end1[0] - end0[0], end1[1] - end0[1]);
    let len = dx.hypot(dy).max(1.0);
    let ahead = [dx / len, dy / len];
    let probes = [
        [end0[0] - ahead[0] * 15.0, end0[1] - ahead[1] * 15.0],
        [end1[0] + ahead[0] * 15.0, end1[1] + ahead[1] * 15.0],
    ];

    let mut hits: Vec<&WallTag> = Vec::new();
    for probe in probes {
        if let Some((_, tag)) = coloured.iter().find(|(area, _)| dwg::inside(probe, area)) {
            hits.push(tag);
        }
    }
    if hits.is_empty() {
        let mid = [(end0[0] + end1[0]) * 0.5, (end0[1] + end1[1]) * 0.5];
        if let Some((_, tag)) = coloured.iter().min_by(|(a, _), (b, _)| {
            let da = a
                .iter()
                .map(|&[p, q]| point_to_segment_dist_sq(mid, p, q))
                .fold(f32::MAX, f32::min);
            let db = b
                .iter()
                .map(|&[p, q]| point_to_segment_dist_sq(mid, p, q))
                .fold(f32::MAX, f32::min);
            da.total_cmp(&db)
        }) {
            hits.push(tag);
        }
    }
    if let Some(shared) = hits.iter().find(|t| matches!(t, WallTag::Shared { .. })) {
        return Some((*shared).clone());
    }
    if let Some(ext) = hits.iter().find(|t| {
        matches!(t, WallTag::Single(c) if c.trim().to_ascii_uppercase().starts_with("TNN"))
    }) {
        return Some((*ext).clone());
    }
    hits.first().map(|t| (*t).clone())
}

/// 2D occupancy + exterior-air BFS grid built from walls, openings and columns so shared-hatch
/// wall strips can be split into exterior (`TNN`) vs interior (`TNT`).
struct ExteriorGrid {
    origin: [f32; 2],
    step: f32,
    cols: usize,
    rows: usize,
    barrier: Vec<bool>,
    outside: Vec<bool>,
}

impl ExteriorGrid {
    fn build(walls: &[Wall], others: &[Vec<Edge>]) -> Option<Self> {
        let [mut min_x, mut min_y, mut max_x, mut max_y] =
            [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for wall in walls {
            for quad in &wall.quads {
                for &[x, y] in quad {
                    min_x = min_x.min(x);
                    min_y = min_y.min(y);
                    max_x = max_x.max(x);
                    max_y = max_y.max(y);
                }
            }
        }
        if !min_x.is_finite() || max_x <= min_x || max_y <= min_y {
            return None;
        }
        let span = (max_x - min_x).max(max_y - min_y);
        let step = (span / 600.0).clamp(40.0, 100.0);
        let margin = step * 3.0;
        let origin = [min_x - margin, min_y - margin];
        let cols = (((max_x - min_x) + margin * 2.0) / step).ceil() as usize + 2;
        let rows = (((max_y - min_y) + margin * 2.0) / step).ceil() as usize + 2;
        if cols * rows > 1_000_000 {
            return None;
        }

        let mut grid = Self {
            origin,
            step,
            cols,
            rows,
            barrier: vec![false; cols * rows],
            outside: vec![false; cols * rows],
        };

        for wall in walls {
            for quad in &wall.quads {
                grid.rasterize_quad(quad);
            }
        }
        // Rasterize slim columns / concrete shear walls overlapping the floor-plan bounding box
        // so exterior air does not leak through structural columns into indoor rooms.
        let pad = 500.0;
        for area in others {
            let [l, b, r, t] = area.iter().flatten().fold(
                [f32::MAX, f32::MAX, f32::MIN, f32::MIN],
                |[l, b, r, t], &[x, y]| [l.min(x), b.min(y), r.max(x), t.max(y)],
            );
            if r < min_x - pad || l > max_x + pad || t < min_y - pad || b > max_y + pad {
                continue;
            }
            grid.rasterize_area(area);
        }

        grid.flood_outside();
        Some(grid)
    }

    fn cell_of(&self, p: [f32; 2]) -> Option<(usize, usize)> {
        let cx = ((p[0] - self.origin[0]) / self.step).floor() as isize;
        let cy = ((p[1] - self.origin[1]) / self.step).floor() as isize;
        if cx < 0 || cy < 0 {
            return None;
        }
        let (cx, cy) = (cx as usize, cy as usize);
        (cx < self.cols && cy < self.rows).then_some((cx, cy))
    }

    fn mark(&mut self, p: [f32; 2]) {
        if let Some((c, r)) = self.cell_of(p) {
            self.barrier[r * self.cols + c] = true;
        }
    }

    fn rasterize_edge(&mut self, a: [f32; 2], b: [f32; 2]) {
        let len = (b[0] - a[0]).hypot(b[1] - a[1]);
        let steps = ((len / (self.step * 0.4)).ceil() as usize).max(1);
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            self.mark([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    }

    fn rasterize_quad(&mut self, quad: &[[f32; 2]; 4]) {
        let edges = [0, 1, 2, 3].map(|i| [quad[i], quad[(i + 1) % 4]]);
        for &[a, b] in &edges {
            self.rasterize_edge(a, b);
        }
        let [l, b, r, t] = quad.iter().fold(
            [f32::MAX, f32::MAX, f32::MIN, f32::MIN],
            |[l, b, r, t], &[x, y]| [l.min(x), b.min(y), r.max(x), t.max(y)],
        );
        let c0 = (((l - self.origin[0]) / self.step).floor().max(0.0) as usize).min(self.cols - 1);
        let c1 = (((r - self.origin[0]) / self.step).ceil().max(0.0) as usize).min(self.cols - 1);
        let r0 = (((b - self.origin[1]) / self.step).floor().max(0.0) as usize).min(self.rows - 1);
        let r1 = (((t - self.origin[1]) / self.step).ceil().max(0.0) as usize).min(self.rows - 1);
        for row in r0..=r1 {
            let y = self.origin[1] + (row as f32 + 0.5) * self.step;
            for col in c0..=c1 {
                let x = self.origin[0] + (col as f32 + 0.5) * self.step;
                if dwg::inside([x, y], &edges) {
                    self.barrier[row * self.cols + col] = true;
                }
            }
        }
    }

    fn rasterize_area(&mut self, area: &[Edge]) {
        for &[a, b] in area {
            self.rasterize_edge(a, b);
        }
        let [l, b, r, t] = area.iter().flatten().fold(
            [f32::MAX, f32::MAX, f32::MIN, f32::MIN],
            |[l, b, r, t], &[x, y]| [l.min(x), b.min(y), r.max(x), t.max(y)],
        );
        let c0 = (((l - self.origin[0]) / self.step).floor().max(0.0) as usize).min(self.cols - 1);
        let c1 = (((r - self.origin[0]) / self.step).ceil().max(0.0) as usize).min(self.cols - 1);
        let r0 = (((b - self.origin[1]) / self.step).floor().max(0.0) as usize).min(self.rows - 1);
        let r1 = (((t - self.origin[1]) / self.step).ceil().max(0.0) as usize).min(self.rows - 1);
        for row in r0..=r1 {
            let y = self.origin[1] + (row as f32 + 0.5) * self.step;
            for col in c0..=c1 {
                let x = self.origin[0] + (col as f32 + 0.5) * self.step;
                if dwg::inside([x, y], area) {
                    self.barrier[row * self.cols + col] = true;
                }
            }
        }
    }

    fn flood_outside(&mut self) {
        let mut queue = VecDeque::new();
        for c in 0..self.cols {
            for r in [0, self.rows - 1] {
                let idx = r * self.cols + c;
                if !self.barrier[idx] && !self.outside[idx] {
                    self.outside[idx] = true;
                    queue.push_back((c, r));
                }
            }
        }
        for r in 0..self.rows {
            for c in [0, self.cols - 1] {
                let idx = r * self.cols + c;
                if !self.barrier[idx] && !self.outside[idx] {
                    self.outside[idx] = true;
                    queue.push_back((c, r));
                }
            }
        }
        while let Some((c, r)) = queue.pop_front() {
            let neighbours = [
                (c > 0).then(|| (c - 1, r)),
                (c + 1 < self.cols).then(|| (c + 1, r)),
                (r > 0).then(|| (c, r - 1)),
                (r + 1 < self.rows).then(|| (c, r + 1)),
            ];
            for (nc, nr) in neighbours.into_iter().flatten() {
                let idx = nr * self.cols + nc;
                if !self.barrier[idx] && !self.outside[idx] {
                    self.outside[idx] = true;
                    queue.push_back((nc, nr));
                }
            }
        }
    }

    /// True if at least one face of `quad` touches outdoor air.
    fn is_quad_exterior(&self, quad: &[[f32; 2]; 4]) -> bool {
        let cx = (quad[0][0] + quad[1][0] + quad[2][0] + quad[3][0]) * 0.25;
        let cy = (quad[0][1] + quad[1][1] + quad[2][1] + quad[3][1]) * 0.25;
        let edges = [0, 1, 2, 3].map(|i| [quad[i], quad[(i + 1) % 4]]);
        let lengths = edges.map(|[a, b]| (b[0] - a[0]).hypot(b[1] - a[1]));
        let max_len = lengths.iter().copied().fold(0.0_f32, f32::max);
        let min_len = lengths
            .iter()
            .copied()
            .filter(|&l| l > 1.0)
            .fold(f32::MAX, f32::min);
        let long_only = max_len > min_len * 1.25;

        let d1 = self.step * 0.85;
        let d2 = self.step * 1.35;

        for (&[a, b], len) in edges.iter().zip(lengths) {
            if len < 20.0 {
                continue;
            }
            if long_only && len < max_len * 0.7 {
                continue;
            }
            let mid = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
            let mut n = [-(b[1] - a[1]) / len, (b[0] - a[0]) / len];
            if n[0] * (mid[0] - cx) + n[1] * (mid[1] - cy) < 0.0 {
                n = [-n[0], -n[1]];
            }
            for t in [0.25_f32, 0.5, 0.75] {
                let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                let q1 = [p[0] + n[0] * d1, p[1] + n[1] * d1];
                match self.cell_of(q1) {
                    None => return true,
                    Some((c, r)) => {
                        let idx = r * self.cols + c;
                        if self.outside[idx] {
                            return true;
                        }
                        if !self.barrier[idx] {
                            continue;
                        }
                    }
                }
                let q2 = [p[0] + n[0] * d2, p[1] + n[1] * d2];
                match self.cell_of(q2) {
                    None => return true,
                    Some((c, r)) => {
                        if self.outside[r * self.cols + c] {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }
}

/// Scans walls in `region` using `toTuong`'s width/opening detection without painting or exporting,
/// tagging each strip with its wall code (`TNN`, `TNT`, custom...). When two groups share the same
/// hatch symbol, strips facing the building perimeter take the outer code (`TNN`) and interior
/// strips take the inner code (`TNT`).
pub fn scan_tagged_walls(
    drawing: &Drawing,
    region: &[[f32; 2]],
    groups: &[WallCodeGroup],
) -> Vec<TaggedWall> {
    scan_tagged_walls_with_columns(drawing, region, groups).walls
}

/// Same as `scan_tagged_walls`, also returning slim non-wall hatches (columns / concrete walls)
/// so lintel matching will not reach across a concrete column to grab a wall on the other side.
pub fn scan_tagged_walls_with_columns(
    drawing: &Drawing,
    region: &[[f32; 2]],
    groups: &[WallCodeGroup],
) -> WallScan {
    let active_groups: Vec<(String, Vec<Symbol>)> = groups
        .iter()
        .filter_map(|g| {
            let code = g.code.trim().to_string();
            (!code.is_empty() && !g.symbols.is_empty()).then_some((code, g.symbols.clone()))
        })
        .collect();
    if active_groups.is_empty() || region.len() < 3 {
        return WallScan { walls: Vec::new(), columns: Vec::new() };
    }

    let mut all_symbols: Vec<Symbol> = Vec::new();
    for (_, syms) in &active_groups {
        for sym in syms {
            if !all_symbols.contains(sym) {
                all_symbols.push(sym.clone());
            }
        }
    }

    let mut walls: Vec<Wall> = Vec::new();
    let mut tags: Vec<WallTag> = Vec::new();
    let mut coloured: Vec<(Vec<Edge>, WallTag)> = Vec::new();

    for hatch in drawing.hatches.iter() {
        let sym = symbol(drawing, hatch);
        let Some(tag) = tag_for_symbol(&sym, &active_groups) else {
            continue;
        };
        for area in pieces(hatch) {
            if !reaches(&area, region) {
                continue;
            }
            let parts = split(&area).unwrap_or_else(|| fallback_parts(&area));
            if parts.is_empty() {
                continue;
            }
            for (width, quads) in parts {
                walls.push(Wall { width, opening: false, quads, height_mm: None });
                tags.push(tag.clone());
            }
            coloured.push((area, tag.clone()));
        }
    }

    let others: Vec<Vec<Edge>> = drawing
        .hatches
        .iter()
        .filter(|h| !all_symbols.contains(&symbol(drawing, h)))
        .map(|h| edges(h).copied().collect())
        .filter(|h: &Vec<Edge>| is_slim(h))
        .collect();
    let column_at = |point| others.iter().any(|h| dwg::inside(point, h));
    let coloured_areas: Vec<Vec<Edge>> = coloured.iter().map(|(a, _)| a.clone()).collect();
    let across = openings::openings(&coloured_areas, &others, &drawing.segments, &drawing.layers, &mut Vec::new(), column_at);
    for (width, quad) in across {
        let tag = tag_for_opening(&quad, &coloured)
            .unwrap_or_else(|| WallTag::Single(active_groups[0].0.clone()));
        walls.push(Wall { width, opening: true, quads: vec![quad], height_mm: None });
        tags.push(tag);
    }
    openings::widen_jambs(&mut walls);

    let needs_grid = tags.iter().any(|t| matches!(t, WallTag::Shared { .. }));
    let grid = if needs_grid { ExteriorGrid::build(&walls, &others) } else { None };

    let mut out: Vec<TaggedWall> = Vec::new();
    for (wall, tag) in walls.into_iter().zip(tags) {
        match tag {
            WallTag::Single(code) => {
                out.push(TaggedWall {
                    code,
                    width: wall.width,
                    opening: wall.opening,
                    quads: wall.quads,
                });
            }
            WallTag::Shared { outer, inner } => {
                let mut outer_quads = Vec::new();
                let mut inner_quads = Vec::new();
                for quad in wall.quads {
                    let is_ext = grid
                        .as_ref()
                        .is_some_and(|g| g.is_quad_exterior(&quad));
                    if is_ext {
                        outer_quads.push(quad);
                    } else {
                        inner_quads.push(quad);
                    }
                }
                if !outer_quads.is_empty() {
                    out.push(TaggedWall {
                        code: outer,
                        width: wall.width,
                        opening: wall.opening,
                        quads: outer_quads,
                    });
                }
                if !inner_quads.is_empty() {
                    out.push(TaggedWall {
                        code: inner,
                        width: wall.width,
                        opening: wall.opening,
                        quads: inner_quads,
                    });
                }
            }
        }
    }
    WallScan { walls: out, columns: others }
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
            xrefs: Vec::new(),
            layer_colours: Vec::new(),
        };
        let symbol = pick(&drawing, [1500.0, 50.0]).unwrap();
        assert_eq!(symbol, Symbol { layer: "TUONG".into(), pattern: "ANSI31".into() });
        let region = [[-100.0, -100.0], [4000.0, -100.0], [4000.0, 4000.0], [-100.0, 4000.0]];
        let painted = paint(&drawing, &region, &[symbol]);
        assert_eq!(painted.walls.iter().map(|w| w.width).collect::<Vec<_>>(), [100, 200]);
        assert_eq!(painted.other, 1);
    }

    #[test]
    fn shared_symbol_splits_exterior_tnn_and_interior_tnt_walls() {
        // Closed 4000x3000 building perimeter (200mm walls) + an interior 200mm partition + an interior 100mm partition.
        let loops = vec![
            rectangle(0.0, 0.0, 4000.0, 200.0),      // south outer 200
            rectangle(0.0, 2800.0, 4000.0, 200.0),   // north outer 200
            rectangle(0.0, 200.0, 200.0, 2600.0),    // west outer 200
            rectangle(3800.0, 200.0, 200.0, 2600.0), // east outer 200
            rectangle(1900.0, 200.0, 200.0, 2600.0), // interior partition 200
            rectangle(200.0, 1450.0, 1700.0, 100.0), // interior partition 100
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
            xrefs: Vec::new(),
            layer_colours: Vec::new(),
        };
        let sym = Symbol { layer: "TUONG".into(), pattern: "ANSI31".into() };
        let groups = vec![
            WallCodeGroup { code: "TNN".into(), symbols: vec![sym.clone()] },
            WallCodeGroup { code: "TNT".into(), symbols: vec![sym] },
        ];
        let region = [[-500.0, -500.0], [4500.0, -500.0], [4500.0, 3500.0], [-500.0, 3500.0]];
        let tagged = scan_tagged_walls(&drawing, &region, &groups);
        let tnn_200 = tagged.iter().filter(|w| w.code == "TNN" && w.width == 200).count();
        let tnt_200 = tagged.iter().filter(|w| w.code == "TNT" && w.width == 200).count();
        let tnt_100 = tagged.iter().filter(|w| w.code == "TNT" && w.width == 100).count();
        let tnn_100 = tagged.iter().filter(|w| w.code == "TNN" && w.width == 100).count();
        assert_eq!(tnn_200, 4, "4 outer 200 walls should be TNN");
        assert_eq!(tnt_200, 1, "1 interior 200 wall should be TNT");
        assert_eq!(tnt_100, 1, "1 interior 100 wall should be TNT");
        assert_eq!(tnn_100, 0, "no outer 100 walls");
    }

    #[test]
    fn distinct_symbols_tag_each_wall_group_including_third_custom_code() {
        let drawing = Drawing {
            paint: Vec::new(),
            hatches: vec![
                HatchArea { layer: 0, pattern: "ANSI31".into(), loops: vec![rectangle(0.0, 0.0, 3000.0, 200.0)] },
                HatchArea { layer: 1, pattern: "ANSI31".into(), loops: vec![rectangle(0.0, 1000.0, 3000.0, 100.0)] },
                HatchArea { layer: 2, pattern: "SOLID".into(), loops: vec![rectangle(0.0, 2000.0, 2000.0, 100.0)] },
            ],
            segments: Vec::new(),
            labels: Vec::new(),
            fills: Vec::new(),
            layers: vec!["W_OUT".into(), "W_IN".into(), "W_WC".into()],
            bounds: [0.0; 4],
            skipped: 0,
            truncated: false,
            missing: Vec::new(),
            xrefs: Vec::new(),
            layer_colours: Vec::new(),
        };
        let groups = vec![
            WallCodeGroup { code: "TNN".into(), symbols: vec![Symbol { layer: "W_OUT".into(), pattern: "ANSI31".into() }] },
            WallCodeGroup { code: "TNT".into(), symbols: vec![Symbol { layer: "W_IN".into(), pattern: "ANSI31".into() }] },
            WallCodeGroup { code: "TVS".into(), symbols: vec![Symbol { layer: "W_WC".into(), pattern: "SOLID".into() }] },
        ];
        let region = [[-500.0, -500.0], [4000.0, -500.0], [4000.0, 3000.0], [-500.0, 3000.0]];
        let tagged = scan_tagged_walls(&drawing, &region, &groups);
        let summary: Vec<(String, u32)> = tagged.into_iter().map(|w| (w.code, w.width)).collect();
        assert_eq!(
            summary,
            vec![("TNN".into(), 200), ("TNT".into(), 100), ("TVS".into(), 100)]
        );
    }

    #[test]
    fn transition_collar_between_150_and_170_is_not_left_unpainted() {
        // A 200 wall stepping down to a 100 wall via a 160 mm thick collar (150..170 dead zone).
        let area = outline(&[
            [0.0, 0.0],
            [1000.0, 0.0],
            [1000.0, 40.0],
            [1400.0, 40.0],
            [1400.0, 100.0],
            [2400.0, 100.0],
            [2400.0, 200.0],
            [0.0, 200.0],
        ]);
        let parts = split(&area).unwrap();
        let total = surface(&parts, 100) + surface(&parts, 200);
        // Full polygon area: 1000*200 + 400*160 + 1000*100 = 364_000.
        assert!((total - 364_000.0).abs() < 100.0, "total painted area was {total}");
    }

    #[test]
    fn oversized_slanted_hatch_fallback_does_not_emit_empty_wall() {
        // Curved ring (> 4000 edges, 100 mm thick) so split returns None (>20% slanted),
        // forcing fallback_parts where dwg::fill returns empty (> MAX_HATCH_EDGES).
        let n = 2100usize;
        let circle = |r: f32| {
            let pts: Vec<[f32; 2]> = (0..n)
                .map(|i| {
                    let a = std::f32::consts::TAU * i as f32 / n as f32;
                    [r * a.cos(), r * a.sin()]
                })
                .collect();
            outline(&pts)
        };
        let drawing = Drawing {
            paint: Vec::new(),
            hatches: vec![HatchArea {
                layer: 0,
                pattern: "ANSI31".into(),
                loops: vec![circle(2000.0), circle(1900.0)],
            }],
            segments: Vec::new(),
            labels: Vec::new(),
            fills: Vec::new(),
            layers: vec!["TUONG".into()],
            bounds: [0.0; 4],
            skipped: 0,
            truncated: false,
            missing: Vec::new(),
            xrefs: Vec::new(),
            layer_colours: Vec::new(),
        };
        let region = [[-3000.0, -3000.0], [3000.0, -3000.0], [3000.0, 3000.0], [-3000.0, 3000.0]];
        let sym = Symbol { layer: "TUONG".into(), pattern: "ANSI31".into() };
        let painted = paint(&drawing, &region, &[sym]);
        assert!(painted.walls.iter().all(|w| !w.quads.is_empty()));
        assert_eq!(painted.other, 1);
    }

    #[test]
    fn hole_touching_top_edge_of_outer_loop_stays_a_hole() {
        // Outer loop y in [0, 200], inner hole touching top edge y = 200 (first edge on y = 200).
        let outer = outline(&[[0.0, 0.0], [1000.0, 0.0], [1000.0, 200.0], [0.0, 200.0]]);
        let hole = outline(&[[400.0, 200.0], [600.0, 200.0], [600.0, 100.0], [400.0, 100.0]]);
        let hatch = HatchArea { layer: 0, pattern: "ANSI31".into(), loops: vec![outer, hole] };
        let grouped = pieces(&hatch);
        assert_eq!(grouped.len(), 1, "hole touching outer top edge must stay grouped with outer loop");
    }

    #[test]
    fn split_separates_disconnected_100_components_so_jamb_widens() {
        // One connected hatch:
        // - Vertical 200 wall at x in [0, 200], y in [0, 2000]
        // - Branching 100 partition at x in [200, 1200], y in [0, 100] (far from door)
        // - Short 100x200 jamb at x in [0, 100], y in [2000, 2200] (measures along=100, across=2200 -> 100)
        //   touching a 200 door opening at x in [100, 1100], y in [2000, 2200].
        let hatch_loop = outline(&[
            [0.0, 0.0],
            [1200.0, 0.0],
            [1200.0, 100.0],
            [200.0, 100.0],
            [200.0, 2000.0],
            [100.0, 2000.0],
            [100.0, 2200.0],
            [0.0, 2200.0],
        ]);
        let parts = split(&hatch_loop).unwrap();
        let mut walls: Vec<Wall> = parts
            .into_iter()
            .map(|(width, quads)| Wall { width, opening: false, quads, height_mm: None })
            .collect();
        walls.push(Wall {
            width: 200,
            opening: true,
            quads: vec![[[100.0, 2000.0], [100.0, 2200.0], [1100.0, 2200.0], [1100.0, 2000.0]]],
            height_mm: None,
        });
        openings::widen_jambs(&mut walls);
        let area_of = |w: u32| -> f32 {
            walls
                .iter()
                .filter(|wall| !wall.opening && wall.width == w)
                .flat_map(|wall| &wall.quads)
                .map(|q| {
                    (0..4)
                        .map(|i| q[i][0] * q[(i + 1) % 4][1] - q[(i + 1) % 4][0] * q[i][1])
                        .sum::<f32>()
                        .abs()
                        / 2.0
                })
                .sum()
        };
        // Partition is 1000x100 = 100_000 (stays 100); vertical wall (200x2000 = 400_000) + jamb (100x200 = 20_000) = 420_000 (200).
        assert!((area_of(100) - 100_000.0).abs() < 100.0, "100 area was {}", area_of(100));
        assert!((area_of(200) - 420_000.0).abs() < 100.0, "200 area was {}", area_of(200));
    }

    #[test]
    fn inner_corner_100_protrusion_next_to_200_l_corner_is_classified_as_100() {
        // Matches real DWG corner above a 300 mm column:
        // - Far-left 100 horizontal wall [0..200, 250..350] (adds extra grid line y=250)
        // - Left vertical 200 wall [200..400, -500..350]
        // - Horizontal 200 wall [400..2400, 150..350]
        // - Right vertical 200 wall [2500..2700, 0..2000]
        // - 100x150 protrusion tucked into the inner corner above the 300 column: [2400..2500, 0..150]
        let area = outline(&[
            [0.0, 350.0],
            [2500.0, 350.0],
            [2500.0, 2000.0],
            [2700.0, 2000.0],
            [2700.0, 0.0],
            [2400.0, 0.0],
            [2400.0, 150.0],
            [400.0, 150.0],
            [400.0, -500.0],
            [200.0, -500.0],
            [200.0, 250.0],
            [0.0, 250.0],
        ]);
        let parts = split(&area).unwrap();
        // 100 area = far-left 100 wall (200*100 = 20_000) + inner-corner 100x150 protrusion (15_000) = 35_000.
        // 200 area = left vert (200*850 = 170_000) + horiz (2100*200 = 420_000) + right vert (200*2000 = 400_000) = 990_000.
        assert!((surface(&parts, 100) - 35_000.0).abs() < 100.0, "100 area was {}", surface(&parts, 100));
        assert!((surface(&parts, 200) - 990_000.0).abs() < 100.0, "200 area was {}", surface(&parts, 200));
    }

    #[test]
    fn offset_200_wall_dogleg_and_inner_chamfer_stay_200() {
        // 100 mm dog-leg jog in a 200 mm horizontal wall must stay 200 throughout.
        let dogleg = outline(&[
            [0.0, 0.0],
            [1200.0, 0.0],
            [1200.0, 100.0],
            [2200.0, 100.0],
            [2200.0, 300.0],
            [1000.0, 300.0],
            [1000.0, 200.0],
            [0.0, 200.0],
        ]);
        let parts = split(&dogleg).unwrap();
        assert_eq!(surface(&parts, 100), 0.0, "dogleg should have no 100 area");
        assert!((surface(&parts, 200) - 460_000.0).abs() < 100.0, "200 area was {}", surface(&parts, 200));

        // 200 L-corner with a 45° triangular inner haunch (100x100 triangle) must stay 200.
        let haunch = outline(&[
            [0.0, 200.0],
            [900.0, 200.0],
            [1000.0, 300.0],
            [1000.0, 1200.0],
            [1200.0, 1200.0],
            [1200.0, 0.0],
            [0.0, 0.0],
        ]);
        let parts = split(&haunch).unwrap();
        assert_eq!(surface(&parts, 100), 0.0, "45-deg inner haunch should stay 200");
        assert!((surface(&parts, 200) - 445_000.0).abs() < 100.0, "200 area was {}", surface(&parts, 200));
    }

    #[test]
    fn thin_50mm_lining_wall_is_classified_as_100() {
        let parts = split(&rectangle(0.0, 0.0, 50.0, 2000.0)).unwrap();
        assert!((surface(&parts, 100) - 100_000.0).abs() < 10.0, "100 area was {}", surface(&parts, 100));
        assert_eq!(surface(&parts, 200), 0.0);
        // Very thin slivers (< 45 mm) remain excluded.
        let sliver = split(&rectangle(0.0, 0.0, 30.0, 2000.0)).unwrap();
        assert_eq!(surface(&sliver, 100), 0.0);
    }
}
