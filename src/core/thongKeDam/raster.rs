//! Reads schedule tables that are pictures in the PDF: ruling lines are found in the rendered
//! page, numbers are matched glyph by glyph, member names are read by OCR.

use crate::core::ocr::{Grey, Ocr, Word};
use crate::core::thongKeDam::table::{Area, Row, VALUE_COUNT};
use eframe::egui::ColorImage;
use pdf_extract::Document;
use std::io::Cursor;
use std::rc::Rc;

/// Long side the page must be rendered at; the pixel sizes below assume it.
pub const SIDE: f32 = 8000.0;

/// Pixels darker than this belong to a ruling or a character.
const INK: u8 = 180;
/// Stricter, so that neighbouring characters do not run into one blot.
const CHARACTER: u8 = 120;
/// A horizontal ruling is at least this long; bar drawings are far shorter.
const LONG_RUN: usize = 660;
/// Borders of the ten columns of a table.
const BORDERS: usize = 11;
/// Column positions.
const NAME: usize = 0;
const MARK: usize = 1;
const SHAPE: usize = 2;
const DIAMETER: usize = 3;

/// Whether the page (number from 1) places any sizeable picture. Rendering a page to look for
/// tables takes seconds, so pages without one are not looked at.
pub fn has_pictures(document: &Document, number: u32) -> bool {
    let Some(&page) = document.get_pages().get(&number) else {
        return false;
    };
    let Ok((own, inherited)) = document.get_page_resources(page) else {
        return false;
    };
    let inherited = inherited.into_iter().filter_map(|id| document.get_dictionary(id).ok());
    own.into_iter().chain(inherited).any(|resources| {
        let objects = resources
            .get(b"XObject")
            .and_then(|o| document.dereference(o))
            .and_then(|(_, o)| o.as_dict());
        objects.is_ok_and(|objects| {
            objects.iter().any(|(_, object)| {
                let stream = document.dereference(object).and_then(|(_, o)| o.as_stream());
                // CAD exports are full of tiny images used as fills; tables are far larger.
                stream.is_ok_and(|s| {
                    let side = |key: &[u8]| s.dict.get(key).and_then(|v| v.as_i64()).unwrap_or(0);
                    side(b"Width") >= 500 && side(b"Height") >= 500
                })
            })
        })
    })
}

pub fn grey(image: &ColorImage) -> Grey {
    Grey {
        width: image.size[0],
        height: image.size[1],
        pixels: image.pixels.iter().map(|p| p.r().min(p.g()).min(p.b())).collect(),
    }
}

/// Decodes a rendered page straight to grey: at `SIDE` a colour copy would be 200 MB.
pub fn grey_png(png: &[u8]) -> Result<Grey, String> {
    let mut decoder = png::Decoder::new(Cursor::new(png));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let (width, height) = (reader.info().width as usize, reader.info().height as usize);
    let channels = reader.output_color_type().0.samples();
    let mut pixels = Vec::with_capacity(width * height);
    while let Some(row) = reader.next_row().map_err(|e| e.to_string())? {
        let darkest = |p: &[u8]| p.iter().take(3).copied().min().unwrap_or(255);
        pixels.extend(row.data().chunks(channels).map(darkest));
    }
    Ok(Grey {
        width,
        height,
        pixels,
    })
}

impl Grey {
    fn ink(&self, x: usize, y: usize) -> bool {
        self.pixels[y * self.width + x] < INK
    }

    fn character(&self, x: usize, y: usize) -> bool {
        self.pixels[y * self.width + x] < CHARACTER
    }

    /// The rectangle `x0..x1`, `y0..y1`.
    fn cut(&self, x0: usize, y0: usize, x1: usize, y1: usize) -> Grey {
        let mut pixels = Vec::with_capacity((x1 - x0) * (y1 - y0));
        for y in y0..y1 {
            pixels.extend_from_slice(&self.pixels[y * self.width + x0..y * self.width + x1]);
        }
        Grey {
            width: x1 - x0,
            height: y1 - y0,
            pixels,
        }
    }

    /// A quarter turn clockwise (text written bottom-to-top becomes upright), enlarged `zoom`
    /// times on a white margin, which the OCR engine needs around small text.
    fn upright(&self, zoom: usize) -> Grey {
        let margin = 20;
        let width = self.height * zoom + 2 * margin;
        let height = self.width * zoom + 2 * margin;
        let mut pixels = vec![255; width * height];
        for y in margin..height - margin {
            for x in margin..width - margin {
                let (u, v) = ((x - margin) / zoom, (y - margin) / zoom);
                pixels[y * width + x] = self.pixels[(self.height - 1 - u) * self.width + v];
            }
        }
        Grey {
            width,
            height,
            pixels,
        }
    }
}

impl Grey {
    /// The topmost line of text, cut close to its ink.
    fn first_line(&self) -> Option<Grey> {
        let inked = |y: usize| (0..self.width).any(|x| self.character(x, y));
        let top = (0..self.height).find(|&y| inked(y))?;
        let bottom = (top..self.height).find(|&y| !inked(y)).unwrap_or(self.height);
        let used = |x: usize| (top..bottom).any(|y| self.character(x, y));
        let left = (0..self.width).find(|&x| used(x))?;
        let right = (0..self.width).rfind(|&x| used(x))? + 1;
        Some(self.cut(left, top, right, bottom))
    }

    /// `zoom` times larger on a white margin.
    fn enlarged(&self, zoom: usize) -> Grey {
        let margin = 40;
        let width = (self.width * zoom + 2 * margin).max(200);
        let height = (self.height * zoom + 2 * margin).max(100);
        let mut pixels = vec![255; width * height];
        for y in 0..self.height * zoom {
            for x in 0..self.width * zoom {
                pixels[(y + margin) * width + x + margin] =
                    self.pixels[y / zoom * self.width + x / zoom];
            }
        }
        Grey {
            width,
            height,
            pixels,
        }
    }
}

/// A horizontal ruling.
#[derive(Clone, Copy)]
struct Line {
    y: usize,
    left: usize,
    right: usize,
}

pub struct Grid {
    columns: [usize; BORDERS],
    lines: Vec<Line>,
}

impl Grid {
    /// Heights of the rulings that cross the middle of a column, top to bottom.
    fn borders(&self, column: usize) -> Vec<usize> {
        let x = (self.columns[column] + self.columns[column + 1]) / 2;
        let crossing = self.lines.iter().filter(|l| l.left <= x && x <= l.right);
        crossing.map(|l| l.y).collect()
    }
}

fn horizontal_lines(page: &Grey) -> Vec<Line> {
    let mut lines: Vec<(Line, usize)> = Vec::new();
    for y in 0..page.height {
        let mut start = None;
        for x in 0..=page.width {
            if x < page.width && page.ink(x, y) {
                start.get_or_insert(x);
                continue;
            }
            let Some(left) = start.take() else { continue };
            if x - left < LONG_RUN {
                continue;
            }
            // A ruling a few pixels thick is one line.
            let same = lines.iter_mut().rev().find(|(l, last)| {
                y - *last <= 1 && l.left.abs_diff(left) < 8 && l.right.abs_diff(x) < 8
            });
            match same {
                Some((_, last)) => *last = y,
                None => lines.push((Line { y, left, right: x }, y)),
            }
        }
    }
    lines.into_iter().map(|(line, _)| line).collect()
}

/// X positions between `left` and `right` that are mostly ink from `top` to `bottom`.
fn vertical_rulings(page: &Grey, left: usize, right: usize, top: usize, bottom: usize) -> Vec<usize> {
    let mut found: Vec<usize> = Vec::new();
    let mut previous = 0;
    for x in left.saturating_sub(3)..(right + 3).min(page.width) {
        let ink = (top..bottom).filter(|&y| page.ink(x, y)).count();
        if ink * 10 < (bottom - top) * 7 {
            continue;
        }
        if found.is_empty() || x > previous + 2 {
            found.push(x);
        }
        previous = x;
    }
    found
}

/// The ten-column tables of a page.
pub fn tables(page: &Grey) -> Vec<Grid> {
    let mut groups: Vec<Vec<Line>> = Vec::new();
    // Lines of one table end at the same x and follow each other closely.
    for line in horizontal_lines(page) {
        let group = groups.iter_mut().find(|g| {
            let last = g[g.len() - 1];
            last.right.abs_diff(line.right) < 8 && line.y - last.y < 400
        });
        match group {
            Some(group) => group.push(line),
            None => groups.push(vec![line]),
        }
    }
    let mut grids = Vec::new();
    for lines in groups.into_iter().filter(|g| g.len() >= 3) {
        let left = lines.iter().map(|l| l.left).min().unwrap_or(0);
        let right = lines.iter().map(|l| l.right).max().unwrap_or(0);
        let (top, bottom) = (lines[0].y, lines[lines.len() - 1].y);
        let rulings = vertical_rulings(page, left, right, top, bottom);
        if let Ok(columns) = rulings.try_into() {
            grids.push(Grid { columns, lines });
        }
    }
    grids.sort_by_key(|g| g.columns[0]);
    grids
}

/// A connected blot of ink.
#[derive(Clone, Copy, Debug)]
struct Blot {
    left: usize,
    top: usize,
    right: usize,
    bottom: usize,
}

/// The characters inside a cell, left to right.
fn blots(page: &Grey, x0: usize, y0: usize, x1: usize, y1: usize) -> Vec<Blot> {
    let (width, height) = (x1 - x0, y1 - y0);
    let mut seen = vec![false; width * height];
    let mut found = Vec::new();
    for start in 0..width * height {
        if seen[start] || !page.character(x0 + start % width, y0 + start / width) {
            continue;
        }
        seen[start] = true;
        let mut stack = vec![start];
        let mut blot = Blot {
            left: usize::MAX,
            top: usize::MAX,
            right: 0,
            bottom: 0,
        };
        while let Some(at) = stack.pop() {
            let (x, y) = (at % width, at / width);
            blot.left = blot.left.min(x0 + x);
            blot.right = blot.right.max(x0 + x + 1);
            blot.top = blot.top.min(y0 + y);
            blot.bottom = blot.bottom.max(y0 + y + 1);
            for ny in y.saturating_sub(1)..(y + 2).min(height) {
                for nx in x.saturating_sub(1)..(x + 2).min(width) {
                    let next = ny * width + nx;
                    if !seen[next] && page.character(x0 + nx, y0 + ny) {
                        seen[next] = true;
                        stack.push(next);
                    }
                }
            }
        }
        found.push(blot);
    }
    found.sort_by_key(|b| b.left);
    found
}

/// Width one digit takes, relative to its height. The rotated names are set narrower than the
/// number cells.
const NUMBER_PITCH: f32 = 0.73;
const NAME_PITCH: f32 = 0.62;

/// A blot much wider than a digit is several touching.
fn split(blot: Blot, pitch: f32) -> Vec<Blot> {
    let (width, height) = (blot.right - blot.left, blot.bottom - blot.top);
    // Points and dashes are flat; only digit-high blots are split.
    let count = if height >= 13 && width * 10 > height * 9 {
        (width as f32 / (height as f32 * pitch)).round().max(1.0) as usize
    } else {
        1
    };
    (0..count)
        .map(|i| Blot {
            left: blot.left + width * i / count,
            right: blot.left + width * (i + 1) / count,
            ..blot
        })
        .collect()
}

const SAMPLE: (usize, usize) = (10, 15);
/// Darkness of a character on a fixed grid, its width relative to its height, and its loops.
const FEATURES: usize = SAMPLE.0 * SAMPLE.1 + 2;
type Shape = [f32; FEATURES];

/// Background areas shut in by the character: "8" has two, "6" one, "5" none. These tell apart
/// digits whose darkness on the grid is nearly the same.
fn loops(page: &Grey, blot: Blot) -> usize {
    let (width, height) = (blot.right - blot.left, blot.bottom - blot.top);
    let open = |at: usize| {
        page.pixels[(blot.top + at / width) * page.width + blot.left + at % width] >= CHARACTER
    };
    let mut seen = vec![false; width * height];
    let mut found = 0;
    for start in 0..width * height {
        if seen[start] || !open(start) {
            continue;
        }
        seen[start] = true;
        let mut stack = vec![start];
        let (mut size, mut outside) = (0, false);
        while let Some(at) = stack.pop() {
            let (x, y) = (at % width, at / width);
            size += 1;
            outside |= x == 0 || y == 0 || x + 1 == width || y + 1 == height;
            let neighbours = [
                (x > 0).then(|| at - 1),
                (x + 1 < width).then(|| at + 1),
                (y > 0).then(|| at - width),
                (y + 1 < height).then(|| at + width),
            ];
            for next in neighbours.into_iter().flatten() {
                if !seen[next] && open(next) {
                    seen[next] = true;
                    stack.push(next);
                }
            }
        }
        // A pixel or two enclosed is noise of the rendering.
        found += usize::from(!outside && size > 2);
    }
    found
}

fn shape(page: &Grey, blot: Blot) -> Shape {
    let (width, height) = (blot.right - blot.left, blot.bottom - blot.top);
    let mut out = [0.0; FEATURES];
    for row in 0..SAMPLE.1 {
        for column in 0..SAMPLE.0 {
            // Average 3x3 points of the part of the character this square covers.
            let mut sum = 0.0;
            for i in 0..9 {
                let fx = (column as f32 + (i % 3) as f32 / 3.0 + 0.17) / SAMPLE.0 as f32;
                let fy = (row as f32 + (i / 3) as f32 / 3.0 + 0.17) / SAMPLE.1 as f32;
                let x = blot.left + (fx * width as f32) as usize;
                let y = blot.top + (fy * height as f32) as usize;
                sum += 1.0 - page.pixels[y * page.width + x] as f32 / 255.0;
            }
            out[row * SAMPLE.0 + column] = sum / 9.0;
        }
    }
    // Weighted so that a narrow "1" cannot pass for a wide digit.
    out[SAMPLE.0 * SAMPLE.1] = 6.0 * width as f32 / height as f32;
    out[SAMPLE.0 * SAMPLE.1 + 1] = 2.0 * loops(page, blot) as f32;
    out
}

/// A numeric cell: its characters, a decimal point being `None`.
type Glyphs = Vec<Option<Shape>>;

fn glyphs(page: &Grey, x0: usize, y0: usize, x1: usize, y1: usize) -> Glyphs {
    let blots: Vec<Blot> = blots(page, x0, y0, x1, y1)
        .into_iter()
        .flat_map(|blot| split(blot, NUMBER_PITCH))
        .collect();
    let tallest = blots.iter().map(|b| b.bottom - b.top).max().unwrap_or(0);
    blots
        .into_iter()
        .map(|b| ((b.bottom - b.top) * 2 >= tallest).then(|| shape(page, b)))
        .collect()
}

/// What each digit looks like in this document, learnt from the cells the OCR read whole.
#[derive(Default)]
pub struct Digits {
    sum: Vec<Shape>,
    count: [u32; 10],
}

impl Digits {
    /// Learns from `text` when it has exactly one character per glyph, points matching points.
    fn learn(&mut self, glyphs: &Glyphs, text: &str) {
        let fits = text.chars().count() == glyphs.len()
            && text.chars().zip(glyphs).all(|(c, g)| match g {
                Some(_) => c.is_ascii_digit(),
                None => c == '.',
            });
        if !fits {
            return;
        }
        self.sum.resize(10, [0.0; FEATURES]);
        for (c, glyph) in text.chars().zip(glyphs) {
            if let (Some(digit), Some(glyph)) = (c.to_digit(10), glyph) {
                let digit = digit as usize;
                self.sum[digit].iter_mut().zip(glyph).for_each(|(s, v)| *s += v);
                self.count[digit] += 1;
            }
        }
    }

    fn digit(&self, glyph: &Shape) -> Option<char> {
        let distance = |digit: usize| {
            let n = self.count[digit] as f32;
            let pairs = self.sum[digit].iter().zip(glyph);
            pairs.map(|(s, v)| (s / n - v).powi(2)).sum::<f32>()
        };
        (0..10)
            .filter(|&d| self.count[d] > 0)
            .min_by(|&a, &b| distance(a).total_cmp(&distance(b)))
            .and_then(|d| char::from_digit(d as u32, 10))
    }

    fn read(&self, glyphs: &Glyphs) -> String {
        glyphs
            .iter()
            .map(|g| match g {
                Some(shape) => self.digit(shape).unwrap_or('?'),
                None => '.',
            })
            .collect()
    }
}

/// A row whose numbers are not yet recognised.
struct Pending {
    member: Option<Rc<Name>>,
    mark: Glyphs,
    values: [Glyphs; VALUE_COUNT],
    shape: Area,
}

/// The member name of a cell: its first text line and what the OCR made of it.
struct Name {
    line: Option<Grey>,
    ocr: String,
}

impl Name {
    fn read(&self, digits: &Digits) -> String {
        let code = self.line.as_ref().map(|line| code_name(line, digits));
        match code {
            // Beam codes are read glyph by glyph; the OCR often drops parts of them.
            Some(code) if code.starts_with(['D', '(']) && !self.ocr.starts_with('T') => code,
            _ => self.ocr.clone(),
        }
    }
}

/// Mean darkness of a part of a character, in grid squares.
fn dark(shape: &Shape, columns: std::ops::Range<usize>, rows: std::ops::Range<usize>) -> f32 {
    let count = (columns.len() * rows.len()) as f32;
    let squares = rows.flat_map(|y| columns.clone().map(move |x| shape[y * SAMPLE.0 + x]));
    squares.sum::<f32>() / count
}

/// Which of the letters of a beam code prefix this is, if any. `first` is the start of a name.
fn letter(shape: &Shape, first: bool) -> Option<char> {
    // Where the ink of a grid row is centred, 0 left to 1 right.
    let centre = |row: usize| {
        let ink: f32 = (0..SAMPLE.0).map(|x| dark(shape, x..x + 1, row..row + 1)).sum();
        let moment: f32 = (0..SAMPLE.0)
            .map(|x| dark(shape, x..x + 1, row..row + 1) * (x as f32 + 0.5))
            .sum();
        moment / ink.max(0.01) / SAMPLE.0 as f32
    };
    let stem = dark(shape, 0..2, 2..13);
    if first {
        // A "D" has square corners on the left, a "0" round ones.
        let corners = dark(shape, 0..2, 0..2).min(dark(shape, 0..2, 13..15));
        return (stem > 0.55 && corners > 0.4).then_some('D');
    }
    if dark(shape, 0..2, 5..10) > 0.45 && dark(shape, 7..10, 6..9) < 0.15 {
        return Some('C');
    }
    // A "T" has a straight stem in the middle, a "7" a slanted one.
    let top = dark(shape, 0..10, 0..2) > 0.45 && stem < 0.2;
    (top && (centre(5) - centre(13)).abs() < 0.08).then_some('T')
}

/// Separates a dash stuck to the right of a character: a long thin tail at mid height.
fn cut_dash(line: &Grey, blot: Blot, capital: usize) -> Vec<Blot> {
    let rows = |x: usize| {
        let ys = (blot.top..blot.bottom).filter(move |&y| line.character(x, y));
        ys.fold(None, |span: Option<(usize, usize)>, y| {
            Some((span.map_or(y, |s| s.0), y + 1))
        })
    };
    let thin = |x: usize| rows(x).is_some_and(|(top, bottom)| (bottom - top) * 4 < capital);
    let start = (blot.left..blot.right).rev().take_while(|&x| thin(x)).last();
    let height = blot.bottom - blot.top;
    // The tail of a "4" is far shorter than a dash; the bars of "2" and "7" are not mid height.
    match start.and_then(|x| Some((x, rows(blot.right - 1)?))) {
        Some((x, (top, bottom)))
            if height * 2 > capital
                && x > blot.left
                && (blot.right - x) * 10 >= capital * 3
                && (top - blot.top) * 3 > height
                && (blot.bottom - bottom) * 4 > height =>
        {
            let dash = Blot {
                left: x,
                top,
                right: blot.right,
                bottom,
            };
            vec![Blot { right: x, ..blot }, dash]
        }
        _ => vec![blot],
    }
}

/// Reads a line such as `(D7.92-D,DCT7.10-D)` or `D7(91,85)-D`.
fn code_name(line: &Grey, digits: &Digits) -> String {
    let mut blots = blots(line, 0, 0, line.width, line.height);
    let mut heights: Vec<usize> = blots.iter().map(|b| b.bottom - b.top).collect();
    heights.sort_unstable();
    // Digits and capitals are the most common height; points and dashes are far lower.
    let Some(&capital) = heights.get(heights.len() * 6 / 10) else {
        return String::new();
    };
    let baseline = {
        let mut bottoms: Vec<usize> = blots.iter().map(|b| b.bottom).collect();
        bottoms.sort_unstable();
        bottoms[bottoms.len() / 2]
    };
    blots = blots
        .into_iter()
        .flat_map(|blot| cut_dash(line, blot, capital))
        .flat_map(|blot| split(blot, NAME_PITCH))
        .collect();
    let mut name = String::new();
    for blot in blots {
        let (width, height) = (blot.right - blot.left, blot.bottom - blot.top);
        let next = if height * 2 < capital {
            if blot.bottom + capital / 5 < baseline {
                '-'
            } else {
                // Points and commas look alike at this size, so their place decides: commas
                // separate the numbers of a group such as `D7.(74,75)` and whole names.
                let grouped = name.find('(').is_some_and(|at| at > 0) && !name.contains(')');
                match name.chars().last() {
                    Some(',' | '.' | '(') => continue,
                    Some('D') => ',',
                    _ if grouped => ',',
                    _ => '.',
                }
            }
        } else if height * 100 > capital * 112 && width * 2 < capital {
            // A parenthesis bulges to the left or to the right in the middle.
            let ink = |y: usize| {
                let xs: Vec<usize> = (blot.left..blot.right).filter(|&x| line.ink(x, y)).collect();
                xs.iter().sum::<usize>() * 10 / xs.len().max(1)
            };
            if ink((blot.top + blot.bottom) / 2) < ink(blot.top + 1) {
                '('
            } else {
                ')'
            }
        } else {
            let shape = shape(line, blot);
            let previous = name.chars().last();
            let letter = match previous {
                // Every name ends in "-D"; elsewhere inside a list the numbers start items.
                Some('-') => Some('D'),
                None | Some('(' | ',') => letter(&shape, true),
                Some('D' | 'C') => letter(&shape, false),
                _ => None,
            };
            letter.or_else(|| digits.digit(&shape)).unwrap_or('?')
        };
        name.push(next);
    }
    // A "(" touching its neighbour can be lost; a closing one says where it belongs.
    if name.contains(')') && !name.contains('(') {
        if let Some(point) = name.find('.') {
            name.insert(point + 1, '(');
            let (head, list) = name.split_at(point + 2);
            name = format!("{head}{}", list.replacen('.', ",", 1));
        }
    }
    name
}

fn pending_rows(page: &Grey, grid: &Grid, ocr: &Ocr, digits: &mut Digits) -> Result<Vec<Pending>, String> {
    let c = grid.columns;
    // The OCR reads long numbers well but skips lone digits: good enough to learn from.
    let (top, bottom) = (grid.lines[0].y, grid.lines[grid.lines.len() - 1].y);
    let words = ocr.words(&page.cut(c[0], top, c[BORDERS - 1], bottom))?;
    // Stay inside the borders of a cell.
    let inside = 6;
    let numbers = |column: usize, above: usize, below: usize| {
        glyphs(page, c[column] + 3, above + inside, c[column + 1] - 2, below - inside)
    };
    let word_in = |column: usize, above: usize, below: usize| -> String {
        let mut inside: Vec<&Word> = words
            .iter()
            .filter(|w| {
                let (x, y) = (w.x + c[0] as f32, w.y + top as f32);
                x > c[column] as f32
                    && x < c[column + 1] as f32
                    && y > above as f32
                    && y < below as f32
            })
            .collect();
        inside.sort_by(|a, b| a.x.total_cmp(&b.x));
        inside.iter().map(|w| w.text.as_str()).collect()
    };

    let mut names: Vec<((usize, usize), Rc<Name>)> = Vec::new();
    for cell in grid.borders(NAME).windows(2).skip(1) {
        let (above, below) = (cell[0], cell[1]);
        let line = page
            .cut(c[NAME] + inside, above + inside, c[NAME + 1] - inside, below - inside)
            .upright(1)
            .first_line();
        // The OCR is the fallback for names that are not beam codes, e.g. slab layers.
        let words = match &line {
            Some(line) => ocr.words(&line.enlarged(2))?,
            None => Vec::new(),
        };
        let text: String = words.into_iter().map(|w| w.text).collect();
        names.push(((above, below), Rc::new(Name { line, ocr: text })));
    }

    let mut rows = Vec::new();
    for cell in grid.borders(MARK).windows(2).skip(1) {
        let (above, below) = (cell[0], cell[1]);
        let mark = numbers(MARK, above, below);
        if mark.is_empty() {
            continue;
        }
        let values: [Glyphs; VALUE_COUNT] =
            std::array::from_fn(|i| numbers(DIAMETER + i, above, below));
        for (i, value) in values.iter().enumerate() {
            digits.learn(value, &word_in(DIAMETER + i, above, below));
        }
        let middle = (above + below) / 2;
        let member = names
            .iter()
            .find(|((from, to), _)| *from < middle && middle < *to)
            .map(|(_, name)| name.clone());
        let x = |x: usize| x as f32 / page.width as f32;
        let y = |y: usize| y as f32 / page.height as f32;
        rows.push(Pending {
            member,
            mark,
            values,
            shape: Area {
                left: x(c[SHAPE]),
                top: y(above),
                right: x(c[SHAPE + 1]),
                bottom: y(below),
            },
        });
    }
    Ok(rows)
}

/// The rows of every table of a page rendered at `SIDE`. `digits` keeps what was learnt,
/// so later pages benefit from earlier ones. The dimensions in the shape cells are not read.
pub fn rows(page: &Grey, grids: &[Grid], ocr: &Ocr, digits: &mut Digits) -> Result<Vec<Row>, String> {
    let mut pending = Vec::new();
    for grid in grids {
        pending.extend(pending_rows(page, grid, ocr, digits)?);
    }
    Ok(pending
        .into_iter()
        .map(|row| Row {
            member: row.member.map(|name| name.read(digits)).unwrap_or_default(),
            mark: digits.read(&row.mark),
            dimensions: Vec::new(),
            values: std::array::from_fn(|i| digits.read(&row.values[i])),
            shape: row.shape,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fill(page: &mut Grey, x0: usize, y0: usize, x1: usize, y1: usize) {
        for y in y0..y1 {
            page.pixels[y * page.width + x0..y * page.width + x1].fill(0);
        }
    }

    #[test]
    fn finds_a_ruled_table_and_its_cells() {
        let mut page = Grey {
            width: 1000,
            height: 400,
            pixels: vec![255; 1000 * 400],
        };
        let columns: Vec<usize> = (0..BORDERS).map(|i| 50 + 80 * i).collect();
        for &x in &columns {
            fill(&mut page, x, 20, x + 2, 222);
        }
        // Header, then two rows sharing one name cell.
        for y in [20, 80, 220] {
            fill(&mut page, 50, y, 852, y + 2);
        }
        fill(&mut page, 130, 150, 852, 152);
        // A bar drawing: too short to be a ruling.
        fill(&mut page, 230, 110, 270, 112);

        let grids = tables(&page);
        assert_eq!(grids.len(), 1);
        assert_eq!(grids[0].columns.to_vec(), columns);
        assert_eq!(grids[0].borders(MARK), [20, 80, 150, 220]);
        assert_eq!(grids[0].borders(NAME), [20, 80, 220]);
    }

    #[test]
    fn reads_a_beam_code_glyph_by_glyph() {
        let mut page = Grey {
            width: 200,
            height: 30,
            pixels: vec![255; 6000],
        };
        // Squares stand for "D", narrow bars for "1".
        fill(&mut page, 10, 5, 22, 25);
        fill(&mut page, 30, 5, 34, 25);
        fill(&mut page, 40, 22, 43, 25);
        fill(&mut page, 50, 5, 54, 25);
        fill(&mut page, 60, 14, 68, 17);
        fill(&mut page, 80, 5, 92, 25);
        let mut digits = Digits::default();
        digits.learn(&glyphs(&page, 28, 0, 36, 30), "1");
        assert_eq!(code_name(&page, &digits), "D1.1-D");
    }

    #[test]
    fn counts_the_loops_of_a_character() {
        let mut page = Grey {
            width: 20,
            height: 30,
            pixels: vec![255; 600],
        };
        // A frame with a bar across it, like an "8".
        for (x0, y0, x1, y1) in [(2, 2, 4, 26), (14, 2, 16, 26), (2, 2, 16, 4), (2, 13, 16, 15), (2, 24, 16, 26)] {
            fill(&mut page, x0, y0, x1, y1);
        }
        let blot = Blot { left: 2, top: 2, right: 16, bottom: 26 };
        assert_eq!(loops(&page, blot), 2);
    }

    #[test]
    fn learns_digits_and_reads_them_back() {
        let mut page = Grey {
            width: 100,
            height: 30,
            pixels: vec![255; 3000],
        };
        // A narrow bar for "1", a square for "0", then a point.
        fill(&mut page, 10, 5, 14, 25);
        fill(&mut page, 20, 5, 32, 25);
        fill(&mut page, 40, 22, 43, 25);
        let cell = glyphs(&page, 0, 0, 100, 30);
        let mut digits = Digits::default();
        digits.learn(&cell, "10"); // one character short: ignored
        assert_eq!(digits.read(&cell), "??.");
        digits.learn(&cell, "10.");
        assert_eq!(digits.read(&cell), "10.");
    }
}

#[cfg(test)]
mod real {
    use super::*;

    /// Manual check against a real file: set TEST_PDF and run with `--ignored`.
    #[test]
    #[ignore]
    fn reads_real_pictures() {
        let path = std::path::PathBuf::from(std::env::var("TEST_PDF").unwrap());
        let mut renderer = crate::core::pdf::Renderer::default();
        let (ocr, mut digits) = (Ocr::new().unwrap(), Digits::default());
        let (mut total, mut wrong) = (0, 0);
        let mut names = std::collections::BTreeSet::new();
        for number in 45..=57 {
            let start = std::time::Instant::now();
            let page = grey_png(&renderer.png(&path, number - 1, SIDE).unwrap()).unwrap();
            let grids = tables(&page);
            let rows = rows(&page, &grids, &ocr, &mut digits).unwrap();
            let mut here = 0;
            for row in &rows {
                names.insert(row.member.clone());
                if !crate::core::thongKeDam::export::consistent(&row.values) {
                    here += 1;
                    if here <= 4 {
                        println!("  bad {} #{} {:?}", row.member, row.mark, row.values);
                    }
                }
            }
            println!("page {number}: {} tables {} rows {here} bad {:?}", grids.len(), rows.len(), start.elapsed());
            total += rows.len();
            wrong += here;
        }
        println!("total {total} bad {wrong}; samples {:?}", digits.count);
        println!("{names:?}");
    }
}
