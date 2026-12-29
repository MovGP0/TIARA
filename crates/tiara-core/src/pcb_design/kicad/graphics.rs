//! Each graphic inherits the footprint transform. Keep these coordinates local.
use super::{BoardFile, position};
use crate::pcb_design::Point;
use std::fmt::{self, Write};
use tiara_parts::{FootprintDrawing, FootprintGraphic};

impl BoardFile {
    // Kind, stroke, layer and point counts are checked by Layout::validate.
    pub(super) fn graphic(&mut self, graphic: &FootprintGraphic) -> fmt::Result {
        let drawing = &graphic.drawing;
        let points = &drawing.points;
        write!(self, "    (fp_{} ", drawing.kind)?;
        match drawing.kind.as_str() {
            "line" | "rect" => write!(
                self,
                "(start {}) (end {})",
                position(points[0]),
                position(points[1])
            )?,
            "circle" => write!(
                self,
                "(center {}) (end {})",
                position(points[0]),
                position(points[1])
            )?,
            "arc" => self.arc_points(points)?,
            "curve" | "poly" => self.path(drawing)?,
            _ => return Err(fmt::Error),
        }
        write!(
            self,
            " (stroke (width {:.6}) (type {}))",
            drawing.width, drawing.dash
        )?;
        if matches!(drawing.kind.as_str(), "rect" | "circle" | "poly") {
            self.write_str(if drawing.fill {
                " (fill yes)"
            } else {
                " (fill no)"
            })?;
        }
        writeln!(self, " (layer \"{}\"))", graphic.layer)
    }

    fn arc_points(&mut self, points: &[Point]) -> fmt::Result {
        write!(
            self,
            "(start {}) (mid {}) (end {})",
            position(points[0]),
            position(points[1]),
            position(points[2])
        )
    }

    fn path(&mut self, drawing: &FootprintDrawing) -> fmt::Result {
        self.write_str("(pts")?;
        let mut arcs = drawing.arcs.iter().copied().peekable();
        let mut i = 0;
        while i < drawing.points.len() {
            if arcs.next_if_eq(&i).is_some() {
                self.write_str(" (arc ")?;
                self.arc_points(&drawing.points[i..])?;
                self.write_char(')')?;
                i += 3;
            } else {
                write!(self, " (xy {})", position(drawing.points[i]))?;
                i += 1;
            }
        }
        self.write_char(')')
    }
}
