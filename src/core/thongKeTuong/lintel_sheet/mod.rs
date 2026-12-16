mod read;
mod write;

#[cfg(test)]
mod tests;

use crate::core::thongKeTuong::lintels::LintelRow;

pub use read::read_lintel_and_pilaster_sheets;
pub use write::{write_lintel_and_pilaster_sheets, write_lintel_sheet};

/// Lintel and pilaster rows read back from an existing masonry Excel workbook.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct SavedLintelSheets {
    pub lintels: Vec<LintelRow>,
    pub pilasters: Vec<LintelRow>,
}

/// The sheets the lintel and pilaster tables live in.
const SHEET: &str = "Lanh tô";
const PILASTER_SHEET: &str = "Bổ trụ";
