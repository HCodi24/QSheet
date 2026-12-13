//! The legend ("GHI CHÚ") of a wall plan: the kinds of wall the drawing distinguishes.

use crate::core::thongKeDam::scan::{self, Spot};
use pdf_extract::Document;
use std::path::Path;

/// How far below the heading, and how far to the side, an entry may sit (page fractions).
const BELOW: f32 = 0.1;
const ASIDE: f32 = 0.1;

/// The entries written under the "GHI CHÚ" heading of `page` (number from 1), top to bottom.
pub fn read(pdf: &Path, page: u32) -> Result<Vec<String>, String> {
    let document = Document::load(pdf).map_err(|e| e.to_string())?;
    let lines = scan::page_lines(&document, page)?;
    Ok(entries(&lines))
}

fn entries(lines: &[(String, Spot)]) -> Vec<String> {
    let is_heading = |text: &str| text.trim().trim_end_matches(':').trim().eq_ignore_ascii_case("GHI CHÚ");
    let Some(&(_, (x, y))) = lines.iter().find(|(text, _)| is_heading(text)) else {
        return Vec::new();
    };
    let mut found: Vec<&(String, Spot)> = lines
        .iter()
        .filter(|(text, (lx, ly))| {
            !is_heading(text)
                && !text.trim().is_empty()
                && *ly > y
                && ly - y < BELOW
                && (lx - x).abs() < ASIDE
        })
        .collect();
    found.sort_by(|a, b| a.1 .1.total_cmp(&b.1 .1));
    let mut names: Vec<String> = Vec::new();
    for (text, _) in found {
        let text = text.trim().to_string();
        if !names.contains(&text) {
            names.push(text);
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_the_lines_under_the_heading_only() {
        let line = |text: &str, x, y| (text.to_string(), (x, y));
        let lines = [
            line("KTS. TRẦN THANH HẢI", 0.9, 0.84),
            line("TƯỜNG XÂY GẠCH BLOCK", 0.055, 0.965),
            line("GHI CHÚ:", 0.05, 0.93),
            line("TƯỜNG XÂY GẠCH ỐNG", 0.055, 0.95),
            line("MẶT BẰNG", 0.6, 0.97),
            line("TƯỜNG XÂY GẠCH ỐNG", 0.055, 0.95),
        ];
        assert_eq!(entries(&lines), ["TƯỜNG XÂY GẠCH ỐNG", "TƯỜNG XÂY GẠCH BLOCK"]);
        assert!(entries(&lines[..1]).is_empty());
    }
}

/// Manual check: set TEST_PDF and TEST_PAGE (default 14).
#[cfg(test)]
#[test]
#[ignore]
fn reads_real_notes() {
    let pdf = std::path::PathBuf::from(std::env::var("TEST_PDF").unwrap());
    let page = std::env::var("TEST_PAGE").ok().and_then(|p| p.parse().ok()).unwrap_or(14);
    println!("{:?}", read(&pdf, page).unwrap());
}
