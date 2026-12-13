//! Reads the lines of a DWG drawing: model space with blocks expanded, as plain segments.

mod entities;
mod hatch;
mod shapes;
mod text;

use acadrust::DwgReader;
use entities::Builder;
use shapes::Map;
use std::collections::HashMap;
use std::path::Path;

const MAX_SEGMENTS: usize = 20_000_000;
const MAX_DEPTH: u32 = 6;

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

pub struct Drawing {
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
}

pub fn length_sq(s: &Segment) -> f32 {
    (s.to[0] - s.from[0]).powi(2) + (s.to[1] - s.from[1]).powi(2)
}

pub fn read(path: &Path) -> Result<Drawing, String> {
    let document = DwgReader::from_file(path)
        .and_then(|mut reader| reader.read())
        .map_err(|e| e.to_string())?;
    let mut builder = Builder {
        folder: path.parent().map(Path::to_path_buf).unwrap_or_default(),
        loaded: HashMap::new(),
        out: Drawing {
            segments: Vec::new(),
            labels: Vec::new(),
            fills: Vec::new(),
            layers: Vec::new(),
            bounds: [0.0; 4],
            skipped: 0,
            truncated: false,
            missing: Vec::new(),
        },
    };
    builder.entities(&document, document.model_space_entities(), &Map::IDENTITY, 0);
    let mut out = builder.out;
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
