use crate::core::dwg::Label;
use regex::Regex;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct FloorSpec {
    pub(super) label: String,
    pub(super) count: u32,
    prefix: &'static str,
    nums: Vec<u32>,
    is_plan_title: bool,
    is_generic: bool,
}

fn format_floor_nums(prefix: &str, nums: &[u32]) -> String {
    match nums {
        [] => String::new(),
        [only] => format!("{prefix}{only}"),
        [first, .., last] => {
            let contiguous = nums.windows(2).all(|w| w[1] == w[0] + 1);
            if contiguous {
                format!("{prefix}{first}-{last}")
            } else {
                let joined = nums
                    .iter()
                    .map(|n| n.to_string())
                    .collect::<Vec<_>>()
                    .join(",");
                format!("{prefix}{joined}")
            }
        }
    }
}

/// Parses a single floor number, comma/ampersand list (`3,4`, `3, 4, 5`, `3&4`, `3 VÀ 4`), or
/// range (`3-16`, `3÷16`, `3 ĐẾN 16`) right after `TẦNG` or `HẦM`, stopping before unrelated
/// suffixes like `- TƯỜNG 200` or `TL: 1/100`.
fn parse_floor_list_after_keyword(
    after_kw: &str,
    prefix: &'static str,
    is_plan_title: bool,
) -> Option<FloorSpec> {
    let mut rest = after_kw.trim_start();
    if rest.is_empty() {
        return None;
    }

    let first_digits_end = rest
        .bytes()
        .take_while(|b| b.is_ascii_digit())
        .count();
    if first_digits_end == 0 || first_digits_end > 2 {
        return None;
    }
    let first_num: u32 = rest[..first_digits_end].parse().ok()?;
    if first_num == 0 || first_num >= 100 {
        return None;
    }
    rest = &rest[first_digits_end..];

    // Single alphanumeric floor like "2A" (not followed by another letter, e.g. not "2AB").
    if let Some(ch) = rest.chars().next() {
        if ch.is_ascii_alphabetic()
            && !rest[ch.len_utf8()..]
                .chars()
                .next()
                .is_some_and(|c| c.is_alphanumeric())
        {
            return Some(FloorSpec {
                label: format!("{prefix}{first_num}{ch}"),
                count: 1,
                prefix,
                nums: vec![first_num],
                is_plan_title,
                is_generic: false,
            });
        }
    }

    let mut nums = vec![first_num];
    loop {
        let trimmed = rest.trim_start();
        let (is_range, after_sep) = if let Some(s) = trimmed.strip_prefix(',') {
            (false, s)
        } else if let Some(s) = trimmed.strip_prefix('&') {
            (false, s)
        } else if let Some(s) = trimmed.strip_prefix('+') {
            (false, s)
        } else if let Some(s) = trimmed.strip_prefix("VÀ") {
            (false, s)
        } else if let Some(s) = trimmed.strip_prefix("VA ") {
            (false, s)
        } else if let Some(s) = trimmed.strip_prefix('-') {
            (true, s)
        } else if let Some(s) = trimmed.strip_prefix('–') {
            (true, s)
        } else if let Some(s) = trimmed.strip_prefix('—') {
            (true, s)
        } else if let Some(s) = trimmed.strip_prefix('÷') {
            (true, s)
        } else if let Some(s) = trimmed.strip_prefix('~') {
            (true, s)
        } else if let Some(s) = trimmed.strip_prefix("ĐẾN") {
            (true, s)
        } else if let Some(s) = trimmed.strip_prefix("DEN ") {
            (true, s)
        } else {
            break;
        };

        let mut cand = after_sep.trim_start();
        for kw in ["TẦNG", "TANG", "HẦM", "HAM"] {
            if let Some(stripped) = cand.strip_prefix(kw) {
                if stripped.starts_with(|c: char| c.is_whitespace() || c.is_ascii_digit()) {
                    cand = stripped.trim_start();
                    break;
                }
            }
        }
        let d_end = cand.bytes().take_while(|b| b.is_ascii_digit()).count();
        if d_end == 0 || d_end > 2 {
            break;
        }
        // Reject tokens like "200" or "1/100" (dimension or scale).
        let after_digits = &cand[d_end..];
        if after_digits.starts_with('/') {
            break;
        }
        let Ok(next_num) = cand[..d_end].parse::<u32>() else {
            break;
        };
        if next_num == 0 || next_num >= 100 {
            break;
        }
        if is_range {
            let prev = *nums.last().unwrap_or(&first_num);
            if next_num >= prev && next_num - prev <= 60 {
                for n in (prev + 1)..=next_num {
                    nums.push(n);
                }
            } else {
                break;
            }
        } else {
            nums.push(next_num);
        }
        rest = after_digits;
    }

    nums.sort_unstable();
    nums.dedup();
    let count = nums.len().max(1) as u32;
    let label = format_floor_nums(prefix, &nums);
    Some(FloorSpec {
        label,
        count,
        prefix,
        nums,
        is_plan_title,
        is_generic: false,
    })
}

pub(super) fn extract_floor_from_title(text: &str) -> Option<FloorSpec> {
    let upper = text.trim().to_uppercase();
    // Ignore address lines in title blocks such as "ĐỊA CHỈ: TẦNG 5, ...".
    if upper.contains("ĐỊA CHỈ") || upper.contains("DIA CHI") {
        return None;
    }
    let is_plan_title = upper.contains("MẶT BẰNG") || upper.contains("MAT BANG");
    let is_plan_or_table = is_plan_title
        || upper.contains("LANH TÔ")
        || upper.contains("LANH TO")
        || upper.contains("BỔ TRỤ")
        || upper.contains("BO TRU");
    if !is_plan_or_table {
        return None;
    }

    // Check basement first ("TẦNG HẦM 1,2", "HẦM 1-2", "HẦM").
    for kw in ["TẦNG HẦM", "TANG HAM", "HẦM", "HAM"] {
        if let Some(pos) = upper.find(kw) {
            let after = &upper[pos + kw.len()..];
            if let Some(spec) = parse_floor_list_after_keyword(after, "H", is_plan_title) {
                return Some(spec);
            }
            return Some(FloorSpec {
                label: "H1".into(),
                count: 1,
                prefix: "H",
                nums: vec![1],
                is_plan_title,
                is_generic: false,
            });
        }
    }

    for kw in ["TẦNG", "TANG"] {
        if let Some(pos) = upper.find(kw) {
            let after = &upper[pos + kw.len()..];
            if let Some(spec) = parse_floor_list_after_keyword(after, "T", is_plan_title) {
                return Some(spec);
            }
            let trimmed = after.trim_start();
            if trimmed.starts_with("ĐIỂN HÌNH") || trimmed.starts_with("DIEN HINH") {
                return Some(FloorSpec {
                    label: "TĐH".into(),
                    count: 1,
                    prefix: "T",
                    nums: Vec::new(),
                    is_plan_title,
                    is_generic: true,
                });
            }
        }
    }

    for kw in ["SÂN THƯỢNG", "TRỆT", "LỬNG", "MÁI", "TUM"] {
        if upper.contains(kw) {
            return Some(FloorSpec {
                label: kw.to_string(),
                count: 1,
                prefix: "",
                nums: Vec::new(),
                is_plan_title,
                is_generic: false,
            });
        }
    }
    None
}

fn extract_floor_from_anchor(name: &str, anchor_floor_re: &Regex) -> Option<FloorSpec> {
    let upper = name.trim().to_uppercase();
    anchor_floor_re.captures(&upper).and_then(|caps| {
        let digits = &caps[1];
        let num = digits.parse::<u32>().ok()?;
        // Avoid mistaking dimension codes like BT100 / BT200 for floor numbers.
        (num > 0 && num < 100).then(|| FloorSpec {
            label: format!("T{digits}"),
            count: 1,
            prefix: "T",
            nums: vec![num],
            is_plan_title: false,
            is_generic: false,
        })
    })
}

fn plan_subsumes(plan: &FloorSpec, sub: &FloorSpec) -> bool {
    if !plan.is_plan_title || plan.is_generic || plan.prefix.is_empty() || plan.prefix != sub.prefix {
        return false;
    }
    if sub.is_generic {
        return !plan.nums.is_empty();
    }
    plan.count > sub.count
        && !sub.nums.is_empty()
        && sub.nums.iter().all(|n| plan.nums.contains(n))
}

pub(super) fn detect_floor_for_anchor(
    anchor: &Label,
    titles: &[([f32; 2], FloorSpec)],
    anchor_floor_re: &Regex,
) -> (String, u32) {
    let base = titles
        .iter()
        .filter(|(pos, _)| pos[1] >= anchor.at[1] - 2000.0)
        .min_by(|(a, _), (b, _)| {
            let da = (a[0] - anchor.at[0]).hypot((a[1] - anchor.at[1]) * 1.5);
            let db = (b[0] - anchor.at[0]).hypot((b[1] - anchor.at[1]) * 1.5);
            da.total_cmp(&db)
        })
        .map(|(_, spec)| spec.clone())
        .or_else(|| extract_floor_from_anchor(&anchor.text, anchor_floor_re))
        .or_else(|| titles.first().map(|(_, spec)| spec.clone()));

    let Some(chosen) = base else {
        return (String::new(), 1);
    };

    // If a sub-table title says "CHI TIẾT BỔ TRỤ TẦNG 3" (ST=1) or "TẦNG ĐIỂN HÌNH" while the
    // enclosing floor-plan title above says "MẶT BẰNG ... TẦNG 3,4" or "TẦNG 5,6,9,10,15",
    // inherit the plan's full floor list and count.
    let subsuming = titles
        .iter()
        .filter(|(pos, t)| pos[1] >= anchor.at[1] - 2000.0 && plan_subsumes(t, &chosen))
        .min_by(|(a, _), (b, _)| {
            let da = (a[0] - anchor.at[0]).hypot(a[1] - anchor.at[1]);
            let db = (b[0] - anchor.at[0]).hypot(b[1] - anchor.at[1]);
            da.total_cmp(&db)
        })
        .or_else(|| {
            titles
                .iter()
                .filter(|(_, t)| plan_subsumes(t, &chosen))
                .min_by(|(a, _), (b, _)| {
                    let da = (a[0] - anchor.at[0]).hypot(a[1] - anchor.at[1]);
                    let db = (b[0] - anchor.at[0]).hypot(b[1] - anchor.at[1]);
                    da.total_cmp(&db)
                })
        });
    if let Some((_, plan)) = subsuming {
        return (plan.label.clone(), plan.count);
    }

    (chosen.label, chosen.count)
}

pub(super) fn floor_sort_key(floor: &str) -> (u8, u32, String) {
    if floor.is_empty() {
        return (2, 0, String::new());
    }
    if let Some(rest) = floor.strip_prefix('T') {
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(n) = digits.parse::<u32>() {
            return (0, n, floor.to_string());
        }
    }
    (1, 0, floor.to_string())
}
