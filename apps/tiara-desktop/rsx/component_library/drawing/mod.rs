use super::Pin;
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::Deserialize;
use wasm_bindgen::JsCast;

mod artwork;
mod leads;
mod markup;

const CONNECTOR_STYLES: &str =
    include_str!("../../../src-tauri/src/desktop/parts/iec-connector-styles.txt");

const fn units(nm: f64) -> f64 {
    nm / 100_000.0
}

const fn svg_point([x, y]: [f64; 2]) -> [f64; 2] {
    [units(x), -units(y)]
}

fn count(n: usize) -> f64 {
    f64::from(u32::try_from(n).unwrap_or(u32::MAX))
}

#[derive(Deserialize)]
struct Artwork {
    graphics: Vec<artwork::Graphic>,
    show_names: bool,
    show_numbers: bool,
    name_offset_nm: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Drawing {
    pins: Vec<Pin>,
    groups: Option<Vec<Vec<usize>>>,
    artwork: Artwork,
    focus: Option<String>,
    reference: Option<String>,
    style: Option<String>,
    iec_reference: Option<String>,
    #[serde(default)]
    power: bool,
}

impl Drawing {
    fn reference(&self) -> String {
        let raw = self.reference.as_deref().unwrap_or_default().trim();
        if self.power || raw.is_empty() || raw == "~" || raw.starts_with('#') {
            return String::new();
        }
        let base = raw.strip_suffix('?').unwrap_or(raw);
        if base.is_empty() || !base.bytes().all(|b| b.is_ascii_alphabetic()) {
            return raw.into();
        }
        let style = self.style.as_deref().unwrap_or_default();
        let iec = style == "IEC 60617"
            || (matches!(base, "J" | "SK") && CONNECTOR_STYLES.lines().any(|name| name == style));
        let prefix = self
            .iec_reference
            .as_deref()
            .filter(|s| iec && !s.is_empty())
            .unwrap_or(raw);
        format!("{}?", prefix.strip_suffix('?').unwrap_or(prefix))
    }

    fn draw(&self) -> Element {
        rsx! {
            g {
                stroke_linejoin: "round",
                stroke_linecap: "round",
                fill: "currentColor",
                for background in [true, false] {
                    for shape in self.artwork.graphics.iter().filter(|g| g.background() == background) {
                        {shape.draw()}
                    }
                }
                if let Some(groups) = &self.groups {
                    for indices in groups {
                        {leads::terminal(self, indices)}
                    }
                } else {
                    for index in 0..self.pins.len() {
                        {leads::terminal(self, &[index])}
                    }
                }
            }
        }
    }
}

crate::instrument_view!(LibraryDrawing, Drawing, (), drawing);
crate::instrument_view!(SymbolPreview, Drawing, (), preview);

fn drawing(view: &Drawing, _: Callback<()>) -> Element {
    view.draw()
}

#[derive(Default)]
struct Layout {
    bounds: String,
    label: Option<(f64, f64, f64)>,
}

fn measure(group: &web_sys::Element, reference: &str) -> Option<Layout> {
    let target = group.query_selector("[data-focus-pin]").ok().flatten();
    let focused = target.is_some();
    let [x, y, width, height] = if let Some(pin) = target {
        // The enclosing SVG uses uniform scaling, with no rotation on the root group.
        let rect = pin.get_bounding_client_rect();
        let matrix = js_sys::Reflect::get(group, &"getScreenCTM".into())
            .ok()?
            .dyn_into::<js_sys::Function>()
            .ok()?
            .call0(group)
            .ok()?;
        let get = |key: &str| js_sys::Reflect::get(&matrix, &key.into()).ok()?.as_f64();
        let scale = get("a")?;
        if scale <= 0.0 {
            return None;
        }
        [
            (rect.left() - get("e")?) / scale,
            (rect.top() - get("f")?) / scale,
            rect.width() / scale,
            rect.height() / scale,
        ]
    } else {
        let bbox = js_sys::Reflect::get(group, &"getBBox".into())
            .ok()?
            .dyn_into::<js_sys::Function>()
            .ok()?
            .call0(group)
            .ok()?;
        let get = |key: &str| js_sys::Reflect::get(&bbox, &key.into()).ok()?.as_f64();
        [get("x")?, get("y")?, get("width")?, get("height")?]
    };
    let extent = width.max(height);
    let pad = (extent * 0.05).max(if focused { 30.0 } else { 10.0 });
    let size = if focused || reference.is_empty() {
        0.0
    } else {
        (extent * 0.075).max(18.0)
    };
    let span = width.max(size * count(reference.encode_utf16().count()));
    let left = (width - span).mul_add(0.5, x) - pad;
    let top = size.mul_add(-1.2, y - pad);
    let wide = pad.mul_add(2.0, span);
    let tall = size.mul_add(1.2, pad.mul_add(2.0, height));
    Some(Layout {
        bounds: format!("{left} {top} {wide} {tall}"),
        label: (size > 0.0).then_some((width.mul_add(0.5, x), y - pad, size)),
    })
}

fn preview(view: &Drawing, send: Callback<()>) -> Element {
    let state = use_context::<Signal<Drawing>>();
    let mut group = use_signal(|| None::<web_sys::Element>);
    let mut layout = use_signal(Layout::default);
    use_effect(move || {
        let reference = state.read().reference();
        if let Some(next) = group.read().as_ref().and_then(|el| measure(el, &reference)) {
            layout.set(next);
        }
    });
    if view.pins.is_empty() && view.artwork.graphics.is_empty() {
        return rsx! {};
    }
    let frame = layout.read();
    rsx! {
        figure {
            svg {
                role: "img",
                "aria-label": "Symbol preview",
                view_box: if frame.bounds.is_empty() { "0 0 1 1" } else { frame.bounds.as_str() },
                g {
                    onmounted: move |event| group.set(Some(event.as_web_event())),
                    {view.draw()}
                }
                if let Some((x,y,size)) = frame.label {
                    text {
                        x: "{x}",
                        y: "{y}",
                        font_size: "{size}",
                        text_anchor: "middle",
                        fill: "currentColor",
                        stroke: "none",
                        "{view.reference()}"
                    }
                }
            }
            figcaption {
                if let Some(focus) = view.focus.as_deref().filter(|s| !s.is_empty()) {
                    "Pin {focus}"
                    button {
                        r#type: "button",
                        onclick: move |_| send.call(()),
                        "Show whole symbol"
                    }
                } else { "Symbol preview · mm" }
            }
        }
    }
}
