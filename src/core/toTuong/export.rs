//! Writes the colouring into a copy of the drawing, one new layer per wall width.

use super::Wall;
use crate::core::dwg::PAINT_LAYER;
use acadrust::entities::Solid;
use acadrust::tables::Layer;
use acadrust::types::{Color, Transparency, Vector3};
use acadrust::{DwgReader, DwgWriter, EntityType};
use std::path::Path;

/// `colours` are for the 100 and the 200 walls. The source file is never written to.
pub fn write(source: &Path, output: &Path, walls: &[Wall], colours: [[u8; 3]; 2]) -> Result<(), String> {
    let same = |path: &Path| path.canonicalize().ok();
    if same(output).is_some() && same(output) == same(source) {
        return Err("Hãy lưu ra file khác, không ghi đè bản vẽ gốc".into());
    }
    let mut document = DwgReader::from_file(source)
        .and_then(|mut reader| reader.read())
        .map_err(|e| e.to_string())?;
    for (width, [r, g, b]) in [100, 200].into_iter().zip(colours) {
        let mut quads = walls.iter().filter(|w| w.width == width).flat_map(|w| &w.quads).peekable();
        if quads.peek().is_none() {
            continue;
        }
        let name = format!("{PAINT_LAYER}{width}");
        // A drawing painted before already has the layer.
        let _ = document.layers.add(Layer::with_color(name.clone(), Color::from_rgb(r, g, b)));
        for quad in quads {
            let p = quad.map(|[x, y]| Vector3::new(f64::from(x), f64::from(y), 0.0));
            // SOLID takes its last two corners crosswise.
            let mut solid = Solid::new(p[0], p[1], p[3], p[2]);
            solid.common.layer = name.clone();
            solid.common.transparency = Transparency::from_percent(0.5);
            document.add_entity(EntityType::Solid(solid)).map_err(|e| e.to_string())?;
        }
    }
    DwgWriter::write_to_file(output, &document).map_err(|e| e.to_string())
}
