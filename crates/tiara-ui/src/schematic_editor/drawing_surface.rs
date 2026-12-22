//! One vector operation contract for the canvas and exported SVG.

use iced::Color;
use iced::widget::canvas::{Frame, Path, Stroke};

pub trait Surface {
    fn fill(&mut self, path: &Path, color: Color);
    fn stroke_path(&mut self, path: &Path, color: Color, width: f32, cosmetic: bool);
}

impl Surface for Frame {
    fn fill(&mut self, path: &Path, color: Color) {
        Self::fill(self, path, color);
    }
    fn stroke_path(&mut self, path: &Path, color: Color, width: f32, _cosmetic: bool) {
        self.stroke(path, Stroke::default().with_color(color).with_width(width));
    }
}
