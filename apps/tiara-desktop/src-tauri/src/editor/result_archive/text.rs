//! Bind saved text after stacking axes so curve IDs address the final
//! interactive plot and row. Original records remain in the archive draft.
use super::{ArchivedPlot, AxisFont, Serialize, display_color, project_font, tdr};
use tiara_text::equation_text::{self, EquationText, TextFormat};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SavedText {
    pub(super) id: u32,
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
    pub(super) row: usize,
    curve_position: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    point_to: Option<[f64; 2]>,
}

pub(super) fn restore(
    plots: &mut [ArchivedPlot],
    labels: Vec<tdr::ChartText<'_>>,
) -> Result<(), String> {
    let all = project(plots, labels)?;
    for (plot, items) in plots.iter_mut().zip(all) {
        plot.saved_text = items;
    }
    Ok(())
}

pub(super) fn project(
    plots: &[ArchivedPlot],
    labels: Vec<tdr::ChartText<'_>>,
) -> Result<Vec<Vec<SavedText>>, String> {
    let mut result = vec![Vec::new(); plots.len()];
    for label in labels {
        // FUN_01a5eef0 projects free labels against the page rectangle.
        // Curve labels use the owner's data transform, even after zooming.
        let (owner, anchor) = match label.curve {
            None => (0, None),
            Some(curve) => plots
                .iter()
                .enumerate()
                .find_map(|(i, plot)| {
                    let index = plot.curves.iter().position(|c| c.native_curve == curve)?;
                    Some((i, Some(index)))
                })
                .ok_or_else(|| format!("Unsupported diagram for TDR text on curve {curve}."))?,
        };
        let plot = plots.get(owner).ok_or("Missing plot for TDR page text.")?;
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
        let (format, content) = interpret(&body, label.content_type)?;
        let point_to = (anchor.is_some() && label.point_to.iter().all(|n| *n < 1e30))
            .then_some(label.point_to);
        result[owner].push(SavedText {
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
    Ok(result)
}

pub(super) fn interpret(
    body: &str,
    content_type: u8,
) -> Result<(TextFormat, EquationText), String> {
    // Preserve interpreter text as literal content. Never execute it.
    let (format, content) = if content_type == 0
        && body.contains('\\')
        && let Ok(parsed) = equation_text::interpret(body, TextFormat::Tina)
        && crate::symbol_font::validate(&parsed).is_ok()
    {
        (TextFormat::Tina, parsed)
    } else {
        (
            TextFormat::Plain,
            equation_text::interpret(body, TextFormat::Plain).map_err(|why| why.to_string())?,
        )
    };
    Ok((format, content))
}
