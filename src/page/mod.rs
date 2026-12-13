mod columns;
mod dwg;
mod export;
mod region;
mod scan;
mod view;
mod wall;

use crate::core::pdf::{self, Reply, Request};
use eframe::egui;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};

pub struct App {
    pdf: Option<PathBuf>,
    index: u32,
    page_count: u32,
    requested: Option<Request>,
    shown: Option<Result<view::Sheet, String>>,
    view: view::View,
    scan: scan::Scan,
    region: region::Region,
    wall: wall::Wall,
    dwg: dwg::Dwg,
    loading: bool,
    render_tx: Sender<Request>,
    render_rx: Receiver<Reply>,
}

impl App {
    pub fn new(ctx: &egui::Context) -> Self {
        let (render_tx, render_rx) = pdf::spawn(ctx.clone());
        Self {
            pdf: None,
            index: 0,
            page_count: 0,
            requested: None,
            shown: None,
            view: view::View::default(),
            scan: scan::Scan::default(),
            region: region::Region::default(),
            wall: wall::Wall::default(),
            dwg: dwg::Dwg::default(),
            loading: false,
            render_tx,
            render_rx,
        }
    }

    fn pick_file(&mut self) {
        // Cancelling the dialog keeps the file already chosen.
        let Some(path) = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .pick_file()
        else {
            return;
        };
        self.dwg.close();
        self.pdf = Some(path);
        self.index = 0;
        self.page_count = 0;
        self.requested = None;
        self.shown = None;
        self.view = view::View::default();
        self.scan = scan::Scan::default();
        self.region = region::Region::default();
    }

    /// Takes finished pages and asks for the current one if it has not been asked for yet.
    fn sync_page(&mut self, ctx: &egui::Context) {
        while let Ok((request, result)) = self.render_rx.try_recv() {
            // Drop replies for a page or file the user has already left.
            if self.requested.as_ref() != Some(&request) {
                continue;
            }
            match result {
                Ok(page) if page.sharp => {
                    self.loading = false;
                    if let Some(Ok(sheet)) = &mut self.shown {
                        if sheet.key == request {
                            sheet.sharpen(ctx, page);
                        }
                    }
                }
                Ok(page) => {
                    self.page_count = page.page_count;
                    self.shown = Some(Ok(view::Sheet::new(ctx, request, page)));
                }
                Err(error) => {
                    self.loading = false;
                    self.shown = Some(Err(error));
                }
            }
        }
        let Some(path) = &self.pdf else { return };
        let wanted = (path.clone(), self.index);
        if self.requested.as_ref() != Some(&wanted) {
            self.loading = self.render_tx.send(wanted.clone()).is_ok();
            self.requested = Some(wanted);
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button("Chọn file PDF…").clicked() {
                self.pick_file();
            }
            if ui.button("Mở DWG…").clicked() {
                self.dwg.pick(ui.ctx());
            }
            match (self.dwg.summary(), &self.pdf) {
                (Some(text), _) => ui.label(text),
                (None, Some(p)) => ui.label(p.display().to_string()),
                (None, None) => ui.weak("Chưa chọn file"),
            };
        });
        if self.dwg.active() || self.page_count == 0 {
            return;
        }
        ui.horizontal(|ui| {
            let last = self.page_count - 1;
            if ui
                .add_enabled(self.index > 0, egui::Button::new("◀ Trước"))
                .clicked()
            {
                self.index -= 1;
            }
            let mut number = self.index + 1;
            ui.label("Trang");
            ui.add(egui::DragValue::new(&mut number).range(1..=self.page_count));
            self.index = number - 1;
            ui.label(format!("/ {}", self.page_count));
            if ui
                .add_enabled(self.index < last, egui::Button::new("Sau ▶"))
                .clicked()
            {
                self.index += 1;
            }
            if self.loading {
                ui.spinner();
            }
            ui.separator();
            ui.label(format!("{:.0}%", self.view.zoom * 100.0));
            if ui.button("Vừa khung").clicked() {
                self.view = view::View::default();
            }
            ui.weak("Lăn chuột: phóng to · Kéo: di chuyển · Nhấp đúp: vừa khung");
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let frame = egui::Frame::NONE
            .fill(egui::Color32::WHITE)
            .inner_margin(12.0);
        egui::Panel::top("toolbar")
            .frame(frame)
            .show(ui, |ui| self.toolbar(ui));

        egui::Panel::left("sidebar")
            .frame(frame)
            .resizable(true)
            .default_size(220.0)
            .show(ui, |ui| {
                let sidebar = egui::ScrollArea::vertical().auto_shrink(false);
                let clicked = sidebar
                    .show(ui, |ui| {
                        // One section per kind of statistics.
                        let beams = egui::CollapsingHeader::new(
                            egui::RichText::new("Thống kê dầm").heading(),
                        )
                        .default_open(true)
                        .show(ui, |ui| {
                            self.scan.show(
                                ui,
                                self.pdf.as_deref(),
                                self.index,
                                &mut self.region,
                                self.page_count,
                            )
                        })
                        .body_returned
                        .flatten();
                        ui.separator();
                        egui::CollapsingHeader::new(egui::RichText::new("Thống kê tường").heading())
                            .default_open(false)
                            .show(ui, |ui| {
                                self.wall.show(ui, self.pdf.as_deref(), self.page_count, &mut self.region)
                            });
                        beams
                    })
                    .inner;
                if let Some((index, spot)) = clicked {
                    self.index = index;
                    self.view.focus(index, spot);
                }
                // Without this the panel shrinks to its content and ignores resizing.
                ui.take_available_space();
            });

        if self.page_count > 1 {
            egui::Panel::right("scroll")
                .frame(frame)
                .resizable(false)
                .show(ui, |ui| {
                    let mut number = self.index + 1;
                    ui.spacing_mut().slider_width = ui.available_height();
                    // Reversed range so that page 1 is at the top, like a scrollbar.
                    ui.add(
                        egui::Slider::new(&mut number, self.page_count..=1)
                            .vertical()
                            .show_value(false),
                    )
                    .on_hover_text(format!("Trang {number} / {}", self.page_count));
                    self.index = number - 1;
                });
        }

        self.sync_page(ui.ctx());

        let viewer = frame.fill(egui::Color32::from_gray(230));
        egui::CentralPanel::default().frame(viewer).show(ui, |ui| {
            if self.dwg.active() {
                self.dwg.show(ui);
                return;
            }
            if let Some(Ok(sheet)) = &self.shown {
                if self.view.show(ui, sheet, &mut self.region) {
                    if let Some(path) = &self.pdf {
                        let area = self.region.corners();
                        if self.wall.measuring() {
                            self.wall.measure(ui.ctx(), path, self.region.page, area);
                        } else {
                            self.scan.start(ui.ctx(), path, self.region.page, Some(area));
                        }
                        // The sidebar was already drawn this frame.
                        ui.ctx().request_repaint();
                    }
                }
                return;
            }
            ui.centered_and_justified(|ui| match &self.shown {
                Some(Err(error)) => {
                    ui.colored_label(
                        ui.visuals().error_fg_color,
                        format!("Không mở được: {error}"),
                    );
                }
                None if self.loading => {
                    ui.spinner();
                }
                _ => {
                    ui.weak("Chọn file PDF để xem");
                }
            });
        });
    }
}
