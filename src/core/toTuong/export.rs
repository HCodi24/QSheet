//! Writes a complete wall colouring into a DWG on dedicated paint layers.

use crate::core::dwg::PAINT_LAYER;
use acadrust::entities::Solid;
use acadrust::tables::Layer;
use acadrust::types::{Color, Transparency, Vector3};
use acadrust::{DwgReader, DwgWriter, EntityType};
use std::path::Path;

pub struct PaintLayer {
    pub name: String,
    pub colour: [u8; 3],
    pub polygons: Vec<Vec<[f64; 2]>>,
}

/// Writes the complete paint snapshot, including when the target is the source drawing.
pub fn write(source: &Path, output: &Path, layers: &[PaintLayer]) -> Result<(), String> {
    let mut document = DwgReader::from_file(source)
        .and_then(|mut reader| reader.read())
        .map_err(|e| e.to_string())?;
    let old: Vec<_> = document
        .model_space_entities()
        .into_iter()
        .filter(|e| matches!(e, EntityType::Solid(_)) && e.common().layer.starts_with(PAINT_LAYER))
        .map(|e| e.common().handle)
        .collect();
    for handle in old {
        document.remove_entity(handle);
    }
    for PaintLayer { name, colour: [r, g, b], polygons } in layers {
        if !name.starts_with(PAINT_LAYER) {
            return Err("Tên layer tô tường không hợp lệ".into());
        }
        let colour = Color::from_rgb(*r, *g, *b);
        match document.layers.get_mut(name) {
            Some(layer) => layer.color = colour,
            None => document.layers.add(Layer::with_color(name.clone(), colour)).map_err(|e| e.to_string())?,
        }
        for polygon in polygons {
            if polygon.len() < 3 || !polygon.iter().flatten().all(|v| v.is_finite()) {
                return Err("Hình tô tường không hợp lệ".into());
            }
            let point = |[x, y]: [f64; 2]| Vector3::new(x, y, 0.0);
            let mut add_solid = |a, b, c, d| {
                // SOLID takes its last two corners crosswise.
                let mut solid = Solid::new(point(a), point(b), point(d), point(c));
                solid.common.layer = name.clone();
                solid.common.transparency = Transparency::from_percent(0.5);
                document.add_entity(EntityType::Solid(solid)).map_err(|e| e.to_string())
            };
            if let [a, b, c, d] = polygon.as_slice() {
                add_solid(*a, *b, *c, *d)?;
            } else {
                // Clipping produces convex pieces. Encode each triangle as a three-corner SOLID.
                for edge in polygon[1..].windows(2) {
                    add_solid(polygon[0], edge[0], edge[1], edge[1])?;
                }
            }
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

    fn square(name: &str, colour: [u8; 3], x: f64) -> PaintLayer {
        PaintLayer {
            name: name.to_string(),
            colour,
            polygons: vec![vec![[x, 0.0], [x + 100.0, 0.0], [x + 100.0, 100.0], [x, 100.0]]],
        }
    }

    fn assert_layer(drawing: &dwg::Drawing, layer: &PaintLayer) {
        let index = drawing
            .layers
            .iter()
            .position(|name| name == &layer.name)
            .unwrap_or_else(|| panic!("thiếu lớp {}", layer.name)) as u16;
        assert!(drawing.paint.contains(&(index, layer.colour)), "sai màu lớp {}", layer.name);
        assert_eq!(drawing.layer_colours[usize::from(index)], Some(layer.colour));
        let expected: Vec<[[f32; 2]; 4]> = layer
            .polygons
            .iter()
            .map(|polygon| {
                let [a, b, c, d] = polygon.as_slice() else { panic!("hình tô phải có 4 đỉnh") };
                [*a, *b, *c, *d].map(|[x, y]| [x as f32, y as f32])
            })
            .collect();
        let actual: Vec<[[f32; 2]; 4]> = drawing
            .fills
            .iter()
            .filter(|fill| fill.layer == index)
            .map(|fill| fill.corners)
            .collect();
        assert_eq!(actual, expected, "sai vị trí hình tô của lớp {}", layer.name);
    }

    #[test]
    fn saving_the_paint_snapshot_keeps_all_visible_regions_and_spares_the_original() {
        let dir = std::env::temp_dir().join(format!("qsheet-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (original, copy) = (dir.join("goc.dwg"), dir.join("to.dwg"));
        // The reader refuses a drawing with no lines.
        let mut plan = acadrust::CadDocument::new();
        let line = acadrust::entities::Line::from_points(Vector3::new(0.0, 0.0, 0.0), Vector3::new(1000.0, 0.0, 0.0));
        plan.add_entity(EntityType::Line(line)).unwrap();
        DwgWriter::write_to_file(&original, &plan).unwrap();
        let wall = |width, colour, x: f64| PaintLayer {
            name: format!("{PAINT_LAYER}{width}"),
            colour,
            polygons: vec![vec![[x, 0.0], [x + 100.0, 0.0], [x + 100.0, 100.0], [x, 100.0]]],
        };
        let red = [255, 0, 0];
        let blue = [0, 0, 255];
        write(&original, &copy, &[wall(100, red, 0.0)]).unwrap();
        write(&copy, &copy, &[wall(100, red, 0.0), wall(200, blue, 500.0)]).unwrap();
        let drawing = dwg::read(&copy).unwrap();
        assert_eq!(drawing.fills.len(), 2);
        assert!(drawing.paint.iter().any(|&(_, colour)| colour == red));
        assert!(drawing.paint.iter().any(|&(_, colour)| colour == blue));
        assert!(dwg::read(&original).unwrap().fills.is_empty());

        let mut clipped = wall(100, red, 0.0);
        clipped.polygons[0] = vec![[0.0, 0.0], [100.0, 0.0], [100.0, 50.0], [50.0, 100.0], [0.0, 100.0]];
        write(&copy, &copy, &[clipped]).unwrap();
        let drawing = dwg::read(&copy).unwrap();
        assert_eq!(drawing.fills.len(), 3);
        let area: f32 = drawing.fills.iter().map(|fill| {
            let [a, b, c, d] = fill.corners;
            let cross = |p: [f32; 2], q: [f32; 2]| {
                (p[0] - a[0]) * (q[1] - a[1]) - (p[1] - a[1]) * (q[0] - a[0])
            };
            (cross(b, c) + cross(c, d)).abs() / 2.0
        }).sum();
        assert_eq!(area, 8_750.0);
        write(&copy, &copy, &[]).unwrap();
        assert!(dwg::read(&copy).unwrap().fills.is_empty());
        write(&copy, &copy, &[wall(200, blue, 500.0)]).unwrap();
        assert!(!copy.with_extension("dwg.tmp").exists());

        // Ctrl+S must also work on the original before it has any paint layers.
        let original_bytes = std::fs::read(&original).unwrap();
        let mut invalid = wall(100, red, 0.0);
        invalid.polygons[0].truncate(2);
        assert!(write(&original, &original, &[invalid]).is_err());
        assert_eq!(std::fs::read(&original).unwrap(), original_bytes);
        write(&original, &original, &[wall(100, red, 0.0)]).unwrap();
        assert_eq!(dwg::read(&original).unwrap().fills.len(), 1);
        assert!(!original.with_extension("dwg.tmp").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn height_paint_layers_round_trip_through_the_dwg_reader() {
        let dir = std::env::temp_dir().join(format!("qsheet-height-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let sample = dir.join("mau.dwg");
        let mut plan = acadrust::CadDocument::new();
        let line = acadrust::entities::Line::from_points(Vector3::new(0.0, 0.0, 0.0), Vector3::new(1000.0, 0.0, 0.0));
        plan.add_entity(EntityType::Line(line)).unwrap();
        DwgWriter::write_to_file(&sample, &plan).unwrap();

        let layers = [
            square("QS_TUONG_200_H650", [14, 165, 233], 0.0),
            square("QS_TUONG_200_H900", [16, 185, 129], 200.0),
            square("QS_TUONG_200_HNA", [115, 115, 115], 400.0),
            square("QS_TUONG_200", [124, 58, 237], 600.0),
            square("QS_TUONG_100", [225, 29, 72], 800.0),
        ];
        write(&sample, &sample, &layers).unwrap();

        let drawing = dwg::read(&sample).unwrap();
        assert_eq!(drawing.fills.len(), layers.len());
        for layer in &layers {
            assert_layer(&drawing, layer);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn saving_into_the_sample_keeps_existing_height_and_width_layers() {
        let dir = std::env::temp_dir().join(format!("qsheet-height-keep-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let sample = dir.join("mau.dwg");
        let mut plan = acadrust::CadDocument::new();
        let line = acadrust::entities::Line::from_points(Vector3::new(0.0, 0.0, 0.0), Vector3::new(1000.0, 0.0, 0.0));
        plan.add_entity(EntityType::Line(line)).unwrap();
        DwgWriter::write_to_file(&sample, &plan).unwrap();

        // The first save writes the height layer H650 beside the old width layers 100 and 200.
        let first = [
            square("QS_TUONG_200_H650", [14, 165, 233], 0.0),
            square("QS_TUONG_100", [225, 29, 72], 200.0),
            square("QS_TUONG_200", [124, 58, 237], 400.0),
        ];
        write(&sample, &sample, &first).unwrap();
        let drawing = dwg::read(&sample).unwrap();
        assert_eq!(drawing.fills.len(), first.len());
        for layer in &first {
            assert_layer(&drawing, layer);
        }

        // A later save adds the H900 group at a new place and keeps the fills already in the file.
        let snapshot = [
            square("QS_TUONG_200_H650", [14, 165, 233], 0.0),
            square("QS_TUONG_200_H900", [16, 185, 129], 600.0),
            square("QS_TUONG_100", [225, 29, 72], 200.0),
            square("QS_TUONG_200", [124, 58, 237], 400.0),
        ];
        write(&sample, &sample, &snapshot).unwrap();
        let drawing = dwg::read(&sample).unwrap();
        assert_eq!(drawing.fills.len(), snapshot.len());
        for layer in &snapshot {
            assert_layer(&drawing, layer);
        }
        // The height layer H650 and the old width layers keep their names, colours and coordinates.
        for layer in &first {
            assert_layer(&drawing, layer);
        }
        // The new height group sits where the snapshot puts it.
        let h900 = drawing.layers.iter().position(|name| name == "QS_TUONG_200_H900").unwrap() as u16;
        let placed: Vec<[[f32; 2]; 4]> =
            drawing.fills.iter().filter(|fill| fill.layer == h900).map(|fill| fill.corners).collect();
        assert_eq!(placed, vec![[[600.0, 0.0], [700.0, 0.0], [700.0, 100.0], [600.0, 100.0]]]);

        // Saving again keeps the height layers that were already in the file.
        write(&sample, &sample, &snapshot).unwrap();
        let drawing = dwg::read(&sample).unwrap();
        assert_eq!(drawing.fills.len(), snapshot.len());
        for layer in &snapshot {
            assert_layer(&drawing, layer);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
