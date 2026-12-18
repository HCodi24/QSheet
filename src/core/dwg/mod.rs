//! Reads the lines of a DWG drawing: model space with blocks expanded, as plain segments.

mod entities;
mod hatch;
mod shapes;
mod text;

use acadrust::DwgReader;
use entities::Builder;
use shapes::Map;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const MAX_SEGMENTS: usize = 20_000_000;
const MAX_DEPTH: u32 = 6;
/// Layers holding the wall colouring this app saves; their solids are paint, not linework.
pub const PAINT_LAYER: &str = "QS_TUONG_";

pub struct Segment {
    pub from: [f32; 2],
    pub to: [f32; 2],
    pub layer: u16,
    /// Distance between the lines of the hatch this belongs to; 0 for a drawn line.
    pub gap: f32,
}

/// A solid-filled trapezium.
pub struct Fill {
    pub corners: [[f32; 2]; 4],
    pub layer: u16,
}

pub struct Label {
    pub at: [f32; 2],
    pub height: f32,
    /// Radians, counter-clockwise.
    pub rotation: f32,
    pub text: String,
    pub layer: u16,
}

/// One hatch entity as placed in the drawing: its pattern and the outlines that bound it.
pub struct HatchArea {
    pub layer: u16,
    pub pattern: String,
    /// Each boundary path as its straight edges; a point is in the hatch by the even-odd rule.
    pub loops: Vec<Vec<[[f32; 2]; 2]>>,
}

pub struct Drawing {
    /// The paint layers found, with their colour.
    pub paint: Vec<(u16, [u8; 3])>,
    pub hatches: Vec<HatchArea>,
    pub segments: Vec<Segment>,
    pub labels: Vec<Label>,
    pub fills: Vec<Fill>,
    pub layers: Vec<String>,
    /// Left, bottom, right, top.
    pub bounds: [f32; 4],
    /// Left out because the reader does not draw them: meshes, points and rarer objects.
    pub skipped: usize,
    pub truncated: bool,
    /// Referenced drawings (xref) that were not found next to the file.
    pub missing: Vec<String>,
    /// The colour each layer has in the file (index-wise like `layers`), where it is a real one.
    pub layer_colours: Vec<Option<[u8; 3]>>,
    /// Every referenced drawing the file inserts: how it was read and how many times it is placed.
    pub xrefs: Vec<Xref>,
}

/// How a referenced drawing was read: `bound` into the file itself, `loaded` from its own file, or
/// `missing` (not found).
#[derive(Clone, Debug)]
pub struct Xref {
    pub name: String,
    pub state: &'static str,
    pub count: usize,
}

pub fn length_sq(s: &Segment) -> f32 {
    (s.to[0] - s.from[0]).powi(2) + (s.to[1] - s.from[1]).powi(2)
}

/// The lines to draw for a view: those crossing `window` (left, bottom, right, top) and at least
/// `pixel` long, longest first, at most `limit`. Hatching closer than three pixels is left out.
/// `segments` must be sorted longest first, as `read` leaves them.
pub fn visible(
    segments: &[Segment],
    window: [f32; 4],
    pixel: f32,
    limit: usize,
) -> impl Iterator<Item = &Segment> {
    let [left, bottom, right, top] = window;
    segments
        .iter()
        .take_while(move |s| length_sq(s) >= pixel * pixel)
        .filter(move |s| {
            (s.gap == 0.0 || s.gap >= 3.0 * pixel)
                && s.from[0].max(s.to[0]) >= left
                && s.from[0].min(s.to[0]) <= right
                && s.from[1].max(s.to[1]) >= bottom
                && s.from[1].min(s.to[1]) <= top
        })
        .take(limit)
}

/// Even-odd rule: a ray to the right crosses the edges an odd number of times.
pub fn inside<'a>([x, y]: [f32; 2], edges: impl IntoIterator<Item = &'a [[f32; 2]; 2]>) -> bool {
    edges
        .into_iter()
        .filter(|[a, b]| (a[1] > y) != (b[1] > y) && x < a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]))
        .count()
        % 2
        == 1
}

/// Every line that has any part inside `polygon` (drawing coordinates), however short.
pub fn within<'a>(segments: &'a [Segment], polygon: &'a [[f32; 2]]) -> impl Iterator<Item = &'a Segment> {
    let bounds = polygon.iter().fold(
        [f32::MAX, f32::MAX, f32::MIN, f32::MIN],
        |[left, bottom, right, top], &[x, y]| [left.min(x), bottom.min(y), right.max(x), top.max(y)],
    );
    let edges = move || polygon.iter().zip(polygon.iter().cycle().skip(1));
    let outline: Vec<[[f32; 2]; 2]> = edges().map(|(&a, &b)| [a, b]).collect();
    let side = |a: [f32; 2], b: [f32; 2], p: [f32; 2]| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
    segments.iter().filter(move |s| {
        s.from[0].max(s.to[0]) >= bounds[0]
            && s.from[0].min(s.to[0]) <= bounds[2]
            && s.from[1].max(s.to[1]) >= bounds[1]
            && s.from[1].min(s.to[1]) <= bounds[3]
            && (inside(s.from, &outline)
                || inside(s.to, &outline)
                // Both ends outside: the line may still cross the region.
                || edges().any(|(&a, &b)| {
                    side(a, b, s.from) * side(a, b, s.to) < 0.0 && side(s.from, s.to, a) * side(s.from, s.to, b) < 0.0
                }))
    })
}

/// Every line as five little-endian `f32`: x1, y1, x2, y2, layer. Millions of lines are too many
/// to send to the window as JSON.
pub fn pack<'a>(segments: impl IntoIterator<Item = &'a Segment>) -> Vec<u8> {
    segments
        .into_iter()
        .flat_map(|s| [s.from[0], s.from[1], s.to[0], s.to[1], f32::from(s.layer)])
        .flat_map(f32::to_le_bytes)
        .collect()
}

/// Every solid fill of the drawing as nine little-endian `f32`: the four corners' x and y, then the
/// layer. The saved wall colouring is left out; it is drawn on its own.
pub fn pack_fills(drawing: &Drawing) -> Vec<u8> {
    let paint = |layer: u16| drawing.paint.iter().any(|p| p.0 == layer);
    drawing
        .fills
        .iter()
        .filter(|f| !paint(f.layer))
        .flat_map(|f| f.corners.into_iter().flatten().chain([f32::from(f.layer)]))
        .flat_map(f32::to_le_bytes)
        .collect()
}

/// The area bounded by `edges` as trapeziums, holes left out.
pub fn fill(edges: &[[[f32; 2]; 2]]) -> Vec<[[f32; 2]; 4]> {
    let edges: Vec<_> = edges.iter().map(|[a, b]| (a.map(f64::from), b.map(f64::from))).collect();
    hatch::trapeziums(&edges)
        .into_iter()
        .map(|corners| corners.map(|p| p.map(|v| v as f32)))
        .collect()
}

pub fn read(path: &Path) -> Result<Drawing, String> {
    read_with(path, &[])
}

/// Like `read`, also looking for referenced drawings in `xref_folders`.
pub fn read_with(path: &Path, xref_folders: &[PathBuf]) -> Result<Drawing, String> {
    let document = DwgReader::from_file(path)
        .and_then(|mut reader| reader.read())
        .map_err(|e| e.to_string())?;
    let mut builder = Builder {
        folder: path.parent().map(Path::to_path_buf).unwrap_or_default(),
        extra: xref_folders.to_vec(),
        index: None,
        loaded: HashMap::new(),
        out: Drawing {
            paint: Vec::new(),
            hatches: Vec::new(),
            segments: Vec::new(),
            labels: Vec::new(),
            fills: Vec::new(),
            layers: Vec::new(),
            bounds: [0.0; 4],
            skipped: 0,
            truncated: false,
            missing: Vec::new(),
            xrefs: Vec::new(),
            layer_colours: Vec::new(),
        },
    };
    builder.entities(&document, document.model_space_entities(), &Map::IDENTITY, 0);
    let mut out = builder.out;
    for (index, name) in out.layers.iter().enumerate() {
        if !name.starts_with(PAINT_LAYER) {
            continue;
        }
        if let Some((r, g, b)) = document.layers.get(name).and_then(|l| l.color.rgb()) {
            out.paint.push((index as u16, [r, g, b]));
        }
    }
    out.layer_colours = out
        .layers
        .iter()
        .map(|name| document.layers.get(name)?.color.rgb().map(|(r, g, b)| [r, g, b]))
        .collect();
    if out.segments.is_empty() {
        return Err("Bản vẽ không có đường nét nào trong model space".into());
    }
    // The view fits the bulk of the drawing: a stray line far away must not shrink everything.
    let spread = |axis: usize| {
        let mut v: Vec<f32> = out.segments.iter().flat_map(|s| [s.from[axis], s.to[axis]]).collect();
        v.sort_by(f32::total_cmp);
        (v[v.len() / 200], v[v.len() - 1 - v.len() / 200])
    };
    let (x, y) = (spread(0), spread(1));
    let bounds = [x.0, y.0, x.1, y.1];
    out.bounds = bounds;
    // Longest first, so the viewer can stop as soon as the rest is too small to see.
    out.segments.sort_by(|a, b| length_sq(b).total_cmp(&length_sq(a)));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_writes_five_numbers_a_line() {
        let segments = [Segment { from: [1.0, 2.0], to: [3.0, 4.0], layer: 5, gap: 0.0 }];
        let numbers: Vec<f32> = pack(&segments).chunks(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect();
        assert_eq!(numbers, [1.0, 2.0, 3.0, 4.0, 5.0]);
    }

    #[test]
    fn a_region_keeps_every_line_that_reaches_into_it() {
        let line = |from, to| Segment { from, to, layer: 0, gap: 0.0 };
        let segments = [
            line([1.0, 1.0], [1.1, 1.0]),   // tiny, inside
            line([-5.0, 5.0], [15.0, 5.0]), // crosses, both ends outside
            line([9.0, 9.0], [20.0, 20.0]), // one end inside
            line([20.0, 0.0], [30.0, 0.0]), // away
            line([-1.0, 8.0], [2.0, 12.0]), // in the bounds of the corner, outside the outline
        ];
        let triangle_cut = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [2.0, 10.0], [0.0, 8.0]];
        let kept: Vec<f32> = within(&segments, &triangle_cut).map(|s| s.from[0]).collect();
        assert_eq!(kept, [1.0, -5.0, 9.0]);
    }

    #[test]
    fn a_view_keeps_short_lines_near_it_only() {
        let line = |x: f32, length: f32| Segment { from: [x, 0.0], to: [x + length, 0.0], layer: 0, gap: 0.0 };
        let segments = [line(1000.0, 500.0), line(0.0, 200.0), line(10.0, 0.1)];
        let seen: Vec<f32> = visible(&segments, [-50.0, -50.0, 300.0, 50.0], 1.0, 10).map(|s| s.from[0]).collect();
        assert_eq!(seen, [0.0]);
    }

    #[test]
    fn paint_layer_with_aci_colour_is_recognised_as_saved_paint() {
        use acadrust::entities::{Line, Solid};
        use acadrust::tables::Layer;
        use acadrust::types::{Color, Vector3};
        use acadrust::{CadDocument, DwgWriter, EntityType};

        let dir = std::env::temp_dir().join(format!("qsheet-paint-aci-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("aci.dwg");

        let mut plan = CadDocument::new();
        let line = Line::from_points(Vector3::new(0.0, 0.0, 0.0), Vector3::new(1000.0, 0.0, 0.0));
        plan.add_entity(EntityType::Line(line)).unwrap();

        let layer_name = format!("{PAINT_LAYER}100");
        plan.layers.add(Layer::with_color(layer_name.clone(), Color::Index(1))).unwrap();
        let mut solid = Solid::new(
            Vector3::new(0.0, 0.0, 0.0),
            Vector3::new(100.0, 0.0, 0.0),
            Vector3::new(0.0, 100.0, 0.0),
            Vector3::new(100.0, 100.0, 0.0),
        );
        solid.common.layer = layer_name;
        plan.add_entity(EntityType::Solid(solid)).unwrap();
        DwgWriter::write_to_file(&file, &plan).unwrap();

        let drawing = read(&file).unwrap();
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(drawing.paint.len(), 1);
        assert_eq!(drawing.paint[0].1, [255, 0, 0]);
        assert!(pack_fills(&drawing).is_empty());
    }

    /// `TEST_DWG=path cargo test reads_real_drawing -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn reads_real_drawing() {
        let path = std::env::var("TEST_DWG").unwrap();
        let drawing = read(Path::new(&path)).unwrap();
        println!(
            "{} segments, {} fills, {} layers, bounds {:?}, skipped {}, truncated {}",
            drawing.segments.len(), drawing.fills.len(), drawing.layers.len(), drawing.bounds, drawing.skipped, drawing.truncated
        );
        println!("missing xref: {:?}", drawing.missing);
        if let Ok(out) = std::env::var("TEST_DUMP") {
            let text: String = drawing
                .segments
                .iter()
                .map(|s| format!("{} {} {} {} {}
", s.from[0], s.from[1], s.to[0], s.to[1], s.layer))
                .collect();
            std::fs::write(out, text).unwrap();
        }
    }
}
