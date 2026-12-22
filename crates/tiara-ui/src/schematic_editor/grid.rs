//! Draw whole document-grid subsets across the measured, clipped sheet.

use iced::advanced::{Renderer as _, renderer};
use iced::{Color, Rectangle, Vector};

pub fn paint(
    renderer: &mut iced::Renderer,
    bounds: Rectangle,
    viewport: Rectangle,
    scale: f32,
    translation: Vector,
    color: Color,
) {
    if !scale.is_finite() || scale <= 0.0 {
        return;
    }
    let Some(visible) = bounds.intersection(&viewport) else {
        return;
    };
    let base = super::GRID_STEP * scale;
    let spacing = base * (1.0 / scale).ceil().max(1.0);
    let first_x = translation.x.rem_euclid(spacing);
    let first_y = translation.y.rem_euclid(spacing);
    let first_x = ((visible.x - first_x) / spacing)
        .ceil()
        .mul_add(spacing, first_x);
    let first_y = ((visible.y - first_y) / spacing)
        .ceil()
        .mul_add(spacing, first_y);
    let columns = point_count(visible.x + visible.width - first_x, spacing);
    let rows = point_count(visible.y + visible.height - first_y, spacing);
    renderer.with_layer(visible, |renderer| {
        for row in 0..rows {
            let y = point_position(row, spacing, first_y);
            for column in 0..columns {
                let x = point_position(column, spacing, first_x);
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle {
                            x,
                            y,
                            width: 1.0,
                            height: 1.0,
                        },
                        ..renderer::Quad::default()
                    },
                    color,
                );
            }
        }
    });
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "ceil counts visible points; the cast saturates and the viewport is finite"
)]
fn point_count(length: f32, spacing: f32) -> u32 {
    (length / spacing).ceil().max(0.0) as u32
}

#[allow(
    clippy::cast_precision_loss,
    reason = "a visible grid index is far below the exact integer range of f32"
)]
const fn point_position(index: u32, spacing: f32, first: f32) -> f32 {
    (index as f32).mul_add(spacing, first)
}
