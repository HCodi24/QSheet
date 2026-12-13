//! Sidebar section: scan a page, or an area of it, for beam codes and list them.

use super::columns::Columns;
use super::region::Region;
use crate::core::thongKeDam::scan::{self, Code, Spot};
use eframe::egui;
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, TryRecvError};

type Codes = Result<Vec<Code>, String>;

#[derive(Default)]
pub struct Scan {
    /// Page number the list below belongs to.
    page: u32,
    /// The list is limited to a drawn area.
    in_region: bool,
    running: Option<Receiver<Codes>>,
    codes: Option<Codes>,
    /// Clicked code and which of its places is shown.
    selected: Option<(usize, usize)>,
    /// First and last schedule page chosen by the user; kept across scans.
    schedule: Option<(u32, u32)>,
    columns: Columns,
}

impl Scan {
    pub fn start(&mut self, ctx: &egui::Context, path: &Path, index: u32, area: Option<Vec<Spot>>) {
        let in_region = area.is_some();
        let (tx, rx) = channel();
        let (ctx, path) = (ctx.clone(), path.to_owned());
        std::thread::spawn(move || {
            // The receiver is gone if another file was opened meanwhile.
            let codes = scan::codes_on_page(&path, index).map(|codes| match &area {
                Some(area) => scan::within(codes, area),
                None => codes,
            });
            let _ = tx.send(codes);
            ctx.request_repaint();
        });
        *self = Self {
            page: index + 1,
            in_region,
            running: Some(rx),
            codes: None,
            selected: None,
            schedule: self.schedule,
            columns: std::mem::take(&mut self.columns),
        };
    }

    fn poll(&mut self) {
        let Some(rx) = &self.running else { return };
        self.codes = match rx.try_recv() {
            Ok(codes) => Some(codes),
            Err(TryRecvError::Empty) => return,
            // The PDF library panicked on this page.
            Err(TryRecvError::Disconnected) => Some(Err("không đọc được chữ của trang này".into())),
        };
        self.running = None;
    }

    /// Returns the page index and place to jump to when a code is clicked.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        pdf: Option<&Path>,
        index: u32,
        region: &mut Region,
        page_count: u32,
    ) -> Option<(u32, Spot)> {
        let mut jump = None;
        self.poll();
        let ready = pdf.is_some() && self.running.is_none();
        if ui
            .add_enabled(ready, egui::Button::new("Quét mã trang này"))
            .clicked()
        {
            if let Some(path) = pdf {
                *region = Region::default();
                self.start(ui.ctx(), path, index, None);
            }
        }
        if ui
            .add_enabled(
                pdf.is_some() && !region.drawing,
                egui::Button::new("Quét theo vùng"),
            )
            .clicked()
        {
            region.begin();
        }
        if region.drawing {
            ui.label("Bấm lên bản vẽ để chấm điểm; bấm lại điểm đầu để đóng vùng và quét.");
            ui.weak("Chuột phải: bỏ điểm vừa chấm · Esc: huỷ");
        }
        if (region.drawing || region.closed) && ui.button("Xoá vùng").clicked() {
            *region = Region::default();
        }
        if self.running.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(format!("Đang quét trang {}…", self.page));
            });
        }
        let scope = if self.in_region { " (trong vùng)" } else { "" };
        match &self.codes {
            None => {}
            Some(Err(error)) => {
                ui.colored_label(ui.visuals().error_fg_color, format!("Lỗi: {error}"));
            }
            Some(Ok(codes)) if codes.is_empty() => {
                ui.label(format!(
                    "Trang {}{scope}: không thấy mã dạng D3.40-D1",
                    self.page
                ));
            }
            Some(Ok(codes)) => {
                ui.label(format!("Trang {}{scope}: {} mã", self.page, codes.len()));
                if ui.button("Sao chép danh sách").clicked() {
                    let names: Vec<_> = codes.iter().map(|c| c.name.as_str()).collect();
                    ui.ctx().copy_text(names.join("\n"));
                }
                ui.separator();
                let range = self.schedule.get_or_insert((1, page_count));
                schedule_pages(ui, range, page_count);
                self.columns.show(ui, pdf, *range, codes);
                ui.separator();
                // The arrow folds the list away; the open state survives new scans.
                egui::CollapsingHeader::new("Danh sách mã")
                    .default_open(true)
                    .show(ui, |ui| {
                        ui.weak("Bấm mã để zoom; bấm lại để sang vị trí khác");
                        ui.separator();
                        // The sidebar scrolls as a whole, so the list needs its own height limit.
                        egui::ScrollArea::vertical()
                            .max_height(300.0)
                            .auto_shrink([false, true])
                            .show_rows(ui, 18.0, codes.len(), |ui, rows| {
                                for row in rows {
                                    let code = &codes[row];
                                    let shown =
                                        self.selected.filter(|&(r, _)| r == row).map(|(_, s)| s);
                                    let text = match shown {
                                        Some(s) => {
                                            format!(
                                                "{}  ({}/{})",
                                                code.name,
                                                s + 1,
                                                code.spots.len()
                                            )
                                        }
                                        None => code.name.clone(),
                                    };
                                    if ui.selectable_label(shown.is_some(), text).clicked() {
                                        let next = shown.map_or(0, |s| (s + 1) % code.spots.len());
                                        self.selected = Some((row, next));
                                        jump = Some((self.page - 1, code.spots[next]));
                                    }
                                }
                            });
                    });
            }
        }
        jump
    }
}

/// Inputs for the page range that holds the schedule tables.
fn schedule_pages(ui: &mut egui::Ui, (first, last): &mut (u32, u32), page_count: u32) {
    ui.strong("Chọn trang bảng thống kê");
    ui.horizontal(|ui| {
        ui.label("Từ trang");
        if ui.add(page_input(first, page_count)).changed() {
            *last = (*last).max(*first);
        }
        ui.label("đến");
        if ui.add(page_input(last, page_count)).changed() {
            *first = (*first).min(*last);
        }
    });
    ui.weak(format!(
        "Đã chọn {} / {page_count} trang",
        *last - *first + 1
    ));
}

/// Applied on Enter or focus loss, so half-typed numbers do not push the other end.
pub(super) fn page_input(value: &mut u32, page_count: u32) -> egui::DragValue<'_> {
    egui::DragValue::new(value)
        .range(1..=page_count.max(1))
        .update_while_editing(false)
}
