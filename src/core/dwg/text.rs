//! Text of the drawing.

use super::Label;
use super::entities::Builder;
use super::shapes::Map;

impl Builder {
    pub(super) fn label(&mut self, map: &Map, layer: u16, at: [f64; 2], height: f64, rotation: f64, text: &str) {
        let text = plain(text);
        if text.is_empty() || height <= 0.0 {
            return;
        }
        let m = &map.0;
        let at = map.apply(at[0], at[1]);
        self.out.labels.push(Label {
            at: [at[0] as f32, at[1] as f32],
            height: (height * (m[0] * m[3] - m[1] * m[2]).abs().sqrt()) as f32,
            rotation: (rotation + m[1].atan2(m[0])) as f32,
            text,
            layer,
        });
    }
}

/// Text without the formatting codes of MTEXT: `{\fArial|b1;Hello\P}` becomes `Hello`.
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' | '}' => {}
            '\\' => match chars.next() {
                Some('P' | 'p') => out.push(' '),
                Some('\\') => out.push('\\'),
                Some('~') => out.push(' '),
                // A code such as \f..., \H..., \C... runs up to its semicolon.
                Some('f' | 'F' | 'H' | 'h' | 'C' | 'c' | 'Q' | 'q' | 'W' | 'w' | 'T' | 't' | 'A' | 'a' | 'S' | 's') => {
                    for d in chars.by_ref() {
                        if d == ';' {
                            break;
                        }
                    }
                }
                Some('L' | 'l' | 'O' | 'o' | 'K' | 'k' | 'N' | 'n') | None => {}
                Some(other) => out.push(other),
            },
            _ => out.push(c),
        }
    }
    out.replace("%%c", "Ø").replace("%%C", "Ø").replace("%%d", "°").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_drops_formatting_codes() {
        assert_eq!(plain("{\\fBarlow|b1;CH\\P07}"), "CH 07");
        assert_eq!(plain("%%c100"), "Ø100");
    }
}
