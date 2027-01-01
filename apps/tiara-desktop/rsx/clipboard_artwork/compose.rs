use super::{
    ClipboardPaper, Dom, WIDTH, detach::Destination, error, legend::Legend, position, size,
};
use serde::Deserialize;
use std::cell::Cell;
use wasm_bindgen::JsCast;
use web_sys::{Element, SvgsvgElement};

thread_local! {
    static COPIES: Cell<u64> = const { Cell::new(0) };
}

#[derive(Deserialize)]
pub(super) struct Diagram {
    title: String,
    legend: Vec<Legend>,
    blocks: Vec<Block>,
}

#[derive(Deserialize)]
struct Block {
    heading: Option<String>,
    height: f64,
    overlay: Option<f64>,
}

struct Placed<'a> {
    block: &'a Block,
    drawing: SvgsvgElement,
    overlay: Option<SvgsvgElement>,
}

impl ClipboardPaper {
    fn drawings<'a>(&self, diagram: &'a Diagram, plot: usize) -> Dom<Vec<Placed<'a>>> {
        let mut next = 0;
        let mut source = || -> Dom<Option<SvgsvgElement>> {
            let selector = format!(r#"[data-clipboard-drawing="{plot}-{next}"] svg"#);
            next += 1;
            Ok(self
                .host
                .query_selector(&selector)?
                .map(JsCast::unchecked_into))
        };
        let mut placed = Vec::new();
        for block in &diagram.blocks {
            let drawing = source()?;
            let overlay = if block.overlay.is_some() {
                source()?
            } else {
                None
            };
            // Rows without plottable values have a message instead of an SVG.
            if let Some(drawing) = drawing {
                placed.push(Placed {
                    block,
                    drawing,
                    overlay,
                });
            }
        }
        Ok(placed)
    }

    fn layer(
        &self,
        group: &Element,
        source: &SvgsvgElement,
        prefix: &str,
        y: f64,
        block: &Block,
        overlay: Option<f64>,
    ) -> Dom<f64> {
        let copy = self.detach(source, prefix, Destination::Clipboard)?;
        let bounds = source
            .view_box()
            .base_val()
            .ok_or_else(|| error("The clipboard drawing bounds are invalid."))?;
        let source_height = f64::from(bounds.height());
        let mut height = overlay.unwrap_or(source_height);
        if height == 0.0 {
            height = block.height;
        }
        position(&copy, 0.0, y)?;
        size(&copy, f64::from(WIDTH), height)?;
        let view_width = if bounds.width() == 0.0 {
            f64::from(WIDTH)
        } else {
            f64::from(bounds.width())
        };
        let view_height = if source_height == 0.0 {
            height
        } else {
            source_height
        };
        copy.set_attribute(
            "viewBox",
            &format!(
                "{} {} {view_width} {view_height}",
                f64::from(bounds.x()),
                f64::from(bounds.y())
            ),
        )?;
        copy.set_attribute("overflow", "hidden")?;
        copy.style().set_property("overflow", "hidden")?;
        group.append_child(&copy)?;
        Ok(source_height)
    }

    pub(super) fn artwork(&self, diagrams: &[Diagram]) -> Dom<SvgsvgElement> {
        let composed = self.svg()?;
        self.paper.append_child(&composed)?;
        let prefix = COPIES.with(|copies| {
            let id = copies.get();
            copies.set(id.wrapping_add(1));
            format!("tiara-copy-{}-{id}", js_sys::Date::now())
        });
        let mut y = 0.0;
        let mut drawn = false;
        for (plot, diagram) in diagrams.iter().enumerate() {
            let placed = self.drawings(diagram, plot)?;
            if placed.is_empty() {
                continue;
            }
            if drawn {
                y += 16.0;
            }
            drawn = true;
            let group = self.append(&composed, "g")?;
            self.title(
                &group,
                &diagram.title,
                8.0,
                y + 14.0,
                "font-size:14px;font-weight:bold;fill:var(--text, #000)",
            )?;
            y += 22.0;
            y += self.legend(&group, &diagram.legend, y)?;
            for (at, row) in placed.iter().enumerate() {
                let block = row.block;
                if let Some(heading) = block.heading.as_deref().filter(|s| !s.is_empty()) {
                    self.title(
                        &group,
                        heading,
                        12.0,
                        y + 13.0,
                        "font-size:12px;font-weight:bold;fill:var(--text, #000)",
                    )?;
                    y += 18.0;
                }
                let height = self.layer(
                    &group,
                    &row.drawing,
                    &format!("{prefix}-{plot}-{at}-d"),
                    y,
                    block,
                    None,
                )?;
                if let Some(overlay) = &row.overlay {
                    self.layer(
                        &group,
                        overlay,
                        &format!("{prefix}-{plot}-{at}-t"),
                        y,
                        block,
                        block.overlay,
                    )?;
                }
                y += block.height.max(height);
            }
        }
        if !drawn {
            return Err(error("The selected curves have no values to draw."));
        }
        size(&composed, f64::from(WIDTH), y)?;
        composed.remove();
        Ok(composed)
    }
}
