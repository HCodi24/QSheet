//! Reads the rebar schedule tables of a page from its text and ruling lines.

use pdf_extract::{
    ColorSpace, Document, MediaBox, OutputDev, OutputError, Path, PathOp, Transform,
};

/// Columns of a schedule table, left to right.
const NAME: usize = 0;
const MARK: usize = 1;
const SHAPE: usize = 2;
const DIAMETER: usize = 3;
const COLUMN_COUNT: usize = 10;

/// Values of a row right of the shape cell: Ø, length, members, bars per member,
/// bars in total, total length, total weight.
pub const VALUE_COUNT: usize = COLUMN_COUNT - DIAMETER;

/// A rectangle as fractions of the page size from its top-left corner.
#[derive(Debug, Clone, Copy)]
pub struct Area {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

#[derive(Debug, Clone)]
pub struct Row {
    /// Member as written in the table, e.g. `D3.1.D1`.
    pub member: String,
    /// Bar mark, e.g. `3` or `1.2`.
    pub mark: String,
    /// Dimensions written in the shape cell, left to right.
    pub dimensions: Vec<String>,
    /// Empty when the cell holds no text.
    pub values: [String; VALUE_COUNT],
    /// The shape drawing.
    pub shape: Area,
}

/// How every schedule title starts, before the floor or member type.
pub const TITLE: &str = "BẢNG THỐNG KÊ CỐT THÉP";

pub struct Schedule {
    /// E.g. `BẢNG THỐNG KÊ CỐT THÉP TẦNG 02`; empty when the page shows none.
    pub title: String,
    /// Rows of every table on the page.
    pub rows: Vec<Row>,
}

/// Reads the schedule of a page (number from 1).
pub fn read_page(document: &Document, number: u32) -> Result<Schedule, String> {
    let mut sheet = Sheet::default();
    pdf_extract::output_doc_page(document, &mut sheet, number).map_err(|e| e.to_string())?;
    // All rulings are known only now.
    sheet.join_pieces();
    let title = sheet
        .pieces
        .iter()
        .map(|p| p.text.trim())
        .find(|text| text.starts_with(TITLE));
    Ok(Schedule {
        title: title.unwrap_or_default().into(),
        rows: sheet.rows(),
    })
}

/// One drawing operation of text; cells are often written as several of these.
struct Piece {
    start: (f64, f64),
    last: (f64, f64),
    /// Advance of the last character, in character sizes.
    advance: f64,
    /// Unit vector of the writing direction, and the character size.
    along: (f64, f64),
    size: f64,
    text: String,
}

/// A horizontal or vertical ruling: its fixed coordinate and the span it covers.
#[derive(Clone, Copy)]
struct Line {
    at: f64,
    from: f64,
    to: f64,
}

#[derive(Default)]
struct Sheet {
    pieces: Vec<Piece>,
    horizontal: Vec<Line>,
    vertical: Vec<Line>,
    /// Lower-left corner, width and height of the page.
    page: (f64, f64, f64, f64),
    /// The next character starts a new drawing operation.
    new_piece: bool,
}

/// Coordinates closer than this are the same ruling.
const SAME: f64 = 0.5;

/// Sorted positions of the rulings that cross `through`.
fn crossing(lines: &[Line], through: f64) -> Vec<f64> {
    let mut at: Vec<f64> = lines
        .iter()
        .filter(|l| l.from - SAME <= through && through <= l.to + SAME)
        .map(|l| l.at)
        .collect();
    at.sort_by(f64::total_cmp);
    at.dedup_by(|a, b| (*a - *b).abs() < SAME);
    at
}

/// A bar mark is a number such as `3`, or a dotted one such as `1.10`.
fn is_mark(text: &str) -> bool {
    text.split('.').all(|part| part.parse::<u32>().is_ok())
}

/// Where a piece would be continued: one advance after its last character.
fn continues(piece: &Piece, next: (f64, f64)) -> bool {
    let (dx, dy) = (next.0 - piece.last.0, next.1 - piece.last.1);
    let along = (dx * piece.along.0 + dy * piece.along.1) / piece.size;
    let across = (dy * piece.along.0 - dx * piece.along.1) / piece.size;
    (along - piece.advance).abs() < 0.15 && across.abs() < 0.1
}

impl Sheet {
    /// Joins pieces that continue each other, but never across a vertical ruling: wide numbers
    /// of neighbouring cells can look exactly like one text.
    fn join_pieces(&mut self) {
        let mut joined: Vec<Piece> = Vec::new();
        for piece in std::mem::take(&mut self.pieces) {
            let ruled = |from: (f64, f64)| {
                self.vertical.iter().any(|l| {
                    from.0 < l.at
                        && l.at <= piece.start.0 + SAME
                        && l.from <= piece.start.1
                        && piece.start.1 <= l.to
                })
            };
            match joined.last_mut() {
                Some(last) if continues(last, piece.start) && !ruled(last.start) => {
                    last.text += &piece.text;
                    last.last = piece.last;
                    last.advance = piece.advance;
                }
                _ => joined.push(piece),
            }
        }
        self.pieces = joined;
    }

    fn rows(&self) -> Vec<Row> {
        // Each table has one "TÊN CẤU KIỆN" header, whose first line is "TÊN".
        self.pieces
            .iter()
            .filter(|p| p.text.trim() == "TÊN")
            .flat_map(|header| self.table_rows(header.start))
            .collect()
    }

    /// Column borders of the table whose header starts at `header`.
    fn columns(&self, header: (f64, f64)) -> Option<[f64; COLUMN_COUNT + 1]> {
        // Vertical rulings are drawn cell by cell: look at the band holding the first data rows.
        let (low, high) = (header.1 - 90.0, header.1 - 35.0);
        let mut at: Vec<f64> = self
            .vertical
            .iter()
            .filter(|l| l.from < high && l.to > low)
            .map(|l| l.at)
            .collect();
        at.sort_by(f64::total_cmp);
        at.dedup_by(|a, b| (*a - *b).abs() < SAME);
        let left = at.iter().rposition(|&x| x <= header.0)?;
        at.get(left..left + COLUMN_COUNT + 1)?.try_into().ok()
    }

    fn table_rows(&self, header: (f64, f64)) -> Vec<Row> {
        let Some(columns) = self.columns(header) else {
            return Vec::new();
        };
        let middle = |column: usize| (columns[column] + columns[column + 1]) / 2.0;
        let row_borders = crossing(&self.horizontal, middle(MARK));
        let name_borders = crossing(&self.horizontal, middle(NAME));

        let mut rows = Vec::new();
        // Top to bottom; PDF y grows upwards.
        for pair in row_borders.windows(2).rev() {
            let (bottom, top) = (pair[0], pair[1]);
            if top > header.1 {
                continue;
            }
            let cell = |column: usize, bottom: f64, top: f64| {
                let mut inside: Vec<&Piece> = self
                    .pieces
                    .iter()
                    .filter(|p| {
                        let (x, y) = p.start;
                        x >= columns[column] - SAME
                            && x < columns[column + 1] - SAME
                            && y > bottom
                            && y < top
                    })
                    .collect();
                inside.sort_by(|a, b| a.start.0.total_cmp(&b.start.0));
                inside
                    .into_iter()
                    .map(|p| p.text.trim().to_string())
                    .filter(|t| !t.is_empty())
                    .collect::<Vec<_>>()
            };
            let mark = cell(MARK, bottom, top).concat();
            if !is_mark(&mark) {
                continue;
            }
            // The member cell spans all rows of the member.
            let centre = (bottom + top) / 2.0;
            let name_top = name_borders.iter().find(|&&y| y > centre);
            let name_bottom = name_borders.iter().rev().find(|&&y| y < centre);
            let (Some(&name_top), Some(&name_bottom)) = (name_top, name_bottom) else {
                continue;
            };
            let Some(member) = cell(NAME, name_bottom, name_top)
                .into_iter()
                .find(|t| t.contains('.') && !t.starts_with("SL"))
            else {
                continue;
            };
            let mut values: [String; VALUE_COUNT] = Default::default();
            for (i, value) in values.iter_mut().enumerate() {
                *value = cell(DIAMETER + i, bottom, top).concat();
            }
            if values[0].parse::<u32>().is_err() {
                continue;
            }
            rows.push(Row {
                member,
                mark,
                dimensions: cell(SHAPE, bottom, top),
                values,
                shape: self.area(columns[SHAPE], columns[SHAPE + 1], bottom, top),
            });
        }
        rows
    }

    fn area(&self, left: f64, right: f64, bottom: f64, top: f64) -> Area {
        let (x0, y0, width, height) = self.page;
        let x = |x: f64| ((x - x0) / width) as f32;
        let y = |y: f64| (1.0 - (y - y0) / height) as f32;
        Area {
            left: x(left),
            top: y(top),
            right: x(right),
            bottom: y(bottom),
        }
    }

    fn add_line(&mut self, a: (f64, f64), b: (f64, f64)) {
        let line = |at, a: f64, b: f64| Line {
            at,
            from: a.min(b),
            to: a.max(b),
        };
        if (a.1 - b.1).abs() < 0.1 {
            self.horizontal.push(line(a.1, a.0, b.0));
        } else if (a.0 - b.0).abs() < 0.1 {
            self.vertical.push(line(a.0, a.1, b.1));
        }
    }
}

impl OutputDev for Sheet {
    fn begin_page(
        &mut self,
        _: u32,
        media: &MediaBox,
        _: Option<(f64, f64, f64, f64)>,
    ) -> Result<(), OutputError> {
        // shortcut: schedule sheets here are not rotated or cropped; handle both if another set is.
        self.page = (
            media.llx,
            media.lly,
            media.urx - media.llx,
            media.ury - media.lly,
        );
        Ok(())
    }

    fn output_character(
        &mut self,
        transform: &Transform,
        width: f64,
        _spacing: f64,
        font_size: f64,
        character: &str,
    ) -> Result<(), OutputError> {
        let scale = transform.m11.hypot(transform.m12);
        let size = (font_size * scale).abs();
        let here = (transform.m31, transform.m32);
        let (ux, uy) = (transform.m11 / scale, transform.m12 / scale);
        let new_piece = std::mem::take(&mut self.new_piece);
        match self.pieces.last_mut() {
            Some(piece) if !new_piece && continues(piece, here) => {
                piece.text += character;
                piece.last = here;
                piece.advance = width;
            }
            _ => self.pieces.push(Piece {
                start: here,
                last: here,
                advance: width,
                along: (ux, uy),
                size,
                text: character.into(),
            }),
        }
        Ok(())
    }

    fn stroke(
        &mut self,
        ctm: &Transform,
        _: &ColorSpace,
        color: &[f64],
        path: &Path,
    ) -> Result<(), OutputError> {
        // Table rulings are black; the red bar drawings must not count as cell borders.
        if color.iter().any(|&c| c > 0.1) {
            return Ok(());
        }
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
                        self.add_line(from, to);
                    }
                }
                _ => pen = None,
            }
        }
        Ok(())
    }

    fn end_page(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
    fn begin_word(&mut self) -> Result<(), OutputError> {
        self.new_piece = true;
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

    #[test]
    fn accepts_dotted_marks() {
        assert!(is_mark("3") && is_mark("1.1") && is_mark("2.10"));
        assert!(!is_mark("") && !is_mark("1.") && !is_mark("HIỆU"));
    }

    #[test]
    fn reads_rows_by_ruled_cells() {
        // Columns 20 wide from x=100; header at y=500, two data rows below y=460.
        let mut sheet = Sheet {
            page: (0.0, 0.0, 1000.0, 1000.0),
            ..Sheet::default()
        };
        for column in 0..=COLUMN_COUNT {
            let x = 100.0 + 20.0 * column as f64;
            sheet.add_line((x, 400.0), (x, 460.0));
        }
        // The member cell spans both rows, the other cells are split at y=440.
        for y in [460.0, 420.0] {
            sheet.add_line((100.0, y), (300.0, y));
        }
        sheet.add_line((120.0, 440.0), (300.0, 440.0));
        let mut put = |x: f64, y: f64, text: &str| {
            sheet.pieces.push(Piece {
                start: (x, y),
                last: (x, y),
                advance: 1.0,
                along: (1.0, 0.0),
                size: 6.0,
                text: text.into(),
            })
        };
        put(102.0, 500.0, "TÊN");
        put(110.0, 425.0, "D3.1.D");
        put(115.0, 425.0, "SL: 1");
        put(125.0, 448.0, "1");
        put(155.0, 448.0, "830");
        put(141.0, 448.0, "65");
        put(165.0, 448.0, "16");
        put(185.0, 448.0, "9480");
        put(125.0, 428.0, "2");
        put(165.0, 428.0, "8");

        // Both continue exactly one size further, but only the first pair shares a cell.
        put(245.0, 428.0, "1");
        put(251.0, 428.0, "2");
        put(257.0, 428.0, "99");
        sheet.add_line((255.0, 400.0), (255.0, 460.0));
        sheet.join_pieces();
        let texts: Vec<_> = sheet.pieces.iter().map(|p| p.text.as_str()).collect();
        assert_eq!(texts[texts.len() - 2..], ["12", "99"]);

        let rows = sheet.rows();
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].member.as_str(), rows[0].mark.as_str()), ("D3.1.D", "1"));
        assert_eq!(rows[0].dimensions, ["65", "830"]);
        assert_eq!(rows[0].values[..3], ["16", "9480", ""]);
        assert_eq!((rows[1].mark.as_str(), rows[1].values[0].as_str()), ("2", "8"));
        assert!((rows[0].shape.left - 0.14).abs() < 1e-5);
        assert!((rows[0].shape.top - 0.54).abs() < 1e-5);
    }
}
