use super::{PILASTER_SHEET, SHEET};
use crate::core::thongKeTuong::lintels::LintelRow;
use std::path::Path;
use umya_spreadsheet::{
    Border, Coordinate, HorizontalAlignmentValues, NumberingFormat, Pane, PaneStateValues,
    PaneValues, SheetView, Spreadsheet, Style, VerticalAlignmentValues, Worksheet,
};

/// Styling constants matched to the `data` (doors) sheet in `doors.rs`.
const FONT_NAME: &str = "Calibri";
const FONT_SIZE: f64 = 11.0;
pub(super) const HEADER_BG: &str = "FF4F81BD";
pub(super) const HEADER_FG: &str = "FFFFFFFF";
pub(super) const BORDER_COLOR: &str = "FF999999";
pub(super) const HEADER_HEIGHT_PT: f64 = 36.0; // 48px at 96 DPI, matching doors.rs
pub(super) const MIN_FLOOR_COL_WIDTH: f64 = 12.0;
const MAX_FLOOR_COL_WIDTH: f64 = 20.0;
pub(super) const MIN_KH_COL_WIDTH: f64 = 16.0;
const MAX_KH_COL_WIDTH: f64 = 28.0;
pub(super) const MIN_KT_COL_WIDTH: f64 = 18.0;
const MAX_KT_COL_WIDTH: f64 = 36.0;
const SL_COL_WIDTH: f64 = 10.0;
const ST_COL_WIDTH: f64 = 10.0;
pub(super) const KL_COL_WIDTH: f64 = 16.0;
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
