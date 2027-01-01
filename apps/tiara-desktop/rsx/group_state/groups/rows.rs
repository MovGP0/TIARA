use super::{Actions, EditCommand, Group, Parent, Part, Source, Tree};
use crate::group_state::icon;
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use wasm_bindgen::JsCast;
use web_sys::HtmlElement;

pub(super) fn token(id: Parent) -> String {
    id.map_or_else(|| "root".to_owned(), |id| id.to_string())
}

impl Actions {
    pub(super) fn navigate(self, event: &KeyboardEvent) {
        let key = event.key();
        if !matches!(
            key,
            Key::ArrowUp | Key::ArrowDown | Key::Home | Key::End | Key::ArrowLeft | Key::ArrowRight
        ) {
            return;
        }
        event.prevent_default();
        event.stop_propagation();
        let Some(row) = event
            .as_web_event()
            .target()
            .and_then(|el| el.dyn_into::<HtmlElement>().ok())
        else {
            return;
        };
        if row.get_attribute("role").as_deref() != Some("treeitem") {
            return;
        }
        if let Some(id) = row.get_attribute("data-group-drop")
            && matches!(key, Key::ArrowLeft | Key::ArrowRight)
        {
            self.show(id.parse().ok(), key == Key::ArrowRight);
            return;
        }
        let Ok(Some(tree)) = row.closest("[role=tree]") else {
            return;
        };
        let Ok(rows) = tree.query_selector_all("[role=treeitem]") else {
            return;
        };
        let Some(index) = (0..rows.length()).find(|&i| row.is_same_node(rows.item(i).as_ref()))
        else {
            return;
        };
        let next = match key {
            Key::Home => 0,
            Key::End => rows.length() - 1,
            Key::ArrowUp => index.saturating_sub(1),
            _ => index + 1,
        };
        if let Some(node) = rows
            .item(next)
            .and_then(|node| node.dyn_into::<HtmlElement>().ok())
        {
            let _ = node.focus();
        }
    }

    fn start(mut self, event: &DragEvent, source: Source) {
        if let Some(transfer) = event.as_web_event().data_transfer() {
            transfer.set_effect_allowed("move");
            let _ = transfer.set_data("application/x-tiara-group", "move");
        }
        self.drag.set(Some(source));
    }

    fn clear(mut self) {
        self.drag.set(None);
        self.over.set(None);
    }

    fn drag_over(mut self, event: &DragEvent, id: Parent) {
        let tree = self.tree.peek();
        if !tree.sheet.editable
            || !self
                .drag
                .peek()
                .as_ref()
                .is_some_and(|source| tree.can_move(source, id))
        {
            return;
        }
        event.prevent_default();
        if let Some(transfer) = event.as_web_event().data_transfer() {
            transfer.set_drop_effect("move");
        }
        if *self.over.peek() != Some(id) {
            self.over.set(Some(id));
        }
    }

    fn drop_on(mut self, event: &DragEvent, id: Parent) {
        event.prevent_default();
        let source = self.drag.write().take();
        self.over.set(None);
        if let Some(source) = source {
            self.transfer(source, id);
        }
    }

    fn part(self, tree: &Tree, item: &Part, parent: Parent, depth: usize) -> Element {
        let id = item.id;
        let selected = tree.sheet.selected.contains(&id);
        let editable = tree.sheet.editable;
        let label = if item.label.is_empty() {
            &item.kind
        } else {
            &item.label
        };
        let padding = depth * 12 + 30;
        let level = depth + 2;
        rsx! {
            div {
                class:"groups-row",
                padding_left:"{padding}px",
                button {
                    r#type:"button",
                    role:"treeitem",
                    "aria-level":"{level}",
                    "aria-selected":"{selected}",
                    disabled:!editable,
                    title:"{item.label} · {item.kind}",
                    draggable:"{editable}",
                    "data-group-part":"{id}",
                    ondragstart:move |event| {
                        let tree = self.tree.peek();
                        let ids = if tree.direct.contains(&id) {tree.direct.clone()} else {vec![id]};
                        self.start(&event,Source::Parts{ids,parent});
                    },
                    ondragend:move |_|self.clear(),
                    onclick:move |_| {
                        let mut commands=Vec::new();
                        if parent != self.tree.peek().sheet.active {commands.push(EditCommand::FocusGroup{id:parent});}
                        commands.push(EditCommand::Select{id});
                        self.edit.call(commands);
                    },
                    {icon(&tree.sheet.icons.circuit)}
                    span {"{label}"}
                    small {"{item.kind}"}
                }
            }
        }
    }

    pub(super) fn branch(mut self, tree: &Tree, group: Option<&Group>, depth: usize) -> Element {
        let id = group.map(|g| g.id);
        let parent = group.and_then(|g| g.parent);
        let label = group.map_or("All", |g| g.name.as_str());
        let count = group.map_or_else(
            || tree.sheet.parts.len() + tree.sheet.wires,
            |g| g.members.len(),
        );
        let expanded = !self.collapsed.read().contains(&id);
        let over = *self.over.read() == Some(id);
        let expandable = tree.branches.contains_key(&id) || tree.parts.contains_key(&id);
        let toggle = if expanded { "Collapse" } else { "Expand" };
        let padding = depth * 12;
        let level = depth + 1;
        let selected = tree.sheet.active == id;
        let draggable = tree.sheet.editable && group.is_some();
        let children = tree.branches.get(&id).map_or(&[][..], Vec::as_slice);
        let parts = tree.parts.get(&id).map_or(&[][..], Vec::as_slice);
        rsx! {
            div {
                div {
                    class:"groups-row",
                    padding_left:"{padding}px",
                    button {
                        r#type:"button",
                        class:"groups-toggle",
                        "aria-label":"{toggle} {label}",
                        "aria-expanded":"{expanded}",
                        disabled:!expandable,
                        tabindex:"-1",
                        onclick:move |_|self.show(id,!expanded),
                        {icon(&tree.sheet.icons.chevron)}
                    }
                    button {
                        r#type:"button",
                        role:"treeitem",
                        "aria-level":"{level}",
                        "aria-selected":"{selected}",
                        "aria-expanded":expandable.then(||expanded.to_string()),
                        "aria-label":label,
                        title:label,
                        disabled:!tree.sheet.editable,
                        "data-group-drop":token(id),
                        "data-sheet-owner":tree.sheet.owner.clone(),
                        "data-over":"{over}",
                        draggable:"{draggable}",
                        ondragstart:move |event| {
                            if let Some(id) = id {self.start(&event,Source::Group{id,parent});}
                        },
                        ondragend:move |_|self.clear(),
                        ondragover:move |event|self.drag_over(&event,id),
                        ondragleave:move |_|self.over.set(None),
                        ondrop:move |event|self.drop_on(&event,id),
                        onclick:move |_| {
                            self.show(id,true);
                            self.edit.call(vec![EditCommand::FocusGroup{id}]);
                        },
                        {icon(&tree.sheet.icons.groups)}
                        span {"{label}"}
                        small {"{count}"}
                    }
                }
                if expanded {
                    for &index in children {
                        {self.branch(tree,Some(&tree.sheet.groups[index]),depth+1)}
                    }
                    for &index in parts {
                        {self.part(tree,&tree.sheet.parts[index],id,depth)}
                    }
                }
            }
        }
    }
}
