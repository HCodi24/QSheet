use super::{PILASTER_SHEET, SHEET, SavedLintelSheets};
use crate::core::thongKeTuong::lintels::LintelRow;
use calamine::{Data, Range, Reader, open_workbook_auto};
use std::collections::BTreeSet;
use std::path::Path;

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
