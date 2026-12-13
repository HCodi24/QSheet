//! Viewer for a DWG drawing: the lines of model space, zoom with the wheel, pan by dragging.

use crate::core::dwg::{self, Drawing};
use eframe::egui::{self, pos2, vec2, Color32, Pos2, Rect, Stroke};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};

/// Lines per frame: more than this and panning stutters.
const MAX_DRAWN: usize = 200_000;

#[derive(Default)]
pub struct Dwg {
    path: Option<PathBuf>,
    drawing: Option<Result<Drawing, String>>,
    loading: Option<Receiver<Result<Drawing, String>>>,
    /// World point at the viewport centre, and screen pixels per drawing unit.
    centre: Pos2,
    scale: f32,
    /// The next frame fits the drawing to the viewport.
    fit: bool,
}

impl Dwg {
    /// True while a drawing is open or being read: the viewer replaces the PDF page.
    pub fn active(&self) -> bool {
        self.path.is_some()
    }

    pub fn close(&mut self) {
        *self = Self::default();
    }

    pub fn pick(&mut self, ctx: &egui::Context) {
        let Some(path) = rfd::FileDialog::new().add_filter("DWG", &["dwg"]).pick_file() else {
            return;
        };
        let (tx, rx) = channel();
        let (ctx, reading) = (ctx.clone(), path.clone());
        std::thread::spawn(move || {
            let _ = tx.send(dwg::read(&reading));
            ctx.request_repaint();
        });
        *self = Self { path: Some(path), loading: Some(rx), fit: true, ..Self::default() };
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        if let Some(rx) = &self.loading {
            if let Ok(result) = rx.try_recv() {
                self.drawing = Some(result);
                self.loading = None;
            }
        }
        match &self.drawing {
            Some(Ok(_)) => {}
            Some(Err(error)) => {
                ui.colored_label(ui.visuals().error_fg_color, format!("Không mở được: {error}"));
                return;
            }
            None => {
                ui.centered_and_justified(|ui| ui.spinner());
                return;
            }
        }
        let Some(Ok(drawing)) = &self.drawing else { return };
        let (area, response) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        let [left, bottom, right, top] = drawing.bounds;
        let fit = (area.width() / (right - left)).min(area.height() / (top - bottom)) * 0.95;
        if self.fit || response.double_clicked() {
            self.centre = pos2((left + right) / 2.0, (bottom + top) / 2.0);
            self.scale = fit;
            self.fit = false;
        }
        if let Some(cursor) = response.hover_pos() {
            let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            let factor = pinch * (scroll * 0.005).exp();
            let next = (self.scale * factor).clamp(fit * 0.1, fit * 5000.0);
            // Keep the drawing point under the cursor still.
            let offset = vec2(cursor.x - area.center().x, area.center().y - cursor.y);
            self.centre += offset * (1.0 / self.scale - 1.0 / next);
            self.scale = next;
        }
        let drag = response.drag_delta();
        self.centre -= vec2(drag.x, -drag.y) / self.scale;

        let (centre, scale) = (self.centre, self.scale);
        let to_screen = |p: [f32; 2]| {
            pos2(area.center().x + (p[0] - centre.x) * scale, area.center().y - (p[1] - centre.y) * scale)
        };
        let painter = ui.painter_at(area);
        painter.rect_filled(area, 0.0, Color32::WHITE);
        // A colour per layer, so walls, doors and grids tell apart.
        let strokes: Vec<Stroke> = (0..drawing.layers.len())
            .map(|i| {
                let hue = (i as f32 * 0.381966).fract();
                Stroke::new(1.0, Color32::from(egui::ecolor::Hsva::new(hue, 0.8, 0.55, 1.0)))
            })
            .collect();
        // Solid fills go underneath, half transparent so the lines on them stay readable.
        let mut mesh = egui::Mesh::default();
        for fill in &drawing.fills {
            let p = fill.corners.map(to_screen);
            let mut seen = Rect::from_two_pos(p[0], p[2]);
            seen.extend_with(p[1]);
            seen.extend_with(p[3]);
            if !seen.intersects(area) {
                continue;
            }
            let first = mesh.vertices.len() as u32;
            for corner in p {
                mesh.colored_vertex(corner, strokes[fill.layer as usize].color.gamma_multiply(0.45));
            }
            mesh.add_triangle(first, first + 1, first + 2);
            mesh.add_triangle(first, first + 2, first + 3);
        }
        painter.add(mesh);
        // Segments come longest first: zooming out draws the big shapes and drops the detail.
        let shortest = (1.0 / scale).powi(2);
        let visible = drawing.segments.partition_point(|s| dwg::length_sq(s) >= shortest);
        let mut drawn = 0;
        for s in &drawing.segments[..visible] {
            // Hatching denser than a few pixels would only smear.
            if s.gap > 0.0 && s.gap * scale < 3.0 {
                continue;
            }
            let (a, b) = (to_screen(s.from), to_screen(s.to));
            let seen = Rect::from_two_pos(a, b);
            if !seen.intersects(area) {
                continue;
            }
            drawn += 1;
            if drawn > MAX_DRAWN {
                break;
            }
            let mut stroke = strokes[s.layer as usize];
            if s.gap > 0.0 {
                stroke.color = stroke.color.gamma_multiply(0.55);
            }
            painter.line_segment([a, b], stroke);
        }
        for label in &drawing.labels {
            let size = label.height * scale;
            // Text too small to read is only noise.
            if size < 5.0 || size > 400.0 {
                continue;
            }
            let base = to_screen(label.at);
            if !area.expand(size * 20.0).contains(base) {
                continue;
            }
            let (sin, cos) = label.rotation.sin_cos();
            // The galley hangs from its top-left corner; the drawing's text sits on its baseline.
            let top_left = base + vec2(-sin, -cos) * size * 0.85;
            let galley = painter.layout_no_wrap(
                label.text.clone(),
                egui::FontId::proportional(size),
                strokes[label.layer as usize].color,
            );
            painter.add(egui::epaint::TextShape::new(top_left, galley, Color32::BLACK).with_angle(-label.rotation));
        }
        if response.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
    }

    /// One line for the toolbar: the file and what was left out.
    pub fn summary(&self) -> Option<String> {
        let path = self.path.as_ref()?;
        let mut text = path.display().to_string();
        if let Some(Ok(d)) = &self.drawing {
            text += &format!(" · {} nét · {} lớp", d.segments.len(), d.layers.len());
            if d.skipped > 0 {
                text += &format!(" · chưa vẽ {} đối tượng hiếm", d.skipped);
            }
            if !d.missing.is_empty() {
                text += &format!(" · THIẾU {} file xref: {}", d.missing.len(), d.missing.join(", "));
            }
            if d.truncated {
                text += " · bản vẽ quá lớn, chỉ vẽ một phần";
            }
        }
        Some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `TEST_DWG=path cargo test --release draws_real_drawing -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn draws_real_drawing() {
        let path = PathBuf::from(std::env::var("TEST_DWG").unwrap());
        let drawing = dwg::read(&path);
        let mut view = Dwg { path: Some(path), drawing: Some(drawing), fit: true, ..Dwg::default() };
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 900.0))),
            ..Default::default()
        };
        for zoom in [1.0, 8.0, 40.0] {
            view.scale *= zoom;
            let start = std::time::Instant::now();
            let output = ctx.run_ui(input.clone(), |ui| view.show(ui));
            let drawn = ctx.tessellate(output.shapes, output.pixels_per_point);
            let vertices: usize = drawn
                .iter()
                .map(|p| match &p.primitive {
                    egui::epaint::Primitive::Mesh(m) => m.vertices.len(),
                    _ => 0,
                })
                .sum();
            println!("zoom x{zoom}: {:?}, {vertices} vertices", start.elapsed());
        }
    }
}
