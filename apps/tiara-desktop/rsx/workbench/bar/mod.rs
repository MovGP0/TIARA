//! Navigation is indexed by the same root-to-leaf path as the current
//! callback tree. Window-level accelerators and dismissal arrive as requests.
mod keyboard;
mod placement;

use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use std::rc::Rc;
use wasm_bindgen::JsCast;

crate::instrument_view!(MenuSurface, Snapshot, InvokeCommand, render);

#[derive(Deserialize)]
struct Snapshot {
    prefix: String,
    label: String,
    menus: Vec<Root>,
    request: Option<Request>,
}

#[derive(Deserialize, Clone, Copy)]
struct Request {
    revision: u32,
    root: Option<usize>,
}

#[derive(Deserialize)]
struct Root {
    label: String,
    id: Option<String>,
    items: Vec<Row>,
}

#[derive(Deserialize, Clone, Default)]
#[serde(default)]
struct Row {
    label: String,
    id: Option<String>,
    checked: Option<bool>,
    shortcut: Option<String>,
    disabled: bool,
    separator: bool,
    accelerator: Option<usize>,
    reason: Option<String>,
    children: Vec<Self>,
}

#[derive(Serialize)]
struct InvokeCommand {
    path: Vec<usize>,
}

#[derive(Clone, Copy)]
struct Bar {
    frame: Signal<Option<web_sys::Element>>,
    open: Signal<Vec<usize>>,
    focus: Signal<Option<Vec<usize>>>,
    count: usize,
    send: Callback<InvokeCommand>,
}

fn key(path: &[usize]) -> String {
    path.iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join("-")
}

impl Bar {
    fn show(mut self, path: Vec<usize>, focus: bool) {
        self.focus.set(focus.then(|| path.clone()));
        self.open.set(path);
    }

    fn focus_node(self, path: &[usize]) {
        if let Some(menu) = self.frame.peek().as_ref()
            && let Ok(Some(node)) =
                menu.query_selector(&format!("[data-menu-path='{}']", key(path)))
            && let Ok(button) = node.dyn_into::<web_sys::HtmlElement>()
        {
            let _ = button.focus();
        }
    }

    fn switch(self, index: usize, expand: bool) {
        let index = index % self.count;
        self.show(if expand { vec![index] } else { Vec::new() }, false);
        self.focus_node(&[index]);
    }

    fn activate(self, path: Vec<usize>, branch: bool) {
        if branch {
            self.show(path, true);
        } else {
            self.show(Vec::new(), false);
            self.focus_node(&path[..1]);
            self.send.call(InvokeCommand { path });
        }
    }

    fn root(self, index: usize, menu: &Root, prefix: &str) -> Element {
        let expanded = self.open.read().first() == Some(&index);
        let id = expanded.then(|| format!("{prefix}-menu-{index}"));
        rsx! {
            div {
                class:"menu-root",
                button {
                    r#type:"button",
                    role:"menuitem",
                    "data-command-id":menu.id.clone(),
                    "data-menu-path":"{index}",
                    aria_haspopup:"menu",
                    aria_expanded:"{expanded}",
                    aria_controls:id,
                    class:if expanded{"active"}else{""},
                    onclick: move |_| self.show(if expanded { Vec::new() }else{vec![index]},false),
                    onpointerenter:move |_|{
                        if !(self.open.peek()).is_empty(){self.switch(index,true);}
                    },
                    onkeydown:move |event|self.root_key(&event,index),
                    "{menu.label}"
                }
            }
        }
    }

    fn row(self, prefix: &str, path: &[usize], index: usize, item: &Row) -> Element {
        if item.separator {
            return rsx! {div{role:"separator",class:"menu-separator"}};
        }
        let mut child = path.to_vec();
        child.push(index);
        let row_key = key(&child);
        let branch = !item.children.is_empty();
        let expanded = self.open.read().starts_with(&child);
        let disabled = item.disabled;
        let hover = if branch && !disabled {
            child.clone()
        } else {
            path.to_vec()
        };
        rsx! {
            button {
                r#type:"button",
                "data-menu-path":"{row_key}",
                "data-command-id":item.id.clone(),
                role:if item.checked.is_some() {"menuitemcheckbox"}else{"menuitem"},
                aria_checked:item.checked.map(|value|value.to_string()),
                disabled,
                title:item.reason.clone(),
                "aria-description":item.reason.clone(),
                tabindex:"-1",
                aria_haspopup:branch.then_some("menu"),
                aria_expanded:branch.then(||expanded.to_string()),
                aria_controls:(branch && expanded).then(||format!("{prefix}-menu-{row_key}")),
                class:if expanded {"active"}else{""},
                onpointerenter:move |_|self.show(hover.clone(),false),
                onclick:move |_|if !disabled{self.activate(child.clone(),branch);},
                span {class:"menu-check","aria-hidden":"true",if item.checked==Some(true) {"✓"}}
                span {class:"menu-caption","{item.label}"}
                kbd {"{item.shortcut.as_deref().unwrap_or_default()}"}
                span {class:"menu-arrow","aria-hidden":"true",if branch {"›"}}
            }
        }
    }
}

fn popup(bar: Bar, snapshot: &Snapshot, path: &[usize]) -> Element {
    let Some(root) = snapshot.menus.get(path[0]) else {
        return rsx! {};
    };
    let mut label = &root.label;
    let mut items = &root.items;
    for index in &path[1..] {
        let Some(row) = items.get(*index) else {
            return rsx! {};
        };
        items = &row.children;
        label = &row.label;
    }
    let id = format!("{}-menu-{}", snapshot.prefix, key(path));
    let buttons = items
        .iter()
        .enumerate()
        .map(|(index, item)| bar.row(&snapshot.prefix, path, index, item));
    let keys = keyboard::Rows::new(path, items);
    rsx! {
        div {
            id,
            class:"menu-popup",
            role:"menu",
            tabindex:"-1",
            "data-anchor":key(path),
            aria_label:"{label}",
            onkeydown:move |event| keys.handle(bar,&event),
            {buttons}
        }
    }
}

fn render(snapshot: &Snapshot, send: Callback<InvokeCommand>) -> Element {
    let mut bar = Bar {
        frame: use_signal(|| None),
        open: use_signal(Vec::new),
        focus: use_signal(|| None),
        count: snapshot.menus.len(),
        send,
    };
    let _listeners = use_hook(move || Rc::new(placement::Listeners::new(bar.frame)));
    let mut revision = use_signal(|| 0);
    let model = use_context::<Signal<Snapshot>>();
    use_effect(move || {
        if let Some(next) = model.read().request
            && *revision.peek() != next.revision
        {
            revision.set(next.revision);
            bar.show(next.root.into_iter().collect(), next.root.is_some());
        }
    });
    use_effect(move || {
        // Subscribe only to the committed open path. A host request updates
        // the model one render before the popup buttons are mounted.
        let open = bar.open.read().clone();
        if let Some(frame) = bar.frame.read().as_ref() {
            placement::place(frame);
            if bar.focus.peek().as_ref() == Some(&open) {
                placement::focus(frame, &open);
                bar.focus.set(None);
            }
        }
    });
    let open = bar.open.read().clone();
    rsx! {
        div {
            class:"menu-bar",
            role:"menubar",
            aria_label:"{snapshot.label}",
            onmounted:move |event|bar.frame.set(Some(event.as_web_event())),
            onkeydown:move |event| if event.key()==Key::Tab {bar.show(Vec::new(),false);},
            for (index,menu) in snapshot.menus.iter().enumerate() {
                {bar.root(index,menu,&snapshot.prefix)}
            }
            for depth in 1..=open.len() {
                {popup(bar,snapshot,&open[..depth])}
            }
        }
    }
}
