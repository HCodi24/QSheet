//! Collects the schedule rows of the wanted codes and writes them to an Excel file.

use crate::core::thongKeDam::columns::COLUMNS;
use crate::core::ocr::{Grey, Ocr};
use crate::core::pdf::{Renderer, SHARP_SIDE};
use crate::core::thongKeDam::raster::{self, Digits};
use crate::core::thongKeDam::scan;
use crate::core::thongKeDam::table::{self, Area, Row, TITLE, VALUE_COUNT};
use pdf_extract::Document;
use rust_xlsxwriter::{
    Color, Format, FormatAlign, FormatBorder, Formula, IgnoreError, Image, Workbook,
    Worksheet, XlsxError,
};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

pub struct Entry {
    pub row: Row,
    /// The wanted beams of the row's cell, as listed in the "Dầm" column.
    pub beams: String,
    pub page: u32,
    /// PNG of the shape drawing, when that column is exported.
    pub shape: Option<Vec<u8>>,
    /// Read from a picture of a table, so worth a second look.
    pub from_picture: bool,
}

pub struct Summary {
    pub rows: usize,
    /// Wanted codes that no schedule row belongs to.
    pub missing: Vec<String>,
    /// Rows with missing numbers or numbers that disagree; highlighted in the sheet.
    pub suspect: usize,
    /// Rows recognised from pictures of tables.
    pub from_pictures: usize,
    /// Blocks a later page prints again, counted only once.
    pub reprinted: Vec<String>,
}

/// Whether the numbers of a row agree with each other: bars, total length and steel weight.
pub fn consistent(values: &[String; VALUE_COUNT]) -> bool {
    let mut numbers = [0.0; VALUE_COUNT];
    for (number, text) in numbers.iter_mut().zip(values) {
        let Ok(parsed) = text.parse::<f64>() else {
            return false;
        };
        *number = parsed;
    }
    let [diameter, length, members, each, all, metres, kg] = numbers;
    let weight = metres * diameter * diameter * 0.006165;
    members * each == all
        && (length * all / 1000.0 - metres).abs() <= 0.02
        && (weight - kg).abs() <= 0.01 * kg + 0.05
}

/// Plan labels write `D3.1-D1`, some schedules `D3.1.D1`.
fn key(name: &str) -> String {
    name.trim().to_uppercase().replace('-', ".")
}

/// The members one table cell stands for: `(D7.90-D,DCT7.9-D)` or `D7.(74,75)-D` name several.
fn names(cell: &str) -> Vec<String> {
    let inner = cell.strip_prefix('(').and_then(|c| c.strip_suffix(')'));
    if let Some(list) = inner {
        return list.split(',').flat_map(names).collect();
    }
    let group = cell.split_once('(').and_then(|(head, rest)| {
        let (list, tail) = rest.split_once(')')?;
        Some((head.trim_end_matches('.'), list, tail))
    });
    match group {
        // The OCR may read a comma as a point.
        Some((head, list, tail)) => list
            .split([',', '.'])
            .filter(|number| !number.is_empty())
            .map(|number| format!("{head}.{number}{tail}"))
            .collect(),
        None => vec![cell.to_string()],
    }
}

/// `D3.1.D1` and `D3.1-D1` belong to beam `D3.1`; a name such as `DCX.1` is the beam itself.
fn beam(member: &str) -> &str {
    match member.rsplit_once(['.', '-']) {
        Some((beam, part)) if beam.contains('.') && part.starts_with('D') => beam,
        _ => member,
    }
}

/// The wanted members a cell names, and their beams as the "Dầm" column lists them.
fn scanned(cell: &str, wanted: &HashSet<String>) -> (Vec<String>, String) {
    let mut members = names(cell);
    members.retain(|name| wanted.contains(&key(name)));
    members.sort_by(|a, b| natural(a, b));
    let mut beams: Vec<&str> = members.iter().map(|name| beam(name)).collect();
    beams.dedup();
    let beams = beams.join(", ");
    (members, beams)
}

/// A block as printed: schedule title, member cell, then mark and numbers of every row.
type Block = (String, String, Vec<(String, [String; VALUE_COUNT])>);

/// Members whose whole block on this page was already printed on an earlier one. The drawing's
/// own totals count such a block once. The title keeps equal blocks of two floors apart.
fn reprinted<'a>(
    title: &str,
    rows: impl Iterator<Item = &'a Row>,
    seen: &mut HashSet<Block>,
) -> BTreeSet<String> {
    let mut blocks = BTreeMap::<&str, Vec<_>>::new();
    for row in rows {
        let block = blocks.entry(&row.member).or_default();
        block.push((row.mark.clone(), row.values.clone()));
    }
    blocks
        .into_iter()
        .filter(|(member, rows)| !seen.insert((title.into(), member.to_string(), rows.clone())))
        .map(|(member, _)| member.to_string())
        .collect()
}

/// Compares runs of digits as numbers, so `D3.2` sorts before `D3.10`.
fn natural(a: &str, b: &str) -> Ordering {
    fn chunks(s: &str) -> Vec<(u64, &str)> {
        let mut out = Vec::new();
        let mut rest = s;
        while let Some(first) = rest.chars().next() {
            let digit = first.is_ascii_digit();
            let end = rest
                .find(|c: char| c.is_ascii_digit() != digit)
                .unwrap_or(rest.len());
            let (chunk, tail) = rest.split_at(end);
            out.push(match chunk.parse() {
                Ok(number) => (number, ""),
                Err(_) => (u64::MAX, chunk),
            });
            rest = tail;
        }
        out
    }
    chunks(a).cmp(&chunks(b))
}

/// Rows found for the wanted codes, not yet written anywhere.
pub struct Collected {
    entries: Vec<Entry>,
    ticked: [bool; COLUMNS.len()],
    missing: Vec<String>,
    reprinted: Vec<String>,
    /// Titles of the schedules the rows come from.
    titles: BTreeSet<String>,
}

/// Reads `pages` (numbers from 1) of the PDF and gathers the rows of `codes`.
pub fn collect(
    pdf: &Path,
    pages: &[u32],
    codes: &[String],
    ticked: [bool; COLUMNS.len()],
    mut progress: impl FnMut(u32),
) -> Result<Collected, String> {
    let document = Document::load(pdf).map_err(|e| e.to_string())?;
    let mut missing: HashMap<String, &String> = codes.iter().map(|c| (key(c), c)).collect();
    let wanted: HashSet<String> = missing.keys().cloned().collect();
    let with_shapes = column(&ticked, "Hình dạng");
    let mut renderer = Renderer::default();
    // Only needed for tables that are pictures; what the digits look like carries over pages.
    let mut ocr = None;
    let mut digits = Digits::default();
    let mut entries = Vec::new();
    let mut titles = BTreeSet::new();
    let (mut seen, mut skipped) = (HashSet::new(), Vec::new());

    for &page in pages {
        progress(page);
        let schedule =
            table::read_page(&document, page).map_err(|e| format!("trang {page}: {e}"))?;
        let (mut rows, mut title, mut picture) = (schedule.rows, schedule.title, None);
        let from_picture = rows.is_empty() && raster::has_pictures(&document, page);
        if from_picture {
            let image = raster::grey_png(&renderer.png(pdf, page - 1, raster::SIDE)?)?;
            let grids = raster::tables(&image);
            if grids.is_empty() {
                continue;
            }
            if ocr.is_none() {
                ocr = Some(Ocr::new()?);
            }
            let ocr = ocr.as_ref().expect("just made");
            rows = raster::rows(&image, &grids, ocr, &mut digits)?;
            title = picture_title(&scan::page_text(&document, page)?);
            picture = Some(image);
        }
        // A cell grouping several beams holds the numbers of the whole group: take it once.
        let mut rows: Vec<_> = rows
            .into_iter()
            .filter_map(|row| {
                let (members, beams) = scanned(&row.member, &wanted);
                (!members.is_empty()).then_some((row, members, beams))
            })
            .collect();
        let again = reprinted(&title, rows.iter().map(|(row, ..)| row), &mut seen);
        rows.retain(|(row, ..)| !again.contains(&row.member));
        skipped.extend(again.iter().map(|member| format!("{member} (trang {page})")));
        if rows.is_empty() {
            continue;
        }
        titles.insert(title);
        if with_shapes && picture.is_none() {
            picture = Some(raster::grey(&renderer.render(pdf, page - 1, SHARP_SIDE)?.image));
        }
        for (row, members, beams) in rows {
            let shape = match &picture {
                Some(picture) if with_shapes => Some(crop(picture, row.shape)?),
                _ => None,
            };
            for member in &members {
                missing.remove(&key(member));
            }
            entries.push(Entry {
                row,
                beams,
                page,
                shape,
                from_picture,
            });
        }
    }
    if entries.is_empty() {
        return Err("không có mã nào đã quét nằm trong bảng thống kê của các trang này".into());
    }
    // By the smallest wanted beam of each block.
    entries.sort_by(|a, b| {
        natural(&a.beams, &b.beams)
            .then_with(|| natural(&a.row.member, &b.row.member))
            .then_with(|| natural(&a.row.mark, &b.row.mark))
    });
    let mut missing: Vec<String> = missing.into_values().cloned().collect();
    missing.sort_by(|a, b| natural(a, b));
    Ok(Collected {
        entries,
        ticked,
        missing,
        reprinted: skipped,
        titles,
    })
}

impl Collected {
    /// Suggested file name, taken from the schedule titles.
    pub fn file_name(&self) -> String {
        file_name(&self.titles)
    }

    pub fn save(self, output: &Path) -> Result<Summary, String> {
        write(&self.entries, self.ticked, output)
            .map_err(|e| format!("không ghi được file Excel: {e}"))?;
        Ok(Summary {
            rows: self.entries.len(),
            suspect: self.entries.iter().filter(|e| !consistent(&e.row.values)).count(),
            from_pictures: self.entries.iter().filter(|e| e.from_picture).count(),
            missing: self.missing,
            reprinted: self.reprinted,
        })
    }
}

/// A picture's title cannot be copied; the title block of the sheet names the floor.
fn picture_title(page_text: &str) -> String {
    let floor = regex::Regex::new(r"TẦNG\s*(\d+)").expect("valid pattern");
    match floor.captures(page_text) {
        Some(found) => format!("{TITLE} TẦNG {}", &found[1]),
        None => TITLE.into(),
    }
}

/// Several floors are listed once: `BẢNG THỐNG KÊ CỐT THÉP TẦNG 02, 03.xlsx`.
fn file_name(titles: &BTreeSet<String>) -> String {
    let mut floors = BTreeSet::new();
    let mut others = BTreeSet::new();
    for title in titles {
        let rest = title.strip_prefix(TITLE).unwrap_or(title).trim();
        match rest.split_once("TẦNG") {
            Some((_, floor)) => floors.insert(floor.trim()),
            None => others.insert(rest),
        };
    }
    let mut parts = Vec::new();
    if !floors.is_empty() {
        let floors: Vec<_> = floors.into_iter().collect();
        parts.push(format!("TẦNG {}", floors.join(", ")));
    }
    parts.extend(
        others
            .into_iter()
            .filter(|o| !o.is_empty())
            .map(String::from),
    );
    let name = format!("{TITLE} {}", parts.join(" + "));
    // Characters Windows does not allow in file names.
    let name: String = name
        .chars()
        .map(|c| if r#"\/:*?"<>|"#.contains(c) { '-' } else { c })
        .collect();
    format!("{}.xlsx", name.trim())
}

/// Whether the optional column whose title starts with `prefix` is ticked.
fn column(ticked: &[bool; COLUMNS.len()], prefix: &str) -> bool {
    COLUMNS
        .iter()
        .zip(ticked)
        .any(|((name, _), &on)| on && name.starts_with(prefix))
}

/// Cuts `area` out of the page and returns it as a PNG, red drawing lines turned black.
fn crop(page: &Grey, area: Area) -> Result<Vec<u8>, String> {
    let (width, height) = (page.width, page.height);
    // Stay just inside the cell so its borders are left out.
    let inset = 3;
    let pixel = |fraction: f32, size: usize| (fraction.clamp(0.0, 1.0) * size as f32) as usize;
    let (left, right) = (pixel(area.left, width) + inset, pixel(area.right, width));
    let (top, bottom) = (pixel(area.top, height) + inset, pixel(area.bottom, height));
    let (w, h) = (
        right.saturating_sub(left + inset),
        bottom.saturating_sub(top + inset),
    );
    if w == 0 || h == 0 {
        return Err("ô hình dạng quá nhỏ".into());
    }
    let mut grey = Vec::with_capacity(w * h);
    for y in top..top + h {
        grey.extend_from_slice(&page.pixels[y * width + left..y * width + left + w]);
    }
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, w as u32, h as u32);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(&grey).map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())?;
    Ok(png)
}

enum Cell<'a> {
    Text(&'a str),
    Centred(&'a str),
    /// Written as a number when it parses, else as the text found in the PDF.
    Number(&'a str, &'static str),
    Shape,
}

/// The sheet's columns in order: title, width in pixels and which value goes there.
fn layout(ticked: [bool; COLUMNS.len()]) -> Vec<(&'static str, u32, usize)> {
    // Index 0..12 follows COLUMNS; BEAM marks the mandatory column.
    const WIDTHS: [u32; COLUMNS.len()] = [110, 60, 380, 150, 60, 105, 70, 80, 80, 105, 110, 60];
    let optional = |i: usize| ticked[i].then(|| (COLUMNS[i].0, WIDTHS[i], i));
    let mut columns: Vec<_> = optional(0).into_iter().collect();
    columns.push(("Dầm", 160, BEAM));
    columns.extend((1..COLUMNS.len()).filter_map(optional));
    columns
}

const BEAM: usize = COLUMNS.len();

fn value<'a>(entry: &'a Entry, column: usize, text: &'a [String; 3]) -> Cell<'a> {
    let [dimensions, mark, page] = text;
    let values: &[String; VALUE_COUNT] = &entry.row.values;
    match column {
        BEAM => Cell::Text(&entry.beams),
        0 => Cell::Text(&entry.row.member),
        // As a number `1.1` would show as 1, and `1.10` would become `1.1`.
        1 if mark.contains('.') => Cell::Centred(mark),
        1 => Cell::Number(mark, "0"),
        2 => Cell::Shape,
        3 => Cell::Text(dimensions),
        4 => Cell::Number(&values[0], "0"),
        5 => Cell::Number(&values[1], "#,##0"),
        6..=8 => Cell::Number(&values[column - 4], "0"),
        9 => Cell::Number(&values[5], "#,##0.00"),
        10 => Cell::Number(&values[6], "#,##0.00"),
        _ => Cell::Number(page, "0"),
    }
}

fn write(entries: &[Entry], ticked: [bool; COLUMNS.len()], output: &Path) -> Result<(), XlsxError> {
    let cell = Format::new()
        .set_border(FormatBorder::Thin)
        .set_border_color(Color::RGB(0x999999))
        .set_align(FormatAlign::VerticalCenter);
    let header = cell
        .clone()
        .set_bold()
        .set_text_wrap()
        .set_align(FormatAlign::Center)
        .set_background_color(Color::RGB(0xD9E1F2));

    let mut workbook = Workbook::new();
    let sheet: &mut Worksheet = workbook.add_worksheet();
    sheet.set_name(DATA_SHEET)?;
    let columns = layout(ticked);
    for (col, &(title, width, _)) in columns.iter().enumerate() {
        let col = col as u16;
        sheet.set_column_width_pixels(col, width)?;
        sheet.write_string_with_format(0, col, title, &header)?;
    }
    sheet.set_row_height_pixels(0, 48)?;

    for (i, entry) in entries.iter().enumerate() {
        let row = i as u32 + 1;
        sheet.set_row_height_pixels(row, 60)?;
        let text = [
            entry.row.dimensions.join(" / "),
            entry.row.mark.clone(),
            entry.page.to_string(),
        ];
        // Rows whose numbers disagree are painted yellow.
        let cell = if consistent(&entry.row.values) {
            cell.clone()
        } else {
            cell.clone().set_background_color(Color::Yellow)
        };
        for (col, &(_, _, column)) in columns.iter().enumerate() {
            let col = col as u16;
            let centred = cell.clone().set_align(FormatAlign::Center);
            match value(entry, column, &text) {
                Cell::Text(t) => {
                    // A grouped block lists several names.
                    let wrapped = cell.clone().set_text_wrap();
                    sheet.write_string_with_format(row, col, t, &wrapped)?;
                }
                Cell::Centred(t) => {
                    sheet.write_string_with_format(row, col, t, &centred)?;
                }
                Cell::Number(t, number_format) => match t.parse::<f64>() {
                    Ok(number) => {
                        let format = centred.set_num_format(number_format);
                        sheet.write_number_with_format(row, col, number, &format)?;
                    }
                    Err(_) => {
                        sheet.write_string_with_format(row, col, t, &centred)?;
                    }
                },
                Cell::Shape => {
                    sheet.write_blank(row, col, &cell)?;
                    if let Some(png) = &entry.shape {
                        let image = Image::new_from_buffer(png)?;
                        sheet.insert_image_fit_to_cell(row, col, &image, true)?;
                    }
                }
            }
        }
    }
    // Marks such as 1.1 are text on purpose: no green "number stored as text" corners.
    sheet.ignore_error_range(
        1,
        0,
        entries.len() as u32,
        columns.len() as u16 - 1,
        IgnoreError::NumberStoredAsText,
    )?;
    sheet.autofilter(0, 0, entries.len() as u32, columns.len() as u16 - 1)?;
    sheet.set_freeze_panes(1, 0)?;
    let totals = by_diameter(entries.iter().map(|e| &e.row.values));
    let sources = sources(&columns, entries.len());
    write_summary(workbook.add_worksheet(), &totals, &sources, &cell, &header)?;
    workbook.save(output)
}

/// Stock length of a rebar as delivered, in metres.
const STOCK_LENGTH: f64 = 11.7;

#[derive(Debug, Default, PartialEq)]
struct Total {
    bars: f64,
    metres: f64,
    kg: f64,
}

impl Total {
    /// Stock bars needed for the total length, ignoring cutting waste.
    fn stock_bars(&self) -> f64 {
        // The tolerance keeps an exact multiple from being rounded one bar up.
        (self.metres / STOCK_LENGTH - 1e-9).ceil().max(0.0)
    }
}

/// Sums the rows per diameter; an empty cell adds nothing.
fn by_diameter<'a>(rows: impl Iterator<Item = &'a [String; VALUE_COUNT]>) -> BTreeMap<u32, Total> {
    let mut totals = BTreeMap::<u32, Total>::new();
    for [diameter, _, _, _, bars, metres, kg] in rows {
        let Ok(diameter) = diameter.parse() else {
            continue;
        };
        let number = |text: &str| text.parse::<f64>().unwrap_or(0.0);
        let total = totals.entry(diameter).or_default();
        total.bars += number(bars);
        total.metres += number(metres);
        total.kg += number(kg);
    }
    totals
}

/// A formula that shows `value` until the spreadsheet recalculates, or just the number.
fn write_total(
    sheet: &mut Worksheet,
    row: u32,
    col: u16,
    value: f64,
    formula: Option<String>,
    format: &Format,
) -> Result<(), XlsxError> {
    match formula {
        Some(formula) => {
            let formula = Formula::new(formula).set_result(value.to_string());
            sheet.write_formula_with_format(row, col, formula, format)?;
        }
        None => {
            sheet.write_number_with_format(row, col, value, format)?;
        }
    }
    Ok(())
}

/// The data sheet's ranges the summary adds up: Ø, then bars, length and weight. `None` when
/// that column is not exported, so there is nothing for a formula to read.
fn sources(columns: &[(&str, u32, usize)], rows: usize) -> [Option<String>; 4] {
    // Positions in COLUMNS.
    [4, 8, 9, 10].map(|wanted| {
        let at = columns.iter().position(|&(_, _, column)| column == wanted)?;
        // There are far fewer than 26 columns.
        let letter = char::from(b'A' + at as u8);
        let last = rows + 1;
        Some(format!("'{DATA_SHEET}'!${letter}$2:${letter}${last}"))
    })
}

const DATA_SHEET: &str = "Thống kê thép";

fn write_summary(
    sheet: &mut Worksheet,
    totals: &BTreeMap<u32, Total>,
    sources: &[Option<String>; 4],
    cell: &Format,
    header: &Format,
) -> Result<(), XlsxError> {
    sheet.set_name("Tổng hợp")?;
    let titles = [
        ("Ø (mm)", 120),
        ("Tổng số thanh", 130),
        ("Tổng chiều dài (m)", 160),
        ("Tổng khối lượng (kg)", 180),
        ("Số thanh 11.7m", 130),
    ];
    for (col, (title, width)) in titles.into_iter().enumerate() {
        sheet.set_column_width_pixels(col as u16, width)?;
        sheet.write_string_with_format(0, col as u16, title, header)?;
    }
    sheet.set_row_height_pixels(0, 40)?;

    let whole = cell.clone().set_num_format("#,##0");
    let decimal = cell.clone().set_num_format("#,##0.00");
    let formats = [&whole, &decimal, &decimal, &whole];
    let [diameters, summed @ ..] = sources;
    let mut sums = [0.0; 4];
    for (i, (&diameter, total)) in totals.iter().enumerate() {
        let row = i as u32 + 1;
        // Rows are numbered from 1 in formulas.
        let here = row + 1;
        sheet.write_number_with_format(row, 0, diameter, cell)?;
        let values = [total.bars, total.metres, total.kg, total.stock_bars()];
        // Bars, length and weight add up the data sheet; stock bars follow from the length.
        let formulas = [0, 1, 2]
            .map(|k| match (diameters, &summed[k]) {
                (Some(diameters), Some(source)) => {
                    Some(format!("=SUMIF({diameters},A{here},{source})"))
                }
                _ => None,
            });
        // Rounding first keeps an exact multiple from going one bar up.
        let stock = format!("=ROUNDUP(ROUND(C{here}/{STOCK_LENGTH},6),0)");
        let formulas = formulas.into_iter().chain([Some(stock)]);
        for (col, ((value, format), formula)) in
            values.into_iter().zip(formats).zip(formulas).enumerate()
        {
            write_total(sheet, row, col as u16 + 1, value, formula, format)?;
            sums[col] += value;
        }
    }
    let last = totals.len() as u32 + 1;
    let bold = cell.clone().set_bold();
    sheet.write_string_with_format(last, 0, "Tổng cộng", &bold)?;
    for (col, (value, format)) in sums.into_iter().zip(formats).enumerate() {
        let letter = char::from(b'B' + col as u8);
        // With no diameter rows the sum would refer to itself.
        let formula = (!totals.is_empty()).then(|| format!("=SUM({letter}2:{letter}{last})"));
        let format = format.clone().set_bold();
        write_total(sheet, last, col as u16 + 1, value, formula, &format)?;
    }
    sheet.set_freeze_panes(1, 0)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_plan_codes_to_schedule_members() {
        assert_eq!(key("D3.1-D1"), key("D3.1.D1"));
        assert_ne!(key("D3.1-D1"), key("D3.1.D"));
        assert_eq!(beam("D3.1.D1"), "D3.1");
        assert_eq!(beam("D3.1.DKT"), "D3.1");
        assert_eq!(beam("DCX.1"), "DCX.1");
        assert_eq!(beam("D7.73-D"), "D7.73");
        assert_eq!(names("(D7.90-D,DCT7.9-D)"), ["D7.90-D", "DCT7.9-D"]);
        assert_eq!(names("D7.(74,75,.76)-D"), ["D7.74-D", "D7.75-D", "D7.76-D"]);
        assert_eq!(names("D3.1.D1"), ["D3.1.D1"]);
        assert_eq!(names("D7.(42,2)-D"), ["D7.42-D", "D7.2-D"]);
        assert_eq!(natural("D3.2.D", "D3.10.D"), Ordering::Less);
        assert_eq!(natural("D3.1.D", "D3.1.D1"), Ordering::Less);
    }

    #[test]
    fn a_grouped_cell_is_one_block() {
        let wanted = ["D7.13-D", "D7.9-D", "D7.19-D"].map(key).into();
        let (members, beams) = scanned("D7.(13,9,26,19)-D", &wanted);
        assert_eq!(members, ["D7.9-D", "D7.13-D", "D7.19-D"]);
        assert_eq!(beams, "D7.9, D7.13, D7.19");
        assert!(scanned("D7.(26,37)-D", &wanted).0.is_empty());
    }

    #[test]
    fn a_block_printed_twice_is_counted_once() {
        let row = |member: &str, mark: &str| Row {
            member: member.into(),
            mark: mark.into(),
            dimensions: Vec::new(),
            values: Default::default(),
            shape: Area {
                left: 0.0,
                right: 0.0,
                top: 0.0,
                bottom: 0.0,
            },
        };
        let mut seen = HashSet::new();
        let first = [row("D1", "1"), row("D1", "2"), row("D2", "1")];
        assert!(reprinted("T7", first.iter(), &mut seen).is_empty());
        // D1 again in full; D2 continues with another row, so it is not a copy.
        let next = [row("D1", "1"), row("D1", "2"), row("D2", "2")];
        assert!(reprinted("T7", next.iter(), &mut seen).into_iter().eq(["D1"]));
        assert!(reprinted("T8", first.iter(), &mut seen).is_empty());
    }

    #[test]
    fn beam_column_is_always_there() {
        let mut ticked = [false; COLUMNS.len()];
        let titles = |t| layout(t).into_iter().map(|c| c.0).collect::<Vec<_>>();
        assert_eq!(titles(ticked), ["Dầm"]);
        ticked[0] = true;
        ticked[4] = true;
        assert_eq!(titles(ticked), ["Tên cấu kiện", "Dầm", "Ø (mm)"]);
        assert!(!column(&ticked, "Hình dạng"));
        ticked[2] = true;
        assert!(column(&ticked, "Hình dạng"));
    }

    #[test]
    fn checks_row_arithmetic() {
        let row = |v: [&str; VALUE_COUNT]| v.map(String::from);
        assert!(consistent(&row(["14", "8500", "1", "2", "2", "17", "20.57"])));
        assert!(!consistent(&row(["14", "8500", "1", "2", "2", "17", "26.57"])));
        assert!(!consistent(&row(["14", "8500", "1", "2", "3", "17", "20.57"])));
        assert!(!consistent(&row(["14", "", "1", "2", "2", "17", "20.57"])));
    }

    #[test]
    fn summary_reads_the_exported_columns() {
        let mut ticked = [true; COLUMNS.len()];
        let [diameter, bars, ..] = sources(&layout(ticked), 3);
        // "Dầm" sits second, so Ø is the sixth column and the bar total the tenth.
        assert_eq!(diameter.as_deref(), Some("'Thống kê thép'!$F$2:$F$4"));
        assert_eq!(bars.as_deref(), Some("'Thống kê thép'!$J$2:$J$4"));
        ticked[8] = false;
        assert_eq!(sources(&layout(ticked), 3)[1], None);
    }

    #[test]
    fn sums_per_diameter() {
        let row = |diameter: &str, bars: &str, metres: &str, kg: &str| {
            [diameter, "0", "1", "0", bars, metres, kg].map(String::from)
        };
        let rows = [
            row("16", "2", "11.70", "18.47"),
            row("8", "1", "0.81", "0.32"),
            row("16", "3", "11.70", ""),
        ];
        let totals = by_diameter(rows.iter());
        assert_eq!(totals.keys().copied().collect::<Vec<_>>(), [8, 16]);
        assert_eq!(totals[&16].bars, 5.0);
        assert_eq!(totals[&16].kg, 18.47);
        // Exactly two stock lengths, not three.
        assert_eq!(totals[&16].stock_bars(), 2.0);
        assert_eq!(totals[&8].stock_bars(), 1.0);
    }

    #[test]
    fn names_the_file_after_the_schedules() {
        let name =
            |titles: &[&str]| file_name(&titles.iter().map(|t| format!("{TITLE} {t}")).collect());
        assert_eq!(name(&["TẦNG 02"]), "BẢNG THỐNG KÊ CỐT THÉP TẦNG 02.xlsx");
        assert_eq!(
            name(&["TẦNG 03", "DẦM TẦNG 04", "TẦNG 02", "CỘT/VÁCH"]),
            "BẢNG THỐNG KÊ CỐT THÉP TẦNG 02, 03, 04 + CỘT-VÁCH.xlsx"
        );
    }

    /// Manual check against a real file: set TEST_PDF and OUT_XLSX and run with `--ignored`.
    #[test]
    #[ignore]
    fn exports_real_file() {
        let pdf = std::path::PathBuf::from(std::env::var("TEST_PDF").unwrap());
        let output = std::path::PathBuf::from(std::env::var("OUT_XLSX").unwrap());
        let range = std::env::var("TEST_PAGES").unwrap_or("107-151".into());
        let (first, last) = range.split_once('-').unwrap();
        let pages: Vec<u32> = (first.parse().unwrap()..=last.parse().unwrap()).collect();

        // Every row of every schedule must agree with its own arithmetic.
        let document = Document::load(&pdf).unwrap();
        let (mut total, mut wrong) = (0, Vec::new());
        for &page in &pages {
            for row in table::read_page(&document, page).unwrap().rows {
                total += 1;
                if !consistent(&row.values) {
                    wrong.push((page, row.member, row.mark, row.values));
                }
            }
        }
        println!("rows {total}, inconsistent {}", wrong.len());
        for row in wrong.iter().take(10) {
            println!("  {row:?}");
        }

        let codes = std::env::var("TEST_CODES").unwrap_or("D2.53-D1,D3.1-D,D3.1-D1,DCX.1,D9.99-D".into());
        let codes: Vec<String> = codes.split(',').map(String::from).collect();
        let start = std::time::Instant::now();
        let found = collect(&pdf, &pages, &codes, [true; COLUMNS.len()], |_| {}).unwrap();
        println!("rows file name {}", found.file_name());
        let summary = found.save(&output).unwrap();
        println!(
            "rows {} suspect {} from pictures {} reprinted {:?} missing {:?} in {:?}",
            summary.rows,
            summary.suspect,
            summary.from_pictures,
            summary.reprinted,
            summary.missing,
            start.elapsed()
        );
    }
}
