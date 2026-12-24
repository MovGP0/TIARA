//! Bind saved text after stacking axes so curve IDs address the final
//! interactive plot and row. Original records remain in the archive draft.
use super::{ArchivedPlot, AxisFont, Serialize, display_color, project_font, tdr};
use tiara_text::equation_text::{self, EquationText, TextFormat};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SavedText {
    id: u32,
    body: String,
    format: TextFormat,
    content: EquationText,
    font: AxisFont,
    background: Option<String>,
    border: bool,
    dotted: bool,
    position: [f64; 2],
    #[serde(skip_serializing_if = "Option::is_none")]
    anchor: Option<usize>,
    row: usize,
    curve_position: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    point_to: Option<[f64; 2]>,
}

pub(super) fn restore(
    plots: &mut [ArchivedPlot],
    labels: Vec<tdr::ChartText<'_>>,
) -> Result<(), String> {
    for label in labels {
        // FUN_01a5eef0 projects free labels against the page rectangle.
        // Curve labels use the owner's data transform, even after zooming.
        let (plot, anchor) = match label.curve {
            None => (
                plots.first_mut().ok_or("Missing plot for TDR page text.")?,
                None,
            ),
            Some(curve) => plots
                .iter_mut()
                .find_map(|plot| {
                    let index = plot.curves.iter().position(|c| c.native_curve == curve)?;
                    Some((plot, Some(index)))
                })
                .ok_or_else(|| format!("Unsupported diagram for TDR text on curve {curve}."))?,
        };
        let row = anchor
            .and_then(|index| {
                plot.saved_rows
                    .iter()
                    .position(|row| row.indexes.contains(&index))
            })
            .unwrap_or_default();
        let body = label
            .lines
            .into_iter()
            .map(|line| line.text)
            .collect::<Vec<_>>()
            .join("\n");
        // Preserve interpreter text as literal content. Never execute it.
        let (format, content) = if label.content_type == 0
            && body.contains('\\')
            && let Ok(parsed) = equation_text::interpret(&body, TextFormat::Tina)
            && crate::symbol_font::validate(&parsed).is_ok()
        {
            (TextFormat::Tina, parsed)
        } else {
            (
                TextFormat::Plain,
                equation_text::interpret(&body, TextFormat::Plain)
                    .map_err(|why| why.to_string())?,
            )
        };
        let point_to = (anchor.is_some() && label.point_to.iter().all(|n| *n < 1e30))
            .then_some(label.point_to);
        plot.saved_text.push(SavedText {
            id: label.id,
            body,
            format,
            content,
            font: project_font(label.font),
            background: if label.background_mode == 1 {
                display_color(label.background_color)
            } else {
                None
            },
            // FUN_01a5daf0 draws a solid frame by default around linked text.
            border: label.border != 0 || anchor.is_some(),
            dotted: label.border == 2,
            position: label.position,
            anchor,
            row,
            curve_position: anchor.is_some(),
            point_to,
        });
    }
    Ok(())
}
