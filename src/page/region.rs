//! A closed area drawn by clicking its corners on the page.

use crate::core::thongKeDam::scan::Spot;
use eframe::egui::{self, Color32, Pos2, Rect};

/// How close to the first point, in screen points, a click closes the area.
const SNAP: f32 = 12.0;

#[derive(Default)]
pub struct Region {
    /// Clicks on the page add corners.
    pub drawing: bool,
    pub closed: bool,
    /// Page index the corners belong to.
    pub page: u32,
    /// Corners as fractions of the page size, so they follow zoom and pan.
    points: Vec<Pos2>,
}

fn on_screen(page: Rect, point: Pos2) -> Pos2 {
    page.min + point.to_vec2() * page.size()
}

impl Region {
    /// Starts a new area, dropping the previous one.
    pub fn begin(&mut self) {
        *self = Self {
            drawing: true,
            ..Self::default()
        };
    }

    pub fn corners(&self) -> Vec<Spot> {
        self.points.iter().map(|p| (p.x, p.y)).collect()
    }

    /// Handles a click at `at` while the page occupies `page`. Returns true when it closes the area.
    fn click(&mut self, index: u32, page: Rect, at: Pos2) -> bool {
        if self.page != index {
            // Corners from two different pages make no area.
            self.points.clear();
            self.page = index;
        }
        let first = self.points.first().map(|&p| on_screen(page, p));
        if self.points.len() >= 3 && first.is_some_and(|first| first.distance(at) <= SNAP) {
            self.drawing = false;
            self.closed = true;
            return true;
        }
        if page.contains(at) {
            let fraction = (at - page.min) / page.size();
            self.points.push(fraction.to_pos2());
        }
        false
    }

    /// Mouse and keyboard input plus painting. Returns true on the frame the area gets closed.
    pub fn show(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        painter: &egui::Painter,
        index: u32,
        page: Rect,
    ) -> bool {
        let mut closed_now = false;
        if self.drawing {
            if let Some(at) = response
                .interact_pointer_pos()
                .filter(|_| response.clicked())
            {
                closed_now = self.click(index, page, at);
            }
            if response.secondary_clicked() {
                self.points.pop();
            }
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                *self = Self::default();
            }
            if response.hovered() && !response.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            }
        }
        if self.page != index || self.points.is_empty() {
            return closed_now;
        }
        let colour = Color32::from_rgb(0, 150, 60);
        let stroke = egui::Stroke::new(2.0, colour);
        let corners: Vec<Pos2> = self.points.iter().map(|&p| on_screen(page, p)).collect();
        for pair in corners.windows(2) {
            painter.line_segment([pair[0], pair[1]], stroke);
        }
        let (first, last) = (corners[0], corners[corners.len() - 1]);
        if self.closed {
            painter.line_segment([last, first], stroke);
        } else if let Some(cursor) = response.hover_pos() {
            painter.line_segment([last, cursor], egui::Stroke::new(1.0, colour));
            if corners.len() >= 3 && first.distance(cursor) <= SNAP {
                painter.circle_stroke(first, SNAP, stroke);
            }
        }
        for corner in corners {
            painter.circle_filled(corner, 4.0, colour);
        }
        closed_now
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::pos2;

    #[test]
    fn clicking_the_first_point_closes_the_area() {
        let page = Rect::from_min_max(pos2(100.0, 100.0), pos2(300.0, 200.0));
        let mut region = Region::default();
        region.begin();
        // Two points are not an area yet, even back at the start; outside the page is ignored.
        assert!(!region.click(4, page, pos2(120.0, 120.0)));
        assert!(!region.click(4, page, pos2(200.0, 120.0)));
        assert!(!region.click(4, page, pos2(10.0, 10.0)));
        assert!(!region.click(4, page, pos2(200.0, 180.0)));
        assert!(region.click(4, page, pos2(125.0, 124.0)));
        assert!(region.closed && !region.drawing);
        assert_eq!(region.corners(), [(0.1, 0.2), (0.5, 0.2), (0.5, 0.8)]);
    }
}
