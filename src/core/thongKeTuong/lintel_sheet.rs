use crate::core::thongKeTuong::lintels::LintelRow;
use std::path::Path;
use umya_spreadsheet::{
    Border, Coordinate, HorizontalAlignmentValues, NumberingFormat, Pane, PaneStateValues,
    PaneValues, SheetView, Style, VerticalAlignmentValues, Worksheet,
};

/// The sheet the lintel table lives in.
const SHEET: &str = "Lanh tô";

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
const KL_COL_WIDTH: f64 = 18.0;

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

/// Writes `rows` (`TẦNG | KH | KT | KL 1T (m)`) into the "Lanh tô" sheet of `workbook`,
/// replacing it when it already exists. Other sheets of the workbook are left untouched.
pub fn write_lintel_sheet(workbook: &Path, rows: &[LintelRow]) -> Result<(), String> {
    if workbook.extension().is_none() {
        return Err(format!(
            "đường dẫn workbook không có phần mở rộng: {}",
            workbook.display()
        ));
    }
    let mut book = if workbook.exists() {
        let mut book = umya_spreadsheet::reader::xlsx::read(workbook)
            .map_err(|e| format!("không đọc được workbook {}: {e}", workbook.display()))?;
        let _ = book.remove_sheet_by_name(SHEET);
        book
    } else {
        umya_spreadsheet::new_file_empty_worksheet()
    };
    let sheet = book
        .new_sheet(SHEET)
        .map_err(|e| format!("không tạo được sheet {SHEET}: {e}"))?;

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
    sheet.get_column_dimension_mut("D").set_width(KL_COL_WIDTH);
    sheet.get_row_dimension_mut(&1).set_height(HEADER_HEIGHT_PT);

    for (coord, label) in [
        ("A1", "TẦNG"),
        ("B1", "KH"),
        ("C1", "KT"),
        ("D1", "KL 1T\n(m)"),
    ] {
        sheet.get_cell_mut(coord).set_value(label);
        apply_header_style(sheet.get_style_mut(coord));
    }

    for (index, item) in rows.iter().enumerate() {
        let row = index as u32 + 2;
        sheet.get_cell_mut((1, row)).set_value(item.floor.as_str());
        apply_code_style(sheet.get_style_mut((1, row)));
        sheet.get_cell_mut((2, row)).set_value(item.kh.as_str());
        apply_code_style(sheet.get_style_mut((2, row)));
        sheet.get_cell_mut((3, row)).set_value(item.kt.as_str());
        apply_code_style(sheet.get_style_mut((3, row)));
        sheet
            .get_cell_mut((4, row))
            .set_value_number((item.length_m * 100.0).round() / 100.0);
        apply_length_style(sheet.get_style_mut((4, row)));
    }

    freeze_header_row(sheet);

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
}
