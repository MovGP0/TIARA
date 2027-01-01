use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use wasm_bindgen::JsCast;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    rows: Vec<Row>,
    selected: Option<u64>,
    disabled: bool,
    show_icons: bool,
}

#[derive(Deserialize, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Group,
    Component,
    Include,
}

#[derive(Deserialize)]
struct Row {
    id: u64,
    name: String,
    kind: Kind,
    visible: Option<bool>,
    caption: Option<String>,
    glyph: Option<String>,
}

#[derive(Clone, Copy)]
struct Node<'a> {
    row: &'a Row,
    parent: Option<u64>,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum TreeEvent {
    Select { id: u64 },
    Delete,
}

crate::instrument_view!(RegistryTree, Snapshot, TreeEvent, render);

#[derive(Clone, Copy)]
struct Tree {
    send: Callback<TreeEvent>,
    collapsed: Signal<HashSet<u64>>,
    focus: Signal<bool>,
}

#[derive(Clone, Copy)]
struct Navigation {
    selected: Option<u64>,
    id: u64,
    parent: Option<u64>,
    expanded: Option<bool>,
    previous: Option<u64>,
    next: Option<u64>,
    child: Option<u64>,
    first: Option<u64>,
    last: Option<u64>,
}

impl Tree {
    fn toggle(mut self, id: u64) {
        let mut closed = self.collapsed.write();
        if !closed.remove(&id) {
            closed.insert(id);
        }
    }

    fn key(mut self, event: &KeyboardEvent, nav: Navigation) {
        let target = match event.key() {
            Key::ArrowUp => nav.previous,
            Key::ArrowDown => nav.next,
            Key::Home => nav.first,
            Key::End => nav.last,
            Key::ArrowLeft if nav.expanded != Some(true) => nav.parent,
            Key::ArrowRight if nav.expanded != Some(false) => nav.child,
            Key::ArrowLeft | Key::ArrowRight => {
                self.toggle(nav.id);
                None
            }
            Key::Delete => {
                self.send.call(TreeEvent::Delete);
                None
            }
            _ => return,
        };
        event.prevent_default();
        if let Some(id) = target
            && Some(id) != nav.selected
        {
            self.focus.set(true);
            self.send.call(TreeEvent::Select { id });
        }
    }
}

fn reveal(root: &web_sys::Element, focus: bool) {
    let Ok(Some(current)) = root.query_selector("[aria-selected=true]") else {
        return;
    };
    let options = web_sys::ScrollIntoViewOptions::new();
    options.set_block(web_sys::ScrollLogicalPosition::Nearest);
    current.scroll_into_view_with_scroll_into_view_options(&options);
    if focus && let Some(element) = current.dyn_ref::<web_sys::HtmlElement>() {
        let _ = element.focus();
    }
}

fn render(view: &Snapshot, send: Callback<TreeEvent>) -> Element {
    let mut tree = Tree {
        send,
        collapsed: use_signal(HashSet::new),
        focus: use_signal(|| false),
    };
    let mut root = use_signal(|| None::<web_sys::Element>);
    let mut group = None;
    let nodes: Vec<_> = view
        .rows
        .iter()
        .map(|row| {
            let parent = match row.kind {
                Kind::Group => {
                    group = Some(row.id);
                    None
                }
                Kind::Include => {
                    group = None;
                    None
                }
                Kind::Component => group,
            };
            Node { row, parent }
        })
        .collect();
    let owner = nodes
        .iter()
        .find(|node| Some(node.row.id) == view.selected)
        .and_then(|node| node.parent);
    use_effect(use_reactive((&view.selected, &owner), move |(_, owner)| {
        if let Some(id) = owner
            && tree.collapsed.peek().contains(&id)
        {
            tree.collapsed.write().remove(&id);
        }
        if let Some(element) = root.read().as_ref() {
            reveal(element, *tree.focus.peek());
            tree.focus.set(false);
        }
    }));
    let closed = tree.collapsed.read();
    let visible: Vec<_> = nodes
        .into_iter()
        .filter(|node| node.parent == owner || node.parent.is_none_or(|id| !closed.contains(&id)))
        .collect();
    rsx! {
        div {
            class: "bar-tree",
            role: "tree",
            aria_label: "Groups and components",
            onmounted: move |event| root.set(Some(event.as_web_event())),
            for (index, node) in visible.iter().enumerate() {
                {entry(tree, view, &visible, index, *node)}
            }
        }
    }
}

fn entry(tree: Tree, view: &Snapshot, nodes: &[Node<'_>], index: usize, node: Node<'_>) -> Element {
    let row = node.row;
    let id = row.id;
    let caption = row.caption.as_ref().unwrap_or(&row.name);
    let is_group = row.kind == Kind::Group;
    let chosen = view.selected == Some(id);
    let next = nodes.get(index + 1);
    let nav = Navigation {
        selected: view.selected,
        id,
        parent: node.parent,
        expanded: is_group.then(|| !tree.collapsed.read().contains(&id)),
        previous: index.checked_sub(1).map(|i| nodes[i].row.id),
        next: next.map(|n| n.row.id),
        child: next
            .filter(|n| is_group && n.parent == Some(id))
            .map(|n| n.row.id),
        first: nodes.first().map(|n| n.row.id),
        last: nodes.last().map(|n| n.row.id),
    };
    rsx! {
        button {
            key: "{id}",
            r#type: "button",
            role: "treeitem",
            aria_level: if node.parent.is_some() { "2" } else { "1" },
            title: "{row.name}",
            aria_expanded: nav.expanded.map(|value| value.to_string()),
            aria_selected: "{chosen}",
            tabindex: if chosen { "0" } else { "-1" },
            disabled: view.disabled,
            onclick: move |_| tree.send.call(TreeEvent::Select { id }),
            ondoubleclick: move |_| { if is_group { tree.toggle(id); } },
            onkeydown: move |event| tree.key(&event, nav),
            if is_group {
                span {
                    class: "bar-disclosure",
                    aria_hidden: "true",
                    onclick: move |_| tree.toggle(id),
                    ondoubleclick: move |event| event.stop_propagation(),
                    {icon(None)}
                }
            }
            if view.show_icons {
                if let Some(glyph) = &row.glyph {
                    img {
                        alt: "",
                        src: "{glyph}",
                    }
                } else {
                    {icon(Some(row.kind))}
                }
            }
            span {
                class: "bar-row-name",
                "{caption}"
                if row.kind == Kind::Component && row.glyph.is_none() && &row.name != caption {
                    small { "{row.name}" }
                }
            }
            if is_group && row.visible == Some(false) { small { "Hidden" } }
            if row.kind == Kind::Include { small { "Include" } }
        }
    }
}

fn icon(kind: Option<Kind>) -> Element {
    let path_data = match kind {
        None => "M8 5l7 7-7 7",
        Some(Kind::Group) => "M3 7V4h6l3 3h9v13H3z M3 10h18",
        Some(Kind::Include) => "M4 4h4v16H4z M10 4h4v16h-4z M16 5l4-1 3 15-4 1z",
        Some(Kind::Component) => "M3 5h18v14H3z M7 9h4v6H7z M15 9h2m-2 3h2m-2 3h2",
    };
    rsx! {
        svg {
            class: "icon",
            view_box: "0 0 24 24",
            "aria-hidden": "true",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.65",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            path { d: path_data }
        }
    }
}
