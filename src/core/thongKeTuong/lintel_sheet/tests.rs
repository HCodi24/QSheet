use super::write::{
    BORDER_COLOR, HEADER_BG, HEADER_FG, HEADER_HEIGHT_PT, KL_COL_WIDTH, MIN_FLOOR_COL_WIDTH,
    MIN_KH_COL_WIDTH, MIN_KT_COL_WIDTH,
};
use super::*;
use calamine::{Data, Reader, Xlsx, open_workbook};
use rust_xlsxwriter::Workbook;
use umya_spreadsheet::{
    Border, HorizontalAlignmentValues, NumberingFormat, PaneStateValues, PatternValues,
    VerticalAlignmentValues,
};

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
