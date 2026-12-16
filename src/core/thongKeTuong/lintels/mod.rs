//! Reads the lintel ("chi tiết lanh tô") and pilaster ("chi tiết bổ trụ") detail tables drawn in a DWG.
//!
//! Every column of a detail table is anchored by its name label (`LT3-1200E`,
//! `LM2-tr(200x300)`, `BT2-1(100x200)`, `Ttr(200x200)`, ...). The width, height and length
//! of that column are the labels that sit in a fixed window below and to the right of the
//! name, so the table is read column by column without any row or column bookkeeping.

use crate::core::dwg::{Drawing, Label, inside};
use crate::core::toTuong::{self, TaggedWall, WallCodeGroup};
use regex::Regex;
use std::collections::BTreeMap;

mod floor;
mod wall_match;

use floor::{FloorSpec, detect_floor_for_anchor, extract_floor_from_title, floor_sort_key};
use wall_match::{PlanLabel, match_wall_kh};

/// One lintel/pilaster group (by floor, wall code `KH`, and cross-section `KT`), its in-wall
/// quantity (`count`), floor repetition (`floor_count` = `ST`), and its total length in metres.
#[derive(Debug, Clone, PartialEq)]
pub struct LintelRow {
    pub floor: String,
    pub kh: String,
    pub kt: String,
    pub length_m: f64,
    pub count: u64,
    pub floor_count: u32,
    pub floor_height_m: Option<f64>,
    pub beam_slab_m: Option<f64>,
}

/// The lintel and pilaster totals, incomplete detail columns, and floor-plan matching warnings.
#[derive(Debug, Clone, PartialEq)]
pub struct LintelScan {
    pub rows: Vec<LintelRow>,
    pub pilaster_rows: Vec<LintelRow>,
    pub incomplete: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ElementKind {
    Lintel,
    Pilaster,
}

// The window constants below are for a table whose name text is 500 high: the
// detail column sits a little to the right of the name and its rows run down to
// the length row about 4300 below the name. A table drawn at another scale is
// matched by multiplying them by its name height / 500.
/// Name height the window constants are measured at.
const NAME_HEIGHT: f32 = 500.0;
/// Left edge of the window around an anchor, in drawing units.
const WINDOW_LEFT: f32 = -2000.0;
/// Right edge of the window around an anchor, in drawing units.
const WINDOW_RIGHT: f32 = 2800.0;
/// Bottom edge of the window around an anchor, in drawing units.
/// Pilaster tables (`BT2-1`, `Ttr`) place `L=..., SL=...` around `dy = -5040`, while the next
/// stacked table row starts below `-7400`, so `-5600` captures both without crossing rows.
const WINDOW_BELOW: f32 = -5600.0;
/// The width row is the first row under the name, so it must be close to it.
const WIDTH_BELOW: f32 = -1600.0;
/// Smallest number that can be a lintel width or height.
const MIN_SIZE: u32 = 50;
/// Rotation tolerance, in radians, for horizontal and vertical text.
const ROTATION_TOLERANCE: f32 = 0.2;

/// Returns true if the suffix after `LT` / `BT` / `TTR` looks like a structural element code:
/// starts with a digit, `-`, `(`, or a 1–3 letter floor/type tag (such as `ĐH`, `DH`, `M`, `H`,
/// `ST`, `KT`) immediately followed by `-`, `(`, or a digit. Multi-word prose is rejected.
fn has_valid_code_tail(rest: &str) -> bool {
    let before_paren = rest.split('(').next().unwrap_or(rest).trim_end();
    if before_paren.chars().any(char::is_whitespace) {
        return false;
    }
    let mut chars = rest.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if first.is_ascii_digit() || first == '-' || first == '(' {
        return true;
    }
    if first.is_alphabetic() {
        let mut letters = 1usize;
        for ch in chars {
            if ch == '-' || ch == '(' || ch.is_ascii_digit() {
                return true;
            }
            if ch.is_alphabetic() && letters < 3 {
                letters += 1;
            } else {
                return false;
            }
        }
    }
    false
}

/// Classifies a detail-table or floor-plan anchor name:
/// - Lintel: `LT` followed by a valid code tail (e.g. `LT3-1200E`, `LTĐH-1200E`, `LT-1200E`,
///   `LTH1-1200`), or `LM` followed by a digit (e.g. `LM2-tr(200x300)` — excludes `LMTĐH` facade
///   louvers).
/// - Pilaster: `BT` followed by a valid code tail (e.g. `BT2-1(100x200)`, `BTĐH-1(100x200)`,
///   `BTĐH-2`, `BT17-2`), or `Ttr` standalone / with code tail (e.g. `Ttr(200x200)`).
fn classify_anchor(text: &str) -> Option<ElementKind> {
    let upper = text.trim().to_uppercase();
    if let Some(rest) = upper.strip_prefix("LT") {
        if has_valid_code_tail(rest) {
            return Some(ElementKind::Lintel);
        }
    }
    if let Some(rest) = upper.strip_prefix("LM") {
        if rest.as_bytes().first().is_some_and(u8::is_ascii_digit) {
            return Some(ElementKind::Lintel);
        }
    }
    if let Some(rest) = upper.strip_prefix("BT") {
        if has_valid_code_tail(rest) {
            return Some(ElementKind::Pilaster);
        }
    }
    if let Some(rest) = upper.strip_prefix("TTR") {
        if rest.is_empty() || rest.trim_start().starts_with('(') || has_valid_code_tail(rest) {
            return Some(ElementKind::Pilaster);
        }
    }
    None
}

fn is_anchor(text: &str) -> bool {
    classify_anchor(text).is_some()
}

/// A label whose whole text is an ASCII integer, e.g. `200`.
fn pure_integer(text: &str) -> Option<u32> {
    let text = text.trim();
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

fn is_horizontal(rotation: f32) -> bool {
    let r = rotation.rem_euclid(std::f32::consts::PI);
    r <= ROTATION_TOLERANCE || r >= std::f32::consts::PI - ROTATION_TOLERANCE
}

fn is_vertical(rotation: f32) -> bool {
    let r = rotation.rem_euclid(std::f32::consts::PI);
    (r - std::f32::consts::FRAC_PI_2).abs() <= ROTATION_TOLERANCE
}

/// Keeps the value of the candidate nearest to the anchor.
fn keep_nearest<T>(slot: &mut Option<(f32, T)>, distance: f32, value: T) {
    if slot.as_ref().is_none_or(|(best, _)| distance < *best) {
        *slot = Some((distance, value));
    }
}

/// Floor-plan labels with the same name closer than this (mm) are treated as duplicates.
const PLAN_DUPLICATE_DIST: f32 = 400.0;

struct TableEntry {
    kind: ElementKind,
    name: String,
    norm_name: String,
    floor: String,
    floor_count: u32,
    width: u32,
    height: u32,
    length_mm: u64,
    count: u64,
    has_sl: bool,
}

fn strip_paren_suffix(name: &str) -> &str {
    name.split('(').next().unwrap_or(name).trim()
}

fn names_match(plan_norm: &str, table_norm: &str) -> bool {
    if plan_norm == table_norm {
        return true;
    }
    // Plan label may include a trailing note like "LT2-1200E (x2)", or the table may include
    // dimensions in parentheses like "LM2-tr(200x300)" while the plan just writes "LM2-tr".
    let plan_base = strip_paren_suffix(plan_norm);
    let table_base = strip_paren_suffix(table_norm);
    if !plan_base.is_empty() && plan_base == table_base {
        return true;
    }
    plan_norm
        .strip_prefix(table_norm)
        .is_some_and(|rest| rest.starts_with(' ') || rest.starts_with('('))
}

/// Allocates `target` integer units across `(key, weight)` pairs using largest-remainder rounding.
fn apportion_counts(counts: &BTreeMap<String, u64>, target: u64) -> Vec<(String, u64)> {
    let total: u64 = counts.values().sum();
    if total == 0 || target == 0 {
        return Vec::new();
    }
    let mut parts: Vec<(String, u64, f64)> = counts
        .iter()
        .map(|(k, &w)| {
            let exact = (w as f64) * (target as f64) / (total as f64);
            let floor_val = exact.floor() as u64;
            (k.clone(), floor_val, exact - floor_val as f64)
        })
        .collect();
    let assigned: u64 = parts.iter().map(|(_, f, _)| *f).sum();
    let mut rem = target.saturating_sub(assigned) as usize;
    parts.sort_by(|a, b| b.2.total_cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
    for item in parts.iter_mut().take(rem) {
        item.1 += 1;
        rem -= 1;
        if rem == 0 {
            break;
        }
    }
    parts
        .into_iter()
        .filter(|(_, c, _)| *c > 0)
        .map(|(k, c, _)| (k, c))
        .collect()
}

fn totals_to_rows(
    totals: BTreeMap<(String, String, u32, u32), (u64, u64, u32)>,
    prefix: &str,
) -> Vec<LintelRow> {
    let mut items: Vec<((String, String, u32, u32), (u64, u64, u32))> = totals.into_iter().collect();
    items.sort_by(|((f1, kh1, w1, h1), _), ((f2, kh2, w2, h2), _)| {
        floor_sort_key(f1)
            .cmp(&floor_sort_key(f2))
            .then_with(|| (kh1.is_empty(), kh1).cmp(&(kh2.is_empty(), kh2)))
            .then_with(|| (w1, h1).cmp(&(w2, h2)))
    });
    items
        .into_iter()
        .map(|((floor, kh, width, height), (millimetres, count, floor_count))| LintelRow {
            floor,
            kh,
            kt: format!("{prefix}{width}x{height}"),
            length_m: millimetres as f64 / 1000.0,
            count,
            floor_count: floor_count.max(1),
            floor_height_m: None,
            beam_slab_m: None,
        })
        .collect()
}

fn scan_core(
    labels: &[Label],
    polygon: &[[f32; 2]],
    has_wall_filter: bool,
    tagged_walls: &[TaggedWall],
    columns: &[Vec<[[f32; 2]; 2]>],
) -> LintelScan {
    let mut result = LintelScan {
        rows: Vec::new(),
        pilaster_rows: Vec::new(),
        incomplete: Vec::new(),
        warnings: Vec::new(),
    };
    if polygon.len() < 3 {
        return result;
    }

    let bounds = polygon.iter().fold(
        [f32::MAX, f32::MAX, f32::MIN, f32::MIN],
        |[left, bottom, right, top], &[x, y]| [left.min(x), bottom.min(y), right.max(x), top.max(y)],
    );
    let outline: Vec<[[f32; 2]; 2]> = polygon
        .iter()
        .zip(polygon.iter().cycle().skip(1))
        .map(|(&a, &b)| [a, b])
        .collect();

    let inside_labels: Vec<&Label> = labels
        .iter()
        .filter(|label| {
            let [x, y] = label.at;
            x >= bounds[0]
                && x <= bounds[2]
                && y >= bounds[1]
                && y <= bounds[3]
                && inside(label.at, &outline)
                && !label.text.trim().is_empty()
        })
        .collect();

    let mut anchors: Vec<(&Label, ElementKind)> = inside_labels
        .iter()
        .copied()
        .filter_map(|label| classify_anchor(&label.text).map(|kind| (label, kind)))
        .collect();
    if anchors.is_empty() {
        return result;
    }
    anchors.sort_by(|(a, _), (b, _)| {
        b.at[1].total_cmp(&a.at[1]).then_with(|| a.at[0].total_cmp(&b.at[0]))
    });

    let l_re = Regex::new(r"(?i)\bL\s*=\s*(\d+)").expect("valid pattern");
    let sl_re = Regex::new(r"(?i)\bSL\s*=\s*(\d+)").expect("valid pattern");
    let anchor_floor_re = Regex::new(r"^(?:L[TM]|BT)(\d+)").expect("valid pattern");

    let titles: Vec<([f32; 2], FloorSpec)> = inside_labels
        .iter()
        .filter_map(|label| extract_floor_from_title(&label.text).map(|spec| (label.at, spec)))
        .collect();

    let mut table_entries: Vec<TableEntry> = Vec::new();
    let mut plan_labels: Vec<PlanLabel> = Vec::new();
    let mut maybe_incomplete: Vec<(&Label, ElementKind, String)> = Vec::new();

    for &(anchor, kind) in &anchors {
        let [ax, ay] = anchor.at;
        // Floor-plan names are smaller than table names; they keep the unscaled window.
        let scale = (anchor.height / NAME_HEIGHT).max(1.0);
        let mut window: Vec<(f32, f32, &Label)> = Vec::new();
        for label in &inside_labels {
            if is_anchor(&label.text) {
                continue;
            }
            let dx = label.at[0] - ax;
            let dy = label.at[1] - ay;
            if dx > WINDOW_LEFT * scale
                && dx < WINDOW_RIGHT * scale
                && dy > WINDOW_BELOW * scale
                && dy < 0.0
            {
                window.push((dx, dy, label));
            }
        }
        // A name with nothing under it sits on the floor plan, not in a detail table.
        if window.is_empty() {
            plan_labels.push(PlanLabel::from_label(anchor, kind));
            continue;
        }

        let mut width: Option<(f32, u32)> = None;
        let mut height: Option<(f32, u32)> = None;
        let mut length: Option<(f32, u64)> = None;
        let mut count: Option<(f32, u64)> = None;
        for &(dx, dy, label) in &window {
            let text = label.text.trim();
            let distance = dx * dx + dy * dy;
            if let Some(number) = pure_integer(text).filter(|value| *value >= MIN_SIZE) {
                if is_horizontal(label.rotation) && dy > WIDTH_BELOW * scale {
                    keep_nearest(&mut width, distance, number);
                }
                if is_vertical(label.rotation) {
                    keep_nearest(&mut height, distance, number);
                }
            }
            if let Some(value) = l_re.captures(text).and_then(|c| c[1].parse::<u64>().ok()) {
                keep_nearest(&mut length, distance, value);
            }
            if let Some(value) = sl_re.captures(text).and_then(|c| c[1].parse::<u64>().ok()) {
                keep_nearest(&mut count, distance, value);
            }
        }

        let width = width.map(|(_, value)| value).filter(|value| *value > 0);
        let height = height.map(|(_, value)| value).filter(|value| *value > 0);
        let length = length.map(|(_, value)| value).filter(|value| *value > 0);
        let has_sl = count.is_some();
        let count = count.map(|(_, value)| value).unwrap_or(1);

        let name = anchor.text.trim().to_string();
        match (width, height, length) {
            (Some(width), Some(height), Some(length_mm)) => {
                let (floor, floor_count) =
                    detect_floor_for_anchor(anchor, &titles, &anchor_floor_re);
                table_entries.push(TableEntry {
                    kind,
                    norm_name: name.to_uppercase(),
                    name,
                    floor,
                    floor_count,
                    width,
                    height,
                    length_mm,
                    count,
                    has_sl,
                });
            }
            _ => {
                // Only treat an anchor as a broken detail-table column when its window carries
                // table-specific cues (L=..., SL=..., or realistic section width & height <= 600mm).
                // Otherwise it is a floor-plan callout sitting above unrelated room/door text.
                let looks_like_table_column = length.is_some()
                    || has_sl
                    || (width.is_some_and(|w| w <= 600) && height.is_some_and(|h| h <= 600));
                if looks_like_table_column {
                    maybe_incomplete.push((anchor, kind, name));
                } else {
                    plan_labels.push(PlanLabel::from_label(anchor, kind));
                }
            }
        }
    }

    // Any candidate whose name was already cleanly parsed in a detail table is a floor-plan
    // callout that happened to sit near small numbers, not a broken table column.
    for (anchor, kind, name) in maybe_incomplete {
        let norm = name.to_uppercase();
        if table_entries
            .iter()
            .any(|e| e.kind == kind && names_match(&norm, &e.norm_name))
        {
            plan_labels.push(PlanLabel::from_label(anchor, kind));
        } else if !result.incomplete.iter().any(|existing| existing == &name) {
            result.incomplete.push(name);
        }
    }

    let column_boxes: Vec<(Vec<[[f32; 2]; 2]>, [f32; 4])> = columns
        .iter()
        .map(|col| {
            let bbox = col.iter().flatten().fold(
                [f32::MAX, f32::MAX, f32::MIN, f32::MIN],
                |[l, b, r, t], &[x, y]| [l.min(x), b.min(y), r.max(x), t.max(y)],
            );
            (col.clone(), bbox)
        })
        .collect();

    // Aggregate `(millimetres, in_wall_count, floor_count)` keyed by `(floor, kh, width, height)`, separated by kind.
    let mut lintel_totals: BTreeMap<(String, String, u32, u32), (u64, u64, u32)> = BTreeMap::new();
    let mut pilaster_totals: BTreeMap<(String, String, u32, u32), (u64, u64, u32)> =
        BTreeMap::new();

    for entry in &table_entries {
        let totals = match entry.kind {
            ElementKind::Lintel => &mut lintel_totals,
            ElementKind::Pilaster => &mut pilaster_totals,
        };
        if !has_wall_filter {
            let acc = totals
                .entry((entry.floor.clone(), String::new(), entry.width, entry.height))
                .or_insert((0, 0, entry.floor_count));
            acc.0 += entry.length_mm.saturating_mul(entry.count);
            acc.1 += entry.count;
            acc.2 = acc.2.max(entry.floor_count);
            continue;
        }

        // Deduplicate floor-plan occurrences of this code that sit right on top of each other.
        let mut spots: Vec<&PlanLabel> = Vec::new();
        for plan in &plan_labels {
            if plan.kind != entry.kind || !names_match(&plan.norm_name, &entry.norm_name) {
                continue;
            }
            if spots
                .iter()
                .any(|p| (p.at[0] - plan.at[0]).hypot(p.at[1] - plan.at[1]) < PLAN_DUPLICATE_DIST)
            {
                continue;
            }
            spots.push(plan);
        }

        let expected_wall_width = toTuong::width_class(entry.width as f32);
        let mut kh_counts: BTreeMap<String, u64> = BTreeMap::new();
        for spot in &spots {
            if let Some(kh) = match_wall_kh(spot, expected_wall_width, tagged_walls, &column_boxes) {
                *kh_counts.entry(kh).or_insert(0) += 1;
            }
        }
        let matched_total: u64 = kh_counts.values().sum();

        // When wall symbols are selected, ONLY elements sitting inside a scanned masonry wall are
        // counted into `KL 1T` and `SL`; decorative/wall-less elements (like facade lintels or Ttr
        // posts outside walls) are excluded.
        if !entry.has_sl {
            // Continuous / total-length item (e.g. "TỔNG CHIỀU DÀI L=63000").
            if matched_total == 0 {
                result.warnings.push(format!(
                    "{}: không nằm trong tường → bỏ qua (không tính KL)",
                    entry.name
                ));
            } else {
                let total_spots = spots.len() as u64;
                let counted_mm = if total_spots > matched_total {
                    (entry.length_mm.saturating_mul(matched_total) + total_spots / 2) / total_spots
                } else {
                    entry.length_mm
                };
                for (kh, mm) in apportion_counts(&kh_counts, counted_mm) {
                    let count_for_kh = kh_counts.get(&kh).copied().unwrap_or(0);
                    let acc = totals
                        .entry((entry.floor.clone(), kh, entry.width, entry.height))
                        .or_insert((0, 0, entry.floor_count));
                    acc.0 += mm;
                    acc.1 += count_for_kh;
                    acc.2 = acc.2.max(entry.floor_count);
                }
                if total_spots > matched_total {
                    result.warnings.push(format!(
                        "{}: chỉ tính {}/{} vị trí nằm trong tường",
                        entry.name, matched_total, total_spots
                    ));
                }
            }
            continue;
        }

        if matched_total == 0 {
            result.warnings.push(format!(
                "{}: không nằm trong tường (SL={}) → bỏ qua (không tính KL)",
                entry.name, entry.count
            ));
        } else if matched_total <= entry.count {
            for (kh, c) in kh_counts {
                let acc = totals
                    .entry((entry.floor.clone(), kh, entry.width, entry.height))
                    .or_insert((0, 0, entry.floor_count));
                acc.0 += entry.length_mm.saturating_mul(c);
                acc.1 += c;
                acc.2 = acc.2.max(entry.floor_count);
            }
            if matched_total < entry.count {
                let skipped = entry.count - matched_total;
                result.warnings.push(format!(
                    "{}: chỉ tính {}/{} cái trong tường (bỏ qua {} cái không có tường)",
                    entry.name, matched_total, entry.count, skipped
                ));
            }
        } else {
            for (kh, c) in apportion_counts(&kh_counts, entry.count) {
                let acc = totals
                    .entry((entry.floor.clone(), kh, entry.width, entry.height))
                    .or_insert((0, 0, entry.floor_count));
                acc.0 += entry.length_mm.saturating_mul(c);
                acc.1 += c;
                acc.2 = acc.2.max(entry.floor_count);
            }
            result.warnings.push(format!(
                "{}: bảng SL={}, mặt bằng thấy {} vị trí trong tường (đã phân bổ theo tỷ lệ)",
                entry.name, entry.count, matched_total
            ));
        }
    }

    result.rows = totals_to_rows(lintel_totals, "LT");
    result.pilaster_rows = totals_to_rows(pilaster_totals, "BT");
    result
}

/// Reads the lintel detail tables whose labels lie inside `polygon` (without wall matching).
pub fn scan_tables(labels: &[Label], polygon: &[[f32; 2]]) -> LintelScan {
    scan_core(labels, polygon, false, &[], &[])
}

/// Reads the lintel detail tables inside `polygon`, scans walls matching `wall_groups` without
/// painting, and resolves `TẦNG` + wall `KH` (`TNN200`, `TNT200`, `TNT100`, ...) for every lintel
/// that sits in a masonry wall. When wall symbols are selected, lintels without a wall are excluded.
pub fn scan_with_walls(
    drawing: &Drawing,
    polygon: &[[f32; 2]],
    wall_groups: &[WallCodeGroup],
) -> LintelScan {
    let has_wall_filter = wall_groups
        .iter()
        .any(|g| !g.code.trim().is_empty() && !g.symbols.is_empty());
    if !has_wall_filter {
        return scan_core(&drawing.labels, polygon, false, &[], &[]);
    }
    let wall_scan = toTuong::scan_tagged_walls_with_columns(drawing, polygon, wall_groups);
    scan_core(&drawing.labels, polygon, true, &wall_scan.walls, &wall_scan.columns)
}

#[cfg(test)]
mod tests;
