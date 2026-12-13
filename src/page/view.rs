//! The page viewport: zoom with the wheel, pan by dragging.

use super::region::Region;
use crate::core::pdf::{Page, Request};
use eframe::egui::{self, pos2, Color32, Pos2, Rect, TextureHandle, TextureOptions, Vec2};

const MIN_ZOOM: f32 = 0.5;
const MAX_ZOOM: f32 = 20.0;
/// Zoom used when jumping to a code.
const FOCUS_ZOOM: f32 = 6.0;

/// The preview stays for the fitted view: without mipmaps, thin lines break up when a big image is shrunk.
pub struct Sheet {
    pub key: Request,
    preview: TextureHandle,
    sharp: Option<TextureHandle>,
}

impl Sheet {
    pub fn new(ctx: &egui::Context, key: Request, page: Page) -> Self {
        Self {
            key,
            preview: ctx.load_texture("pdf-preview", page.image, TextureOptions::LINEAR),
            sharp: None,
        }
    }

    pub fn sharpen(&mut self, ctx: &egui::Context, page: Page) {
        self.sharp = Some(ctx.load_texture("pdf-sharp", page.image, TextureOptions::LINEAR));
    }
}

/// Kept across page turns, so the same corner of two sheets can be compared.
pub struct View {
    /// 1.0 fits the whole page in the viewport.
    pub zoom: f32,
    /// Page centre relative to the viewport centre, in points.
    pan: Vec2,
    /// Circled place: page index and fractions of the page size.
    marker: Option<(u32, Pos2)>,
    /// The viewport still has to move to the marker, once its page is on screen.
    jump: bool,
}

impl Default for View {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            pan: Vec2::ZERO,
            marker: None,
            jump: false,
        }
    }
}

impl View {
    /// Zooms by `factor`, keeping the page point under `anchor` (relative to the viewport centre) still.
    fn zoom_at(&mut self, anchor: Vec2, factor: f32) {
        let zoom = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        self.pan = anchor - (anchor - self.pan) * (zoom / self.zoom);
        self.zoom = zoom;
    }

    pub fn focus(&mut self, index: u32, spot: (f32, f32)) {
        self.marker = Some((index, pos2(spot.0, spot.1)));
        self.jump = true;
    }

    /// Returns true on the frame the user closes the area being drawn.
    pub fn show(&mut self, ui: &mut egui::Ui, sheet: &Sheet, region: &mut Region) -> bool {
        let (area, response) =
            ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());

        if let Some(cursor) = response.hover_pos() {
            let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            // `pinch` covers Ctrl + wheel and touchpad pinching.
            self.zoom_at(cursor - area.center(), pinch * (scroll * 0.005).exp());
        }
        // While drawing, quick clicks place corners instead of resetting the view.
        if response.double_clicked() && !region.drawing {
            *self = Self::default();
        }
        self.pan += response.drag_delta();

        let pixels = sheet.preview.size_vec2();
        let fit = (area.width() / pixels.x).min(area.height() / pixels.y);
        let marker = self.marker.filter(|&(index, _)| index == sheet.key.1);
        if let (true, Some((_, spot))) = (self.jump, marker) {
            self.zoom = FOCUS_ZOOM;
            self.pan = (pos2(0.5, 0.5) - spot) * (pixels * fit * self.zoom);
            self.jump = false;
        }
        let size = pixels * fit * self.zoom;
        // The page centre stays within reach, so the page cannot be dragged out of sight.
        self.pan = self.pan.clamp(-size / 2.0, size / 2.0);

        let on_screen = size.x * ui.ctx().pixels_per_point();
        let texture = match &sheet.sharp {
            Some(sharp) if on_screen > pixels.x => sharp,
            _ => &sheet.preview,
        };
        let uv = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
        let page = Rect::from_center_size(area.center() + self.pan, size);
        let painter = ui.painter_at(area);
        painter.image(texture.id(), page, uv, Color32::WHITE);
        if let Some((_, spot)) = marker {
            let centre = page.min + spot.to_vec2() * page.size();
            let stroke = egui::Stroke::new(3.0, Color32::from_rgb(0, 110, 255));
            // About as wide as a label on an A1 sheet.
            painter.circle_stroke(centre, page.width() * 0.012, stroke);
        }

        let closed_now = region.show(ui, &response, &painter, sheet.key.1, page);
        if response.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        closed_now
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::vec2;

    #[test]
    fn zoom_keeps_the_point_under_the_cursor() {
        let mut view = View {
            zoom: 2.0,
            pan: vec2(10.0, -20.0),
            ..View::default()
        };
        let anchor = vec2(100.0, 50.0);
        // Page point under the cursor, in zoom-independent units.
        let page_point = |v: &View| (anchor - v.pan) / v.zoom;

        let before = page_point(&view);
        view.zoom_at(anchor, 1.5);
        assert_eq!(view.zoom, 3.0);
        assert!((page_point(&view) - before).length() < 0.001);

        view.zoom_at(anchor, 1000.0);
        assert_eq!(view.zoom, MAX_ZOOM);
        assert!((page_point(&view) - before).length() < 0.001);
    }
}
