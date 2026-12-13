//! Finds beam codes such as `D3.40-D1` in the text of a PDF page.

use pdf_extract::{Document, MediaBox, OutputDev, OutputError, Transform};
use regex::Regex;
use std::collections::HashMap;
use std::path::Path;

/// A place on the page, as fractions of its width and height from the top-left corner.
pub type Spot = (f32, f32);

pub struct Code {
    pub name: String,
    /// Where the code is written. Labels on the drawing come before entries of the note tables.
    pub spots: Vec<Spot>,
}

/// Unique codes on the page (0-based index), in natural order.
pub fn codes_on_page(path: &Path, index: u32) -> Result<Vec<Code>, String> {
    // shortcut: reloads the file on every scan (under 0.5 s for 96 MB), cache it if scanning many pages.
    let document = Document::load(path).map_err(|e| e.to_string())?;
    Ok(find_codes(&read_page(&document, index + 1)?))
}

/// The characters of a page (number from 1), one line per separate piece of text.
pub fn page_text(document: &Document, number: u32) -> Result<String, String> {
    Ok(read_page(document, number)?.joined)
}

/// The lines of a page (number from 1) with where each starts.
pub fn page_lines(document: &Document, number: u32) -> Result<Vec<(String, Spot)>, String> {
    let text = read_page(document, number)?;
    let mut at = 0;
    let mut lines = Vec::new();
    for line in text.joined.split('\n') {
        let first = text.glyphs.partition_point(|g| g.at < at);
        if let Some(glyph) = text.glyphs.get(first) {
            lines.push((line.to_string(), text.spot(glyph, 0)));
        }
        at += line.len() + 1;
    }
    Ok(lines)
}

fn read_page(document: &Document, number: u32) -> Result<Text, String> {
    let mut text = Text {
        rotation: rotation(document, number),
        ..Text::default()
    };
    pdf_extract::output_doc_page(document, &mut text, number).map_err(|e| e.to_string())?;
    Ok(text)
}

/// Keeps the places inside the closed polygon, and only the codes that still have one.
pub fn within(codes: Vec<Code>, polygon: &[Spot]) -> Vec<Code> {
    codes
        .into_iter()
        .filter_map(|mut code| {
            code.spots.retain(|&spot| inside(spot, polygon));
            (!code.spots.is_empty()).then_some(code)
        })
        .collect()
}

/// Even-odd rule: a ray to the right crosses the outline an odd number of times.
fn inside((x, y): Spot, polygon: &[Spot]) -> bool {
    let next = polygon.iter().cycle().skip(1);
    let crossings = polygon.iter().zip(next).filter(|(a, b)| {
        (a.1 > y) != (b.1 > y) && x < a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0)
    });
    crossings.count() % 2 == 1
}

/// The page's clockwise display rotation in degrees, possibly inherited from a parent node.
pub(crate) fn rotation(document: &Document, page_number: u32) -> i64 {
    let mut id = document.get_pages().get(&page_number).copied();
    while let Some(Ok(node)) = id.map(|id| document.get_dictionary(id)) {
        if let Ok(degrees) = node.get(b"Rotate").and_then(|r| r.as_i64()) {
            return degrees.rem_euclid(360);
        }
        id = node.get(b"Parent").and_then(|p| p.as_reference()).ok();
    }
    0
}

pub(crate) fn rotate((x, y): Spot, degrees: i64) -> Spot {
    match degrees {
        90 => (1.0 - y, x),
        180 => (1.0 - x, 1.0 - y),
        270 => (y, 1.0 - x),
        _ => (x, y),
    }
}

// No occurrence counts are exposed: CAD exports repeat the text of one label, so counts would mislead.
fn find_codes(text: &Text) -> Vec<Code> {
    let pattern = Regex::new(r"(?:DCTT|DCT|DC|D)\d+\.\d+-D(?:KT|\d)?").expect("valid pattern");
    // Per code: each distinct place with how many times its text is drawn there.
    let mut found: HashMap<&str, Vec<(Spot, u32)>> = HashMap::new();
    for m in pattern.find_iter(&text.joined) {
        let first = text.glyphs.partition_point(|g| g.at < m.start());
        let Some(glyph) = text.glyphs.get(first) else {
            continue;
        };
        let spot = text.spot(glyph, m.len());
        let spots = found.entry(m.as_str()).or_default();
        let same = |a: Spot| (a.0 - spot.0).abs() < 0.002 && (a.1 - spot.1).abs() < 0.002;
        match spots.iter_mut().find(|(a, _)| same(*a)) {
            Some((_, copies)) => *copies += 1,
            None => spots.push((spot, 1)),
        }
    }
    let mut codes: Vec<Code> = found
        .into_iter()
        .map(|(name, mut spots)| {
            // In these exports a drawing label is drawn twice, a table entry once.
            spots.sort_by_key(|&(_, copies)| std::cmp::Reverse(copies));
            Code {
                name: name.into(),
                spots: spots.into_iter().map(|(spot, _)| spot).collect(),
            }
        })
        .collect();
    codes.sort_by(|a, b| {
        (natural_key(&a.name), &a.name).cmp(&(natural_key(&b.name), &b.name))
    });
    codes
}

/// Orders `D3.2-D` before `D3.10-D`.
fn natural_key(code: &str) -> (&str, u32, u32, &str) {
    let digits = code.find(|c: char| c.is_ascii_digit()).unwrap_or(code.len());
    let (prefix, rest) = code.split_at(digits);
    let (numbers, suffix) = rest.split_once('-').unwrap_or((rest, ""));
    let (floor, number) = numbers.split_once('.').unwrap_or((numbers, ""));
    let parse = |s: &str| s.parse().unwrap_or(0);
    (prefix, parse(floor), parse(number), suffix)
}

struct Glyph {
    /// Byte offset of the character in `Text::joined`.
    at: usize,
    origin: (f64, f64),
    /// Unit vector of the writing direction.
    along: (f64, f64),
    size: f64,
}

/// Collects characters in drawing order, with a line break where the pen jumps away.
#[derive(Default)]
struct Text {
    joined: String,
    glyphs: Vec<Glyph>,
    /// Lower-left corner, width and height of the page.
    page: (f64, f64, f64, f64),
    rotation: i64,
}

impl Text {
    /// Approximate centre of a label of `length` characters starting at `glyph`.
    fn spot(&self, glyph: &Glyph, length: usize) -> Spot {
        let (left, bottom, width, height) = self.page;
        let half = length as f64 * 0.3 * glyph.size;
        let up = 0.35 * glyph.size;
        let x = glyph.origin.0 + glyph.along.0 * half - glyph.along.1 * up;
        let y = glyph.origin.1 + glyph.along.1 * half + glyph.along.0 * up;
        let fraction = (
            ((x - left) / width) as f32,
            (1.0 - (y - bottom) / height) as f32,
        );
        rotate(fraction, self.rotation)
    }
}

impl OutputDev for Text {
    fn output_character(
        &mut self,
        transform: &Transform,
        _width: f64,
        _spacing: f64,
        font_size: f64,
        character: &str,
    ) -> Result<(), OutputError> {
        // Glyph widths of these CAD fonts are read as 1.0, so positions inside a run drift:
        // only a jump of several character sizes separates two labels.
        let scale = transform.m11.hypot(transform.m12);
        let size = (font_size * scale).abs();
        let here = (transform.m31, transform.m32);
        if let Some(last) = self.glyphs.last() {
            if (here.0 - last.origin.0).hypot(here.1 - last.origin.1) > 3.0 * size {
                self.joined.push('\n');
            }
        }
        self.glyphs.push(Glyph {
            at: self.joined.len(),
            origin: here,
            along: (transform.m11 / scale, transform.m12 / scale),
            size,
        });
        self.joined += character;
        Ok(())
    }

    fn begin_page(
        &mut self,
        _: u32,
        media: &MediaBox,
        _: Option<(f64, f64, f64, f64)>,
    ) -> Result<(), OutputError> {
        // shortcut: assumes no CropBox smaller than the MediaBox, which would shift the spots.
        self.page = (
            media.llx,
            media.lly,
            media.urx - media.llx,
            media.ury - media.lly,
        );
        Ok(())
    }
    fn end_page(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
    fn begin_word(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
    fn end_word(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
    fn end_line(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Feeds `label` to the collector, 10 units high, on a 1000x500 page.
    fn draw(text: &mut Text, x: f64, y: f64, label: &str) {
        text.page = (0.0, 0.0, 1000.0, 500.0);
        for (i, c) in label.chars().enumerate() {
            let mut at = Transform::identity();
            (at.m31, at.m32) = (x + 6.0 * i as f64, y);
            text.output_character(&at, 1.0, 0.0, 10.0, &c.to_string())
                .unwrap();
        }
    }

    #[test]
    fn finds_unique_codes_in_natural_order() {
        let mut text = Text::default();
        let labels = ["D3.40-D1[700x900]", "D3.2-DKTD3.10-D", "D3.40-D1", "DCTT3.1-D", "D3.1.D1", "DC7.71-D"];
        for (row, label) in labels.iter().enumerate() {
            draw(&mut text, 100.0, 100.0 * row as f64, label);
        }
        let names: Vec<_> = find_codes(&text).into_iter().map(|c| c.name).collect();
        assert_eq!(names, ["D3.2-DKT", "D3.10-D", "D3.40-D1", "DC7.71-D", "DCTT3.1-D"]);
    }

    /// Beam number first, then suffix; floor and number compare as numbers.
    #[test]
    fn sorts_by_beam_then_suffix() {
        let expected = ["D5.1-D", "D5.1-D1", "D5.1-D2", "D5.2-D", "D5.2-D1", "D5.10-D"];
        let mut codes = ["D5.10-D", "D5.2-D1", "D5.1-D2", "D5.2-D", "D5.1-D", "D5.1-D1"];
        codes.sort_by(|a, b| (natural_key(a), a).cmp(&(natural_key(b), b)));
        assert_eq!(codes, expected);
    }

    #[test]
    fn drawing_label_comes_before_table_entry() {
        let mut text = Text::default();
        draw(&mut text, 800.0, 400.0, "D3.1-D1"); // table entry, drawn once
        draw(&mut text, 100.0, 100.0, "D3.1-D1"); // drawing label, drawn twice
        draw(&mut text, 100.0, 100.0, "D3.1-D1");
        let spots = &find_codes(&text)[0].spots;
        assert_eq!(spots.len(), 2);
        // Centre of the label: 7 characters * 3.0 right of its start, 3.5 above its baseline.
        assert!((spots[0].0 - 0.121).abs() < 1e-4, "{spots:?}");
        assert!((spots[0].1 - (1.0 - 103.5 / 500.0)).abs() < 1e-4, "{spots:?}");
        assert!(spots[1].0 > 0.8);
    }

    #[test]
    fn rotated_pages_turn_the_spot() {
        assert_eq!(rotate((0.25, 0.0), 90), (1.0, 0.25));
        assert_eq!(rotate((0.25, 0.0), 180), (0.75, 1.0));
        assert_eq!(rotate((0.25, 0.0), 270), (0.0, 0.75));
    }

    #[test]
    fn keeps_only_places_inside_a_concave_area() {
        // An L shape: the top-right quarter is outside.
        let area = [(0.0, 0.0), (0.5, 0.0), (0.5, 0.5), (1.0, 0.5), (1.0, 1.0), (0.0, 1.0)];
        let code = |name: &str, spots: &[Spot]| Code {
            name: name.into(),
            spots: spots.to_vec(),
        };
        let codes = vec![
            code("a", &[(0.75, 0.25), (0.25, 0.25)]),
            code("b", &[(0.75, 0.25)]),
            code("c", &[(0.75, 0.75)]),
        ];
        let kept = within(codes, &area);
        let names: Vec<_> = kept.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["a", "c"]);
        assert_eq!(kept[0].spots, [(0.25, 0.25)]);
    }

    /// Manual check against a real file: set TEST_PDF and run with `--ignored`.
    #[test]
    #[ignore]
    fn scans_real_file() {
        let path = std::path::PathBuf::from(std::env::var("TEST_PDF").unwrap());
        for index in [11, 33] {
            let start = std::time::Instant::now();
            let codes = codes_on_page(&path, index).unwrap();
            println!(
                "page {}: {} codes in {:?}",
                index + 1,
                codes.len(),
                start.elapsed()
            );
            for code in codes.iter().filter(|c| ["D5.1-D1", "D5.42-D1", "D5.60-D1"].contains(&c.name.as_str())) {
                println!("page {} {} {:?}", index + 1, code.name, code.spots);
            }
        }
    }
}
