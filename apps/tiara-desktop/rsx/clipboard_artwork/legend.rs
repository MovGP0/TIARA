use super::{ClipboardPaper, Dom, WIDTH, position};
use serde::Deserialize;
use wasm_bindgen::JsCast;
use web_sys::{Element, SvgTextContentElement};

#[derive(Deserialize)]
pub(super) struct Legend {
    style: LegendPen,
    color: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LegendPen {
    title: String,
    line_width: f64,
    line_style: Pen,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Pen {
    Clear,
    Dash,
    Dot,
    DashDot,
    DashDotDot,
    #[serde(other)]
    Solid,
}

impl Pen {
    const fn dashes(&self) -> Option<&'static str> {
        match self {
            Self::Dash => Some("8 4"),
            Self::Dot => Some("2 3"),
            Self::DashDot => Some("8 3 2 3"),
            Self::DashDotDot => Some("8 3 2 3 2 3"),
            Self::Solid | Self::Clear => None,
        }
    }
}

impl ClipboardPaper {
    fn sample(&self, group: &Element, style: &LegendPen, x: f64, y: f64) -> Dom<()> {
        let line = self.document.create_element_ns(Some(super::SVG), "line")?;
        line.set_attribute("x1", &x.to_string())?;
        line.set_attribute("x2", &(x + 18.0).to_string())?;
        line.set_attribute("y1", &y.to_string())?;
        line.set_attribute("y2", &y.to_string())?;
        line.set_attribute("stroke", "currentColor")?;
        if style.line_width == 0.0 {
            line.set_attribute("stroke-width", "1")?;
            line.set_attribute("vector-effect", "non-scaling-stroke")?;
        } else {
            line.set_attribute("stroke-width", &style.line_width.to_string())?;
        }
        if let Some(dash) = style.line_style.dashes() {
            line.set_attribute("stroke-dasharray", dash)?;
        }
        group.prepend_with_node_1(&line)
    }

    pub(super) fn legend(&self, parent: &Element, legend: &[Legend], top: f64) -> Dom<f64> {
        let mut x = 8.0;
        let mut y = top;
        for Legend { style, color } in legend {
            let group = self.append(parent, "g")?;
            group.style().set_property("color", color)?;
            let name = self.append(&group, "text")?;
            name.set_attribute("font-size", "11")?;
            name.set_attribute("fill", "currentColor")?;
            name.set_attribute("dominant-baseline", "middle")?;
            name.style().set_property("font-size", "11px")?;
            name.set_text_content(Some(&style.title));
            let measured = f64::from(
                name.unchecked_ref::<SvgTextContentElement>()
                    .get_computed_text_length(),
            );
            let text_width = if measured.is_finite() && measured > 0.0 {
                measured
            } else {
                f64::from(u32::try_from(style.title.encode_utf16().count()).unwrap_or_default())
                    * 6.5
            };
            let sample = !matches!(style.line_style, Pen::Clear);
            let inset = if sample { 22.0 } else { 0.0 };
            let span = inset + text_width;
            if x > 8.0 && x + span > f64::from(WIDTH) - 8.0 {
                x = 8.0;
                y += 16.0;
            }
            if sample {
                self.sample(&group, style, x, y + 8.0)?;
            }
            position(&name, x + inset, y + 8.0)?;
            x += span + 14.0;
        }
        Ok(if legend.is_empty() {
            0.0
        } else {
            y + 20.0 - top
        })
    }
}
