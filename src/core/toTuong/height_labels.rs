//! Wall height labels: a drawing writes `D2(200x650)` beside a wall, naming the wall code and its
//! width and height in millimetres. This round only reads the label; nothing is drawn from it yet.

use regex::Regex;
use std::sync::LazyLock;

/// One component code, then its size pair in brackets: `D2(200x650)`, `D1 (100 × 900)`.
/// The whole label must be that, so a note that merely mentions a size is not read.
static WALL_HEIGHT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*([A-Za-z][A-Za-z0-9]*)\s*\(\s*(\d+)\s*[xX×]\s*(\d+)\s*\)\s*$").expect("valid pattern")
});

/// The width and height in whole millimetres of a wall label such as `D2(200x650)`.
/// Only a width of 100 or 200 and a height above zero are walls; anything else is `None`.
#[allow(dead_code)] // read by the wall height pass in a later round
pub fn parse_wall_height(text: &str) -> Option<(u32, u32)> {
    let size = WALL_HEIGHT.captures(text)?;
    let width: u32 = size.get(2)?.as_str().parse().ok()?;
    let height: u32 = size.get(3)?.as_str().parse().ok()?;
    (matches!(width, 100 | 200) && height > 0).then_some((width, height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_with_its_size_pair_gives_width_and_height() {
        assert_eq!(parse_wall_height("D2(200x650)"), Some((200, 650)));
        assert_eq!(parse_wall_height("D1 (100 × 900)"), Some((100, 900)));
        assert_eq!(parse_wall_height("D2(200X650)"), Some((200, 650)));
        assert_eq!(parse_wall_height("  TNN1 ( 200 x 1200 ) "), Some((200, 1200)));
    }

    #[test]
    fn a_standalone_number_is_not_a_wall_label() {
        assert_eq!(parse_wall_height("650"), None);
        assert_eq!(parse_wall_height("200x650"), None);
        assert_eq!(parse_wall_height("(200x650)"), None);
    }

    #[test]
    fn a_note_that_does_not_match_the_pattern_is_left_alone() {
        assert_eq!(parse_wall_height("GHI CHÚ TƯỜNG"), None);
        assert_eq!(parse_wall_height("D2(200x650) D3(100x900)"), None);
        assert_eq!(parse_wall_height("D2(200x650) ghi chú"), None);
        assert_eq!(parse_wall_height("D2 200x650"), None);
        assert_eq!(parse_wall_height("D2(200x650"), None);
        assert_eq!(parse_wall_height(""), None);
    }

    #[test]
    fn a_missing_dimension_is_not_read() {
        assert_eq!(parse_wall_height("D2()"), None);
        assert_eq!(parse_wall_height("D2(200)"), None);
        assert_eq!(parse_wall_height("D2(200x)"), None);
        assert_eq!(parse_wall_height("D2(x650)"), None);
        assert_eq!(parse_wall_height("D2(200x650.5)"), None);
    }

    #[test]
    fn a_zero_or_overflowing_height_is_not_read() {
        assert_eq!(parse_wall_height("D2(200x0)"), None);
        assert_eq!(parse_wall_height("D2(200x99999999999999999999)"), None);
        assert_eq!(parse_wall_height("D2(99999999999999999999x650)"), None);
    }

    #[test]
    fn a_width_other_than_100_or_200_is_not_read() {
        assert_eq!(parse_wall_height("D2(150x650)"), None);
        assert_eq!(parse_wall_height("D2(300x650)"), None);
        assert_eq!(parse_wall_height("D2(0x650)"), None);
    }
}
