use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use js_sys::Reflect;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    CanvasRenderingContext2d, Document, Element, Event, HtmlCanvasElement, HtmlElement,
    HtmlImageElement, HtmlInputElement, Text,
};

use super::{ElementView, Keys, NodeView, controls, decode, field_value};

#[wasm_bindgen]
pub struct ToolDisplay {
    root: HtmlElement,
    // Removing a focused field during reconciliation can synchronously
    // re-enter forward() with a focusout event.
    elements: RefCell<HashMap<u32, Element>>,
    keys: Keys,
}

#[wasm_bindgen]
impl ToolDisplay {
    #[wasm_bindgen(constructor)]
    pub fn new(root: HtmlElement) -> Self {
        Self {
            root,
            elements: RefCell::default(),
            keys: Keys::new_typed(),
        }
    }

    pub fn forward(&self, event: &Event) -> Result<Option<String>, JsValue> {
        controls::forward(&self.root, &self.keys, event)
    }

    pub fn resize(&self) -> Result<Option<String>, JsValue> {
        controls::resize(&self.root)
    }

    pub fn update(&self, json: &str) -> Result<(), JsValue> {
        let nodes: Vec<NodeView> = decode(json)?;
        let Some(document) = self.root.owner_document() else {
            return Ok(());
        };
        let mut live = HashSet::new();
        self.reconcile(&document, &self.root, &nodes, &mut live)?;
        self.elements
            .borrow_mut()
            .retain(|key, _| live.contains(key));
        Ok(())
    }
}

impl ToolDisplay {
    fn reconcile(
        &self,
        document: &Document,
        parent: &Element,
        nodes: &[NodeView],
        live: &mut HashSet<u32>,
    ) -> Result<(), JsValue> {
        let children = parent.child_nodes();
        for (index, node) in (0u32..).zip(nodes) {
            let old = children.item(index);
            match node {
                NodeView::Text(text) => {
                    if let Some(existing) = old.as_ref().and_then(|n| n.dyn_ref::<Text>()) {
                        if existing.data() != *text {
                            existing.set_data(text);
                        }
                    } else {
                        parent.insert_before(&document.create_text_node(text), old.as_ref())?;
                    }
                }
                NodeView::Element(view) => {
                    live.insert(view.key);
                    let element = self.element(document, view)?;
                    if !element.is_same_node(old.as_ref()) {
                        parent.insert_before(&element, old.as_ref())?;
                    }
                    set_attributes(&element, view)?;
                    self.reconcile(document, &element, &view.children, live)?;
                    update_control(document, &element, view)?;
                }
            }
        }
        while children.length() as usize > nodes.len() {
            let Some(child) = parent.last_child() else {
                break;
            };
            parent.remove_child(&child)?;
        }
        Ok(())
    }

    fn element(&self, document: &Document, view: &ElementView) -> Result<Element, JsValue> {
        if let Some(element) = self.elements.borrow().get(&view.key) {
            return Ok(element.clone());
        }
        let element = if view.svg {
            document.create_element_ns(Some("http://www.w3.org/2000/svg"), &view.tag)?
        } else {
            document.create_element(&view.tag)?
        };
        self.keys.set(&element, &view.key.into());
        self.elements.borrow_mut().insert(view.key, element.clone());
        Ok(element)
    }
}

fn set_attributes(element: &Element, view: &ElementView) -> Result<(), JsValue> {
    for name in element
        .get_attribute_names()
        .iter()
        .filter_map(|attr| attr.as_string())
    {
        if !view.attrs.contains_key(&name) {
            element.remove_attribute(&name)?;
        }
    }
    for (name, value) in &view.attrs {
        if element.get_attribute(name).as_ref() != Some(value) {
            element.set_attribute(name, value)?;
        }
    }
    Ok(())
}

fn update_control(
    document: &Document,
    element: &Element,
    view: &ElementView,
) -> Result<(), JsValue> {
    if let Some(value) = view.value.as_deref()
        && document.active_element().as_ref() != Some(element)
        && field_value(element).is_some_and(|current| current != value)
    {
        Reflect::set(element, &"value".into(), &value.into())?;
    }
    if let Some(checked) = view.checked
        && let Some(input) = element.dyn_ref::<HtmlInputElement>()
    {
        input.set_checked(checked);
    }
    if let Some(pixels) = &view.pixels
        && !pixels.is_empty()
        && let Some(canvas) = element.dyn_ref::<HtmlCanvasElement>()
    {
        let image = HtmlImageElement::new()?;
        image.set_src(pixels);
        let canvas = canvas.clone();
        spawn_local(async move {
            if JsFuture::from(image.decode()).await.is_ok()
                && let Ok(Some(ctx)) = canvas.get_context("2d")
                && let Ok(ctx) = ctx.dyn_into::<CanvasRenderingContext2d>()
            {
                let _ = ctx.draw_image_with_html_image_element(&image, 0.0, 0.0);
            }
        });
    }
    Ok(())
}
