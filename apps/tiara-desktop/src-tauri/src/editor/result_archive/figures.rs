use super::{ArchivedPlot, DisplayPen, Serialize, tdr};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SavedFigure {
    pub(super) object_index: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) anchor: Option<usize>,
    pen: DisplayPen,
    #[serde(flatten)]
    shape: Shape,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum Shape {
    Circle { first: [f64; 2], second: [f64; 2] },
    Line { points: Vec<[f64; 2]> },
}

// Resolve after grouping by shared axes. The client places a linked figure
// on the row containing this trace even after Separate or Collect.
pub(super) fn restore(plots: &mut [ArchivedPlot], figures: Vec<tdr::ChartFigure<'_>>) {
    for figure in figures {
        let (plot, anchor) = match figure.drawing.curve {
            None => (0, None),
            Some(id) => {
                let Some(binding) = plots.iter().enumerate().find_map(|(plot, p)| {
                    Some((
                        plot,
                        Some(p.curves.iter().position(|c| c.native_curve == id)?),
                    ))
                }) else {
                    continue;
                };
                binding
            }
        };
        let Some(target) = plots.get_mut(plot) else {
            continue;
        };
        let shape = match figure.drawing.geometry {
            tdr::ChartGeometry::Circle {
                corners: [first, second],
                ..
            } => Shape::Circle { first, second },
            tdr::ChartGeometry::Line { positions, .. } if positions.len() >= 2 => {
                Shape::Line { points: positions }
            }
            // A pixel-only line has no reference canvas dimensions. Keep
            // the source record intact instead of guessing its position.
            tdr::ChartGeometry::Line { .. } => continue,
        };
        target.saved_figures.push(SavedFigure {
            object_index: figure.object_index,
            anchor,
            pen: figure.drawing.pen.into(),
            shape,
        });
    }
}
