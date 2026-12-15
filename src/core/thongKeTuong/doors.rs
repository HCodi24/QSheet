//! The door cards of the schedule ("chi tiết cửa"): code, width and height, as an Excel sheet.

use crate::core::thongKeDam::scan;
use calamine::{open_workbook_auto, Data, Reader};
use pdf_extract::Document;
use regex::Regex;
use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder, Formula, Workbook, XlsxError};
use std::path::Path;

/// The sheet that holds the door rows, in the workbook [`write`] produces.
pub const SHEET: &str = "data";

/// What a card describes, in the order the sheet lists the groups.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Door,
    Window,
    Glass,
    Rail,
    Louvre,
    Other,
}

impl Kind {
    /// Each kind with the title of its group in the sheet and the mark in its last column.
    const ALL: [(Kind, &'static str, &'static str); 6] = [
        (Kind::Door, "Cửa đi", "CĐ"),
        (Kind::Window, "Cửa sổ", "CS"),
        (Kind::Glass, "Vách kính", "VK"),
        (Kind::Rail, "Lan can", "LC"),
        (Kind::Louvre, "Lá sách", "LS"),
        (Kind::Other, "Khác", ""),
    ];

    /// A card's description opens with what it is: "CỬA ĐI 1 CÁNH …", "VÁCH KÍNH CỐ ĐỊNH".
    fn of(description: &str) -> Self {
        let text = description.trim().to_uppercase();
        let opens = |words: &str| text.starts_with(words);
        if opens("CỬA ĐI") {
            Kind::Door
        } else if opens("CỬA SỔ") {
            Kind::Window
        } else if opens("VÁCH KÍNH") {
            Kind::Glass
        } else if opens("LAN CAN") {
            Kind::Rail
        } else if opens("LÁ SÁCH") {
            Kind::Louvre
        } else {
            Kind::Other
        }
    }

    /// The kind a group's mark in the last column stands for; unknown marks are `Other`.
    pub fn from_mark(mark: &str) -> Self {
        let mark = mark.trim();
        Kind::ALL
            .iter()
            .find(|(_, _, known)| !known.is_empty() && *known == mark)
            .map(|(kind, _, _)| *kind)
            .unwrap_or(Kind::Other)
    }
}

/// Sizes are in millimetres, as the cards give them.
#[derive(Debug, PartialEq)]
pub struct Door {
    pub code: String,
    pub width: u32,
    pub height: u32,
    pub kind: Kind,
}

#[derive(Default)]
pub struct Doors {
    pub doors: Vec<Door>,
    /// Cards without a usable width and height, such as handrails measured by length.
    pub skipped: Vec<String>,
}

/// Cards sit in the text as `code`, `QUY CÁCH …`, then `R:1000C:2200`.
fn parse(text: &str, found: &mut Doors) {
    let size = Regex::new(r"R:\s*([\d.,]+)\s*C:\s*([\d.,]*)").expect("valid pattern");
    let lines: Vec<&str> = text.lines().collect();
    let starts: Vec<usize> = (0..lines.len())
        .filter(|&i| lines[i].trim_start().starts_with("QUY CÁCH"))
        .collect();
    for (n, &start) in starts.iter().enumerate() {
        let Some(code) = lines[..start].iter().rev().map(|l| l.trim()).find(|l| !l.is_empty()) else {
            continue;
        };
        let end = starts.get(n + 1).copied().unwrap_or(lines.len());
        let card = lines[start..end].join(" ");
        let description = card.trim_start().trim_start_matches("QUY CÁCH");
        let sizes = size.captures(&card).and_then(|c| Some((c[1].parse().ok()?, c[2].parse().ok()?)));
        match sizes {
            _ if found.doors.iter().any(|d| d.code == code) => {}
            Some((width, height)) => found.doors.push(Door {
                code: code.into(),
                width,
                height,
                kind: Kind::of(description),
            }),
            None => found.skipped.push(code.into()),
        }
    }
}

/// Reads the cards on `pages` (numbers from 1) of the PDF.
pub fn read(pdf: &Path, pages: &[u32]) -> Result<Doors, String> {
    let document = Document::load(pdf).map_err(|e| e.to_string())?;
    let mut found = Doors::default();
    for &page in pages {
        let text = scan::page_text(&document, page).map_err(|e| format!("trang {page}: {e}"))?;
        parse(&text, &mut found);
    }
    if found.doors.is_empty() {
        return Err("không thấy thẻ cửa nào (dòng \"QUY CÁCH\" với R và C) ở các trang này".into());
    }
    Ok(found)
}

/// Writes code, width and height in metres; the area is a formula over those two columns.
pub fn write(doors: &[Door], output: &Path) -> Result<(), XlsxError> {
    let cell = Format::new()
        .set_border(FormatBorder::Thin)
        .set_border_color(Color::RGB(0x999999))
        .set_align(FormatAlign::VerticalCenter);
    let header = cell
        .clone()
        .set_bold()
        .set_text_wrap()
        .set_align(FormatAlign::Center)
        .set_font_color(Color::White)
        .set_background_color(Color::RGB(0x4F81BD));
    let size = cell
        .clone()
        .set_bold()
        .set_font_color(Color::Red)
        .set_num_format("0.00");
    let area = cell.clone().set_num_format("0.00");
    let centred = cell.clone().set_align(FormatAlign::Center);
    let title = centred.clone().set_bold().set_background_color(Color::Yellow);

    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet.set_name(SHEET)?;
    let columns = [("KH", 110), ("Rộng", 90), ("Cao", 90), ("Diện tích cửa\n(m2)", 130), ("Loại cửa", 110)];
    for (col, (name, width)) in columns.into_iter().enumerate() {
        sheet.set_column_width_pixels(col as u16, width)?;
        sheet.write_string_with_format(0, col as u16, name, &header)?;
    }
    sheet.set_row_height_pixels(0, 48)?;
    let mut row = 1;
    for (kind, name, mark) in Kind::ALL {
        let mut group = doors.iter().filter(|d| d.kind == kind).peekable();
        if group.peek().is_none() {
            continue;
        }
        // A yellow row opens each group and names it in the last column.
        for col in 0..4 {
            sheet.write_blank(row, col, &title)?;
        }
        sheet.write_string_with_format(row, 4, name, &title)?;
        row += 1;
        for door in group {
            let (width, height) = (door.width as f64 / 1000.0, door.height as f64 / 1000.0);
            sheet.write_string_with_format(row, 0, &door.code, &centred)?;
            sheet.write_number_with_format(row, 1, width, &size)?;
            sheet.write_number_with_format(row, 2, height, &size)?;
            // Rows are numbered from 1 in formulas.
            let formula = Formula::new(format!("=B{0}*C{0}", row + 1)).set_result((width * height).to_string());
            sheet.write_formula_with_format(row, 3, formula, &area)?;
            sheet.write_string_with_format(row, 4, mark, &centred)?;
            row += 1;
        }
    }
    sheet.set_freeze_panes(1, 0)?;
    workbook.save(output)
}

/// The trimmed text of a cell; empty cells give an empty string.
fn text(cell: Option<&Data>) -> String {
    match cell {
        Some(Data::String(s)) => s.trim().to_string(),
        Some(Data::Empty) | None => String::new(),
        Some(other) => other.to_string().trim().to_string(),
    }
}

/// The number in a cell, whether the reader gives it as a float, an integer or text.
fn number(cell: Option<&Data>) -> Option<f64> {
    match cell {
        Some(Data::Float(f)) => Some(*f),
        Some(Data::Int(i)) => Some(*i as f64),
        Some(Data::String(s)) => s.trim().replace(',', ".").parse().ok(),
        _ => None,
    }
}

/// Reads back a workbook written by [`write`]: the sheet [`SHEET`] with the header `KH`, `Rộng`, `Cao`.
/// Returns `Ok(None)` when the workbook has no such sheet or its header is different.
pub fn read_excel(path: &Path) -> Result<Option<Vec<Door>>, String> {
    let mut book = open_workbook_auto(path).map_err(|e| format!("không mở được file Excel: {e}"))?;
    if !book.sheet_names().iter().any(|n| n == SHEET) {
        return Ok(None);
    }
    let range = book.worksheet_range(SHEET).map_err(|e| format!("không đọc được sheet {SHEET}: {e}"))?;
    let header = [text(range.get((0, 0))), text(range.get((0, 1))), text(range.get((0, 2)))];
    if header != ["KH", "Rộng", "Cao"] {
        return Ok(None);
    }
    let mut doors = Vec::new();
    for row in 1..range.height() {
        // A yellow group-title row has no code in column A.
        let code = text(range.get((row, 0)));
        if code.is_empty() {
            continue;
        }
        let (Some(width), Some(height)) = (number(range.get((row, 1))), number(range.get((row, 2)))) else {
            continue;
        };
        doors.push(Door {
            code,
            width: (width * 1000.0).round() as u32,
            height: (height * 1000.0).round() as u32,
            kind: Kind::from_mark(&text(range.get((row, 4)))),
        });
    }
    Ok(Some(doors))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_cards_and_skips_those_without_a_size() {
        let text = "Dcc\nQUY CÁCH\nCỬA ĐI\nVẬT LIỆUTHÉP\nR:1000C:2200GHI CHÚ:\nSỐ LƯỢNG\n90\n\
                    Dt1\nQUY CÁCHVÁCH KÍNH CỐ ĐỊNH\nR:4000C:2800GHI CHÚ\n1\n\
                    Lc t4.1\nQUY CÁCH\nR:6.450C:GHI CHÚ:\n1\n\
                    Dcc\nQUY CÁCH\nR:1C:1";
        let mut found = Doors::default();
        parse(text, &mut found);
        let door = |code: &str, width, height, kind| Door { code: code.into(), width, height, kind };
        assert_eq!(
            found.doors,
            [door("Dcc", 1000, 2200, Kind::Door), door("Dt1", 4000, 2800, Kind::Glass)]
        );
        assert_eq!(found.skipped, ["Lc t4.1"]);
    }

    #[test]
    fn excel_round_trip() {
        let doors = vec![
            Door { code: "D1".into(), width: 1000, height: 2200, kind: Kind::Door },
            Door { code: "S1".into(), width: 1200, height: 1500, kind: Kind::Window },
            Door { code: "VK1".into(), width: 4000, height: 2800, kind: Kind::Glass },
        ];
        let path = std::env::temp_dir().join(format!("qsheet_doors_{}.xlsx", std::process::id()));
        write(&doors, &path).expect("write ok");
        let read_back = read_excel(&path);
        let _ = std::fs::remove_file(&path);
        assert_eq!(read_back.expect("read ok").expect("has sheet"), doors);
    }
}

/// Manual check: set TEST_PDF, TEST_PAGES (default 97-99) and OUT_XLSX, run with `--ignored`.
#[cfg(test)]
#[test]
#[ignore]
fn reads_real_cards() {
    let pdf = std::path::PathBuf::from(std::env::var("TEST_PDF").unwrap());
    let range = std::env::var("TEST_PAGES").unwrap_or("97-99".into());
    let (first, last) = range.split_once('-').unwrap();
    let pages: Vec<u32> = (first.parse().unwrap()..=last.parse().unwrap()).collect();
    let found = read(&pdf, &pages).unwrap();
    for (kind, name, _) in Kind::ALL {
        let codes: Vec<_> = found.doors.iter().filter(|d| d.kind == kind).map(|d| d.code.as_str()).collect();
        println!("{name}: {codes:?}");
    }
    println!("skipped {:?}", found.skipped);
    write(&found.doors, std::path::Path::new(&std::env::var("OUT_XLSX").unwrap())).unwrap();
}
