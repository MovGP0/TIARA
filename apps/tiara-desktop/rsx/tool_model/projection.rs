use std::collections::HashMap;

use serde::Serialize;
use wasm_bindgen::prelude::*;
use web_sys::{Element, HtmlCanvasElement, HtmlElement, HtmlInputElement, Node, SvgElement};

use super::{
    ElementView, Keys, NodeView, controls::ControlCommand, decode, encode, field_value, lookup,
};

#[derive(Serialize)]
struct SnapshotResponse {
    title: String,
    nodes: Vec<NodeView>,
    paused: bool,
}

#[wasm_bindgen]
pub struct ToolProjection {
    root: HtmlElement,
    next: u32,
    keys: Keys,
    targets: HashMap<u32, Element>,
}

#[wasm_bindgen]
impl ToolProjection {
    #[wasm_bindgen(constructor)]
    pub fn new(root: HtmlElement) -> Self {
        Self {
            root,
            next: 0,
            keys: Keys::new_typed(),
            targets: HashMap::new(),
        }
    }

    pub fn snapshot(&mut self) -> Result<String, JsValue> {
        self.targets.clear();
        let title = self
            .root
            .query_selector(".vi-panel")?
            .and_then(|panel| panel.get_attribute("aria-label"))
            .or_else(|| {
                self.root
                    .parent_element()?
                    .query_selector("[role=tab][aria-selected=true]")
                    .ok()??
                    .get_attribute("aria-label")
            })
            .unwrap_or_else(|| "Tool".into());
        encode(&SnapshotResponse {
            title,
            nodes: self.children(&self.root.clone())?,
            paused: false,
        })
    }

    pub fn control(&self, json: &str) -> Result<(), JsValue> {
        let command = decode::<ControlCommand>(json)?;
        command.dispatch(&self.root, self.targets.get(&command.key))
    }
}

impl ToolProjection {
    fn children(&mut self, parent: &Element) -> Result<Vec<NodeView>, JsValue> {
        let children = parent.child_nodes();
        (0..children.length())
            .filter_map(|index| children.item(index))
            .map(|child| self.read(&child))
            .collect()
    }

    fn read(&mut self, node: &Node) -> Result<NodeView, JsValue> {
        let Some(element) = node.dyn_ref::<Element>() else {
            return Ok(NodeView::Text(if node.node_type() == Node::TEXT_NODE {
                node.text_content().unwrap_or_default()
            } else {
                String::new()
            }));
        };
        let key = lookup(&self.keys, element).unwrap_or_else(|| {
            self.next += 1;
            self.keys.set(element, &self.next.into());
            self.next
        });
        self.targets.insert(key, element.clone());
        let attrs = element.attributes();
        Ok(NodeView::Element(ElementView {
            key,
            tag: element.local_name(),
            svg: element.is_instance_of::<SvgElement>(),
            attrs: (0..attrs.length())
                .filter_map(|index| attrs.item(index))
                .map(|attr| (attr.name(), attr.value()))
                .collect(),
            children: self.children(element)?,
            value: field_value(element),
            checked: element
                .dyn_ref::<HtmlInputElement>()
                .map(HtmlInputElement::checked),
            pixels: element
                .dyn_ref::<HtmlCanvasElement>()
                .map(HtmlCanvasElement::to_data_url)
                .transpose()?,
        }))
    }
}
