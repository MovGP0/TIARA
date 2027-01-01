//! Compose result rows on a light, offscreen sheet. Work from rendered SVG
//! elements so the clipboard keeps the same samples and formatted text.
mod compose;
mod detach;
mod layout;
mod legend;
mod picture;

use wasm_bindgen::prelude::*;
use web_sys::{Document, Element, HtmlElement, SvgElement, SvgsvgElement, Window};

const WIDTH: u32 = 880;
const SVG: &str = "http://www.w3.org/2000/svg";
type Dom<T> = Result<T, JsValue>;

fn error(message: &str) -> JsValue {
    js_sys::Error::new(message).into()
}

fn select(source: &Element, selector: &str) -> Dom<Vec<Element>> {
    let list = source.query_selector_all(selector)?;
    Ok((0..list.length())
        .filter_map(|index| list.item(index))
        .map(JsCast::unchecked_into)
        .collect())
}

fn position(node: &Element, x: f64, y: f64) -> Dom<()> {
    node.set_attribute("x", &x.to_string())?;
    node.set_attribute("y", &y.to_string())
}

fn size(node: &Element, width: f64, height: f64) -> Dom<()> {
    node.set_attribute("width", &width.to_string())?;
    node.set_attribute("height", &height.to_string())
}

#[wasm_bindgen]
pub struct ClipboardPaper {
    window: Window,
    document: Document,
    paper: HtmlElement,
    host: HtmlElement,
    colors: [Option<String>; 8],
}

impl Drop for ClipboardPaper {
    fn drop(&mut self) {
        self.paper.remove();
    }
}

impl ClipboardPaper {
    fn create(for_copy: bool) -> Dom<Self> {
        let window = web_sys::window().ok_or_else(|| error("No clipboard window."))?;
        let document = window
            .document()
            .ok_or_else(|| error("No clipboard document."))?;
        let paper: HtmlElement = document.create_element("div")?.unchecked_into();
        paper.set_class_name("workbench");
        paper.set_attribute("data-theme", "light")?;
        paper.set_attribute("aria-hidden", "true")?;
        paper.set_inert(true);
        let style = paper.style();
        style.set_css_text("position:fixed;left:-10000px;top:0;pointer-events:none");
        if for_copy {
            style.set_property("background", "#fff")?;
            style.set_property("width", &format!("{WIDTH}px"))?;
        }
        let host: HtmlElement = document.create_element("div")?.unchecked_into();
        if for_copy {
            paper.append_child(&host)?;
        }
        document
            .body()
            .ok_or_else(|| error("No clipboard body."))?
            .append_child(&paper)?;
        Ok(Self {
            window,
            document,
            paper,
            host,
            colors: std::array::from_fn(|_| None),
        })
    }

    fn svg(&self) -> Dom<SvgsvgElement> {
        let node = self.document.create_element_ns(Some(SVG), "svg")?;
        node.set_attribute("xmlns", SVG)?;
        Ok(node.unchecked_into())
    }

    fn append(&self, parent: &Element, tag: &str) -> Dom<SvgElement> {
        let node = self.document.create_element_ns(Some(SVG), tag)?;
        parent.append_child(&node)?;
        Ok(node.unchecked_into())
    }

    fn title(&self, parent: &Element, text: &str, x: f64, y: f64, style: &str) -> Dom<()> {
        let title = self.append(parent, "text")?;
        position(&title, x, y)?;
        title.style().set_css_text(style);
        title.set_text_content(Some(text));
        Ok(())
    }
}

#[wasm_bindgen]
impl ClipboardPaper {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Dom<Self> {
        Self::create(true)
    }

    pub fn host(&self) -> HtmlElement {
        self.host.clone()
    }

    pub fn color(&mut self, index: usize) -> Dom<String> {
        let slot = index % self.colors.len();
        if let Some(color) = &self.colors[slot] {
            return Ok(color.clone());
        }
        let probe = self.document.create_element("span")?;
        probe.set_class_name(&format!("color-{slot}"));
        self.paper.append_child(&probe)?;
        let color = self
            .window
            .get_computed_style(&probe)?
            .ok_or_else(|| error("Could not resolve curve colors."))?
            .get_property_value("color")?;
        probe.remove();
        self.colors[slot] = Some(color.clone());
        Ok(color)
    }

    pub fn compose(&self, diagrams: &str) -> Dom<SvgsvgElement> {
        let diagrams = serde_json::from_str::<Vec<compose::Diagram>>(diagrams)
            .map_err(|why| error(&why.to_string()))?;
        self.artwork(&diagrams)
    }
}

#[wasm_bindgen]
pub fn result_picture(dialog: &Element) -> Dom<SvgsvgElement> {
    ClipboardPaper::create(false)?.picture(dialog)
}
