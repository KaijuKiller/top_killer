//! A btop-style scrolling area graph drawn with braille characters
//! (2 samples across × 4 levels down per cell), newest sample on the right,
//! coloured by height from the theme's ramp.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::widgets::Widget;

pub struct BrailleGraph<'a> {
    /// Values 0–100, oldest first.
    pub values: &'a [f64],
    /// Colours for the bottom, middle and top thirds.
    pub ramp: [Color; 3],
}

// Dots filled from the bottom up, for the left and right column of a cell.
const LEFT: [u8; 4] = [0x40, 0x04, 0x02, 0x01];
const RIGHT: [u8; 4] = [0x80, 0x20, 0x10, 0x08];

/// Braille character for a cell whose left and right columns have `l` and `r`
/// dots lit from the bottom (0–4 each).
pub fn cell(l: usize, r: usize) -> char {
    let bits = LEFT[..l.min(4)].iter().chain(&RIGHT[..r.min(4)]).fold(0u32, |b, d| b | u32::from(*d));
    char::from_u32(0x2800 + bits).unwrap_or(' ')
}

/// Dots lit for a 0–100 value in a graph `levels` dots tall. Anything above
/// zero lights at least one, so an idle CPU at 1% still draws a baseline
/// instead of an empty pane.
fn height(v: f64, levels: usize) -> usize {
    if v > 0.0 { (((v / 100.0) * levels as f64).round() as usize).clamp(1, levels) } else { 0 }
}

impl Widget for BrailleGraph<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.is_empty() {
            return;
        }
        let cols = area.width as usize;
        let rows = area.height as usize;
        let levels = rows * 4;
        // Right-align: the newest pair of samples lands in the last column.
        let wanted = cols * 2;
        let skip = self.values.len().saturating_sub(wanted);
        let shown = &self.values[skip..];
        let offset = wanted - shown.len(); // empty samples on the left
        let dots =
            |i: usize| -> usize { i.checked_sub(offset).and_then(|j| shown.get(j)).map_or(0, |v| height(*v, levels)) };
        for col in 0..cols {
            let (a, b) = (dots(col * 2), dots(col * 2 + 1));
            for row in 0..rows {
                // Dots below this row's bottom edge.
                let base = (rows - 1 - row) * 4;
                let l = a.saturating_sub(base).min(4);
                let r = b.saturating_sub(base).min(4);
                if l == 0 && r == 0 {
                    continue;
                }
                let third = (rows - 1 - row) * 3 / rows; // 0 bottom … 2 top
                let x = area.x + col as u16;
                let y = area.y + row as u16;
                buf[(x, y)].set_char(cell(l, r)).set_style(Style::new().fg(self.ramp[third]));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells() {
        assert_eq!(cell(0, 0), '⠀');
        assert_eq!(cell(4, 4), '⣿');
        assert_eq!(cell(1, 1), '⣀');
        assert_eq!(cell(2, 0), '⡄');
    }

    #[test]
    fn full_and_empty_columns() {
        let area = Rect::new(0, 0, 2, 2);
        let mut buf = Buffer::empty(area);
        BrailleGraph { values: &[100.0, 100.0, 0.0, 50.0], ramp: [Color::Red; 3] }.render(area, &mut buf);
        assert_eq!(buf[(0, 0)].symbol(), "⣿"); // both samples at 100%
        assert_eq!(buf[(0, 1)].symbol(), "⣿");
        assert_eq!(buf[(1, 0)].symbol(), " "); // 0 and 50%: top row empty
        assert_eq!(buf[(1, 1)].symbol(), "⢸"); // right column half = bottom row full
    }

    #[test]
    fn small_values_still_show() {
        assert_eq!(height(0.0, 40), 0);
        assert_eq!(height(0.98, 40), 1, "an idle CPU draws a baseline");
        assert_eq!(height(50.0, 40), 20);
        assert_eq!(height(150.0, 40), 40);
    }
}
