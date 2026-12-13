//! Checks which columns the rebar schedule tables of a page range actually have.

use crate::core::pdf::Renderer;
use crate::core::thongKeDam::{raster, scan};
use pdf_extract::Document;
use std::path::Path;

/// Header the mandatory beam column ("Dầm") is derived from.
const BEAM_HEADER: &str = "TÊNCẤUKIỆN";

/// Optional Excel columns, each with the table header (spaces removed) it is read from.
/// The PDF page number needs no header.
pub const COLUMNS: [(&str, Option<&str>); 12] = [
    ("Tên cấu kiện", Some(BEAM_HEADER)),
    ("Số hiệu", Some("SỐHIỆU")),
    ("Hình dạng & kích thước (mm)", Some("HÌNHDẠNG")),
    ("Kích thước dạng chữ (mm)", Some("HÌNHDẠNG")),
    ("Ø (mm)", Some("ĐƯỜNGKÍNH")),
    ("Chiều dài 1 thanh (mm)", Some("CHIỀUDÀITHANH")),
    ("Số C.kiện", Some("SỐCẤUKIỆN")),
    ("Số thanh một CK", Some("1CK")),
    ("Số thanh toàn bộ", Some("T.BỘ")),
    ("Tổng chiều dài (m)", Some("TỔNGCHIỀUDÀI")),
    ("Tổng khối lượng (kg)", Some("TỔNGKHỐILƯỢNG")),
    ("Trang PDF", None),
];

#[derive(Default)]
pub struct Found {
    /// Page numbers (from 1) that carry a schedule table.
    pub pages: Vec<u32>,
    pub beam: bool,
    pub columns: [bool; COLUMNS.len()],
}

impl Found {
    /// Adds what one page's text shows; pages without a schedule header change nothing.
    fn add(&mut self, number: u32, text: &str) {
        // Header cells wrap over several lines, so compare without any white space.
        let flat: String = text.split_whitespace().collect();
        if !(flat.contains(BEAM_HEADER) && flat.contains("SỐHIỆU")) {
            return;
        }
        self.pages.push(number);
        self.beam = true;
        for (found, (_, header)) in self.columns.iter_mut().zip(COLUMNS) {
            *found |= header.is_none_or(|header| flat.contains(header));
        }
    }

    /// A table that is a picture has the ten usual columns; the dimensions written in its
    /// shape drawings are not read.
    fn add_picture(&mut self, number: u32) {
        self.pages.push(number);
        self.beam = true;
        for (found, (name, _)) in self.columns.iter_mut().zip(COLUMNS) {
            *found |= !name.starts_with("Kích thước dạng chữ");
        }
    }
}

/// Reads pages `first..=last` (numbers from 1), reporting each page before it is read.
pub fn check(
    path: &Path,
    first: u32,
    last: u32,
    mut progress: impl FnMut(u32),
) -> Result<Found, String> {
    let document = Document::load(path).map_err(|e| e.to_string())?;
    let mut found = Found::default();
    let mut renderer = Renderer::default();
    for number in first..=last {
        progress(number);
        let text =
            scan::page_text(&document, number).map_err(|e| format!("trang {number}: {e}"))?;
        found.add(number, &text);
        if found.pages.last() != Some(&number) && raster::has_pictures(&document, number) {
            let png = renderer.png(path, number - 1, raster::SIDE)?;
            if !raster::tables(&raster::grey_png(&png)?).is_empty() {
                found.add_picture(number);
            }
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_wrapped_headers_and_ignores_other_pages() {
        let mut found = Found::default();
        found.add(1, "DANH MỤC BẢN VẼ\nTHỐNG KÊ THÉP DẦM - TẦNG 2");
        assert!(found.pages.is_empty() && !found.beam);

        // No "SỐ CẤU KIỆN" and no totals on this one.
        found.add(
            2,
            "TÊNCẤUKIỆNSỐHIỆUHÌNH DẠNG, KÍCH THƯỚC\nĐƯỜNG\nKÍNH\nCHIỀU DÀI\nTHANH\n1 CKT. BỘ",
        );
        assert_eq!(found.pages, [2]);
        assert!(found.beam);
        let missing: Vec<_> = COLUMNS
            .iter()
            .zip(found.columns)
            .filter(|(_, found)| !found)
            .map(|((name, _), _)| *name)
            .collect();
        assert_eq!(
            missing,
            ["Số C.kiện", "Tổng chiều dài (m)", "Tổng khối lượng (kg)"]
        );
    }

    /// Manual check against a real file: set TEST_PDF and run with `--ignored`.
    #[test]
    #[ignore]
    fn checks_real_file() {
        let path = std::path::PathBuf::from(std::env::var("TEST_PDF").unwrap());
        let start = std::time::Instant::now();
        let range = std::env::var("TEST_PAGES").unwrap_or("1-171".into());
        let (first, last) = range.split_once('-').unwrap();
        let found = check(&path, first.parse().unwrap(), last.parse().unwrap(), |_| {}).unwrap();
        println!("took {:?}", start.elapsed());
        println!("pages {:?}", found.pages);
        println!("columns {:?}", found.columns);
    }
}
