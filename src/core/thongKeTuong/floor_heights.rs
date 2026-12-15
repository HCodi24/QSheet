//! Reads floor-to-floor heights ("cao tầng") from architectural section/elevation drawings
//! (`MẶT CẮT`, `MẶT ĐỨNG`) in PDF (and later DWG) files.
//!
//! A typical Vietnamese section drawing places floor labels (`HẦM`, `TẦNG 1`, `TẦNG 2`, ...,
//! `TẦNG 17`, `SÂN THƯỢNG`, `MÁI 1`, `MÁI 2`) beside or directly above their datum elevations
//! (`-3.400`, `+0.600`, `+4.600`, ..., `+52.000`, `+55.500`, `+59.600`, `+61.000`), and often
//! also draws vertical dimension chains (`4000`, `3100`, `3500`, ...).
//!
//! Strategy:
//! 1. Extract positioned text via `pdf_extract` (fast, exact). If the PDF has no embedded text
//!    (e.g. SHX strokes or scanned image), fall back to rendering at high resolution and running
//!    offline Windows OCR on the page and its left/right elevation strips.
//! 2. Merge tightly spaced tokens on the same horizontal line (e.g. `"TẦNG"` + `"17"`,
//!    `"+"` + `"52.000"`, `"SÂN"` + `"THƯỢNG"`).
//! 3. Pair each building floor label with its nearest datum elevation, ignoring non-building site
//!    markers (`VỈA HÈ`, `S.D. NỘI BỘ`, `ĐƯỜNG`, `RANH ĐẤT`, ...) and interior room elevations.
//! 4. Sort unique building levels by elevation ascending and compute `height_m = elev[next] - elev[i]`.
//! 5. If no `+x.xxx` elevations are present, fall back to reading vertical dimension figures
//!    (`1200..=12000` mm) lying between consecutive floor labels.

use crate::core::ocr::{Grey, Ocr};
use crate::core::pdf;
use crate::core::thongKeDam::{raster, scan};
use pdf_extract::Document;
use regex::Regex;
use std::collections::BTreeMap;
use std::path::Path;

/// One building floor's slab elevation and floor-to-floor height in metres.
#[derive(Debug, Clone, PartialEq)]
pub struct FloorHeight {
    pub floor: String,
    pub elevation_m: f64,
    pub height_m: f64,
}

/// Floor heights detected from one or more PDF pages.
#[derive(Debug, Clone, PartialEq)]
pub struct FloorHeightScan {
    pub floors: Vec<FloorHeight>,
    pub used_ocr: bool,
}

/// Folds Vietnamese diacritics to uppercase ASCII so both Unicode PDF text and `en-US` OCR output
/// match consistently.
fn fold_vietnamese_upper(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        let mapped = match ch {
            'à' | 'á' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ằ' | 'ắ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ầ' | 'ấ'
            | 'ẩ' | 'ẫ' | 'ậ' | 'À' | 'Á' | 'Ả' | 'Ã' | 'Ạ' | 'Ă' | 'Ằ' | 'Ắ' | 'Ẳ' | 'Ẵ'
            | 'Ặ' | 'Â' | 'Ầ' | 'Ấ' | 'Ẩ' | 'Ẫ' | 'Ậ' | 'å' | 'Å' | 'ä' | 'Ä' => 'A',
            'đ' | 'Đ' => 'D',
            'è' | 'é' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ề' | 'ế' | 'ể' | 'ễ' | 'ệ' | 'È' | 'É' | 'Ẻ'
            | 'Ẽ' | 'Ẹ' | 'Ê' | 'Ề' | 'Ế' | 'Ể' | 'Ễ' | 'Ệ' => 'E',
            'ì' | 'í' | 'ỉ' | 'ĩ' | 'ị' | 'Ì' | 'Í' | 'Ỉ' | 'Ĩ' | 'Ị' => 'I',
            'ò' | 'ó' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ồ' | 'ố' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ờ' | 'ớ'
            | 'ở' | 'ỡ' | 'ợ' | 'Ò' | 'Ó' | 'Ỏ' | 'Õ' | 'Ọ' | 'Ô' | 'Ồ' | 'Ố' | 'Ổ' | 'Ỗ'
            | 'Ộ' | 'Ơ' | 'Ờ' | 'Ớ' | 'Ở' | 'Ỡ' | 'Ợ' => 'O',
            'ù' | 'ú' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ừ' | 'ứ' | 'ử' | 'ữ' | 'ự' | 'Ù' | 'Ú' | 'Ủ'
            | 'Ũ' | 'Ụ' | 'Ư' | 'Ừ' | 'Ứ' | 'Ử' | 'Ữ' | 'Ự' => 'U',
            'ỳ' | 'ý' | 'ỷ' | 'ỹ' | 'ỵ' | 'Ỳ' | 'Ý' | 'Ỷ' | 'Ỹ' | 'Ỵ' => 'Y',
            other => other.to_ascii_uppercase(),
        };
        out.push(mapped);
    }
    out
}

/// Normalizes a floor label into the canonical key used across QSheet (`T1`, `T2`, `H1`, `TRỆT`,
/// `LỬNG`, `SÂN THƯỢNG`, `TUM`, `MÁI 1`, `MÁI`). Returns `None` for non-floor text or site markers.
pub fn normalize_floor_key(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 40 {
        return None;
    }
    let folded = fold_vietnamese_upper(trimmed);
    let cleaned: String = folded
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");

    // Ignore drawing titles, room names, and non-building site/pavement elevation markers.
    const IGNORED: &[&str] = &[
        "VIA HE",
        "NOI BO",
        "DUONG",
        "RANH DAT",
        "SAN VUON",
        "COT TU NHIEN",
        "MAT DAT",
        "NEN SAN",
        "BE NUOC",
        "PHONG BOM",
        "NHA TRE",
        "MAT CAT",
        "MAT DUNG",
        "MAT BANG",
        "CHI TIET",
        "TY LE",
        "TI LE",
        "DIA CHI",
        "GHI CHU",
        "SINH HOAT",
    ];
    if IGNORED.iter().any(|kw| cleaned.contains(kw)) {
        return None;
    }

    // Strip any inline elevation suffix like "(+4.600)" or "+ 4.600" so the floor part is clean.
    let elev_strip = Regex::new(r"(?i)\(?\s*(?:\+\s*-|±|\+|-)\s*\d{1,3}[.,]\d{2,3}\s*\)?")
        .expect("valid pattern");
    let without_elev = elev_strip.replace_all(&cleaned, " ");
    let base = without_elev
        .trim()
        .trim_matches(|c: char| matches!(c, ':' | '-' | '(' | ')' | '/' | '.'))
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if base.is_empty() {
        return None;
    }

    // "TANG 2", "TANG 17", "TANG 2A", "TANG2", "T.2", "T2"
    let tang_re = Regex::new(r"^(?:TANG|T\.)\s*(\d{1,2}[A-Z]?)$").expect("valid pattern");
    if let Some(caps) = tang_re.captures(&base) {
        return Some(format!("T{}", &caps[1]));
    }
    let short_t_re = Regex::new(r"^T(\d{1,2}[A-Z]?)$").expect("valid pattern");
    if let Some(caps) = short_t_re.captures(&base) {
        return Some(format!("T{}", &caps[1]));
    }

    // "HAM", "TANG HAM", "HAM 1", "H1", "B1"
    let ham_num_re = Regex::new(r"^(?:TANG\s+)?(?:HAM|H|B)\s*(\d{1,2})$").expect("valid pattern");
    if let Some(caps) = ham_num_re.captures(&base) {
        return Some(format!("H{}", &caps[1]));
    }
    if matches!(base.as_str(), "HAM" | "TANG HAM") {
        return Some("H1".into());
    }

    // Special named building levels.
    if matches!(base.as_str(), "TRET" | "TANG TRET") {
        return Some("TRỆT".into());
    }
    if matches!(base.as_str(), "LUNG" | "TANG LUNG") {
        return Some("LỬNG".into());
    }
    if matches!(base.as_str(), "SAN THUONG" | "TANG SAN THUONG" | "ST") {
        return Some("SÂN THƯỢNG".into());
    }
    if matches!(base.as_str(), "TUM" | "TANG TUM") {
        return Some("TUM".into());
    }
    let mai_num_re = Regex::new(r"^(?:TANG\s+)?MAI\s*(\d{1,2})$").expect("valid pattern");
    if let Some(caps) = mai_num_re.captures(&base) {
        return Some(format!("MÁI {}", &caps[1]));
    }
    if matches!(base.as_str(), "MAI" | "TANG MAI") {
        return Some("MÁI".into());
    }

    None
}

/// Parses a signed datum elevation in metres (`+4.600`, `+ 4.600`, `- 3.400`, `±0.000`, `+4,600`).
fn parse_elevation(text: &str, elev_re: &Regex) -> Option<f64> {
    let caps = elev_re.captures(text)?;
    let sign_str = caps[1].trim();
    let int_part: f64 = caps[2].parse().ok()?;
    let frac_str = &caps[3];
    let frac_val: f64 = frac_str.parse().ok()?;
    let denom = 10_f64.powi(frac_str.len() as i32);
    let mag = int_part + frac_val / denom;
    if mag > 500.0 {
        return None;
    }
    let val = if sign_str == "-" { -mag } else { mag };
    Some((val * 1000.0).round() / 1000.0)
}

#[derive(Debug, Clone)]
struct MergedItem {
    text: String,
    x: f32,
    y: f32,
}

/// Merges closely spaced text fragments sitting on the same horizontal line (common in both
/// `pdf_extract` and Windows OCR word lists: `"TẦNG"` + `"17"`, `"+"` + `"52.000"`,
/// `"SÂN"` + `"THƯỢNG"`).
fn merge_same_line(items: &[(String, f32, f32)]) -> Vec<MergedItem> {
    let mut sorted: Vec<(String, f32, f32)> = items
        .iter()
        .filter_map(|(t, x, y)| {
            let trimmed = t.trim();
            (!trimmed.is_empty()).then(|| (trimmed.to_string(), *x, *y))
        })
        .collect();
    sorted.sort_by(|a, b| a.2.total_cmp(&b.2).then_with(|| a.1.total_cmp(&b.1)));

    // Group into narrow horizontal bands first so slight baseline jitter doesn't break x-order.
    const LINE_DY: f32 = 0.006;
    const MAX_GAP_DX: f32 = 0.032;

    let mut bands: Vec<Vec<(String, f32, f32)>> = Vec::new();
    for item in sorted {
        if let Some(band) = bands.last_mut() {
            if (item.2 - band[0].2).abs() <= LINE_DY {
                band.push(item);
                continue;
            }
        }
        bands.push(vec![item]);
    }

    let mut merged: Vec<MergedItem> = Vec::new();
    for mut band in bands {
        band.sort_by(|a, b| a.1.total_cmp(&b.1));
        let mut iter = band.into_iter();
        let Some((mut cur_text, cur_x, cur_y)) = iter.next() else {
            continue;
        };
        let mut last_x = cur_x;
        let mut last_len = cur_text.chars().count();
        let mut start_x = cur_x;
        let mut sum_y = cur_y;
        let mut count = 1usize;

        for (text, x, y) in iter {
            // Rough width estimate of previous token in normalized page units.
            let est_end = last_x + (last_len as f32 * 0.0045).min(0.06);
            let gap = x - est_end;
            let same_group = gap <= MAX_GAP_DX && (x - last_x) <= 0.075;
            if same_group {
                let join_tight = matches!(cur_text.as_str(), "+" | "-" | "±")
                    || cur_text.ends_with('+')
                    || cur_text.ends_with('-')
                    || cur_text.ends_with('±');
                if !join_tight {
                    cur_text.push(' ');
                }
                cur_text.push_str(&text);
                last_x = x;
                last_len = text.chars().count();
                sum_y += y;
                count += 1;
            } else {
                merged.push(MergedItem {
                    text: cur_text,
                    x: start_x,
                    y: sum_y / count as f32,
                });
                cur_text = text;
                start_x = x;
                last_x = x;
                last_len = cur_text.chars().count();
                sum_y = y;
                count = 1;
            }
        }
        merged.push(MergedItem {
            text: cur_text,
            x: start_x,
            y: sum_y / count as f32,
        });
    }
    merged
}

#[derive(Debug, Clone)]
struct FloorLevel {
    floor: String,
    elevation_m: f64,
    y_up: f32,
}

/// Parses floor heights from positioned text items `(text, x, y)` normalized to `[0..1, 0..1]`.
/// Set `y_down = true` for PDF/image coordinates (y increases downward) or `false` for CAD/DWG.
pub fn parse_from_items(items: &[(String, f32, f32)], y_down: bool) -> Vec<FloorHeight> {
    if items.is_empty() {
        return Vec::new();
    }
    let merged = merge_same_line(items);
    let elev_re = Regex::new(r"(?i)(\+\s*-|±|\+|-)\s*(\d{1,3})[.,](\d{2,3})").expect("valid pattern");
    let to_y_up = |y: f32| if y_down { 1.0 - y } else { y };

    let mut paired: Vec<FloorLevel> = Vec::new();
    let mut floor_only: Vec<(String, f32, f32)> = Vec::new();
    let mut elev_only: Vec<(f64, f32, f32)> = Vec::new();

    for item in &merged {
        let floor = normalize_floor_key(&item.text);
        let elev = parse_elevation(&item.text, &elev_re);
        let y_up = to_y_up(item.y);
        match (floor, elev) {
            (Some(f), Some(e)) => {
                paired.push(FloorLevel { floor: f, elevation_m: e, y_up });
            }
            (Some(f), None) => {
                floor_only.push((f, item.x, y_up));
            }
            (None, Some(e)) => {
                elev_only.push((e, item.x, y_up));
            }
            (None, None) => {}
        }
    }

    // Pair standalone floor labels with their nearest datum elevation (in section drawings,
    // `+ 4.600` sits directly under or right beside `TẦNG 2`).
    let mut used_elev = vec![false; elev_only.len()];
    // Process from top to bottom so greedy nearest pairing stays deterministic.
    floor_only.sort_by(|a, b| b.2.total_cmp(&a.2).then_with(|| a.1.total_cmp(&b.1)));

    for &(ref floor, fx, fy) in &floor_only {
        let mut best: Option<(f32, usize)> = None;
        for (idx, &(_, ex, ey)) in elev_only.iter().enumerate() {
            if used_elev[idx] {
                continue;
            }
            let dx = (ex - fx).abs();
            let dy = ey - fy; // negative means elevation is BELOW the floor label (standard layout)
            if dx > 0.095 || dy.abs() > 0.042 {
                continue;
            }
            // Prefer elevation directly below or level with the floor label; lightly penalize
            // elevations sitting above the label so a floor doesn't steal the upper floor's datum.
            let vertical_weight = if dy <= 0.004 { 1.25 } else { 2.2 };
            let score = (dx * 0.7).hypot(dy.abs() * vertical_weight);
            if best.as_ref().is_none_or(|(b, _)| score < *b) {
                best = Some((score, idx));
            }
        }
        if let Some((_, idx)) = best {
            used_elev[idx] = true;
            paired.push(FloorLevel {
                floor: floor.clone(),
                elevation_m: elev_only[idx].0,
                y_up: fy,
            });
        }
    }

    let heights = compute_heights_from_levels(&paired);
    if !heights.is_empty() {
        return heights;
    }

    // Fallback when a section drawing shows floor names + vertical dimensions (e.g. `4000`, `3100`)
    // without `+x.xxx` datum elevations.
    compute_heights_from_vertical_dims(&merged, &floor_only, y_down)
}

fn compute_heights_from_levels(levels: &[FloorLevel]) -> Vec<FloorHeight> {
    if levels.len() < 2 {
        return Vec::new();
    }

    // If multiple elevation columns exist (left + right of section), deduplicate per floor key,
    // picking the level whose (y_up, elevation_m) agrees best with the majority trend.
    let mut by_floor: BTreeMap<String, Vec<&FloorLevel>> = BTreeMap::new();
    for lvl in levels {
        by_floor.entry(lvl.floor.clone()).or_default().push(lvl);
    }

    let mut unique: Vec<FloorLevel> = by_floor
        .into_values()
        .filter_map(|group| {
            // Take median elevation if a floor appears on both left and right elevation axes.
            let mut copy: Vec<&FloorLevel> = group;
            copy.sort_by(|a, b| a.elevation_m.total_cmp(&b.elevation_m));
            Some(copy[copy.len() / 2].clone())
        })
        .collect();

    // Verify visual vertical ordering agrees with elevation ordering (drops stray interior room
    // tags that accidentally paired with an unrelated elevation).
    if unique.len() >= 3 {
        unique.sort_by(|a, b| a.y_up.total_cmp(&b.y_up));
        let mut filtered: Vec<FloorLevel> = Vec::with_capacity(unique.len());
        for lvl in unique {
            let agrees = filtered
                .last()
                .is_none_or(|prev| lvl.elevation_m >= prev.elevation_m - 0.05);
            if agrees {
                filtered.push(lvl);
            }
        }
        unique = filtered;
    }

    unique.sort_by(|a, b| a.elevation_m.total_cmp(&b.elevation_m));

    let mut results: Vec<FloorHeight> = Vec::new();
    for i in 0..unique.len() {
        let cur = &unique[i];
        // Find the next building level strictly above this floor (>= 0.5m higher).
        let Some(next) = unique[i + 1..]
            .iter()
            .find(|upper| upper.elevation_m - cur.elevation_m >= 0.5)
        else {
            continue;
        };
        let height_m = ((next.elevation_m - cur.elevation_m) * 1000.0).round() / 1000.0;
        if (0.5..=25.0).contains(&height_m) {
            results.push(FloorHeight {
                floor: cur.floor.clone(),
                elevation_m: cur.elevation_m,
                height_m,
            });
        }
    }
    results
}

fn compute_heights_from_vertical_dims(
    merged: &[MergedItem],
    floor_only: &[(String, f32, f32)],
    y_down: bool,
) -> Vec<FloorHeight> {
    if floor_only.len() < 2 {
        return Vec::new();
    }
    let to_y_up = |y: f32| if y_down { 1.0 - y } else { y };

    // Deduplicate floor labels (keep one per floor name) and sort bottom-to-top.
    let mut by_floor: BTreeMap<String, (f32, f32)> = BTreeMap::new();
    for &(ref f, x, y_up) in floor_only {
        by_floor.entry(f.clone()).or_insert((x, y_up));
    }
    let mut floors: Vec<(String, f32, f32)> = by_floor
        .into_iter()
        .map(|(f, (x, y_up))| (f, x, y_up))
        .collect();
    floors.sort_by(|a, b| a.2.total_cmp(&b.2));

    // Collect pure integer vertical dimensions in mm (`1200..=12000`).
    let dims: Vec<(u32, f32, f32)> = merged
        .iter()
        .filter_map(|item| {
            let t = item.text.trim();
            if (4..=5).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_digit()) {
                let val = t.parse::<u32>().ok()?;
                if (1200..=12000).contains(&val) {
                    return Some((val, item.x, to_y_up(item.y)));
                }
            }
            None
        })
        .collect();

    if dims.is_empty() {
        return Vec::new();
    }

    let mut results = Vec::new();
    let mut running_elev = 0.0_f64;
    for pair in floors.windows(2) {
        let (ref f_low, x_low, y_low) = pair[0];
        let (_, _, y_high) = pair[1];
        if y_high - y_low < 0.005 {
            continue;
        }
        let mid_y = (y_low + y_high) * 0.5;
        let best_dim = dims
            .iter()
            .filter(|&&(_, dx, dy)| {
                dy > y_low && dy < y_high && (dx - x_low).abs() <= 0.14
            })
            .min_by(|a, b| {
                let da = (a.1 - x_low).abs().hypot((a.2 - mid_y).abs());
                let db = (b.1 - x_low).abs().hypot((b.2 - mid_y).abs());
                da.total_cmp(&db)
            });
        if let Some(&(mm, _, _)) = best_dim {
            let h = mm as f64 / 1000.0;
            results.push(FloorHeight {
                floor: f_low.clone(),
                elevation_m: running_elev,
                height_m: h,
            });
            running_elev = ((running_elev + h) * 1000.0).round() / 1000.0;
        }
    }
    results
}

fn crop_grey(picture: &Grey, x0: usize, y0: usize, x1: usize, y1: usize) -> Grey {
    let x1 = x1.min(picture.width);
    let y1 = y1.min(picture.height);
    let mut pixels = Vec::with_capacity((x1 - x0) * (y1 - y0));
    for y in y0..y1 {
        pixels.extend_from_slice(&picture.pixels[y * picture.width + x0..y * picture.width + x1]);
    }
    Grey {
        width: x1 - x0,
        height: y1 - y0,
        pixels,
    }
}

/// Runs Windows OCR on the right/left elevation strips (and full page if needed) so tiny elevation
/// labels on wide architectural sections are read sharply.
fn ocr_page_items(picture: &Grey, ocr: &Ocr) -> Result<Vec<(String, f32, f32)>, String> {
    let w = picture.width.max(1);
    let h = picture.height.max(1);
    let mut items: Vec<(String, f32, f32)> = Vec::new();

    // Right 30% strip and left 30% strip: where elevation axes live in section/elevation sheets.
    let strips = [
        ((w * 70) / 100, 0, w, h),
        (0, 0, (w * 30) / 100, h),
    ];
    for (x0, y0, x1, y1) in strips {
        if x1 <= x0 || y1 <= y0 {
            continue;
        }
        let crop = crop_grey(picture, x0, y0, x1, y1);
        for word in ocr.words(&crop)? {
            items.push((
                word.text,
                (x0 as f32 + word.x) / w as f32,
                (y0 as f32 + word.y) / h as f32,
            ));
        }
    }
    if parse_from_items(&items, true).is_empty() {
        items.clear();
        for word in ocr.words(picture)? {
            items.push((word.text, word.x / w as f32, word.y / h as f32));
        }
    }
    Ok(items)
}

/// Reads floor-to-floor heights from `pages` (1-based) of `pdf`.
/// Uses embedded PDF text first; falls back to offline Windows OCR automatically when a page has
/// no embedded elevation text (e.g. SHX CAD strokes or scanned images).
pub fn read_pdf(
    pdf_path: &Path,
    pages: &[u32],
    render_png: impl FnMut(u32) -> Result<Vec<u8>, String>,
) -> Result<FloorHeightScan, String> {
    let document = Document::load(pdf_path).map_err(|e| format!("không mở được PDF: {e}"))?;
    let mut merged: BTreeMap<String, FloorHeight> = BTreeMap::new();
    let mut ocr_needed_pages: Vec<u32> = Vec::new();

    for &page in pages {
        let lines = scan::page_lines(&document, page)
            .map_err(|e| format!("trang {page}: {e}"))?;
        let items: Vec<(String, f32, f32)> = lines
            .into_iter()
            .map(|(text, (x, y))| (text, x, y))
            .collect();
        let found = parse_from_items(&items, true);
        if found.is_empty() {
            ocr_needed_pages.push(page);
        } else {
            for fh in found {
                merged.entry(fh.floor.clone()).or_insert(fh);
            }
        }
    }

    let mut used_ocr = false;
    if merged.is_empty() && !ocr_needed_pages.is_empty() {
        let mut render = render_png;
        let ocr = Ocr::new()?;
        for page in ocr_needed_pages {
            let png = render(page)?;
            let grey = raster::grey_png(&png)?;
            let items = ocr_page_items(&grey, &ocr)?;
            let found = parse_from_items(&items, true);
            if !found.is_empty() {
                used_ocr = true;
                for fh in found {
                    merged.entry(fh.floor.clone()).or_insert(fh);
                }
            }
        }
    }

    let mut floors: Vec<FloorHeight> = merged.into_values().collect();
    floors.sort_by(|a, b| a.elevation_m.total_cmp(&b.elevation_m));
    Ok(FloorHeightScan { floors, used_ocr })
}

/// Convenience helper that uses a `pdf::Renderer` for the OCR fallback path.
pub fn read_pdf_with_renderer(
    pdf_path: &Path,
    pages: &[u32],
    renderer: &mut pdf::Renderer,
) -> Result<FloorHeightScan, String> {
    read_pdf(pdf_path, pages, |page| {
        renderer.png(pdf_path, page.saturating_sub(1), pdf::SHARP_SIDE)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_vietnamese_and_ocr_floor_names() {
        assert_eq!(normalize_floor_key("TẦNG 2").as_deref(), Some("T2"));
        assert_eq!(normalize_floor_key("TANG 17").as_deref(), Some("T17"));
        assert_eq!(normalize_floor_key("Tầng 2A (+4.600)").as_deref(), Some("T2A"));
        assert_eq!(normalize_floor_key("HẦM").as_deref(), Some("H1"));
        assert_eq!(normalize_floor_key("HẦM 2").as_deref(), Some("H2"));
        assert_eq!(normalize_floor_key("SÂN THƯỢNG").as_deref(), Some("SÂN THƯỢNG"));
        assert_eq!(normalize_floor_key("MÁI 1").as_deref(), Some("MÁI 1"));
        assert_eq!(normalize_floor_key("MÁI 2").as_deref(), Some("MÁI 2"));
        assert_eq!(normalize_floor_key("TRỆT").as_deref(), Some("TRỆT"));
        assert_eq!(normalize_floor_key("LỬNG").as_deref(), Some("LỬNG"));
        // Non-building site markers & room labels must be ignored.
        assert_eq!(normalize_floor_key("VỈA HÈ"), None);
        assert_eq!(normalize_floor_key("S.D. NỘI BỘ"), None);
        assert_eq!(normalize_floor_key("ĐƯỜNG NỘI BỘ"), None);
        assert_eq!(normalize_floor_key("MẶT CẮT 1-1"), None);
        assert_eq!(normalize_floor_key("PHÒNG BƠM"), None);
    }

    #[test]
    fn parses_real_mat_cat_1_1_section_layout() {
        // Mirrors the real `MẶT CẮT 1-1` elevation column (y increases downward in PDF space).
        let mut items: Vec<(String, f32, f32)> = vec![
            ("MÁI 2".into(), 0.87, 0.040),
            ("+ 61.000".into(), 0.87, 0.050),
            ("MÁI 1".into(), 0.87, 0.060),
            ("+ 59.600".into(), 0.87, 0.070),
            ("SÂN".into(), 0.855, 0.110),
            ("THƯỢNG".into(), 0.875, 0.110),
            ("+ 55.500".into(), 0.87, 0.120),
        ];
        // TẦNG 17 down to TẦNG 3 (elev 52.000 down to 8.600, step 3.1m)
        let mut elev = 52.0_f64;
        let mut y = 0.155_f32;
        for f in (3..=17).rev() {
            items.push(("TẦNG".into(), 0.860, y));
            items.push((f.to_string(), 0.880, y));
            items.push(("+" .into(), 0.860, y + 0.010));
            items.push((format!("{elev:.3}"), 0.870, y + 0.010));
            elev -= 3.1;
            y += 0.036;
        }
        // TẦNG 2 (+4.600), TẦNG 1 (+0.600), VỈA HÈ (+0.000), HẦM (-3.400) + interior noise
        items.extend([
            ("TẦNG 2".into(), 0.865, 0.720),
            ("+ 4.600".into(), 0.865, 0.730),
            ("TẦNG 1".into(), 0.865, 0.770),
            ("+ 0.600".into(), 0.865, 0.780),
            ("VỈA HÈ".into(), 0.905, 0.780),
            ("+ 0.000".into(), 0.905, 0.790),
            ("HẦM".into(), 0.865, 0.825),
            ("- 3.400".into(), 0.865, 0.835),
            // Interior building noise that must not corrupt floor heights
            ("PHÒNG BƠM".into(), 0.68, 0.82),
            ("-4.570".into(), 0.65, 0.83),
            ("MẶT CẮT 1-1".into(), 0.78, 0.94),
        ]);

        let found = parse_from_items(&items, true);
        let by_floor: BTreeMap<String, f64> = found
            .iter()
            .map(|f| (f.floor.clone(), f.height_m))
            .collect();

        assert_eq!(by_floor.get("H1"), Some(&4.0));
        assert_eq!(by_floor.get("T1"), Some(&4.0));
        assert_eq!(by_floor.get("T2"), Some(&4.0));
        for f in 3..=16 {
            assert_eq!(by_floor.get(&format!("T{f}")), Some(&3.1), "floor T{f}");
        }
        assert_eq!(by_floor.get("T17"), Some(&3.5));
        assert_eq!(by_floor.get("SÂN THƯỢNG"), Some(&4.1));
        assert_eq!(by_floor.get("MÁI 1"), Some(&1.4));
        assert!(!by_floor.contains_key("MÁI 2"));
    }

    #[test]
    fn parses_inline_and_comma_decimal_elevations() {
        let items = vec![
            ("TANG 1 (+0,600)".into(), 0.85, 0.80),
            ("TANG 2 (+4,600)".into(), 0.85, 0.65),
            ("TANG 3 (+7,800)".into(), 0.85, 0.50),
            ("MAI (+11,000)".into(), 0.85, 0.35),
        ];
        let found = parse_from_items(&items, true);
        assert_eq!(
            found
                .iter()
                .map(|f| (f.floor.as_str(), f.height_m))
                .collect::<Vec<_>>(),
            vec![("T1", 4.0), ("T2", 3.2), ("T3", 3.2)]
        );
    }

    #[test]
    fn falls_back_to_vertical_dimensions_without_elevations() {
        let items = vec![
            ("TẦNG 1".into(), 0.85, 0.80),
            ("4000".into(), 0.80, 0.70),
            ("TẦNG 2".into(), 0.85, 0.60),
            ("3500".into(), 0.80, 0.50),
            ("TẦNG 3".into(), 0.85, 0.40),
        ];
        let found = parse_from_items(&items, true);
        assert_eq!(
            found
                .iter()
                .map(|f| (f.floor.as_str(), f.height_m))
                .collect::<Vec<_>>(),
            vec![("T1", 4.0), ("T2", 3.5)]
        );
    }

    #[test]
    fn deduplicates_left_and_right_elevation_axes() {
        let items = vec![
            // Left axis
            ("TẦNG 1".into(), 0.08, 0.80),
            ("+0.600".into(), 0.08, 0.81),
            ("TẦNG 2".into(), 0.08, 0.60),
            ("+4.600".into(), 0.08, 0.61),
            ("TẦNG 3".into(), 0.08, 0.40),
            ("+8.100".into(), 0.08, 0.41),
            // Right axis
            ("TẦNG 1".into(), 0.88, 0.80),
            ("+0.600".into(), 0.88, 0.81),
            ("TẦNG 2".into(), 0.88, 0.60),
            ("+4.600".into(), 0.88, 0.61),
            ("TẦNG 3".into(), 0.88, 0.40),
            ("+8.100".into(), 0.88, 0.41),
        ];
        let found = parse_from_items(&items, true);
        assert_eq!(
            found
                .iter()
                .map(|f| (f.floor.as_str(), f.height_m))
                .collect::<Vec<_>>(),
            vec![("T1", 4.0), ("T2", 3.5)]
        );
    }
}
