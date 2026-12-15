//! Reads the lintel detail tables ("chi tiết lanh tô") drawn in a DWG.
//!
//! Every lintel column of a table is anchored by its name label (`LT3-1200E`,
//! `LM2-tr(200x300)`, ...). The width, height and length of that column are the
//! labels that sit in a fixed window below and to the right of the name, so the
//! table is read column by column without any row or column bookkeeping.

use crate::core::dwg::{Drawing, Label, inside};
use crate::core::toTuong::{self, TaggedWall, WallCodeGroup};
use regex::Regex;
use std::collections::BTreeMap;

/// One lintel group (by floor, wall code `KH`, and cross-section `KT`) and its total length in metres.
#[derive(Debug, Clone, PartialEq)]
pub struct LintelRow {
    pub floor: String,
    pub kh: String,
    pub kt: String,
    pub length_m: f64,
}

/// The lintel totals, incomplete detail columns, and floor-plan matching warnings.
#[derive(Debug, Clone, PartialEq)]
pub struct LintelScan {
    pub rows: Vec<LintelRow>,
    pub incomplete: Vec<String>,
    pub warnings: Vec<String>,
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
const WINDOW_BELOW: f32 = -5000.0;
/// The width row is the first row under the name, so it must be close to it.
const WIDTH_BELOW: f32 = -1600.0;
/// Smallest number that can be a lintel width or height.
const MIN_SIZE: u32 = 50;
/// Rotation tolerance, in radians, for horizontal and vertical text.
const ROTATION_TOLERANCE: f32 = 0.2;

/// A lintel name: `LT` or `LM` followed by a digit, e.g. `LT3-1200E`.
fn is_anchor(text: &str) -> bool {
    let upper = text.trim().to_uppercase();
    let mut chars = upper.chars();
    match (chars.next(), chars.next(), chars.next()) {
        (Some('L'), Some('T'), Some(third)) | (Some('L'), Some('M'), Some(third)) => {
            third.is_ascii_digit()
        }
        _ => false,
    }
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

/// Maximum perpendicular distance (mm) from a floor-plan lintel label to its wall/opening face.
const MAX_WALL_MATCH_DIST: f32 = 900.0;
/// Maximum overhang (mm) past the end of a wall/opening along its axis for a label to still belong to it.
const MAX_ALONG_OVERHANG: f32 = 250.0;
/// Maximum distance (mm) for a tiny corner/jamb quad (length <= 300mm).
const MAX_SHORT_QUAD_DIST: f32 = 450.0;
/// Floor-plan labels with the same name closer than this (mm) are treated as duplicates.
const PLAN_DUPLICATE_DIST: f32 = 400.0;

struct TableEntry {
    name: String,
    norm_name: String,
    floor: String,
    width: u32,
    height: u32,
    length_mm: u64,
    count: u64,
    has_sl: bool,
}

struct PlanLabel {
    norm_name: String,
    at: [f32; 2],
    height: f32,
    rotation: f32,
    char_len: usize,
}

impl PlanLabel {
    fn from_label(label: &Label) -> Self {
        let trimmed = label.text.trim();
        Self {
            norm_name: trimmed.to_uppercase(),
            at: label.at,
            height: label.height,
            rotation: label.rotation,
            char_len: trimmed.chars().count(),
        }
    }

    fn probes(&self) -> [[f32; 2]; 2] {
        let est_len = (self.char_len as f32 * self.height * 0.55).clamp(0.0, 2200.0);
        let mid = [
            self.at[0] + self.rotation.cos() * est_len * 0.5,
            self.at[1] + self.rotation.sin() * est_len * 0.5,
        ];
        [self.at, mid]
    }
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

fn extract_floor_from_title(text: &str, floor_num_re: &Regex, basement_re: &Regex) -> Option<String> {
    let upper = text.trim().to_uppercase();
    // Ignore address lines in title blocks such as "ĐỊA CHỈ: TẦNG 5, ...".
    if upper.contains("ĐỊA CHỈ") || upper.contains("DIA CHI") {
        return None;
    }
    let is_plan_or_table = upper.contains("LANH TÔ")
        || upper.contains("LANH TO")
        || upper.contains("MẶT BẰNG")
        || upper.contains("MAT BANG");
    if !is_plan_or_table {
        return None;
    }
    if let Some(caps) = floor_num_re.captures(&upper) {
        return Some(format!("T{}", &caps[1]));
    }
    if let Some(caps) = basement_re.captures(&upper) {
        return Some(format!("H{}", &caps[1]));
    }
    for kw in ["TRỆT", "LỬNG", "MÁI", "TUM"] {
        if upper.contains(kw) {
            return Some(kw.to_string());
        }
    }
    None
}

fn extract_floor_from_anchor(name: &str, anchor_floor_re: &Regex) -> Option<String> {
    let upper = name.trim().to_uppercase();
    anchor_floor_re
        .captures(&upper)
        .map(|caps| format!("T{}", &caps[1]))
}

fn detect_floor_for_anchor(
    anchor: &Label,
    titles: &[([f32; 2], String)],
    anchor_floor_re: &Regex,
) -> String {
    if let Some(floor) = titles
        .iter()
        .filter(|(pos, _)| pos[1] >= anchor.at[1] - 2000.0)
        .min_by(|(a, _), (b, _)| {
            let da = (a[0] - anchor.at[0]).hypot((a[1] - anchor.at[1]) * 1.5);
            let db = (b[0] - anchor.at[0]).hypot((b[1] - anchor.at[1]) * 1.5);
            da.total_cmp(&db)
        })
        .map(|(_, f)| f.clone())
    {
        return floor;
    }
    if let Some(floor) = extract_floor_from_anchor(&anchor.text, anchor_floor_re) {
        return floor;
    }
    titles.first().map(|(_, f)| f.clone()).unwrap_or_default()
}

fn closest_point_on_segment(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> ([f32; 2], f32) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len_sq = dx * dx + dy * dy;
    if len_sq < 1e-6 {
        return (a, (p[0] - a[0]).hypot(p[1] - a[1]));
    }
    let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len_sq).clamp(0.0, 1.0);
    let q = [a[0] + dx * t, a[1] + dy * t];
    (q, (p[0] - q[0]).hypot(p[1] - q[1]))
}

/// Distance and closest point from `p` to `quad` ONLY when `p` sits alongside the wall/opening
/// face (not far past its end over an empty balcony/facade span).
fn quad_match_dist(p: [f32; 2], quad: &[[f32; 2]; 4]) -> Option<(f32, [f32; 2])> {
    let edges = [0, 1, 2, 3].map(|i| [quad[i], quad[(i + 1) % 4]]);
    if inside(p, &edges) {
        return Some((0.0, p));
    }
    let mut best_dist = f32::MAX;
    let mut best_pt = quad[0];
    let mut longest = edges[0];
    let mut max_edge_len = 0.0_f32;
    for &[a, b] in &edges {
        let len = (b[0] - a[0]).hypot(b[1] - a[1]);
        if len > max_edge_len {
            max_edge_len = len;
            longest = [a, b];
        }
        let (q, d) = closest_point_on_segment(p, a, b);
        if d < best_dist {
            best_dist = d;
            best_pt = q;
        }
    }
    if best_dist > MAX_WALL_MATCH_DIST || max_edge_len < 1.0 {
        return None;
    }
    if max_edge_len <= 300.0 {
        return (best_dist <= MAX_SHORT_QUAD_DIST).then_some((best_dist, best_pt));
    }

    let along = [
        (longest[1][0] - longest[0][0]) / max_edge_len,
        (longest[1][1] - longest[0][1]) / max_edge_len,
    ];
    let across = [-along[1], along[0]];
    let mut u_min = f32::MAX;
    let mut u_max = f32::MIN;
    let mut v_min = f32::MAX;
    let mut v_max = f32::MIN;
    for &[x, y] in quad {
        let u = x * along[0] + y * along[1];
        let v = x * across[0] + y * across[1];
        u_min = u_min.min(u);
        u_max = u_max.max(u);
        v_min = v_min.min(v);
        v_max = v_max.max(v);
    }
    let pu = p[0] * along[0] + p[1] * along[1];
    let pv = p[0] * across[0] + p[1] * across[1];
    let along_overhang = (u_min - pu).max(pu - u_max).max(0.0);
    let across_offset = (v_min - pv).max(pv - v_max).max(0.0);
    if along_overhang > MAX_ALONG_OVERHANG || across_offset > MAX_WALL_MATCH_DIST {
        return None;
    }
    Some((best_dist, best_pt))
}

fn blocked_by_column(
    p: [f32; 2],
    q: [f32; 2],
    columns: &[(Vec<[[f32; 2]; 2]>, [f32; 4])],
) -> bool {
    if columns.is_empty() || (p[0] - q[0]).hypot(p[1] - q[1]) < 10.0 {
        return false;
    }
    let min_x = p[0].min(q[0]);
    let max_x = p[0].max(q[0]);
    let min_y = p[1].min(q[1]);
    let max_y = p[1].max(q[1]);
    for (edges, [l, b, r, t]) in columns {
        if *r < min_x || *l > max_x || *t < min_y || *b > max_y {
            continue;
        }
        for frac in [0.2_f32, 0.4, 0.6, 0.8] {
            let sample = [p[0] + (q[0] - p[0]) * frac, p[1] + (q[1] - p[1]) * frac];
            if inside(sample, edges) {
                return true;
            }
        }
    }
    false
}

fn match_wall_kh(
    label: &PlanLabel,
    expected_width: Option<u32>,
    walls: &[TaggedWall],
    columns: &[(Vec<[[f32; 2]; 2]>, [f32; 4])],
) -> Option<String> {
    let probes = label.probes();
    let find_best = |require_width: Option<u32>| -> Option<String> {
        let mut best: Option<(f32, String)> = None;
        for wall in walls {
            if let Some(w) = require_width {
                if wall.width != w {
                    continue;
                }
            }
            for quad in &wall.quads {
                for &probe in &probes {
                    let Some((dist, closest)) = quad_match_dist(probe, quad) else {
                        continue;
                    };
                    if blocked_by_column(probe, closest, columns) {
                        continue;
                    }
                    // Lintels span openings, so give openings a mild priority over adjacent solid strips.
                    let score = if wall.opening { dist * 0.75 } else { dist };
                    if best.as_ref().is_none_or(|(b, _)| score < *b) {
                        best = Some((score, format!("{}{}", wall.code, wall.width)));
                    }
                }
            }
        }
        best.map(|(_, kh)| kh)
    };

    if expected_width.is_some() {
        if let Some(kh) = find_best(expected_width) {
            return Some(kh);
        }
    }
    find_best(None)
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

fn floor_sort_key(floor: &str) -> (u8, u32, String) {
    if floor.is_empty() {
        return (2, 0, String::new());
    }
    if let Some(rest) = floor.strip_prefix('T') {
        if let Ok(n) = rest.parse::<u32>() {
            return (0, n, floor.to_string());
        }
    }
    (1, 0, floor.to_string())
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

    let mut anchors: Vec<&Label> = inside_labels
        .iter()
        .copied()
        .filter(|label| is_anchor(&label.text))
        .collect();
    if anchors.is_empty() {
        return result;
    }
    anchors.sort_by(|a, b| b.at[1].total_cmp(&a.at[1]).then_with(|| a.at[0].total_cmp(&b.at[0])));

    let l_re = Regex::new(r"(?i)\bL\s*=\s*(\d+)").expect("valid pattern");
    let sl_re = Regex::new(r"(?i)\bSL\s*=\s*(\d+)").expect("valid pattern");
    let floor_num_re = Regex::new(r"(?i)(?:TẦNG|TANG)\s*(\d+[A-Z]?)").expect("valid pattern");
    let basement_re = Regex::new(r"(?i)(?:HẦM|HAM)\s*(\d+)").expect("valid pattern");
    let anchor_floor_re = Regex::new(r"^L[TM](\d+)").expect("valid pattern");

    let titles: Vec<([f32; 2], String)> = inside_labels
        .iter()
        .filter_map(|label| {
            extract_floor_from_title(&label.text, &floor_num_re, &basement_re)
                .map(|floor| (label.at, floor))
        })
        .collect();

    let mut table_entries: Vec<TableEntry> = Vec::new();
    let mut plan_labels: Vec<PlanLabel> = Vec::new();
    let mut maybe_incomplete: Vec<(&Label, String)> = Vec::new();

    for anchor in &anchors {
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
            plan_labels.push(PlanLabel::from_label(anchor));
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
                let floor = detect_floor_for_anchor(anchor, &titles, &anchor_floor_re);
                table_entries.push(TableEntry {
                    norm_name: name.to_uppercase(),
                    name,
                    floor,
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
                    maybe_incomplete.push((anchor, name));
                } else {
                    plan_labels.push(PlanLabel::from_label(anchor));
                }
            }
        }
    }

    // Any candidate whose name was already cleanly parsed in a detail table is a floor-plan
    // callout that happened to sit near small numbers, not a broken table column.
    for (anchor, name) in maybe_incomplete {
        let norm = name.to_uppercase();
        if table_entries.iter().any(|e| names_match(&norm, &e.norm_name)) {
            plan_labels.push(PlanLabel::from_label(anchor));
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

    // Aggregate totals keyed by (floor, kh, width, height) in millimetres.
    let mut totals: BTreeMap<(String, String, u32, u32), u64> = BTreeMap::new();

    for entry in &table_entries {
        if !has_wall_filter {
            *totals
                .entry((entry.floor.clone(), String::new(), entry.width, entry.height))
                .or_insert(0) += entry.length_mm.saturating_mul(entry.count);
            continue;
        }

        // Deduplicate floor-plan occurrences of this lintel name that sit right on top of each other.
        let mut spots: Vec<&PlanLabel> = Vec::new();
        for plan in &plan_labels {
            if !names_match(&plan.norm_name, &entry.norm_name) {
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

        // When wall symbols are selected, ONLY lintels sitting inside a scanned masonry wall are
        // counted into `KL 1T`; decorative/facade lintels with no masonry wall are excluded.
        if !entry.has_sl {
            // Continuous / total-length lintel (e.g. "TỔNG CHIỀU DÀI L=63000").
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
                    *totals
                        .entry((entry.floor.clone(), kh, entry.width, entry.height))
                        .or_insert(0) += mm;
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
                *totals
                    .entry((entry.floor.clone(), kh, entry.width, entry.height))
                    .or_insert(0) += entry.length_mm.saturating_mul(c);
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
                *totals
                    .entry((entry.floor.clone(), kh, entry.width, entry.height))
                    .or_insert(0) += entry.length_mm.saturating_mul(c);
            }
            result.warnings.push(format!(
                "{}: bảng SL={}, mặt bằng thấy {} vị trí trong tường (đã phân bổ theo tỷ lệ)",
                entry.name, entry.count, matched_total
            ));
        }
    }

    let mut items: Vec<((String, String, u32, u32), u64)> = totals.into_iter().collect();
    items.sort_by(|((f1, kh1, w1, h1), _), ((f2, kh2, w2, h2), _)| {
        floor_sort_key(f1)
            .cmp(&floor_sort_key(f2))
            .then_with(|| (kh1.is_empty(), kh1).cmp(&(kh2.is_empty(), kh2)))
            .then_with(|| (w1, h1).cmp(&(w2, h2)))
    });

    result.rows = items
        .into_iter()
        .map(|((floor, kh, width, height), millimetres)| LintelRow {
            floor,
            kh,
            kt: format!("LT{width}x{height}"),
            length_m: millimetres as f64 / 1000.0,
        })
        .collect();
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
mod tests {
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

    fn millimetres(scan: &LintelScan) -> Vec<(String, u64)> {
        scan.rows
            .iter()
            .map(|row| (row.kt.clone(), (row.length_m * 1000.0).round() as u64))
            .collect()
    }

    fn expected(rows: &[(&str, u64)]) -> Vec<(String, u64)> {
        rows.iter().map(|&(kt, mm)| (kt.to_string(), mm)).collect()
    }

    #[test]
    fn reads_the_floor_2_lintel_tables() {
        let scan = scan_tables(&load(include_str!("testdata/lintels_t2.tsv")), &ALL);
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
    }

    #[test]
    fn reads_the_floor_3_lintel_tables() {
        let scan = scan_tables(&load(include_str!("testdata/lintels_t3.tsv")), &ALL);
        assert!(scan.incomplete.is_empty());
        assert_eq!(
            millimetres(&scan),
            expected(&[("LT100x200", 59900), ("LT100x250", 26950), ("LT200x100", 18350)])
        );
    }

    #[test]
    fn reads_the_floor_17_lintel_tables() {
        let scan = scan_tables(&load(include_str!("testdata/lintels_t17.tsv")), &ALL);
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
        let t2 = scan_tables(&load(include_str!("testdata/lintels_t2.tsv")), &ALL);
        assert!(t2.rows.iter().all(|r| r.floor == "T2"), "rows: {:?}", t2.rows);
        let t3 = scan_tables(&load(include_str!("testdata/lintels_t3.tsv")), &ALL);
        assert!(t3.rows.iter().all(|r| r.floor == "T3"), "rows: {:?}", t3.rows);
        let t17 = scan_tables(&load(include_str!("testdata/lintels_t17.tsv")), &ALL);
        assert!(t17.rows.iter().all(|r| r.floor == "T17"), "rows: {:?}", t17.rows);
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
                LintelRow { floor: "T2".into(), kh: "TNN200".into(), kt: "LT200x180".into(), length_m: 2.4 },
                LintelRow { floor: "T2".into(), kh: "TNT100".into(), kt: "LT100x200".into(), length_m: 1.1 },
                LintelRow { floor: "T2".into(), kh: "TNT200".into(), kt: "LT200x180".into(), length_m: 1.2 },
                LintelRow { floor: "T2".into(), kh: "TVS100".into(), kt: "LT100x200".into(), length_m: 1.1 },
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
            }]
        );
        assert_eq!(scan.warnings.len(), 2, "warnings: {:?}", scan.warnings);
    }
}
