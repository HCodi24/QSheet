//! Sidebar section: the "export to Excel" button and what came out of it.

use crate::core::thongKeDam::columns::COLUMNS;
use crate::core::thongKeDam::export::{self, Collected, Summary};
use eframe::egui;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, TryRecvError};

enum Message {
    Reading(u32),
    Done(Result<Collected, String>),
}

#[derive(Default)]
pub struct Export {
    running: Option<Receiver<Message>>,
    reading: u32,
    output: PathBuf,
    done: Option<Result<Summary, String>>,
}

/// What one export needs.
pub struct Job<'a> {
    pub pdf: &'a Path,
    /// Pages that carry a schedule table.
    pub pages: &'a [u32],
    pub codes: Vec<String>,
    pub ticked: [bool; COLUMNS.len()],
}

impl Export {
    fn start(&mut self, ctx: &egui::Context, job: Job) {
        let (tx, rx) = channel();
        let (ctx, pdf, pages) = (ctx.clone(), job.pdf.to_owned(), job.pages.to_vec());
        let (codes, ticked) = (job.codes, job.ticked);
        std::thread::spawn(move || {
            let result = export::collect(&pdf, &pages, &codes, ticked, |page| {
                let _ = tx.send(Message::Reading(page));
                ctx.request_repaint();
            });
            let _ = tx.send(Message::Done(result));
            ctx.request_repaint();
        });
        *self = Self {
            running: Some(rx),
            ..Self::default()
        };
    }

    /// Once the rows are read, the file name is known: ask where to save and write.
    fn save(&mut self, collected: Collected) -> Option<Result<Summary, String>> {
        let target = rfd::FileDialog::new()
            .add_filter("Excel", &["xlsx"])
            .set_file_name(collected.file_name())
            .save_file()?;
        self.output = target;
        Some(collected.save(&self.output))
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
            self.running = None;
            self.done = match result {
                Ok(collected) => self.save(collected),
                Err(error) => Some(Err(error)),
            };
        }
    }

    /// `job` is only built when the button is pressed.
    pub fn show<'a>(&mut self, ui: &mut egui::Ui, job: impl FnOnce() -> Option<Job<'a>>) {
        self.poll();
        let button = egui::Button::new("Xuất Excel…");
        if ui.add_enabled(self.running.is_none(), button).clicked() {
            if let Some(job) = job() {
                self.start(ui.ctx(), job);
            }
        }
        if self.running.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(format!("Đang đọc trang {}…", self.reading));
            });
        }
        match &self.done {
            None => {}
            Some(Err(error)) => {
                ui.colored_label(ui.visuals().error_fg_color, format!("Lỗi: {error}"));
            }
            Some(Ok(summary)) => {
                ui.label(format!(
                    "Đã lưu {} dòng vào {}",
                    summary.rows,
                    self.output.display()
                ));
                if summary.suspect > 0 {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        format!(
                            "{} dòng thiếu hoặc lệch số liệu, đã tô vàng, cần kiểm tra",
                            summary.suspect
                        ),
                    );
                }
                if summary.from_pictures > 0 {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        format!(
                            "{} dòng đọc từ bảng dạng ảnh (OCR), nên dò lại với bản vẽ",
                            summary.from_pictures
                        ),
                    );
                }
                for block in &summary.reprinted {
                    ui.label(format!("Bỏ bản in lặp, đã tính một lần: {block}"));
                }
                if !summary.missing.is_empty() {
                    let title = format!("{} mã không có trong bảng", summary.missing.len());
                    egui::CollapsingHeader::new(title)
                        .id_salt("missing-codes")
                        .show(ui, |ui| {
                            for code in &summary.missing {
                                ui.label(code);
                            }
                        });
                }
            }
        }
    }
}
