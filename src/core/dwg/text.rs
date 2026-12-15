//! Text of the drawing.

use super::Label;
use super::entities::Builder;
use super::shapes::Map;
use acadrust::entities::Dimension;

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

    /// A dimension whose anonymous block gave no text: its own override or measurement.
    pub(super) fn dimension_label(&mut self, map: &Map, layer: u16, dim: &Dimension) {
        let base = dim.base();
        let text = dimension_text(dim);
        let scale = base.insertion_scale.x.abs();
        let height = if scale.is_finite() && scale > 0.0 { 2.5 * scale } else { 2.5 };
        let rotation = if base.text_rotation.is_finite() && base.text_rotation != 0.0 {
            base.text_rotation
        } else {
            match dim {
                Dimension::Linear(l) => l.rotation,
                Dimension::Aligned(a) => {
                    (a.second_point.y - a.first_point.y).atan2(a.second_point.x - a.first_point.x)
                }
                _ => 0.0,
            }
        };
        let at = [base.text_middle_point.x, base.text_middle_point.y];
        self.label(map, layer, at, height, rotation, &text);
    }
}

/// The text a dimension shows: its override, or its measurement when the override is empty or `<>`.
fn dimension_text(dim: &Dimension) -> String {
    let number = format_measurement(dim.measurement());
    match dim.base().text_override().map(str::trim) {
        Some(text) if !text.is_empty() && text != "<>" => text.replace("<>", &number),
        _ => number,
    }
}

/// A measurement as a label: whole numbers without decimals, others without trailing zeros.
fn format_measurement(value: f64) -> String {
    if !value.is_finite() {
        return String::new();
    }
    let rounded = value.round();
    if (value - rounded).abs() < 1e-9 {
        format!("{}", rounded as i64)
    } else {
        let text = format!("{value:.4}");
        text.trim_end_matches('0').trim_end_matches('.').to_string()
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
    use acadrust::entities::DimensionLinear;
    use acadrust::types::Vector3;

    #[test]
    fn plain_text_drops_formatting_codes() {
        assert_eq!(plain("{\\fBarlow|b1;CH\\P07}"), "CH 07");
        assert_eq!(plain("%%c100"), "Ø100");
    }

    #[test]
    fn dimension_text_prefers_override_then_measurement() {
        let mut dim = DimensionLinear::new(Vector3::new(0.0, 0.0, 0.0), Vector3::new(12.0, 0.0, 0.0));
        assert_eq!(dimension_text(&Dimension::Linear(dim.clone())), "12");
        dim.base.set_text_override(Some("<>".into()));
        assert_eq!(dimension_text(&Dimension::Linear(dim.clone())), "12");
        dim.base.set_text_override(Some("L=<>".into()));
        assert_eq!(dimension_text(&Dimension::Linear(dim.clone())), "L=12");
        dim.base.set_text_override(Some("CH".into()));
        assert_eq!(dimension_text(&Dimension::Linear(dim)), "CH");
        assert_eq!(format_measurement(12.5), "12.5");
        assert_eq!(format_measurement(12.0), "12");
    }
}
