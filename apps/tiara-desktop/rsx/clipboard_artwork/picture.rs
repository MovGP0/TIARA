use super::{ClipboardPaper, Dom, detach::Destination, error, position, select, size};
use wasm_bindgen::JsCast;
use web_sys::{DomRect, Element, SvgsvgElement};

struct Row {
    source: Element,
    rect: DomRect,
    heading: Option<Element>,
}

impl Row {
    fn new(source: Element) -> Dom<Self> {
        let heading = match source.closest("[data-curve-row]")? {
            Some(row) => row.query_selector("h3")?,
            None => None,
        };
        Ok(Self {
            rect: source.get_bounding_client_rect(),
            source,
            heading,
        })
    }

    fn top(&self) -> f64 {
        self.heading.as_ref().map_or_else(
            || self.rect.top(),
            |heading| heading.get_bounding_client_rect().top(),
        )
    }
}

impl ClipboardPaper {
    /// Preserve visible and scrolled rows, including cursors, without re-sampling.
    pub(super) fn picture(&self, dialog: &Element) -> Dom<SvgsvgElement> {
        let rows = select(dialog, ".results-window-content svg[data-result-canvas]")?
            .into_iter()
            .map(Row::new)
            .collect::<Dom<Vec<_>>>()?;
        let Some(first) = rows.first() else {
            return Err(error("No visible diagram is available to export."));
        };
        let mut left = first.rect.left();
        let mut top = first.top();
        let mut right = first.rect.right();
        let mut bottom = first.rect.bottom();
        for row in rows.iter().skip(1) {
            left = left.min(row.rect.left());
            top = top.min(row.top());
            right = right.max(row.rect.right());
            bottom = bottom.max(row.rect.bottom());
        }
        let composed = self.svg()?;
        size(&composed, right - left, bottom - top)?;
        for (index, row) in rows.iter().enumerate() {
            if row
                .source
                .query_selector(
                    r#"[data-equation-text][visibility="hidden"], [data-equation-error]"#,
                )?
                .is_some()
            {
                return Err(error(
                    "Wait for the diagram text to finish formatting, then export again.",
                ));
            }
            if let Some(heading) = &row.heading {
                let bounds = heading.get_bounding_client_rect();
                self.title(
                    &composed,
                    &heading.text_content().unwrap_or_default(),
                    bounds.left() - left,
                    bounds.top() - top + 12.0,
                    "font-size:12px;font-weight:bold;fill:#000",
                )?;
            }
            let host = self.document.create_element("div")?;
            if let Some(parent) = row.source.parent_element() {
                host.set_class_name(&parent.class_name());
            }
            self.paper.append_child(&host)?;
            let clone: Element = row.source.clone_node_with_deep(true)?.unchecked_into();
            host.append_child(&clone)?;
            let copy = self.detach(
                &clone,
                &format!("tiara-export-{index}"),
                Destination::Picture,
            )?;
            position(&copy, row.rect.left() - left, row.rect.top() - top)?;
            size(&copy, row.rect.width(), row.rect.height())?;
            composed.append_child(&copy)?;
            host.remove();
        }
        Ok(composed)
    }
}
