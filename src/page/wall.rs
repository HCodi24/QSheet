//! Sidebar section: wall statistics (doors, windows and wall areas). Built step by step.

use super::region::Region;
use super::scan::page_input;
use crate::core::thongKeTuong::doors::{self, Doors};
use crate::core::thongKeDam::scan::Spot;
use crate::core::thongKeTuong::notes;
use crate::core::thongKeTuong::walls::{self, Walls};
use pdf_extract::Document;
use eframe::egui;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, TryRecvError};

#[derive(Default)]
pub struct Wall {
    /// First and last page of the door cards.
    pages: Option<(u32, u32)>,
    running: Option<Receiver<Result<Doors, String>>>,
    /// What the last export did: the file and the cards left out, or the error.
    done: Option<Result<(PathBuf, Doors), String>>,
    /// Page of the wall plan whose legend is read.
    plan: Option<u32>,
    reading: Option<Receiver<Result<Vec<String>, String>>>,
    /// Legend entries with the code the user gave each one.
    legend: Option<Result<Vec<(String, String)>, String>>,
    /// The next closed area on the page is measured instead of scanned for codes.
    measuring: bool,
    measuring_now: Option<Receiver<Result<Walls, String>>>,
    /// One measurement per area the user drew.
    measured: Vec<Walls>,
    measure_error: Option<String>,
    /// Add up the dimension figures in the area instead of measuring the hatching.
    by_figures: bool,
    /// Legend entry and thickness (mm) the figures of the next area belong to.
    kind: usize,
    thickness: u32,
    saved: Option<Result<PathBuf, String>>,
}

impl Wall {
    fn start(&mut self, ctx: &egui::Context, pdf: &Path, (first, last): (u32, u32)) {
        let (tx, rx) = channel();
        let (ctx, pdf) = (ctx.clone(), pdf.to_owned());
        std::thread::spawn(move || {
            let pages: Vec<u32> = (first..=last).collect();
            let _ = tx.send(doors::read(&pdf, &pages));
            ctx.request_repaint();
        });
        self.running = Some(rx);
        self.done = None;
    }

    fn poll(&mut self) {
        let Some(rx) = &self.running else { return };
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            // The PDF library panicked on a page.
            Err(TryRecvError::Disconnected) => Err("không đọc được các trang này".into()),
        };
        self.running = None;
        self.done = match result {
            Ok(found) => save(found),
            Err(error) => Some(Err(error)),
        };
    }

    fn read_legend(&mut self, ctx: &egui::Context, pdf: &Path, page: u32) {
        let (tx, rx) = channel();
        let (ctx, pdf) = (ctx.clone(), pdf.to_owned());
        std::thread::spawn(move || {
            let _ = tx.send(notes::read(&pdf, page));
            ctx.request_repaint();
        });
        self.reading = Some(rx);
    }

    fn poll_legend(&mut self) {
        let Some(rx) = &self.reading else { return };
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("không đọc được trang này".into()),
        };
        self.reading = None;
        // A new scan keeps the codes already typed for entries that are still there.
        let old = match self.legend.take() {
            Some(Ok(old)) => old,
            _ => Vec::new(),
        };
        self.legend = Some(result.map(|names| {
            names
                .into_iter()
                .map(|name| {
                    let code = old.iter().find(|(n, _)| *n == name).map(|(_, c)| c.clone());
                    (name, code.unwrap_or_default())
                })
                .collect()
        }));
    }

    /// True while the user is drawing an area to measure.
    pub fn measuring(&self) -> bool {
        self.measuring
    }

    /// Measures the walls inside `area` (page fractions) on `index` (from 0).
    pub fn measure(&mut self, ctx: &egui::Context, pdf: &Path, index: u32, area: Vec<Spot>) {
        self.measuring = false;
        // Figures belong to the chosen kind of wall: block when its legend entry says so.
        let figures = self.by_figures.then(|| {
            let block = match &self.legend {
                Some(Ok(entries)) => entries
                    .get(self.kind)
                    .is_some_and(|(name, _)| name.to_uppercase().contains("BLOCK")),
                _ => false,
            };
            (block, self.thickness.max(1))
        });
        let (tx, rx) = channel();
        let (ctx, pdf) = (ctx.clone(), pdf.to_owned());
        std::thread::spawn(move || {
            // shortcut: reloads the file for every area (under a second), cache it for many areas.
            let result = Document::load(&pdf)
                .map_err(|e| e.to_string())
                .and_then(|document| match figures {
                    Some((block, thickness)) => {
                        walls::dimension_total(&document, index + 1, &area).map(|metres| {
                            let mut found = Walls::default();
                            let into = if block { &mut found.block } else { &mut found.brick };
                            into.insert(thickness, metres);
                            found
                        })
                    }
                    None => walls::strokes(&document, index + 1).map(|s| s.measure(&area)),
                });
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        self.measuring_now = Some(rx);
        self.measure_error = None;
    }

    fn poll_measure(&mut self) {
        let Some(rx) = &self.measuring_now else { return };
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("không đọc được trang này".into()),
        };
        self.measuring_now = None;
        match result {
            Ok(found) => self.measured.push(found),
            Err(error) => self.measure_error = Some(error),
        }
    }

    /// Codes the user typed for brick and for block; the legend entry naming block is block.
    fn codes(&self) -> (String, String) {
        let (mut brick, mut block) = (String::new(), String::new());
        if let Some(Ok(entries)) = &self.legend {
            for (name, code) in entries {
                if name.to_uppercase().contains("BLOCK") {
                    block = code.clone();
                } else if brick.is_empty() {
                    brick = code.clone();
                }
            }
        }
        (brick, block)
    }

    fn totals(&self) -> Vec<(String, f64)> {
        let mut sum = Walls::default();
        for walls in &self.measured {
            sum.add(walls);
        }
        let (brick, block) = self.codes();
        sum.rows(&brick, &block)
    }

    fn measuring_ui(&mut self, ui: &mut egui::Ui, region: &mut Region, ready: bool) {
        self.poll_measure();
        ui.add_space(4.0);
        ui.strong("Đo chiều dài tường");
        ui.weak("Mỗi vùng khoanh được cộng thêm vào tổng.");
        ui.radio_value(&mut self.by_figures, false, "Đo theo nét gạch chéo");
        ui.radio_value(&mut self.by_figures, true, "Cộng các số đo trong vùng");
        if self.by_figures {
            ui.weak("Khoanh đúng các con số kích thước của tường cần cộng.");
            if self.thickness == 0 {
                self.thickness = 200;
            }
            let names: Vec<String> = match &self.legend {
                Some(Ok(entries)) => entries.iter().map(|(name, _)| name.clone()).collect(),
                _ => Vec::new(),
            };
            self.kind = self.kind.min(names.len().saturating_sub(1));
            if let Some(chosen) = names.get(self.kind) {
                egui::ComboBox::from_label("Loại tường")
                    .selected_text(chosen.as_str())
                    .show_ui(ui, |ui| {
                        for (i, name) in names.iter().enumerate() {
                            ui.selectable_value(&mut self.kind, i, name.as_str());
                        }
                    });
            } else {
                ui.weak("Hãy quét ghi chú trước để chọn loại tường");
            }
            ui.horizontal(|ui| {
                ui.label("Dày (mm)");
                ui.add(egui::DragValue::new(&mut self.thickness).range(50..=500));
            });
        }
        if ui
            .add_enabled(ready && !region.drawing, egui::Button::new("Khoanh vùng đo"))
            .clicked()
        {
            region.begin();
            self.measuring = true;
        }
        if region.drawing && self.measuring {
            ui.label("Bấm lên bản vẽ để chấm điểm; bấm lại điểm đầu để đóng vùng.");
        } else {
            self.measuring &= region.drawing;
        }
        if self.measuring_now.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Đang đo…");
            });
        }
        if let Some(error) = &self.measure_error {
            ui.colored_label(ui.visuals().error_fg_color, format!("Lỗi: {error}"));
        }
        if self.measured.is_empty() {
            return;
        }
        ui.label(format!("Đã đo {} vùng", self.measured.len()));
        let rows = self.totals();
        if rows.is_empty() {
            ui.label("Không thấy tường (nét gạch chéo) trong các vùng này");
        }
        for (name, metres) in &rows {
            ui.label(format!("{name}: {metres:.2} m"));
        }
        ui.horizontal(|ui| {
            if ui.button("Xoá vùng cuối").clicked() {
                self.measured.pop();
            }
            if ui.button("Xoá hết").clicked() {
                self.measured.clear();
            }
        });
        if ui.add_enabled(!rows.is_empty(), egui::Button::new("Xuất data tường…")).clicked() {
            if let Some(output) = rfd::FileDialog::new()
                .add_filter("Excel", &["xlsx"])
                .set_file_name("Data tường.xlsx")
                .save_file()
            {
                self.saved = Some(
                    walls::write(&rows, &output)
                        .map(|()| output)
                        .map_err(|e| format!("không ghi được file Excel: {e}")),
                );
            }
        }
        match &self.saved {
            None => {}
            Some(Ok(output)) => {
                ui.label(format!("Đã lưu vào {}", output.display()));
            }
            Some(Err(error)) => {
                ui.colored_label(ui.visuals().error_fg_color, format!("Lỗi: {error}"));
            }
        }
    }

    fn walls(&mut self, ui: &mut egui::Ui, pdf: Option<&Path>, page_count: u32, region: &mut Region) {
        self.poll_legend();
        ui.strong("Data tường");
        let page = self.plan.get_or_insert(1);
        *page = (*page).min(page_count.max(1));
        ui.horizontal(|ui| {
            ui.label("Trang mặt bằng tường");
            ui.add(page_input(page, page_count.max(1)));
        });
        let page = *page;
        let ready = pdf.is_some() && self.reading.is_none();
        if ui.add_enabled(ready, egui::Button::new("Quét ghi chú")).clicked() {
            if let Some(pdf) = pdf {
                self.read_legend(ui.ctx(), pdf, page);
            }
        }
        if self.reading.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Đang đọc ghi chú…");
            });
        }
        match &mut self.legend {
            None => {}
            Some(Err(error)) => {
                ui.colored_label(ui.visuals().error_fg_color, format!("Lỗi: {error}"));
            }
            Some(Ok(entries)) if entries.is_empty() => {
                ui.label("Không thấy mục \"GHI CHÚ\" ở trang này");
            }
            Some(Ok(entries)) => {
                ui.weak("Nhập mã cho từng ký hiệu (ví dụ TNN, TNT)");
                for (name, code) in entries {
                    ui.label(name.as_str());
                    ui.add(egui::TextEdit::singleline(code).hint_text("mã").desired_width(120.0));
                }
            }
        }
        self.measuring_ui(ui, region, pdf.is_some());
    }

    pub fn show(&mut self, ui: &mut egui::Ui, pdf: Option<&Path>, page_count: u32, region: &mut Region) {
        self.poll();
        ui.strong("Data cửa");
        let range = self.pages.get_or_insert((1, 1));
        let last_page = page_count.max(1);
        range.0 = range.0.min(last_page);
        range.1 = range.1.min(last_page);
        ui.horizontal(|ui| {
            ui.label("Từ trang");
            if ui.add(page_input(&mut range.0, last_page)).changed() {
                range.1 = range.1.max(range.0);
            }
            ui.label("đến");
            if ui.add(page_input(&mut range.1, last_page)).changed() {
                range.0 = range.0.min(range.1);
            }
        });
        let range = *range;
        let ready = pdf.is_some() && self.running.is_none();
        if ui.add_enabled(ready, egui::Button::new("Xuất data cửa…")).clicked() {
            if let Some(pdf) = pdf {
                self.start(ui.ctx(), pdf, range);
            }
        }
        if self.running.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Đang đọc thẻ cửa…");
            });
        }
        match &self.done {
            None => {}
            Some(Err(error)) => {
                ui.colored_label(ui.visuals().error_fg_color, format!("Lỗi: {error}"));
            }
            Some(Ok((output, found))) => {
                ui.label(format!("Đã lưu {} cửa vào {}", found.doors.len(), output.display()));
                if !found.skipped.is_empty() {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        format!("Bỏ {} thẻ thiếu R hoặc C: {}", found.skipped.len(), found.skipped.join(", ")),
                    );
                }
            }
        }
        ui.separator();
        self.walls(ui, pdf, page_count, region);
    }
}

/// Asks where to save and writes the sheet; `None` when the dialog is cancelled.
fn save(found: Doors) -> Option<Result<(PathBuf, Doors), String>> {
    let output = rfd::FileDialog::new()
        .add_filter("Excel", &["xlsx"])
        .set_file_name("Data cửa.xlsx")
        .save_file()?;
    Some(
        doors::write(&found.doors, &output)
            .map(|()| (output, found))
            .map_err(|e| format!("không ghi được file Excel: {e}")),
    )
}
