use crate::core::thongKeTuong::lintels::LintelRow;
use calamine::{Data, Range, Reader, open_workbook_auto};
use std::collections::BTreeSet;
use std::path::Path;
use umya_spreadsheet::{
    Border, Coordinate, HorizontalAlignmentValues, NumberingFormat, Pane, PaneStateValues,
    PaneValues, SheetView, Spreadsheet, Style, VerticalAlignmentValues, Worksheet,
};

/// Lintel and pilaster rows read back from an existing masonry Excel workbook.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct SavedLintelSheets {
    pub lintels: Vec<LintelRow>,
    pub pilasters: Vec<LintelRow>,
}

/// The sheets the lintel and pilaster tables live in.
const SHEET: &str = "Lanh tô";
const PILASTER_SHEET: &str = "Bổ trụ";

/// Styling constants matched to the `data` (doors) sheet in `doors.rs`.
const FONT_NAME: &str = "Calibri";
const FONT_SIZE: f64 = 11.0;
const HEADER_BG: &str = "FF4F81BD";
const HEADER_FG: &str = "FFFFFFFF";
const BORDER_COLOR: &str = "FF999999";
const HEADER_HEIGHT_PT: f64 = 36.0; // 48px at 96 DPI, matching doors.rs
const MIN_FLOOR_COL_WIDTH: f64 = 12.0;
const MAX_FLOOR_COL_WIDTH: f64 = 20.0;
const MIN_KH_COL_WIDTH: f64 = 16.0;
const MAX_KH_COL_WIDTH: f64 = 28.0;
const MIN_KT_COL_WIDTH: f64 = 18.0;
const MAX_KT_COL_WIDTH: f64 = 36.0;
const SL_COL_WIDTH: f64 = 10.0;
const ST_COL_WIDTH: f64 = 10.0;
const KL_COL_WIDTH: f64 = 16.0;
const FLOOR_HEIGHT_COL_WIDTH: f64 = 15.0;
const BEAM_SLAB_COL_WIDTH: f64 = 16.0;
const PILASTER_HEIGHT_COL_WIDTH: f64 = 16.0;
const TOTAL_KL_COL_WIDTH: f64 = 16.0;

fn set_thin_border(border: &mut Border) {
    border.set_border_style(Border::BORDER_THIN);
    border.get_color_mut().set_argb(BORDER_COLOR);
}

fn apply_base_cell_style(style: &mut Style) {
    style
        .get_font_mut()
        .set_name(FONT_NAME)
        .set_size(FONT_SIZE);
    style
        .get_alignment_mut()
        .set_vertical(VerticalAlignmentValues::Center);
    let borders = style.get_borders_mut();
    set_thin_border(borders.get_left_mut());
    set_thin_border(borders.get_right_mut());
    set_thin_border(borders.get_top_mut());
    set_thin_border(borders.get_bottom_mut());
}

fn apply_header_style(style: &mut Style) {
    apply_base_cell_style(style);
    style.set_background_color(HEADER_BG);
    let font = style.get_font_mut();
    font.set_bold(true);
    font.get_color_mut().set_argb(HEADER_FG);
    let align = style.get_alignment_mut();
    align.set_horizontal(HorizontalAlignmentValues::Center);
    align.set_wrap_text(true);
}

fn apply_code_style(style: &mut Style) {
    apply_base_cell_style(style);
    style
        .get_alignment_mut()
        .set_horizontal(HorizontalAlignmentValues::Center);
}

fn apply_count_style(style: &mut Style) {
    apply_base_cell_style(style);
    style
        .get_alignment_mut()
        .set_horizontal(HorizontalAlignmentValues::Center);
    style
        .get_number_format_mut()
        .set_format_code(NumberingFormat::FORMAT_NUMBER);
}

fn apply_length_style(style: &mut Style) {
    apply_base_cell_style(style);
    style
        .get_alignment_mut()
        .set_horizontal(HorizontalAlignmentValues::Right);
    style
        .get_number_format_mut()
        .set_format_code(NumberingFormat::FORMAT_NUMBER_00);
}

fn freeze_header_row(sheet: &mut Worksheet) {
    let mut top_left = Coordinate::default();
    top_left.set_col_num(1);
    top_left.set_row_num(2);
    let mut pane = Pane::default();
    pane.set_vertical_split(1.0);
    pane.set_top_left_cell(top_left);
    pane.set_active_pane(PaneValues::BottomLeft);
    pane.set_state(PaneStateValues::Frozen);

    let views = sheet.get_sheet_views_mut().get_sheet_view_list_mut();
    if let Some(view) = views.first_mut() {
        view.set_pane(pane);
    } else {
        let mut view = SheetView::default();
        view.set_pane(pane);
        views.push(view);
    }
}

fn write_named_sheet(
    book: &mut Spreadsheet,
    sheet_name: &str,
    rows: &[LintelRow],
    is_pilaster: bool,
) -> Result<(), String> {
    let _ = book.remove_sheet_by_name(sheet_name);
    let sheet = book
        .new_sheet(sheet_name)
        .map_err(|e| format!("không tạo được sheet {sheet_name}: {e}"))?;

    let longest_floor = rows
        .iter()
        .map(|r| r.floor.chars().count())
        .max()
        .unwrap_or(0);
    let longest_kh = rows.iter().map(|r| r.kh.chars().count()).max().unwrap_or(0);
    let longest_kt = rows.iter().map(|r| r.kt.chars().count()).max().unwrap_or(0);

    let floor_width = ((longest_floor + 6) as f64).clamp(MIN_FLOOR_COL_WIDTH, MAX_FLOOR_COL_WIDTH);
    let kh_width = ((longest_kh + 6) as f64).clamp(MIN_KH_COL_WIDTH, MAX_KH_COL_WIDTH);
    let kt_width = ((longest_kt + 6) as f64).clamp(MIN_KT_COL_WIDTH, MAX_KT_COL_WIDTH);

    sheet.get_column_dimension_mut("A").set_width(floor_width);
    sheet.get_column_dimension_mut("B").set_width(kh_width);
    sheet.get_column_dimension_mut("C").set_width(kt_width);
    if is_pilaster {
        sheet
            .get_column_dimension_mut("D")
            .set_width(FLOOR_HEIGHT_COL_WIDTH);
        sheet
            .get_column_dimension_mut("E")
            .set_width(BEAM_SLAB_COL_WIDTH);
        sheet
            .get_column_dimension_mut("F")
            .set_width(PILASTER_HEIGHT_COL_WIDTH);
        sheet.get_column_dimension_mut("G").set_width(SL_COL_WIDTH);
        sheet.get_column_dimension_mut("H").set_width(KL_COL_WIDTH);
        sheet.get_column_dimension_mut("I").set_width(ST_COL_WIDTH);
        sheet
            .get_column_dimension_mut("J")
            .set_width(TOTAL_KL_COL_WIDTH);
    } else {
        sheet.get_column_dimension_mut("D").set_width(KL_COL_WIDTH);
    }
    sheet.get_row_dimension_mut(&1).set_height(HEADER_HEIGHT_PT);

    for (coord, label) in [("A1", "TẦNG"), ("B1", "KH"), ("C1", "KT")] {
        sheet.get_cell_mut(coord).set_value(label);
        apply_header_style(sheet.get_style_mut(coord));
    }
    if is_pilaster {
        for (coord, label) in [
            ("D1", "CAO TẦNG\n(m)"),
            ("E1", "GIAO DẦM/SÀN\n(m)"),
            ("F1", "CHIỀU CAO\nBT (m)"),
            ("G1", "SL"),
            ("H1", "KL 1T\n(m)"),
            ("I1", "ST"),
            ("J1", "TỔNG KL\n(m)"),
        ] {
            sheet.get_cell_mut(coord).set_value(label);
            apply_header_style(sheet.get_style_mut(coord));
        }
    } else {
        sheet.get_cell_mut("D1").set_value("KL 1T\n(m)");
        apply_header_style(sheet.get_style_mut("D1"));
    }

    for (index, item) in rows.iter().enumerate() {
        let row = index as u32 + 2;
        sheet.get_cell_mut((1, row)).set_value(item.floor.as_str());
        apply_code_style(sheet.get_style_mut((1, row)));
        sheet.get_cell_mut((2, row)).set_value(item.kh.as_str());
        apply_code_style(sheet.get_style_mut((2, row)));
        sheet.get_cell_mut((3, row)).set_value(item.kt.as_str());
        apply_code_style(sheet.get_style_mut((3, row)));
        if is_pilaster {
            let floor_h = item
                .floor_height_m
                .filter(|v| v.is_finite() && *v > 0.0)
                .map(|v| (v * 100.0).round() / 100.0);
            let beam_slab = item
                .beam_slab_m
                .filter(|v| v.is_finite() && *v >= 0.0)
                .map(|v| (v * 100.0).round() / 100.0);
            let net_h = floor_h.map(|h| ((h - beam_slab.unwrap_or(0.0)).max(0.0) * 100.0).round() / 100.0);
            let st = item.floor_count.max(1);

            // Col D: CAO TẦNG (blank styled cell if unscanned)
            if let Some(h) = floor_h {
                sheet.get_cell_mut((4, row)).set_value_number(h);
            } else {
                sheet.get_cell_mut((4, row));
            }
            apply_length_style(sheet.get_style_mut((4, row)));

            // Col E: GIAO DẦM/SÀN (blank for user input unless preserved from loaded workbook)
            if let Some(b) = beam_slab {
                sheet.get_cell_mut((5, row)).set_value_number(b);
            } else {
                sheet.get_cell_mut((5, row));
            }
            apply_length_style(sheet.get_style_mut((5, row)));

            // Col F: CHIỀU CAO BT = CAO TẦNG - GIAO DẦM/SÀN
            let bt_h_cell = sheet.get_cell_mut((6, row));
            bt_h_cell.set_formula(format!("IF(D{row}=\"\",\"\",D{row}-E{row})"));
            if let Some(nh) = net_h {
                bt_h_cell.set_formula_result_default(format!("{nh:.2}"));
            }
            apply_length_style(sheet.get_style_mut((6, row)));

            // Col G: SL (in-wall pilaster count)
            sheet
                .get_cell_mut((7, row))
                .set_value_number(item.count as f64);
            apply_count_style(sheet.get_style_mut((7, row)));

            // Col H: KL 1T = CHIỀU CAO BT * SL
            let kl_1t_cell = sheet.get_cell_mut((8, row));
            kl_1t_cell.set_formula(format!("IF(F{row}=\"\",\"\",F{row}*G{row})"));
            if let Some(nh) = net_h {
                let kl = (nh * item.count as f64 * 100.0).round() / 100.0;
                kl_1t_cell.set_formula_result_default(format!("{kl:.2}"));
            }
            apply_length_style(sheet.get_style_mut((8, row)));

            // Col I: ST (floor count)
            sheet.get_cell_mut((9, row)).set_value_number(st as f64);
            apply_count_style(sheet.get_style_mut((9, row)));

            // Col J: TỔNG KL = KL 1T * ST
            let total_cell = sheet.get_cell_mut((10, row));
            total_cell.set_formula(format!("IF(H{row}=\"\",\"\",H{row}*I{row})"));
            if let Some(nh) = net_h {
                let total = (nh * item.count as f64 * st as f64 * 100.0).round() / 100.0;
                total_cell.set_formula_result_default(format!("{total:.2}"));
            }
            apply_length_style(sheet.get_style_mut((10, row)));
        } else {
            sheet
                .get_cell_mut((4, row))
                .set_value_number((item.length_m * 100.0).round() / 100.0);
            apply_length_style(sheet.get_style_mut((4, row)));
        }
    }

    if is_pilaster && !rows.is_empty() {
        sheet.set_auto_filter(format!("A1:J{}", rows.len() + 1));
    }

    freeze_header_row(sheet);
    Ok(())
}

/// Writes `lintels` into the "Lanh tô" sheet and/or `pilasters` into the "Bổ trụ" sheet of
/// `workbook`, replacing each sheet that has rows while leaving other sheets untouched.
pub fn write_lintel_and_pilaster_sheets(
    workbook: &Path,
    lintels: &[LintelRow],
    pilasters: &[LintelRow],
) -> Result<(), String> {
    if workbook.extension().is_none() {
        return Err(format!(
            "đường dẫn workbook không có phần mở rộng: {}",
            workbook.display()
        ));
    }
    if lintels.is_empty() && pilasters.is_empty() {
        return Err("không có dòng lanh tô hay bổ trụ nào để xuất".into());
    }
    let mut book = if workbook.exists() {
        umya_spreadsheet::reader::xlsx::read(workbook)
            .map_err(|e| format!("không đọc được workbook {}: {e}", workbook.display()))?
    } else {
        umya_spreadsheet::new_file_empty_worksheet()
    };

    if !lintels.is_empty() {
        write_named_sheet(&mut book, SHEET, lintels, false)?;
    }
    if !pilasters.is_empty() {
        write_named_sheet(&mut book, PILASTER_SHEET, pilasters, true)?;
    }

    umya_spreadsheet::writer::xlsx::write(&book, workbook).map_err(|e| {
        let msg = e.to_string();
        if msg.contains("os error 5")
            || msg.contains("os error 32")
            || msg.to_ascii_lowercase().contains("access is denied")
        {
            format!(
                "Không ghi được file {} vì file đang được mở trong Excel. Hãy đóng file Excel rồi xuất lại.",
                workbook.display()
            )
        } else {
            format!("không ghi được workbook {}: {msg}", workbook.display())
        }
    })
}

/// Writes `rows` (`TẦNG | KH | KT | KL 1T (m)`) into the "Lanh tô" sheet of `workbook`,
/// replacing it when it already exists. Other sheets of the workbook are left untouched.
pub fn write_lintel_sheet(workbook: &Path, rows: &[LintelRow]) -> Result<(), String> {
    write_lintel_and_pilaster_sheets(workbook, rows, &[])
}

fn cell_text(cell: Option<&Data>) -> String {
    match cell {
        Some(Data::String(s)) => s.trim().to_string(),
        Some(Data::Empty) | None => String::new(),
        Some(other) => other.to_string().trim().to_string(),
    }
}

fn cell_number(cell: Option<&Data>) -> Option<f64> {
    match cell {
        Some(Data::Float(f)) if f.is_finite() => Some(*f),
        Some(Data::Int(i)) => Some(*i as f64),
        Some(Data::String(s)) => {
            let cleaned = s.trim().replace(',', ".");
            if cleaned.is_empty() {
                None
            } else {
                cleaned.parse::<f64>().ok().filter(|v| v.is_finite())
            }
        }
        _ => None,
    }
}

fn fold_header(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_space = true;
    for ch in raw.chars() {
        let mapped = match ch {
            'á' | 'à' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ắ' | 'ằ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ấ' | 'ầ'
            | 'ẩ' | 'ẫ' | 'ậ' | 'Á' | 'À' | 'Ả' | 'Ã' | 'Ạ' | 'Ă' | 'Ắ' | 'Ằ' | 'Ẳ' | 'Ẵ' | 'Ặ'
            | 'Â' | 'Ấ' | 'Ầ' | 'Ẩ' | 'Ẫ' | 'Ậ' => 'A',
            'é' | 'è' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ế' | 'ề' | 'ể' | 'ễ' | 'ệ' | 'É' | 'È' | 'Ẻ'
            | 'Ẽ' | 'Ẹ' | 'Ê' | 'Ế' | 'Ề' | 'Ể' | 'Ễ' | 'Ệ' => 'E',
            'í' | 'ì' | 'ỉ' | 'ĩ' | 'ị' | 'Í' | 'Ì' | 'Ỉ' | 'Ĩ' | 'Ị' => 'I',
            'ó' | 'ò' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ố' | 'ồ' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ớ' | 'ờ'
            | 'ở' | 'ỡ' | 'ợ' | 'Ó' | 'Ò' | 'Ỏ' | 'Õ' | 'Ọ' | 'Ô' | 'Ố' | 'Ồ' | 'Ổ' | 'Ỗ' | 'Ộ'
            | 'Ơ' | 'Ớ' | 'Ờ' | 'Ở' | 'Ỡ' | 'Ợ' => 'O',
            'ú' | 'ù' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ứ' | 'ừ' | 'ử' | 'ữ' | 'ự' | 'Ú' | 'Ù' | 'Ủ'
            | 'Ũ' | 'Ụ' | 'Ư' | 'Ứ' | 'Ừ' | 'Ử' | 'Ữ' | 'Ự' => 'U',
            'ý' | 'ỳ' | 'ỷ' | 'ỹ' | 'ỵ' | 'Ý' | 'Ỳ' | 'Ỷ' | 'Ỹ' | 'Ỵ' => 'Y',
            'đ' | 'Đ' => 'D',
            c if c.is_whitespace() => ' ',
            c => c.to_ascii_uppercase(),
        };
        if mapped == ' ' {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(mapped);
            prev_space = false;
        }
    }
    out.trim().to_string()
}

fn find_sheet_name(names: &[String], target: &str) -> Option<String> {
    if let Some(exact) = names.iter().find(|n| n.as_str() == target) {
        return Some(exact.clone());
    }
    let want = fold_header(target);
    names.iter().find(|n| fold_header(n) == want).cloned()
}

fn infer_floor_count(floor: &str) -> u32 {
    let folded = fold_header(floor);
    let rest = folded
        .strip_prefix("TANG ")
        .or_else(|| folded.strip_prefix("HAM "))
        .or_else(|| folded.strip_prefix('T'))
        .or_else(|| folded.strip_prefix('H'))
        .or_else(|| folded.strip_prefix('B'))
        .unwrap_or(&folded)
        .trim();
    if rest.is_empty() {
        return 1;
    }
    let mut nums = BTreeSet::new();
    for part in rest.split([',', '&', '+']) {
        let p = part.trim();
        if let Some((a, b)) = p.split_once(['-', '–', '—', '~']) {
            if let (Ok(start), Ok(end)) = (a.trim().parse::<u32>(), b.trim().parse::<u32>()) {
                if start > 0 && end >= start && end - start <= 60 {
                    for n in start..=end {
                        nums.insert(n);
                    }
                }
            }
        } else if let Ok(n) = p.parse::<u32>() {
            if n > 0 {
                nums.insert(n);
            }
        }
    }
    (nums.len() as u32).max(1)
}

fn is_summary_marker(text: &str) -> bool {
    let folded = fold_header(text);
    folded == "TONG" || folded == "TONG CONG" || folded.starts_with("TONG ")
}

fn parse_lintel_sheet(range: &Range<Data>) -> Vec<LintelRow> {
    if range.height() < 2 {
        return Vec::new();
    }
    let mut floor_col = None;
    let mut kh_col = None;
    let mut kt_col = None;
    let mut kl_col = None;

    for col in 0..range.width() {
        let h = fold_header(&cell_text(range.get((0, col))));
        if h == "TANG" || h.starts_with("TANG ") {
            floor_col.get_or_insert(col);
        } else if h == "KH" {
            kh_col.get_or_insert(col);
        } else if h == "KT" {
            kt_col.get_or_insert(col);
        } else if h.starts_with("KL 1T") || h == "KL" || h.starts_with("KL (") {
            kl_col.get_or_insert(col);
        }
    }

    let (Some(kt_col), Some(kl_col)) = (kt_col, kl_col) else {
        return Vec::new();
    };

    let mut rows = Vec::new();
    for r in 1..range.height() {
        let floor = floor_col
            .map(|c| cell_text(range.get((r, c))))
            .unwrap_or_default();
        let kh = kh_col
            .map(|c| cell_text(range.get((r, c))))
            .unwrap_or_default();
        let kt = cell_text(range.get((r, kt_col)));
        if kt.is_empty() || is_summary_marker(&kt) || is_summary_marker(&floor) {
            continue;
        }
        let length_m = cell_number(range.get((r, kl_col))).unwrap_or(0.0);
        let floor_count = infer_floor_count(&floor);
        rows.push(LintelRow {
            floor,
            kh,
            kt,
            length_m: (length_m * 100.0).round() / 100.0,
            count: 0,
            floor_count,
            floor_height_m: None,
            beam_slab_m: None,
        });
    }
    rows
}

fn parse_pilaster_sheet(range: &Range<Data>) -> Vec<LintelRow> {
    if range.height() < 2 {
        return Vec::new();
    }
    let mut floor_col = None;
    let mut kh_col = None;
    let mut kt_col = None;
    let mut floor_h_col = None;
    let mut beam_slab_col = None;
    let mut sl_col = None;
    let mut kl_col = None;
    let mut st_col = None;

    for col in 0..range.width() {
        let h = fold_header(&cell_text(range.get((0, col))));
        if h == "TANG" || h.starts_with("TANG ") {
            floor_col.get_or_insert(col);
        } else if h == "KH" {
            kh_col.get_or_insert(col);
        } else if h == "KT" {
            kt_col.get_or_insert(col);
        } else if h.contains("CAO TANG") {
            floor_h_col.get_or_insert(col);
        } else if h.contains("GIAO DAM") {
            beam_slab_col.get_or_insert(col);
        } else if h == "SL" {
            sl_col.get_or_insert(col);
        } else if h.starts_with("KL 1T") || h == "KL" || h.starts_with("KL (") {
            kl_col.get_or_insert(col);
        } else if h == "ST" {
            st_col.get_or_insert(col);
        }
    }

    let Some(kt_col) = kt_col else {
        return Vec::new();
    };
    if sl_col.is_none() && kl_col.is_none() {
        return Vec::new();
    }

    let mut rows = Vec::new();
    for r in 1..range.height() {
        let floor = floor_col
            .map(|c| cell_text(range.get((r, c))))
            .unwrap_or_default();
        let kh = kh_col
            .map(|c| cell_text(range.get((r, c))))
            .unwrap_or_default();
        let kt = cell_text(range.get((r, kt_col)));
        if kt.is_empty() || is_summary_marker(&kt) || is_summary_marker(&floor) {
            continue;
        }
        let floor_height_m = floor_h_col
            .and_then(|c| cell_number(range.get((r, c))))
            .filter(|v| *v > 0.0)
            .map(|v| (v * 100.0).round() / 100.0);
        let beam_slab_m = beam_slab_col
            .and_then(|c| cell_number(range.get((r, c))))
            .filter(|v| *v >= 0.0)
            .map(|v| (v * 100.0).round() / 100.0);
        let count = sl_col
            .and_then(|c| cell_number(range.get((r, c))))
            .map(|v| v.max(0.0).round() as u64)
            .unwrap_or(0);
        let length_m = kl_col
            .and_then(|c| cell_number(range.get((r, c))))
            .map(|v| (v * 100.0).round() / 100.0)
            .unwrap_or(0.0);
        let floor_count = st_col
            .and_then(|c| cell_number(range.get((r, c))))
            .map(|v| (v.round() as u32).max(1))
            .unwrap_or_else(|| infer_floor_count(&floor));
        rows.push(LintelRow {
            floor,
            kh,
            kt,
            length_m,
            count,
            floor_count,
            floor_height_m,
            beam_slab_m,
        });
    }
    rows
}

/// Reads back the "Lanh tô" and/or "Bổ trụ" sheets from an existing masonry Excel workbook.
/// Missing sheets return empty vectors without error.
pub fn read_lintel_and_pilaster_sheets(workbook: &Path) -> Result<SavedLintelSheets, String> {
    let mut book =
        open_workbook_auto(workbook).map_err(|e| format!("không mở được file Excel: {e}"))?;
    let names = book.sheet_names();

    let lintels = if let Some(name) = find_sheet_name(&names, SHEET) {
        let range = book
            .worksheet_range(&name)
            .map_err(|e| format!("không đọc được sheet {name}: {e}"))?;
        parse_lintel_sheet(&range)
    } else {
        Vec::new()
    };

    let pilasters = if let Some(name) = find_sheet_name(&names, PILASTER_SHEET) {
        let range = book
            .worksheet_range(&name)
            .map_err(|e| format!("không đọc được sheet {name}: {e}"))?;
        parse_pilaster_sheet(&range)
    } else {
        Vec::new()
    };

    Ok(SavedLintelSheets { lintels, pilasters })
}

#[cfg(test)]
mod tests {
    use super::*;
    use calamine::{Data, Reader, Xlsx, open_workbook};
    use rust_xlsxwriter::Workbook;
    use umya_spreadsheet::PatternValues;

    fn temp_path(tag: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "qsheet_lintel_sheet_{tag}_{}.xlsx",
            std::process::id()
        ))
    }

    fn text(range: &calamine::Range<Data>, row: u32, col: u32) -> String {
        match range.get((row as usize, col as usize)) {
            Some(Data::String(s)) => s.clone(),
            Some(other) => other.to_string(),
            None => String::new(),
        }
    }

    fn number(range: &calamine::Range<Data>, row: u32, col: u32) -> f64 {
        match range.get((row as usize, col as usize)) {
            Some(Data::Float(v)) => *v,
            Some(Data::Int(v)) => *v as f64,
            Some(other) => panic!("expected a number, got {other:?}"),
            None => panic!("expected a number, got nothing"),
        }
    }

    fn row(floor: &str, kh: &str, kt: &str, length_m: f64) -> LintelRow {
        LintelRow {
            floor: floor.to_string(),
            kh: kh.to_string(),
            kt: kt.to_string(),
            length_m,
            count: 1,
            floor_count: 1,
            floor_height_m: None,
            beam_slab_m: None,
        }
    }

    fn pilaster_row(
        floor: &str,
        kh: &str,
        kt: &str,
        count: u64,
        floor_count: u32,
        length_m: f64,
        floor_height_m: Option<f64>,
    ) -> LintelRow {
        LintelRow {
            floor: floor.to_string(),
            kh: kh.to_string(),
            kt: kt.to_string(),
            length_m,
            count,
            floor_count,
            floor_height_m,
            beam_slab_m: None,
        }
    }

    #[test]
    fn writes_sheet_and_keeps_other_sheets() {
        let path = temp_path("keep");
        let _ = std::fs::remove_file(&path);
        let mut book = Workbook::new();
        let data = book.add_worksheet();
        data.set_name("data").unwrap();
        data.write_string(0, 0, "Mã").unwrap();
        data.write_number(0, 1, 12.5).unwrap();
        let other = book.add_worksheet();
        other.set_name("Khac").unwrap();
        other.write_string(0, 0, "ghi chú").unwrap();
        book.save(&path).unwrap();

        let rows = vec![
            row("T2", "TNN200", "LT1", 1.234),
            row("T2", "TNT100", "LT2", 2.5),
        ];
        write_lintel_sheet(&path, &rows).expect("write ok");

        let mut read = open_workbook::<Xlsx<_>, _>(&path).expect("open ok");
        assert_eq!(read.sheet_names(), ["data", "Khac", "Lanh tô"]);
        let data_range = read.worksheet_range("data").unwrap();
        assert_eq!(text(&data_range, 0, 0), "Mã");
        assert_eq!(number(&data_range, 0, 1), 12.5);
        let other_range = read.worksheet_range("Khac").unwrap();
        assert_eq!(text(&other_range, 0, 0), "ghi chú");
        let lintel = read.worksheet_range("Lanh tô").unwrap();
        assert_eq!(text(&lintel, 0, 0), "TẦNG");
        assert_eq!(text(&lintel, 0, 1), "KH");
        assert_eq!(text(&lintel, 0, 2), "KT");
        assert_eq!(text(&lintel, 0, 3), "KL 1T\n(m)");
        assert_eq!(text(&lintel, 1, 0), "T2");
        assert_eq!(text(&lintel, 1, 1), "TNN200");
        assert_eq!(text(&lintel, 1, 2), "LT1");
        assert_eq!(number(&lintel, 1, 3), 1.23);
        assert_eq!(text(&lintel, 2, 0), "T2");
        assert_eq!(text(&lintel, 2, 1), "TNT100");
        assert_eq!(text(&lintel, 2, 2), "LT2");
        assert_eq!(number(&lintel, 2, 3), 2.5);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn rerun_replaces_the_sheet() {
        let path = temp_path("replace");
        let _ = std::fs::remove_file(&path);
        let first = vec![row("T2", "TNN200", "LT1", 1.0)];
        write_lintel_sheet(&path, &first).expect("first write ok");
        let second = vec![
            row("T3", "TNT200", "LT9", 3.456),
            row("T3", "TNN200", "LT10", 4.0),
        ];
        write_lintel_sheet(&path, &second).expect("second write ok");

        let mut read = open_workbook::<Xlsx<_>, _>(&path).expect("open ok");
        let names = read.sheet_names();
        assert_eq!(names.iter().filter(|n| *n == "Lanh tô").count(), 1);
        assert_eq!(names, ["Lanh tô"]);
        let lintel = read.worksheet_range("Lanh tô").unwrap();
        assert_eq!(text(&lintel, 0, 0), "TẦNG");
        assert_eq!(text(&lintel, 0, 1), "KH");
        assert_eq!(text(&lintel, 0, 2), "KT");
        assert_eq!(text(&lintel, 0, 3), "KL 1T\n(m)");
        assert_eq!(text(&lintel, 1, 0), "T3");
        assert_eq!(text(&lintel, 1, 1), "TNT200");
        assert_eq!(text(&lintel, 1, 2), "LT9");
        assert_eq!(number(&lintel, 1, 3), 3.46);
        assert_eq!(text(&lintel, 2, 0), "T3");
        assert_eq!(text(&lintel, 2, 1), "TNN200");
        assert_eq!(text(&lintel, 2, 2), "LT10");
        assert_eq!(number(&lintel, 2, 3), 4.0);
        assert_eq!(lintel.height(), 3);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn creates_a_new_workbook_when_missing() {
        let path = temp_path("new");
        let _ = std::fs::remove_file(&path);
        let rows = vec![row("T2", "TNN200", "LT1", 0.5)];
        write_lintel_sheet(&path, &rows).expect("write ok");

        let mut read = open_workbook::<Xlsx<_>, _>(&path).expect("open ok");
        assert_eq!(read.sheet_names(), ["Lanh tô"]);
        let lintel = read.worksheet_range("Lanh tô").unwrap();
        assert_eq!(text(&lintel, 0, 0), "TẦNG");
        assert_eq!(text(&lintel, 0, 1), "KH");
        assert_eq!(text(&lintel, 0, 2), "KT");
        assert_eq!(text(&lintel, 0, 3), "KL 1T\n(m)");
        assert_eq!(text(&lintel, 1, 0), "T2");
        assert_eq!(text(&lintel, 1, 1), "TNN200");
        assert_eq!(text(&lintel, 1, 2), "LT1");
        assert_eq!(number(&lintel, 1, 3), 0.5);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn matches_doors_sheet_formatting_and_preserves_data_sheet() {
        use crate::core::thongKeTuong::doors::{self, Door, Kind};

        let path = temp_path("styled");
        let _ = std::fs::remove_file(&path);

        let doors_in = vec![
            Door { code: "D1".into(), width: 1000, height: 2200, kind: Kind::Door },
            Door { code: "S1".into(), width: 1600, height: 1500, kind: Kind::Window },
        ];
        doors::write(&doors_in, &path).expect("write doors ok");

        let rows = vec![
            row("T2", "TNT200", "LT180x180", 48.70),
            row("T2", "TNN200", "LT180x180", 112.19),
        ];
        write_lintel_sheet(&path, &rows).expect("write lintel ok");

        // The existing "data" sheet still round-trips through doors::read_excel.
        let doors_out = doors::read_excel(&path).expect("read doors ok").expect("has data sheet");
        assert_eq!(doors_out, doors_in);

        // Verify the "Lanh tô" sheet formatting written to disk.
        let book = umya_spreadsheet::reader::xlsx::read(&path).expect("umya read ok");
        let sheet = book.get_sheet_by_name(SHEET).expect("has Lanh tô sheet");

        assert!(*sheet.get_column_dimension("A").unwrap().get_width() >= MIN_FLOOR_COL_WIDTH);
        assert!(*sheet.get_column_dimension("B").unwrap().get_width() >= MIN_KH_COL_WIDTH);
        assert!(*sheet.get_column_dimension("C").unwrap().get_width() >= MIN_KT_COL_WIDTH);
        assert_eq!(*sheet.get_column_dimension("D").unwrap().get_width(), KL_COL_WIDTH);
        assert_eq!(*sheet.get_row_dimension(&1).unwrap().get_height(), HEADER_HEIGHT_PT);

        for coord in ["A1", "B1", "C1", "D1"] {
            let style = sheet.get_style(coord);
            let pattern = style
                .get_fill()
                .and_then(|f| f.get_pattern_fill())
                .expect("header has pattern fill");
            assert_eq!(*pattern.get_pattern_type(), PatternValues::Solid);
            assert_eq!(pattern.get_foreground_color().unwrap().get_argb(), HEADER_BG);
            assert_eq!(style.get_background_color().unwrap().get_argb(), HEADER_BG);
            let font = style.get_font().unwrap();
            assert!(*font.get_bold());
            assert_eq!(font.get_color().get_argb(), HEADER_FG);
            let align = style.get_alignment().unwrap();
            assert_eq!(*align.get_horizontal(), HorizontalAlignmentValues::Center);
            assert_eq!(*align.get_vertical(), VerticalAlignmentValues::Center);
            assert!(*align.get_wrap_text());
            let borders = style.get_borders().unwrap();
            assert_eq!(borders.get_top().get_border_style(), Border::BORDER_THIN);
            assert_eq!(borders.get_bottom().get_border_style(), Border::BORDER_THIN);
            assert_eq!(borders.get_left().get_border_style(), Border::BORDER_THIN);
            assert_eq!(borders.get_right().get_border_style(), Border::BORDER_THIN);
            assert_eq!(borders.get_top().get_color().get_argb(), BORDER_COLOR);
        }

        for coord in ["A2", "B2", "C2"] {
            let code_style = sheet.get_style(coord);
            assert_eq!(
                *code_style.get_alignment().unwrap().get_horizontal(),
                HorizontalAlignmentValues::Center
            );
            assert_eq!(
                *code_style.get_alignment().unwrap().get_vertical(),
                VerticalAlignmentValues::Center
            );
            assert_eq!(
                code_style.get_borders().unwrap().get_bottom().get_border_style(),
                Border::BORDER_THIN
            );
        }

        let num_style = sheet.get_style("D2");
        assert_eq!(
            *num_style.get_alignment().unwrap().get_horizontal(),
            HorizontalAlignmentValues::Right
        );
        assert_eq!(
            *num_style.get_alignment().unwrap().get_vertical(),
            VerticalAlignmentValues::Center
        );
        assert_eq!(
            num_style.get_number_format().unwrap().get_format_code(),
            NumberingFormat::FORMAT_NUMBER_00
        );
        assert!(!*num_style.get_font().unwrap().get_bold());

        let pane = sheet
            .get_sheets_views()
            .get_sheet_view_list()
            .first()
            .and_then(|v| v.get_pane())
            .expect("header row is frozen");
        assert_eq!(*pane.get_vertical_split(), 1.0);
        assert!(matches!(pane.get_state(), PaneStateValues::Frozen));

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn writes_both_lintel_and_pilaster_sheets_with_matching_format() {
        let path = temp_path("both");
        let _ = std::fs::remove_file(&path);

        let lintels = vec![row("T2", "TNN200", "LT200x180", 12.5)];
        let pilasters = vec![
            pilaster_row("T3-4", "TNN200", "BT200x200", 14, 2, 56.0, Some(3.1)),
            pilaster_row("T2", "TNT100", "BT100x200", 8, 1, 32.0, None),
        ];
        write_lintel_and_pilaster_sheets(&path, &lintels, &pilasters).expect("write both ok");

        let mut read = open_workbook::<Xlsx<_>, _>(&path).expect("open ok");
        assert_eq!(read.sheet_names(), ["Lanh tô", "Bổ trụ"]);

        let lintel = read.worksheet_range("Lanh tô").unwrap();
        assert_eq!(lintel.width(), 4);

        let pilaster = read.worksheet_range("Bổ trụ").unwrap();
        assert_eq!(pilaster.width(), 10);
        assert_eq!(text(&pilaster, 0, 0), "TẦNG");
        assert_eq!(text(&pilaster, 0, 1), "KH");
        assert_eq!(text(&pilaster, 0, 2), "KT");
        assert_eq!(text(&pilaster, 0, 3), "CAO TẦNG\n(m)");
        assert_eq!(text(&pilaster, 0, 4), "GIAO DẦM/SÀN\n(m)");
        assert_eq!(text(&pilaster, 0, 5), "CHIỀU CAO\nBT (m)");
        assert_eq!(text(&pilaster, 0, 6), "SL");
        assert_eq!(text(&pilaster, 0, 7), "KL 1T\n(m)");
        assert_eq!(text(&pilaster, 0, 8), "ST");
        assert_eq!(text(&pilaster, 0, 9), "TỔNG KL\n(m)");

        // Row 1 (T3-4, ST=2, SL=14, CAO TANG=3.10): cached formula results match 3.10 / 43.40 / 86.80
        assert_eq!(text(&pilaster, 1, 0), "T3-4");
        assert_eq!(text(&pilaster, 1, 1), "TNN200");
        assert_eq!(text(&pilaster, 1, 2), "BT200x200");
        assert_eq!(number(&pilaster, 1, 3), 3.1);
        assert_eq!(text(&pilaster, 1, 4), "");
        assert_eq!(number(&pilaster, 1, 6), 14.0);
        assert_eq!(number(&pilaster, 1, 8), 2.0);
        // Row 2 (T2, unscanned floor height): D3 & E3 are blank, G3=8, I3=1
        assert_eq!(text(&pilaster, 2, 0), "T2");
        assert_eq!(text(&pilaster, 2, 1), "TNT100");
        assert_eq!(text(&pilaster, 2, 2), "BT100x200");
        assert_eq!(text(&pilaster, 2, 3), "");
        assert_eq!(text(&pilaster, 2, 4), "");
        assert_eq!(number(&pilaster, 2, 6), 8.0);
        assert_eq!(number(&pilaster, 2, 8), 1.0);

        let book = umya_spreadsheet::reader::xlsx::read(&path).expect("umya read ok");
        let sheet = book.get_sheet_by_name(PILASTER_SHEET).expect("has Bổ trụ sheet");
        assert_eq!(*sheet.get_row_dimension(&1).unwrap().get_height(), HEADER_HEIGHT_PT);
        assert_eq!(sheet.get_style("A1").get_background_color().unwrap().get_argb(), HEADER_BG);
        assert_eq!(sheet.get_style("E1").get_background_color().unwrap().get_argb(), HEADER_BG);
        assert_eq!(sheet.get_style("J1").get_background_color().unwrap().get_argb(), HEADER_BG);
        assert_eq!(sheet.get_cell("F2").unwrap().get_formula(), "IF(D2=\"\",\"\",D2-E2)");
        assert_eq!(sheet.get_cell("H2").unwrap().get_formula(), "IF(F2=\"\",\"\",F2*G2)");
        assert_eq!(sheet.get_cell("J2").unwrap().get_formula(), "IF(H2=\"\",\"\",H2*I2)");
        assert_eq!(sheet.get_cell("F3").unwrap().get_formula(), "IF(D3=\"\",\"\",D3-E3)");
        assert_eq!(sheet.get_cell("H3").unwrap().get_formula(), "IF(F3=\"\",\"\",F3*G3)");
        assert_eq!(sheet.get_cell("J3").unwrap().get_formula(), "IF(H3=\"\",\"\",H3*I3)");
        assert!(sheet.get_auto_filter().is_some());
        assert_eq!(
            sheet.get_style("G2").get_number_format().unwrap().get_format_code(),
            NumberingFormat::FORMAT_NUMBER
        );
        assert_eq!(
            sheet.get_style("I2").get_number_format().unwrap().get_format_code(),
            NumberingFormat::FORMAT_NUMBER
        );
        for coord in ["D2", "E2", "F2", "H2", "J2", "D3", "E3"] {
            assert_eq!(
                sheet.get_style(coord).get_number_format().unwrap().get_format_code(),
                NumberingFormat::FORMAT_NUMBER_00,
                "cell {coord}"
            );
        }

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn round_trips_lintel_and_pilaster_sheets_including_beam_slab_and_multi_floor() {
        let path = temp_path("roundtrip");
        let _ = std::fs::remove_file(&path);

        let lintels = vec![
            row("T2", "TNN100", "LT100x200", 1.60),
            row("T3-4", "TNT100", "LT100x200", 59.90),
        ];
        let mut p2 = pilaster_row("T2", "TNN200", "BT200x200", 15, 1, 60.0, Some(4.0));
        p2.beam_slab_m = Some(0.5);
        let p34 = pilaster_row("T3-4", "TNT100", "BT100x200", 31, 2, 96.1, Some(3.1));
        let pilasters = vec![p2, p34];

        write_lintel_and_pilaster_sheets(&path, &lintels, &pilasters).expect("write ok");

        let loaded = read_lintel_and_pilaster_sheets(&path).expect("read ok");
        assert_eq!(loaded.lintels.len(), 2);
        assert_eq!(loaded.lintels[0].floor, "T2");
        assert_eq!(loaded.lintels[0].kh, "TNN100");
        assert_eq!(loaded.lintels[0].kt, "LT100x200");
        assert!((loaded.lintels[0].length_m - 1.60).abs() < 1e-6);
        assert_eq!(loaded.lintels[1].floor, "T3-4");
        assert_eq!(loaded.lintels[1].floor_count, 2);
        assert!((loaded.lintels[1].length_m - 59.90).abs() < 1e-6);

        assert_eq!(loaded.pilasters.len(), 2);
        assert_eq!(loaded.pilasters[0].floor, "T2");
        assert_eq!(loaded.pilasters[0].kh, "TNN200");
        assert_eq!(loaded.pilasters[0].kt, "BT200x200");
        assert_eq!(loaded.pilasters[0].floor_height_m, Some(4.0));
        assert_eq!(loaded.pilasters[0].beam_slab_m, Some(0.5));
        assert_eq!(loaded.pilasters[0].count, 15);
        assert_eq!(loaded.pilasters[0].floor_count, 1);
        assert!((loaded.pilasters[0].length_m - 52.5).abs() < 1e-6);

        assert_eq!(loaded.pilasters[1].floor, "T3-4");
        assert_eq!(loaded.pilasters[1].floor_height_m, Some(3.1));
        assert_eq!(loaded.pilasters[1].beam_slab_m, None);
        assert_eq!(loaded.pilasters[1].count, 31);
        assert_eq!(loaded.pilasters[1].floor_count, 2);
        assert!((loaded.pilasters[1].length_m - 96.1).abs() < 1e-6);

        let _ = std::fs::remove_file(&path);
    }
}
