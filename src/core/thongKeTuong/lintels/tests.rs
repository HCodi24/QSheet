use super::*;
use std::f32::consts::FRAC_PI_2;

/// A polygon that encloses every label of a test drawing.
const ALL: [[f32; 2]; 4] = [[-1e9, -1e9], [1e9, -1e9], [1e9, 1e9], [-1e9, 1e9]];

/// Floor 1 of the real drawing is drawn at 1.5 times the size of floor 2.
#[test]
fn a_table_drawn_larger_is_still_read() {
    let lbl = |x: f32, y: f32, rotation: f32, height: f32, text: &str| Label { at: [x, y], height, rotation, text: text.to_string(), layer: 0 };
    let labels = [
        lbl(0.0, 0.0, 0.0, 750.0, "LT1-1200E"),
        lbl(1283.0, -1723.0, 0.0, 375.0, "200"),
        lbl(-369.0, -3216.0, FRAC_PI_2, 375.0, "100"),
        lbl(-134.0, -6412.0, 0.0, 375.0, "L=1200, SL=02"),
    ];
    let scan = scan_tables(&labels, &ALL);
    assert_eq!(
        scan.rows,
        vec![LintelRow {
            floor: "T1".into(),
            kh: String::new(),
            kt: "LT200x100".into(),
            length_m: 2.4,
            count: 2,
            floor_count: 1,
            floor_height_m: None,
            beam_slab_m: None,
        }]
    );
    assert!(scan.incomplete.is_empty());
}

/// Parses a `x<TAB>y<TAB>rotation<TAB>height<TAB>text` dump of a drawing.
fn load(tsv: &str) -> Vec<Label> {
    let mut labels = Vec::new();
    for line in tsv.lines() {
        let line = line.trim_end_matches('\r');
        if line.trim().is_empty() {
            continue;
        }
        let mut parts = line.splitn(5, '\t');
        let mut number = || parts.next().unwrap_or("0").trim().parse::<f32>().unwrap_or(0.0);
        let x = number();
        let y = number();
        let rotation = number();
        let height = number();
        let text = parts.next().unwrap_or("").to_string();
        labels.push(Label { at: [x, y], height, rotation, text, layer: 0 });
    }
    labels
}

fn lbl(x: f32, y: f32, rotation: f32, text: &str) -> Label {
    Label { at: [x, y], height: 250.0, rotation, text: text.to_string(), layer: 0 }
}

fn millimetres_of(rows: &[LintelRow]) -> Vec<(String, u64)> {
    rows.iter()
        .map(|row| (row.kt.clone(), (row.length_m * 1000.0).round() as u64))
        .collect()
}

fn millimetres(scan: &LintelScan) -> Vec<(String, u64)> {
    millimetres_of(&scan.rows)
}

fn expected(rows: &[(&str, u64)]) -> Vec<(String, u64)> {
    rows.iter().map(|&(kt, mm)| (kt.to_string(), mm)).collect()
}

#[test]
fn reads_the_floor_2_lintel_tables() {
    let scan = scan_tables(&load(include_str!("../testdata/lintels_t2.tsv")), &ALL);
    assert!(scan.incomplete.is_empty());
    assert_eq!(
        millimetres(&scan),
        expected(&[
            ("LT100x200", 31400),
            ("LT100x250", 17050),
            ("LT200x100", 20200),
            ("LT200x200", 7650),
            ("LT200x250", 17950),
            ("LT200x300", 79000),
        ])
    );
    // BT2-1(100x200): 4000*14 = 56000; BT2-2(200x200): 4000*27 = 108000 + Ttr(200x200): 1150*12 = 13800
    assert_eq!(
        millimetres_of(&scan.pilaster_rows),
        expected(&[("BT100x200", 56000), ("BT200x200", 121800)])
    );
}

#[test]
fn reads_the_floor_3_lintel_tables() {
    let scan = scan_tables(&load(include_str!("../testdata/lintels_t3.tsv")), &ALL);
    assert!(scan.incomplete.is_empty());
    assert_eq!(
        millimetres(&scan),
        expected(&[("LT100x200", 59900), ("LT100x250", 26950), ("LT200x100", 18350)])
    );
    assert!(scan.pilaster_rows.is_empty());
}

#[test]
fn reads_the_floor_17_lintel_tables() {
    let scan = scan_tables(&load(include_str!("../testdata/lintels_t17.tsv")), &ALL);
    assert!(scan.incomplete.is_empty());
    assert_eq!(
        millimetres(&scan),
        expected(&[
            ("LT100x200", 60550),
            ("LT100x250", 24450),
            ("LT200x100", 36650),
            ("LT200x200", 5850),
            ("LT200x250", 35500),
        ])
    );
    // BT17-1(100x200): 3500*31 = 108500; BT17-2(200x200): 3500*41 = 143500
    assert_eq!(
        millimetres_of(&scan.pilaster_rows),
        expected(&[("BT100x200", 108500), ("BT200x200", 143500)])
    );
}

#[test]
fn a_polygon_with_fewer_than_three_points_returns_nothing() {
    let labels = vec![
        lbl(0.0, 0.0, 0.0, "LT1-1000"),
        lbl(500.0, -1000.0, 0.0, "200"),
        lbl(-200.0, -2000.0, FRAC_PI_2, "100"),
        lbl(0.0, -4000.0, 0.0, "L=1000, SL=01"),
    ];
    let scan = scan_tables(&labels, &[[0.0, 0.0], [10000.0, 10000.0]]);
    assert!(scan.rows.is_empty());
    assert!(scan.incomplete.is_empty());
}

#[test]
fn labels_outside_the_polygon_are_ignored() {
    let labels = vec![
        lbl(0.0, 0.0, 0.0, "LT1-1000"),
        lbl(500.0, -1000.0, 0.0, "200"),
        lbl(-200.0, -2000.0, FRAC_PI_2, "100"),
        lbl(0.0, -4000.0, 0.0, "L=1000, SL=01"),
        lbl(50000.0, 0.0, 0.0, "LT1-2000"),
        lbl(50500.0, -1000.0, 0.0, "200"),
        lbl(49800.0, -2000.0, FRAC_PI_2, "100"),
        lbl(50000.0, -4000.0, 0.0, "L=2000, SL=01"),
    ];
    let polygon = [[-1000.0, -6000.0], [10000.0, -6000.0], [10000.0, 1000.0], [-1000.0, 1000.0]];
    let scan = scan_tables(&labels, &polygon);
    assert_eq!(millimetres(&scan), expected(&[("LT200x100", 1000)]));
    assert!(scan.incomplete.is_empty());
}

#[test]
fn labels_in_the_bounds_but_outside_a_concave_outline_are_ignored() {
    let labels = vec![
        lbl(2000.0, 3000.0, 0.0, "LT1-1000"),
        lbl(2500.0, 2000.0, 0.0, "200"),
        lbl(1800.0, 1000.0, FRAC_PI_2, "100"),
        lbl(2000.0, -1000.0, 0.0, "L=1000, SL=01"),
        lbl(8000.0, 9000.0, 0.0, "LT1-2000"),
        lbl(8500.0, 8000.0, 0.0, "200"),
        lbl(7800.0, 7000.0, FRAC_PI_2, "100"),
        lbl(8000.0, 5000.0, 0.0, "L=2000, SL=01"),
    ];
    let polygon = [
        [0.0, -5000.0],
        [10000.0, -5000.0],
        [10000.0, 4000.0],
        [4000.0, 4000.0],
        [4000.0, 10000.0],
        [0.0, 10000.0],
    ];
    let scan = scan_tables(&labels, &polygon);
    assert_eq!(millimetres(&scan), expected(&[("LT200x100", 1000)]));
    assert!(scan.incomplete.is_empty());
}

#[test]
fn an_anchor_with_an_empty_window_is_skipped() {
    let labels = vec![lbl(0.0, 0.0, 0.0, "LT1-1000")];
    let scan = scan_tables(&labels, &ALL);
    assert!(scan.rows.is_empty());
    assert!(scan.incomplete.is_empty());
}

#[test]
fn an_anchor_without_a_length_is_incomplete() {
    let labels = vec![
        lbl(0.0, 0.0, 0.0, "LT1-1000"),
        lbl(500.0, -1000.0, 0.0, "200"),
        lbl(-200.0, -2000.0, FRAC_PI_2, "100"),
        lbl(0.0, -4000.0, 0.0, "SL=02"),
    ];
    let scan = scan_tables(&labels, &ALL);
    assert!(scan.rows.is_empty());
    assert_eq!(scan.incomplete, vec!["LT1-1000".to_string()]);
}

#[test]
fn the_total_length_label_counts_once_without_sl() {
    let labels = vec![
        lbl(0.0, 0.0, 0.0, "LM2-tr(200x300)"),
        lbl(500.0, -1000.0, 0.0, "200"),
        lbl(-200.0, -2000.0, FRAC_PI_2, "300"),
        lbl(0.0, -4000.0, 0.0, "TỔNG CHIỀU DÀI L=63000"),
    ];
    let scan = scan_tables(&labels, &ALL);
    assert_eq!(millimetres(&scan), expected(&[("LT200x300", 63000)]));
    assert!(scan.incomplete.is_empty());
}

#[test]
fn real_floor_tables_detect_floor_ignoring_title_block_address() {
    let t2 = scan_tables(&load(include_str!("../testdata/lintels_t2.tsv")), &ALL);
    assert!(t2.rows.iter().all(|r| r.floor == "T2"), "rows: {:?}", t2.rows);
    assert!(
        t2.pilaster_rows.iter().all(|r| r.floor == "T2"),
        "pilasters: {:?}",
        t2.pilaster_rows
    );
    let t3 = scan_tables(&load(include_str!("../testdata/lintels_t3.tsv")), &ALL);
    assert!(t3.rows.iter().all(|r| r.floor == "T3"), "rows: {:?}", t3.rows);
    let t17 = scan_tables(&load(include_str!("../testdata/lintels_t17.tsv")), &ALL);
    assert!(t17.rows.iter().all(|r| r.floor == "T17"), "rows: {:?}", t17.rows);
    assert!(
        t17.pilaster_rows.iter().all(|r| r.floor == "T17"),
        "pilasters: {:?}",
        t17.pilaster_rows
    );
}

#[test]
fn scan_with_walls_matches_plan_lintels_to_tnn_tnt_and_custom_wall_codes() {
    use crate::core::dwg::HatchArea;
    use crate::core::toTuong::Symbol;

    let rect = |x: f32, y: f32, w: f32, h: f32| -> Vec<[[f32; 2]; 2]> {
        let p = [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
        (0..4).map(|i| [p[i], p[(i + 1) % 4]]).collect()
    };

    // Closed 6000x4000 building perimeter (200mm walls) + interior 200mm & 100mm partitions on shared hatch,
    // plus a separate 100mm wall on a custom TVS layer.
    let shared_loops = vec![
        rect(0.0, 20_000.0, 6000.0, 200.0),      // south outer 200
        rect(0.0, 23_800.0, 6000.0, 200.0),      // north outer 200
        rect(0.0, 20_200.0, 200.0, 3600.0),      // west outer 200
        rect(5800.0, 20_200.0, 200.0, 3600.0),   // east outer 200
        rect(2900.0, 20_200.0, 200.0, 3600.0),   // interior partition 200
        rect(200.0, 21_950.0, 2700.0, 100.0),    // interior partition 100
    ];
    let tvs_loops = vec![rect(3100.0, 21_950.0, 2700.0, 100.0)];

    let labels = vec![
        // Table header + 2 lintel definitions in detail table (bottom half y ~ 0..6000)
        lbl(0.0, 7000.0, 0.0, "CHI TIẾT LANH TÔ TẦNG 2 - TƯỜNG 200"),
        lbl(0.0, 5000.0, 0.0, "LT2-1200E"),
        lbl(500.0, 4000.0, 0.0, "200"),
        lbl(-200.0, 3000.0, FRAC_PI_2, "180"),
        lbl(0.0, 1000.0, 0.0, "L=1200, SL=03"),
        lbl(8000.0, 5000.0, 0.0, "LT2-1100G"),
        lbl(8500.0, 4000.0, 0.0, "100"),
        lbl(7800.0, 3000.0, FRAC_PI_2, "200"),
        lbl(8000.0, 1000.0, 0.0, "L=1100, SL=02"),
        // Floor-plan occurrences (top half y ~ 20000..24000), including unrelated room/door
        // text beneath a callout to make sure it is still recognized as a floor-plan label.
        lbl(1500.0, 20_100.0, 0.0, "LT2-1200E"), // on south outer 200 -> TNN200
        lbl(1600.0, 19_000.0, 0.0, "D01"),       // door tag below LT2-1200E on the floor plan
        lbl(4500.0, 23_900.0, 0.0, "LT2-1200E"), // on north outer 200 -> TNN200
        lbl(3000.0, 22_500.0, 0.0, "LT2-1200E"), // on interior partition 200 -> TNT200
        lbl(1500.0, 22_000.0, 0.0, "LT2-1100G"), // on interior partition 100 -> TNT100
        lbl(4500.0, 22_000.0, 0.0, "LT2-1100G"), // on custom TVS 100 -> TVS100
    ];

    let drawing = Drawing {
        paint: Vec::new(),
        hatches: vec![
            HatchArea { layer: 0, pattern: "ANSI31".into(), loops: shared_loops },
            HatchArea { layer: 1, pattern: "SOLID".into(), loops: tvs_loops },
        ],
        segments: Vec::new(),
        labels,
        fills: Vec::new(),
        layers: vec!["TUONG".into(), "TUONG_WC".into()],
        bounds: [0.0; 4],
        skipped: 0,
        truncated: false,
        missing: Vec::new(),
        xrefs: Vec::new(),
        layer_colours: Vec::new(),
    };

    let shared_sym = Symbol { layer: "TUONG".into(), pattern: "ANSI31".into() };
    let groups = vec![
        WallCodeGroup { code: "TNN".into(), symbols: vec![shared_sym.clone()] },
        WallCodeGroup { code: "TNT".into(), symbols: vec![shared_sym] },
        WallCodeGroup {
            code: "TVS".into(),
            symbols: vec![Symbol { layer: "TUONG_WC".into(), pattern: "SOLID".into() }],
        },
    ];

    let scan = scan_with_walls(&drawing, &ALL, &groups);
    assert!(scan.incomplete.is_empty(), "incomplete: {:?}", scan.incomplete);
    assert!(scan.warnings.is_empty(), "warnings: {:?}", scan.warnings);
    assert_eq!(
        scan.rows,
        vec![
            LintelRow { floor: "T2".into(), kh: "TNN200".into(), kt: "LT200x180".into(), length_m: 2.4, count: 2, floor_count: 1, floor_height_m: None, beam_slab_m: None },
            LintelRow { floor: "T2".into(), kh: "TNT100".into(), kt: "LT100x200".into(), length_m: 1.1, count: 1, floor_count: 1, floor_height_m: None, beam_slab_m: None },
            LintelRow { floor: "T2".into(), kh: "TNT200".into(), kt: "LT200x180".into(), length_m: 1.2, count: 1, floor_count: 1, floor_height_m: None, beam_slab_m: None },
            LintelRow { floor: "T2".into(), kh: "TVS100".into(), kt: "LT100x200".into(), length_m: 1.1, count: 1, floor_count: 1, floor_height_m: None, beam_slab_m: None },
        ]
    );
}

#[test]
fn lintels_without_masonry_wall_are_excluded_from_kl() {
    use crate::core::dwg::HatchArea;
    use crate::core::toTuong::Symbol;

    let rect = |x: f32, y: f32, w: f32, h: f32| -> Vec<[[f32; 2]; 2]> {
        let p = [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
        (0..4).map(|i| [p[i], p[(i + 1) % 4]]).collect()
    };

    // Brick 200 wall runs x = 0..3000, followed by an RC column at x = 3000..3400,
    // followed by an open facade span x = 3400..9000 with NO masonry wall.
    let brick_wall = vec![rect(0.0, 20_000.0, 3000.0, 200.0)];
    let rc_columns = vec![
        rect(3000.0, 19_800.0, 400.0, 600.0),
        rect(9000.0, 19_800.0, 400.0, 600.0),
    ];

    let labels = vec![
        lbl(0.0, 7000.0, 0.0, "CHI TIẾT LANH TÔ TẦNG 2 - TƯỜNG 200"),
        // Decorative facade lintel (total length) — sits only on open span with no wall.
        lbl(0.0, 5000.0, 0.0, "LT2-tr(200x300)"),
        lbl(500.0, 4000.0, 0.0, "200"),
        lbl(-200.0, 3000.0, FRAC_PI_2, "300"),
        lbl(0.0, 1000.0, 0.0, "TỔNG CHIỀU DÀI L=12000"),
        // Normal lintel with SL=03: 2 on the brick wall, 1 on the wall-less span.
        lbl(8000.0, 5000.0, 0.0, "LT2-1200E"),
        lbl(8500.0, 4000.0, 0.0, "200"),
        lbl(7800.0, 3000.0, FRAC_PI_2, "180"),
        lbl(8000.0, 1000.0, 0.0, "L=1200, SL=03"),
        // Floor-plan labels:
        // LT2-tr(200x300) right past the RC column (no masonry wall, blocked by column too).
        lbl(3600.0, 20_350.0, 0.0, "LT2-tr(200x300)"),
        lbl(6000.0, 20_350.0, 0.0, "LT2-tr(200x300)"),
        // Two LT2-1200E sitting along the brick wall:
        lbl(600.0, 20_350.0, 0.0, "LT2-1200E"),
        lbl(2000.0, 20_350.0, 0.0, "LT2-1200E"),
        // Third LT2-1200E in empty space with no wall:
        lbl(7500.0, 20_350.0, 0.0, "LT2-1200E"),
    ];

    let drawing = Drawing {
        paint: Vec::new(),
        hatches: vec![
            HatchArea { layer: 0, pattern: "ANSI31".into(), loops: brick_wall },
            HatchArea { layer: 1, pattern: "SOLID".into(), loops: rc_columns },
        ],
        segments: Vec::new(),
        labels,
        fills: Vec::new(),
        layers: vec!["TUONG".into(), "COT".into()],
        bounds: [0.0; 4],
        skipped: 0,
        truncated: false,
        missing: Vec::new(),
        xrefs: Vec::new(),
        layer_colours: Vec::new(),
    };

    let groups = vec![WallCodeGroup {
        code: "TNN".into(),
        symbols: vec![Symbol { layer: "TUONG".into(), pattern: "ANSI31".into() }],
    }];

    let scan = scan_with_walls(&drawing, &ALL, &groups);
    assert!(scan.incomplete.is_empty());
    // LT2-tr(200x300) must NOT appear at all; LT2-1200E counts ONLY 2*1.20 = 2.40m.
    assert_eq!(
        scan.rows,
        vec![LintelRow {
            floor: "T2".into(),
            kh: "TNN200".into(),
            kt: "LT200x180".into(),
            length_m: 2.4,
            count: 2,
            floor_count: 1,
            floor_height_m: None,
            beam_slab_m: None,
        }]
    );
    assert_eq!(scan.warnings.len(), 2, "warnings: {:?}", scan.warnings);
}

#[test]
fn scan_with_walls_matches_pilasters_and_excludes_wallless_ttr() {
    use crate::core::dwg::HatchArea;
    use crate::core::toTuong::Symbol;

    let rect = |x: f32, y: f32, w: f32, h: f32| -> Vec<[[f32; 2]; 2]> {
        let p = [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
        (0..4).map(|i| [p[i], p[(i + 1) % 4]]).collect()
    };

    // Closed 6000x4000 building perimeter (200mm) + interior 200mm & 100mm partitions.
    // An embedded 200x200 concrete pilaster sits inside the south outer 200 wall at x=1400..1600.
    let shared_loops = vec![
        rect(0.0, 20_000.0, 1400.0, 200.0),      // south outer 200 (left of BT2-2)
        rect(1600.0, 20_000.0, 4400.0, 200.0),   // south outer 200 (right of BT2-2)
        rect(0.0, 23_800.0, 6000.0, 200.0),      // north outer 200
        rect(0.0, 20_200.0, 200.0, 3600.0),      // west outer 200
        rect(5800.0, 20_200.0, 200.0, 3600.0),   // east outer 200
        rect(2900.0, 20_200.0, 200.0, 3600.0),   // interior partition 200
        rect(200.0, 21_950.0, 2700.0, 100.0),    // interior partition 100
    ];
    // Concrete hatches: tiny embedded 200x200 pilaster + standalone 200x200 Ttr on open balcony.
    let concrete_loops = vec![
        rect(1400.0, 20_000.0, 200.0, 200.0),    // embedded BT2-2 inside south outer wall
        rect(9500.0, 20_000.0, 200.0, 200.0),    // standalone Ttr outside all walls
    ];

    let labels = vec![
        lbl(0.0, 7000.0, 0.0, "CHI TIẾT BỔ TRỤ TẦNG 2"),
        lbl(0.0, 5000.0, 0.0, "BT2-1(100x200)"),
        lbl(500.0, 4000.0, 0.0, "100"),
        lbl(-200.0, 3000.0, FRAC_PI_2, "200"),
        lbl(0.0, 0.0, 0.0, "L=4000, SL=01"),
        lbl(6000.0, 5000.0, 0.0, "BT2-2(200x200)"),
        lbl(6500.0, 4000.0, 0.0, "200"),
        lbl(5800.0, 3000.0, FRAC_PI_2, "200"),
        lbl(6000.0, 0.0, 0.0, "L=4000, SL=03"),
        lbl(12000.0, 5000.0, 0.0, "Ttr(200x200)"),
        lbl(12500.0, 4000.0, 0.0, "200"),
        lbl(11800.0, 3000.0, FRAC_PI_2, "200"),
        lbl(12000.0, 0.0, 0.0, "L=1150, SL=03"),
        // Floor-plan pilaster callouts (using short base names without dimensions):
        lbl(1500.0, 22_050.0, 0.0, "BT2-1"),     // on interior 100 -> TNT100
        lbl(1500.0, 20_100.0, 0.0, "BT2-2"),     // on embedded 200x200 in south outer 200 -> TNN200
        lbl(3000.0, 22_500.0, 0.0, "BT2-2"),     // on interior 200 -> TNT200
        lbl(9600.0, 22_500.0, 0.0, "BT2-2"),     // 3rd BT2-2 outside all walls -> excluded from SL & KL!
        lbl(9600.0, 20_300.0, 0.0, "Ttr"),       // standalone outside walls -> excluded!
    ];

    let drawing = Drawing {
        paint: Vec::new(),
        hatches: vec![
            HatchArea { layer: 0, pattern: "ANSI31".into(), loops: shared_loops },
            HatchArea { layer: 1, pattern: "SOLID".into(), loops: concrete_loops },
        ],
        segments: Vec::new(),
        labels,
        fills: Vec::new(),
        layers: vec!["TUONG".into(), "BT".into()],
        bounds: [0.0; 4],
        skipped: 0,
        truncated: false,
        missing: Vec::new(),
        xrefs: Vec::new(),
        layer_colours: Vec::new(),
    };

    let shared_sym = Symbol { layer: "TUONG".into(), pattern: "ANSI31".into() };
    let groups = vec![
        WallCodeGroup { code: "TNN".into(), symbols: vec![shared_sym.clone()] },
        WallCodeGroup { code: "TNT".into(), symbols: vec![shared_sym] },
    ];

    let scan = scan_with_walls(&drawing, &ALL, &groups);
    assert!(scan.incomplete.is_empty(), "incomplete: {:?}", scan.incomplete);
    assert!(scan.rows.is_empty());
    // BT2-2 had SL=3 in detail table, but only 2 sit in masonry walls (1 TNN200 + 1 TNT200);
    // the 3rd BT2-2 and standalone Ttr outside walls are excluded from both SL and KL.
    assert_eq!(
        scan.pilaster_rows,
        vec![
            LintelRow { floor: "T2".into(), kh: "TNN200".into(), kt: "BT200x200".into(), length_m: 4.0, count: 1, floor_count: 1, floor_height_m: None, beam_slab_m: None },
            LintelRow { floor: "T2".into(), kh: "TNT100".into(), kt: "BT100x200".into(), length_m: 4.0, count: 1, floor_count: 1, floor_height_m: None, beam_slab_m: None },
            LintelRow { floor: "T2".into(), kh: "TNT200".into(), kt: "BT200x200".into(), length_m: 4.0, count: 1, floor_count: 1, floor_height_m: None, beam_slab_m: None },
        ]
    );
    assert_eq!(scan.warnings.len(), 2, "warnings: {:?}", scan.warnings);
    assert!(scan.warnings.iter().any(|w| w.contains("BT2-2")), "warnings: {:?}", scan.warnings);
    assert!(scan.warnings.iter().any(|w| w.contains("Ttr")), "warnings: {:?}", scan.warnings);
}

#[test]
fn parses_multi_floor_titles_and_promotes_sub_table_to_plan_floor_range() {
    let parse = |s: &str| {
        extract_floor_from_title(s).map(|spec| (spec.label, spec.count))
    };
    assert_eq!(
        parse("MẶT BẰNG LANH TÔ, BỔ TRỤ, LAM MẶT TIỀN TẦNG 3,4 TL: 1/100"),
        Some(("T3-4".into(), 2))
    );
    assert_eq!(
        parse("MẶT BẰNG LANH TÔ TẦNG 5-16 TL: 1/100"),
        Some(("T5-16".into(), 12))
    );
    assert_eq!(
        parse("MẶT BẰNG BỔ TRỤ TẦNG 5 ÷ 16"),
        Some(("T5-16".into(), 12))
    );
    assert_eq!(
        parse("MẶT BẰNG BỔ TRỤ TẦNG 27, 28"),
        Some(("T27-28".into(), 2))
    );
    assert_eq!(
        parse("MẶT BẰNG BỔ TRỤ TẦNG 3, 5, 7"),
        Some(("T3,5,7".into(), 3))
    );
    assert_eq!(
        parse("CHI TIẾT LANH TÔ TẦNG 2 - TƯỜNG 200"),
        Some(("T2".into(), 1))
    );
    assert_eq!(
        parse("ĐỊA CHỈ: TẦNG 5, 63-65 ĐIỆN BIÊN PHỦ"),
        None
    );

    // When the floor plan title says TẦNG 3,4 (ST=2) and the detail table below only writes
    // TẦNG 3, scanned rows inherit T3-4 with floor_count = 2.
    let labels = vec![
        lbl(0.0, 15_000.0, 0.0, "MẶT BẰNG LANH TÔ, BỔ TRỤ, LAM MẶT TIỀN TẦNG 3,4 TL: 1/100"),
        lbl(0.0, 7_000.0, 0.0, "CHI TIẾT BỔ TRỤ TẦNG 3"),
        lbl(0.0, 5_000.0, 0.0, "BT3-1(100x200)"),
        lbl(500.0, 4_000.0, 0.0, "100"),
        lbl(-200.0, 3_000.0, FRAC_PI_2, "200"),
        lbl(0.0, 0.0, 0.0, "L=3100, SL=05"),
    ];
    let scan = scan_tables(&labels, &ALL);
    assert_eq!(
        scan.pilaster_rows,
        vec![LintelRow {
            floor: "T3-4".into(),
            kh: String::new(),
            kt: "BT100x200".into(),
            length_m: 15.5,
            count: 5,
            floor_count: 2,
            floor_height_m: None,
            beam_slab_m: None,
        }]
    );
}

#[test]
fn scans_typical_floor_codes_ltdh_btdh_and_ignores_facade_louver_lmtdh() {
    assert_eq!(classify_anchor("LTĐH-1200E"), Some(ElementKind::Lintel));
    assert_eq!(classify_anchor("LTĐH-4450G"), Some(ElementKind::Lintel));
    assert_eq!(classify_anchor("LTDH-1100G"), Some(ElementKind::Lintel));
    assert_eq!(classify_anchor("BTĐH-1(100x200)"), Some(ElementKind::Pilaster));
    assert_eq!(classify_anchor("BTĐH-2"), Some(ElementKind::Pilaster));
    assert_eq!(classify_anchor("LMTĐH-1(250x350)"), None);
    assert_eq!(classify_anchor("LMTĐH-2"), None);
    assert_eq!(classify_anchor("BTCT"), None);
    assert_eq!(classify_anchor("BT M250"), None);

    let labels = vec![
        lbl(
            0.0,
            18_000.0,
            0.0,
            "MẶT BẰNG LANH TÔ, BỔ TRỤ, LAM MẶT TIỀN  TẦNG  5,6,9,10,15  TL: 1/100",
        ),
        lbl(0.0, 7_000.0, 0.0, "CHI TIẾT LANH TÔ TẦNG ĐIỂN HÌNH - TƯỜNG 200"),
        lbl(0.0, 5_000.0, 0.0, "LTĐH-1200E"),
        lbl(500.0, 4_000.0, 0.0, "200"),
        lbl(-200.0, 3_000.0, FRAC_PI_2, "100"),
        lbl(0.0, 1_000.0, 0.0, "L=1200, SL=03"),
        lbl(10_000.0, 7_000.0, 0.0, "CHI TIẾT BỔ TRỤ TẦNG ĐIỂN HÌNH"),
        lbl(10_000.0, 5_000.0, 0.0, "BTĐH-1(100x200)"),
        lbl(10_500.0, 4_000.0, 0.0, "100"),
        lbl(9_800.0, 3_000.0, FRAC_PI_2, "200"),
        lbl(10_000.0, 0.0, 0.0, "L=3100, SL=31"),
        lbl(20_000.0, 7_000.0, 0.0, "LAM MẶT TIỀN TẦNG ĐIỂN HÌNH"),
        lbl(20_000.0, 5_000.0, 0.0, "LMTĐH-1(250x350)"),
        lbl(20_500.0, 4_000.0, 0.0, "250"),
        lbl(19_800.0, 3_000.0, FRAC_PI_2, "350"),
        lbl(20_000.0, 0.0, 0.0, "L=3100, SL=12"),
    ];

    let scan = scan_tables(&labels, &ALL);
    assert!(scan.incomplete.is_empty(), "incomplete: {:?}", scan.incomplete);
    assert_eq!(
        scan.rows,
        vec![LintelRow {
            floor: "T5,6,9,10,15".into(),
            kh: String::new(),
            kt: "LT200x100".into(),
            length_m: 3.6,
            count: 3,
            floor_count: 5,
            floor_height_m: None,
            beam_slab_m: None,
        }]
    );
    assert_eq!(
        scan.pilaster_rows,
        vec![LintelRow {
            floor: "T5,6,9,10,15".into(),
            kh: String::new(),
            kt: "BT100x200".into(),
            length_m: 96.1,
            count: 31,
            floor_count: 5,
            floor_height_m: None,
            beam_slab_m: None,
        }]
    );
}
