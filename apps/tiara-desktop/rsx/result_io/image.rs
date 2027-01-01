use super::{Fields, Reply, decimal, error, object};
use js_sys::{Function, Math, Promise};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    CanvasRenderingContext2d, Document, HtmlCanvasElement, HtmlElement, HtmlImageElement,
    SvgElement, SvgsvgElement, Window, XmlSerializer,
};

const SVG: &str = "http://www.w3.org/2000/svg";
const PAINT: &[&str] = &[
    "color",
    "fill",
    "fill-opacity",
    "stroke",
    "stroke-width",
    "stroke-dasharray",
    "stroke-dashoffset",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-opacity",
    "opacity",
    "display",
    "visibility",
    "font-family",
    "font-size",
    "font-style",
    "font-weight",
    "text-decoration",
    "white-space",
];

fn freeze(window: &Window, copy: &SvgsvgElement) -> Reply<bool> {
    let nodes = copy.query_selector_all(
        "g, text, tspan, line, circle, path, rect, polyline, polygon, ellipse, image",
    )?;
    let mut symbol = false;
    for i in 0..nodes.length() {
        let Some(node) = nodes.item(i) else {
            continue;
        };
        let element = node.unchecked_ref::<SvgElement>();
        let Some(style) = window.get_computed_style(element)? else {
            continue;
        };
        let values = PAINT
            .iter()
            .map(|name| style.get_property_value(name))
            .collect::<Reply<Vec<_>>>()?;
        let target = element.style();
        for (property, value) in PAINT.iter().zip(values) {
            target.set_property(property, &value)?;
        }
        symbol |= matches!(element.local_name().as_str(), "text" | "tspan")
            && style
                .get_property_value("font-family")?
                .contains("TIARA Symbol");
    }
    Ok(symbol)
}

struct Paper(HtmlElement);

impl Drop for Paper {
    fn drop(&mut self) {
        self.0.remove();
    }
}

fn measure_copy(
    window: &Window,
    document: &Document,
    copy: &SvgsvgElement,
    measure: &Function,
) -> Reply<(JsValue, bool)> {
    let paper = Paper(document.create_element("div")?.unchecked_into());
    paper.0.set_class_name("workbench");
    paper.0.set_attribute("data-theme", "light")?;
    paper
        .0
        .style()
        .set_css_text("position:fixed;left:-10000px;top:0;pointer-events:none");
    paper.0.set_inert(true);
    paper.0.append_child(copy)?;
    document
        .body()
        .ok_or_else(|| error("No clipboard body."))?
        .append_child(&paper.0)?;
    let bounds = measure.call0(&JsValue::UNDEFINED)?;
    Ok((bounds, freeze(window, copy)?))
}

struct Frame {
    width: u32,
    height: u32,
    artwork: String,
}

impl Frame {
    fn prepare(
        copy: &SvgsvgElement,
        bounds: &JsValue,
        picture: bool,
        serializer: &XmlSerializer,
    ) -> Reply<Self> {
        let margin = if picture { 0.0 } else { 10.0 };
        let [x, y, w, h] =
            ["x", "y", "width", "height"].map(|key| bounds.field(key).as_f64().unwrap_or(f64::NAN));
        let across = 2.0_f64.mul_add(margin, w);
        let down = 2.0_f64.mul_add(margin, h);
        if ![x, y, across, down].into_iter().all(f64::is_finite) || across <= 0.0 || down <= 0.0 {
            return Err(error("The clipboard drawing bounds are invalid."));
        }
        let scale = if picture {
            1.0
        } else {
            (1024.0 / across.max(down)).min(1.0)
        };
        let vector = [across, down].map(|size| Math::round(size * scale).max(1.0));
        let pixels = vector.map(|size| if picture { size } else { size * 2.0 });
        if pixels.iter().any(|value| *value > 16384.0)
            || pixels[0] * pixels[1] > 15.0 * 1024.0 * 1024.0
        {
            return Err(error(
                "The diagram is too large to export at its displayed size.",
            ));
        }
        copy.remove_attribute("class")?;
        copy.set_attribute(
            "viewBox",
            &[x - margin, y - margin, across, down]
                .map(decimal)
                .join(" "),
        )?;
        copy.set_attribute("width", &decimal(vector[0]))?;
        copy.set_attribute("height", &decimal(vector[1]))?;
        // Clipboard clients prefer a metafile, so omit it when only the
        // raster can represent embedded images or the vector data is too large.
        let mut artwork = if copy.query_selector("image")?.is_none() {
            serializer.serialize_to_string(copy)?
        } else {
            String::new()
        };
        if artwork.len() > 4 * 1024 * 1024 {
            artwork.clear();
        }
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "Integral pixel dimensions were checked in 1..=16384"
        )]
        let [width, height] = pixels.map(|value| value as u32);
        Ok(Self {
            width,
            height,
            artwork,
        })
    }

    fn raster(&self, document: &Document, image: &HtmlImageElement) -> Reply<Vec<u8>> {
        let canvas: HtmlCanvasElement = document.create_element("canvas")?.unchecked_into();
        canvas.set_width(self.width);
        canvas.set_height(self.height);
        let options = object();
        options.put("alpha", false)?;
        let context: CanvasRenderingContext2d = canvas
            .get_context_with_context_options("2d", &options)?
            .ok_or_else(|| error("The clipboard image could not be created."))?
            .unchecked_into();
        let width = f64::from(self.width);
        let height = f64::from(self.height);
        context.set_fill_style_str("#fff");
        context.fill_rect(0.0, 0.0, width, height);
        context.draw_image_with_html_image_element_and_dw_and_dh(image, 0.0, 0.0, width, height)?;
        let rgba = context.get_image_data(0.0, 0.0, width, height)?.data().0;
        let mut frame = Vec::with_capacity(8 + rgba.len() + self.artwork.len());
        frame.extend(self.width.to_le_bytes());
        frame.extend(self.height.to_le_bytes());
        frame.extend(rgba);
        frame.extend_from_slice(self.artwork.as_bytes());
        Ok(frame)
    }
}

#[wasm_bindgen]
#[allow(
    clippy::future_not_send,
    reason = "Canvas and font promises live on the owning browser thread"
)]
pub async fn clipboard_svg_image(
    copy: &SvgsvgElement,
    measure: &Function,
    picture: bool,
    font: &Function,
) -> Reply<Vec<u8>> {
    let window = web_sys::window().ok_or_else(|| error("No clipboard window."))?;
    let document = window
        .document()
        .ok_or_else(|| error("No clipboard document."))?;
    let (bounds, symbol) = measure_copy(&window, &document, copy, measure)?;
    let serializer = XmlSerializer::new()?;
    let frame = Frame::prepare(copy, &bounds, picture, &serializer)?;
    if symbol {
        let css = JsFuture::from(Promise::resolve(&font.call0(&JsValue::UNDEFINED)?)).await?;
        let style = document.create_element_ns(Some(SVG), "style")?;
        style.set_text_content(css.as_string().as_deref());
        copy.insert_before(&style, copy.first_child().as_ref())?;
    }
    copy.set_attribute("width", &frame.width.to_string())?;
    copy.set_attribute("height", &frame.height.to_string())?;
    let image = HtmlImageElement::new()?;
    let url = String::from(js_sys::encode_uri_component(
        &serializer.serialize_to_string(copy)?,
    ));
    image.set_src(&format!("data:image/svg+xml;charset=utf-8,{url}"));
    JsFuture::from(image.decode()).await?;
    frame.raster(&document, &image)
}
