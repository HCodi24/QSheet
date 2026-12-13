//! Measures the walls of a plan from its hatching. A wall is a strip hatched with 45° lines, so
//! every hatch line is as long as the strip is thick times √2, and the lines sit a fixed pitch
//! apart along the wall: length = number of lines × pitch. A plain hatch is brick ("ống"), a
//! crossed one is block.

use crate::core::thongKeDam::scan::{self, Spot};
use pdf_extract::{ColorSpace, Document, MediaBox, OutputDev, OutputError, Path, PathOp, Transform};
use std::collections::BTreeMap;

/// Wall thicknesses the plan can have, in millimetres.
pub const THICKNESSES: [u32; 3] = [100, 200, 300];
/// Drawing scale 1:100, as the plan's title block says.
const SCALE: f64 = 100.0;
/// A hatch line may differ this much (as a fraction) from the length its thickness gives.
const LENGTH_TOLERANCE: f64 = 0.08;
/// Degrees a line may stray from 45° or 135°.
const ANGLE_TOLERANCE: f64 = 2.0;
/// Two hatch lines cross at this distance or less (page points).
const CROSSING: f64 = 0.6;

type Line = ((f64, f64), (f64, f64));

/// The straight pieces drawn on a page.
pub struct Strokes {
    lines: Vec<Line>,
    /// Lower-left corner, width and height of the page.
    page: (f64, f64, f64, f64),
    rotation: i64,
}

#[derive(Default)]
struct Collect {
    lines: Vec<Line>,
    page: (f64, f64, f64, f64),
}

impl OutputDev for Collect {
    fn begin_page(&mut self, _: u32, media: &MediaBox, _: Option<(f64, f64, f64, f64)>) -> Result<(), OutputError> {
        self.page = (media.llx, media.lly, media.urx - media.llx, media.ury - media.lly);
        Ok(())
    }
    fn end_page(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
    fn output_character(&mut self, _: &Transform, _: f64, _: f64, _: f64, _: &str) -> Result<(), OutputError> {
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
    fn stroke(&mut self, ctm: &Transform, _: &ColorSpace, _: &[f64], path: &Path) -> Result<(), OutputError> {
        let place = |x: f64, y: f64| {
            (
                ctm.m11 * x + ctm.m21 * y + ctm.m31,
                ctm.m12 * x + ctm.m22 * y + ctm.m32,
            )
        };
        let mut pen = None;
        for op in &path.ops {
            match *op {
                PathOp::MoveTo(x, y) => pen = Some(place(x, y)),
                PathOp::LineTo(x, y) => {
                    let to = place(x, y);
                    if let Some(from) = pen.replace(to) {
                        self.lines.push((from, to));
                    }
                }
                _ => pen = None,
            }
        }
        Ok(())
    }
}

/// Reads the lines of `page` (number from 1).
pub fn strokes(document: &Document, page: u32) -> Result<Strokes, String> {
    let mut collect = Collect::default();
    pdf_extract::output_doc_page(document, &mut collect, page).map_err(|e| e.to_string())?;
    Ok(Strokes {
        lines: collect.lines,
        page: collect.page,
        rotation: scan::rotation(document, page),
    })
}

/// Wall length in metres per thickness in millimetres, for brick and for block.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Walls {
    pub brick: BTreeMap<u32, f64>,
    pub block: BTreeMap<u32, f64>,
}

/// The pieces of text of a page, each as one text-showing operation: the writer of a drawing
/// shows every dimension figure on its own, even when two sit too close to tell apart by gap.
#[derive(Default)]
struct Pieces {
    found: Vec<(String, (f64, f64))>,
    page: (f64, f64, f64, f64),
    fresh: bool,
}

impl OutputDev for Pieces {
    fn begin_page(&mut self, _: u32, media: &MediaBox, _: Option<(f64, f64, f64, f64)>) -> Result<(), OutputError> {
        self.page = (media.llx, media.lly, media.urx - media.llx, media.ury - media.lly);
        Ok(())
    }
    fn end_page(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
    fn output_character(&mut self, transform: &Transform, _: f64, _: f64, _: f64, character: &str) -> Result<(), OutputError> {
        let fresh = std::mem::take(&mut self.fresh);
        match self.found.last_mut() {
            Some((text, _)) if !fresh => text.push_str(character),
            _ => self.found.push((character.into(), (transform.m31, transform.m32))),
        }
        Ok(())
    }
    fn begin_word(&mut self) -> Result<(), OutputError> {
        self.fresh = true;
        Ok(())
    }
    fn end_word(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
    fn end_line(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
}

/// Sums the dimension figures written inside `polygon` (page fractions) of `page` (from 1), in
/// metres. Every whole number of two to five digits counts, so the area should hold only the
/// figures of the walls to be measured.
pub fn dimension_total(document: &Document, page: u32, polygon: &[Spot]) -> Result<f64, String> {
    let mut pieces = Pieces::default();
    pdf_extract::output_doc_page(document, &mut pieces, page).map_err(|e| e.to_string())?;
    let rotation = scan::rotation(document, page);
    let (left, bottom, width, height) = pieces.page;
    let millimetres: u32 = pieces
        .found
        .iter()
        .filter(|(_, (x, y))| {
            let fraction = (((x - left) / width) as f32, (1.0 - (y - bottom) / height) as f32);
            inside(scan::rotate(fraction, rotation), polygon)
        })
        .filter_map(|(text, _)| figure(text))
        .sum();
    Ok(f64::from(millimetres) / 1000.0)
}

/// A dimension such as `1800`; `2260/0` tags, decimals and words are not.
fn figure(text: &str) -> Option<u32> {
    let text = text.trim();
    let digits = (2..=5).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit());
    digits.then(|| text.parse().ok()).flatten()
}

impl Walls {
    pub fn add(&mut self, other: &Walls) {
        for (mine, theirs) in [(&mut self.brick, &other.brick), (&mut self.block, &other.block)] {
            for (&thickness, metres) in theirs {
                *mine.entry(thickness).or_default() += metres;
            }
        }
    }

    /// One row per kind and thickness, named by the code the user gave the kind plus the
    /// thickness (`TNN` and 200 give `TNN200`). A kind without a code keeps `brick` or `block`.
    pub fn rows(&self, brick_code: &str, block_code: &str) -> Vec<(String, f64)> {
        let name = |code: &str, fallback: &str, thickness: u32| {
            format!("{}{thickness}", if code.trim().is_empty() { fallback } else { code.trim() })
        };
        let mut rows = Vec::new();
        for (code, fallback, lengths) in [(brick_code, "ống", &self.brick), (block_code, "block", &self.block)] {
            for (&thickness, &metres) in lengths {
                rows.push((name(code, fallback, thickness), metres));
            }
        }
        rows
    }
}

/// Writes the sheet "data tường": the kind of wall and its length in metres.
pub fn write(rows: &[(String, f64)], output: &std::path::Path) -> Result<(), rust_xlsxwriter::XlsxError> {
    use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder, Workbook};
    let cell = Format::new()
        .set_border(FormatBorder::Thin)
        .set_border_color(Color::RGB(0x999999))
        .set_align(FormatAlign::VerticalCenter);
    let header = cell
        .clone()
        .set_bold()
        .set_align(FormatAlign::Center)
        .set_font_color(Color::White)
        .set_background_color(Color::RGB(0x4F81BD));
    let number = cell.clone().set_num_format("#,##0.00");
    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet.set_name("data tường")?;
    sheet.set_column_width_pixels(0, 120)?;
    sheet.set_column_width_pixels(1, 130)?;
    sheet.write_string_with_format(0, 0, "LK tường", &header)?;
    sheet.write_string_with_format(0, 1, "Chiều dài (m)", &header)?;
    for (i, (name, metres)) in rows.iter().enumerate() {
        sheet.write_string_with_format(i as u32 + 1, 0, name, &cell)?;
        sheet.write_number_with_format(i as u32 + 1, 1, *metres, &number)?;
    }
    workbook.save(output)
}

impl Strokes {
    fn spot(&self, (x, y): (f64, f64)) -> Spot {
        let (left, bottom, width, height) = self.page;
        scan::rotate(
            (((x - left) / width) as f32, (1.0 - (y - bottom) / height) as f32),
            self.rotation,
        )
    }
}

fn inside((x, y): Spot, polygon: &[Spot]) -> bool {
    let next = polygon.iter().cycle().skip(1);
    let crossings = polygon.iter().zip(next).filter(|(a, b)| {
        (a.1 > y) != (b.1 > y) && x < a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0)
    });
    crossings.count() % 2 == 1
}

/// Middle of a line and its direction in degrees, 0 to 180.
fn middle_and_angle(&(a, b): &Line) -> ((f64, f64), f64) {
    let angle = (b.1 - a.1).atan2(b.0 - a.0).to_degrees().rem_euclid(180.0);
    (((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0), angle)
}

fn length(&(a, b): &Line) -> f64 {
    (b.0 - a.0).hypot(b.1 - a.1)
}

/// Chains of points one pitch apart along a horizontal or a vertical line: the hatch lines of
/// one wall piece. Up to two lines may be missing between neighbours, as they are where walls
/// meet. Returns, for each chain, whether it runs along x and the indexes of its points.
fn runs(points: &[(f64, f64)], pitch: f64) -> Vec<(bool, Vec<usize>)> {
    const SIDE: f64 = 0.2;
    const SLACK: f64 = 0.3;
    const MISSING: u32 = 2;
    // Union-find over links along x and, separately, along y.
    let component = |along_x: bool| {
        let mut parent: Vec<usize> = (0..points.len()).collect();
        fn root(parent: &mut [usize], mut i: usize) -> usize {
            while parent[i] != i {
                parent[i] = parent[parent[i]];
                i = parent[i];
            }
            i
        }
        for i in 0..points.len() {
            for j in i + 1..points.len() {
                let (dx, dy) = (points[j].0 - points[i].0, points[j].1 - points[i].1);
                let (step, off) = if along_x { (dx.abs(), dy.abs()) } else { (dy.abs(), dx.abs()) };
                let on_pitch = (1..=MISSING + 1)
                    .any(|k| (step - f64::from(k) * pitch).abs() < SLACK + 0.1 * f64::from(k - 1));
                if off < SIDE && on_pitch {
                    let (a, b) = (root(&mut parent, i), root(&mut parent, j));
                    parent[a] = b;
                }
            }
        }
        (0..points.len()).map(|i| root(&mut parent, i)).collect::<Vec<_>>()
    };
    let (across, down) = (component(true), component(false));
    let size = |ids: &[usize], i: usize| ids.iter().filter(|&&r| r == ids[i]).count();
    // A point where two walls meet belongs to the longer chain only.
    let mut groups = BTreeMap::<(bool, usize), Vec<usize>>::new();
    for i in 0..points.len() {
        let along_x = size(&across, i) >= size(&down, i);
        let id = if along_x { across[i] } else { down[i] };
        groups.entry((along_x, id)).or_default().push(i);
    }
    groups.into_iter().map(|((along_x, _), indexes)| (along_x, indexes)).collect()
}

/// The usual distance from a point to its nearest neighbour: the pitch of the hatching.
fn pitch(points: &[(f64, f64)]) -> Option<f64> {
    let mut nearest: Vec<f64> = points
        .iter()
        .enumerate()
        .filter_map(|(i, p)| {
            points
                .iter()
                .enumerate()
                .filter(|&(j, _)| j != i)
                .map(|(_, q)| (p.0 - q.0).hypot(p.1 - q.1))
                .min_by(f64::total_cmp)
        })
        .collect();
    nearest.sort_by(f64::total_cmp);
    nearest.get(nearest.len() / 2).copied()
}

impl Strokes {
    /// Measures the walls whose hatch lines lie inside `polygon`; an empty polygon is the whole page.
    pub fn measure(&self, polygon: &[Spot]) -> Walls {
        let millimetres = 25.4 / 72.0 * SCALE;
        let mut walls = Walls::default();
        for thickness in THICKNESSES {
            let expected = f64::from(thickness) / millimetres * std::f64::consts::SQRT_2;
            let mut rising = Vec::new();
            let mut falling = Vec::new();
            for line in &self.lines {
                if (length(line) - expected).abs() > expected * LENGTH_TOLERANCE {
                    continue;
                }
                let (middle, angle) = middle_and_angle(line);
                if !polygon.is_empty() && !inside(self.spot(middle), polygon) {
                    continue;
                }
                if (angle - 45.0).abs() <= ANGLE_TOLERANCE {
                    rising.push(middle);
                } else if (angle - 135.0).abs() <= ANGLE_TOLERANCE {
                    falling.push(middle);
                }
            }
            let near = |p: &(f64, f64), others: &[(f64, f64)]| {
                others.iter().any(|q| (p.0 - q.0).hypot(p.1 - q.1) <= CROSSING)
            };
            // Block hatching crosses both ways, so one family stands for the strip; a strip
            // hatched only the other way still counts through its falling lines.
            let mut points: Vec<((f64, f64), bool)> =
                rising.iter().map(|p| (*p, near(p, &falling))).collect();
            points.extend(falling.iter().filter(|p| !near(p, &rising)).map(|p| (*p, false)));
            let spots: Vec<(f64, f64)> = points.iter().map(|(p, _)| *p).collect();
            let Some(pitch) = pitch(&spots) else { continue };
            let strip = f64::from(thickness) / millimetres;
            for (along_x, run) in runs(&spots, pitch) {
                // One line alone is more often a stray cut of other hatching than a wall.
                if run.len() < 2 {
                    continue;
                }
                let block = run.iter().filter(|&&i| points[i].1).count() * 2 > run.len();
                let at = |i: usize| if along_x { spots[i].0 } else { spots[i].1 };
                let first = run.iter().map(|&i| at(i)).fold(f64::MAX, f64::min);
                let last = run.iter().map(|&i| at(i)).fold(f64::MIN, f64::max);
                // The outer lines reach half a thickness past their middles, minus half a pitch.
                let metres = (last - first + strip + pitch / 2.0) * millimetres / 1000.0;
                let into = if block { &mut walls.block } else { &mut walls.brick };
                *into.entry(thickness).or_default() += metres;
            }
        }
        walls
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_are_named_by_code_and_thickness() {
        let mut walls = Walls::default();
        walls.brick.insert(100, 1.5);
        walls.block.insert(200, 2.0);
        let mut more = Walls::default();
        more.brick.insert(100, 0.5);
        walls.add(&more);
        assert_eq!(
            walls.rows("TNT", " "),
            [("TNT100".to_string(), 2.0), ("block200".to_string(), 2.0)]
        );
    }

    #[test]
    fn reads_only_whole_dimension_figures() {
        assert_eq!(figure(" 1800 "), Some(1800));
        assert_eq!(figure("250"), Some(250));
        assert_eq!(figure("5"), None);
        assert_eq!(figure("76.07"), None);
        assert_eq!(figure("CH"), None);
        assert_eq!(figure("123456"), None);
    }

    #[test]
    fn hatch_lines_chain_into_wall_pieces() {
        let mut points: Vec<(f64, f64)> = (0..5).map(|i| (i as f64 * 2.5, 0.0)).collect();
        points.extend((0..3).map(|i| (50.0, 10.0 + i as f64 * 2.5)));
        let mut sizes: Vec<usize> = runs(&points, 2.5).iter().map(|(_, run)| run.len()).collect();
        sizes.sort();
        assert_eq!(sizes, [3, 5]);
    }

    #[test]
    fn pitch_is_the_usual_gap() {
        let points: Vec<(f64, f64)> = (0..10).map(|i| (i as f64 * 2.0, 0.0)).collect();
        assert_eq!(pitch(&points), Some(2.0));
        assert_eq!(pitch(&points[..1]), None);
    }
}

/// Manual check: set TEST_PDF and TEST_PAGE (default 14).
#[cfg(test)]
#[test]
#[ignore]
fn measures_real_plan() {
    let pdf = std::path::PathBuf::from(std::env::var("TEST_PDF").unwrap());
    let page = std::env::var("TEST_PAGE").ok().and_then(|p| p.parse().ok()).unwrap_or(14);
    let document = Document::load(&pdf).unwrap();
    let strokes = strokes(&document, page).unwrap();
    println!("lines {}", strokes.lines.len());
    // TEST_BOX="left,top,right,bottom" as page fractions limits the measure to a rectangle.
    let area: Vec<Spot> = match std::env::var("TEST_BOX") {
        Ok(text) => {
            let n: Vec<f32> = text.split(',').map(|v| v.parse().unwrap()).collect();
            vec![(n[0], n[1]), (n[2], n[1]), (n[2], n[3]), (n[0], n[3])]
        }
        Err(_) => Vec::new(),
    };
    println!("{:?}", strokes.measure(&area));
    if !area.is_empty() {
        println!("figures {:?} m", dimension_total(&document, page, &area));
    }
}
