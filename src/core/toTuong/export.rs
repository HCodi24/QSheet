//! Writes the colouring into a copy of the drawing, one new layer per wall width.

use super::Wall;
use crate::core::dwg::PAINT_LAYER;
use acadrust::entities::Solid;
use acadrust::tables::Layer;
use acadrust::types::{Color, Transparency, Vector3};
use acadrust::{DwgReader, DwgWriter, EntityType};
use std::path::Path;

/// `colours` are for the 100 and the 200 walls. Paint already in the source is replaced, and only
/// such a painted copy may be written over itself: an original drawing is never written to.
pub fn write(source: &Path, output: &Path, walls: &[Wall], colours: [[u8; 3]; 2]) -> Result<(), String> {
    let same = |path: &Path| path.canonicalize().ok();
    let onto_source = same(output).is_some() && same(output) == same(source);
    let mut document = DwgReader::from_file(source)
        .and_then(|mut reader| reader.read())
        .map_err(|e| e.to_string())?;
    let old: Vec<_> = document
        .entities()
        .filter(|e| e.common().layer.starts_with(PAINT_LAYER))
        .map(|e| e.common().handle)
        .collect();
    if onto_source && old.is_empty() {
        return Err("Hãy lưu ra file khác, không ghi đè bản vẽ gốc".into());
    }
    for handle in old {
        document.remove_entity(handle);
    }
    for (width, [r, g, b]) in [100, 200].into_iter().zip(colours) {
        let mut quads = walls.iter().filter(|w| w.width == width).flat_map(|w| &w.quads).peekable();
        if quads.peek().is_none() {
            continue;
        }
        let name = format!("{PAINT_LAYER}{width}");
        // A drawing painted before already has the layer, perhaps in another colour.
        let colour = Color::from_rgb(r, g, b);
        match document.layers.get_mut(&name) {
            Some(layer) => layer.color = colour,
            None => document.layers.add(Layer::with_color(name.clone(), colour)).map_err(|e| e.to_string())?,
        }
        for quad in quads {
            let p = quad.map(|[x, y]| Vector3::new(f64::from(x), f64::from(y), 0.0));
            // SOLID takes its last two corners crosswise.
            let mut solid = Solid::new(p[0], p[1], p[3], p[2]);
            solid.common.layer = name.clone();
            solid.common.transparency = Transparency::from_percent(0.5);
            document.add_entity(EntityType::Solid(solid)).map_err(|e| e.to_string())?;
        }
    }
    // Written beside the target first, so a failed save leaves the old file whole.
    let draft = output.with_extension("dwg.tmp");
    DwgWriter::write_to_file(&draft, &document)
        .map_err(|e| e.to_string())
        .and_then(|()| std::fs::rename(&draft, output).map_err(|e| e.to_string()))
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&draft);
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::dwg;

    #[test]
    fn saving_over_a_painted_copy_replaces_its_paint_and_spares_the_original() {
        let dir = std::env::temp_dir().join(format!("qsheet-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (original, copy) = (dir.join("goc.dwg"), dir.join("to.dwg"));
        // The reader refuses a drawing with no lines.
        let mut plan = acadrust::CadDocument::new();
        let line = acadrust::entities::Line::from_points(Vector3::new(0.0, 0.0, 0.0), Vector3::new(1000.0, 0.0, 0.0));
        plan.add_entity(EntityType::Line(line)).unwrap();
        DwgWriter::write_to_file(&original, &plan).unwrap();
        let wall = |width, x: f32| Wall {
            width,
            opening: false,
            quads: vec![[[x, 0.0], [x + 100.0, 0.0], [x + 100.0, 100.0], [x, 100.0]]],
        };
        let colours = [[255, 0, 0], [0, 0, 255]];
        assert!(write(&original, &original, &[wall(100, 0.0)], colours).is_err());
        write(&original, &copy, &[wall(100, 0.0), wall(200, 500.0)], colours).unwrap();
        write(&copy, &copy, &[wall(200, 900.0)], colours).unwrap();
        let drawing = dwg::read(&copy).unwrap();
        assert_eq!(drawing.fills.len(), 1);
        assert!(!copy.with_extension("dwg.tmp").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
