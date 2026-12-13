//! Sidebar section: confirm the schedule columns, then tick the ones to export.

use super::export::{Export, Job};
use crate::core::thongKeDam::columns::{self, Found, COLUMNS};
use crate::core::thongKeDam::scan::Code;
use eframe::egui;
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, TryRecvError};

enum Message {
    Reading(u32),
    Done(Result<Found, String>),
}

#[derive(Default)]
pub struct Columns {
    /// Page range of the current or last check.
    range: (u32, u32),
    running: Option<Receiver<Message>>,
    reading: u32,
    found: Option<Result<Found, String>>,
    /// Columns to export; the beam column is always exported.
    ticked: [bool; COLUMNS.len()],
    export: Export,
}

impl Columns {
    fn start(&mut self, ctx: &egui::Context, path: &Path, range: (u32, u32)) {
        let (tx, rx) = channel();
        let (ctx, path) = (ctx.clone(), path.to_owned());
        std::thread::spawn(move || {
            let result = columns::check(&path, range.0, range.1, |page| {
                // The receiver is gone once another file is opened; the result is then dropped too.
                let _ = tx.send(Message::Reading(page));
                ctx.request_repaint();
            });
            let _ = tx.send(Message::Done(result));
            ctx.request_repaint();
        });
        *self = Self {
            range,
            running: Some(rx),
            reading: range.0,
            ..Self::default()
        };
    }

    fn poll(&mut self) {
        while let Some(rx) = &self.running {
            let result = match rx.try_recv() {
                Ok(Message::Reading(page)) => {
                    self.reading = page;
                    continue;
                }
                Ok(Message::Done(result)) => result,
                Err(TryRecvError::Empty) => return,
                // The PDF library panicked on a page.
                Err(TryRecvError::Disconnected) => {
                    Err(format!("không đọc được trang {}", self.reading))
                }
            };
            if let Ok(found) = &result {
                self.ticked = found.columns;
            }
            self.found = Some(result);
            self.running = None;
        }
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        pdf: Option<&Path>,
        range: (u32, u32),
        codes: &[Code],
    ) {
        self.poll();
        let ready = pdf.is_some() && self.running.is_none();
        if ui
            .add_enabled(ready, egui::Button::new("Kiểm tra cột"))
            .clicked()
        {
            if let Some(path) = pdf {
                self.start(ui.ctx(), path, range);
            }
        }
        if self.running.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(format!("Đang đọc trang {}/{}…", self.reading, self.range.1));
            });
            return;
        }
        let found = match &self.found {
            None => return,
            Some(_) if self.range != range => {
                ui.weak("Đã đổi khoảng trang, bấm kiểm tra lại");
                return;
            }
            Some(Err(error)) => {
                ui.colored_label(ui.visuals().error_fg_color, format!("Lỗi: {error}"));
                return;
            }
            Some(Ok(found)) => found,
        };
        let (Some(first), Some(last)) = (found.pages.first(), found.pages.last()) else {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                "Không thấy bảng thống kê cốt thép trong khoảng trang này",
            );
            return;
        };
        ui.label(format!(
            "Có bảng ở {} trang (từ {first} đến {last})",
            found.pages.len()
        ));
        egui::CollapsingHeader::new("Chọn cột xuất Excel")
            .default_open(true)
            .show(ui, |ui| {
                ui.label("✔ Dầm (bắt buộc)");
                for (i, (name, _)) in COLUMNS.iter().enumerate() {
                    if found.columns[i] {
                        ui.checkbox(&mut self.ticked[i], *name);
                    } else {
                        let missing = format!("{name} (không thấy)");
                        ui.add_enabled(false, egui::Checkbox::new(&mut false, missing));
                    }
                }
            });
        let ticked = self.ticked;
        self.export.show(ui, || {
            Some(Job {
                pdf: pdf?,
                pages: &found.pages,
                codes: codes.iter().map(|c| c.name.clone()).collect(),
                ticked,
            })
        });
    }
}
