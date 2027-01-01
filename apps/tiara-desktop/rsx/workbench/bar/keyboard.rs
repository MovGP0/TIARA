use super::{Bar, Row};
use dioxus::prelude::*;
use dioxus_web::WebEventExt;

impl Bar {
    pub(super) fn root_key(self, event: &KeyboardEvent, index: usize) {
        let expand = !self.open.peek().is_empty();
        match event.key() {
            Key::ArrowDown | Key::ArrowUp => self.show(vec![index], true),
            Key::ArrowRight => self.switch(index + 1, expand),
            Key::ArrowLeft => self.switch(index + self.count - 1, expand),
            Key::Escape => self.show(Vec::new(), false),
            _ => return,
        }
        event.prevent_default();
    }
}

struct Choice {
    index: usize,
    accelerator: Option<String>,
    branch: bool,
}

pub(super) struct Rows {
    path: Vec<usize>,
    choices: Vec<Choice>,
}

impl Rows {
    pub(super) fn new(path: &[usize], items: &[Row]) -> Self {
        let choices = items
            .iter()
            .enumerate()
            .filter(|(_, row)| !row.disabled && !row.separator)
            .map(|(index, row)| Choice {
                index,
                accelerator: row
                    .accelerator
                    .and_then(|i| row.label.encode_utf16().nth(i))
                    .and_then(|code| char::from_u32(u32::from(code)))
                    .map(|c| c.to_lowercase().to_string()),
                branch: !row.children.is_empty(),
            })
            .collect();
        Self {
            path: path.to_vec(),
            choices,
        }
    }

    fn child(&self, index: usize) -> Vec<usize> {
        let mut path = self.path.clone();
        path.push(index);
        path
    }

    fn active(&self, bar: Bar) -> Option<usize> {
        let frame = bar.frame.peek();
        let element = frame.as_ref()?.owner_document()?.active_element()?;
        let path = element.get_attribute("data-menu-path")?;
        self.choices
            .iter()
            .position(|choice| super::key(&self.child(choice.index)) == path)
    }

    fn accelerate(&self, bar: Bar, active: Option<&Choice>, key: &str) -> bool {
        let key = key.to_lowercase();
        let mut matches = self
            .choices
            .iter()
            .filter(|choice| choice.accelerator.as_ref() == Some(&key));
        let Some(first) = matches.next() else {
            return false;
        };
        if matches.clone().next().is_none() {
            bar.activate(self.child(first.index), first.branch);
        } else {
            let next = active
                .filter(|value| value.index >= first.index)
                .and_then(|value| matches.find(|choice| choice.index > value.index))
                .unwrap_or(first);
            bar.focus_node(&self.child(next.index));
        }
        true
    }

    pub(super) fn handle(&self, bar: Bar, event: &KeyboardEvent) {
        let active = self.active(bar);
        let current = active.map(|position| &self.choices[position]);
        let count = self.choices.len();
        let key = event.key();
        match key {
            Key::ArrowDown | Key::ArrowUp | Key::Home | Key::End => {
                if count > 0 {
                    let next = match key {
                        Key::Home => 0,
                        Key::End => count - 1,
                        Key::ArrowDown => active.map_or(0, |i| (i + 1) % count),
                        _ => (active.unwrap_or(count - 1) + count - 1) % count,
                    };
                    bar.focus_node(&self.child(self.choices[next].index));
                }
            }
            Key::ArrowRight => {
                if let Some(row) = current.filter(|item| item.branch) {
                    bar.show(self.child(row.index), true);
                } else if self.path.len() == 1 {
                    bar.switch(self.path[0] + 1, true);
                }
            }
            Key::ArrowLeft | Key::Escape => {
                if self.path.len() > 1 || key == Key::Escape {
                    bar.show(self.path[..self.path.len() - 1].to_vec(), false);
                    bar.focus_node(&self.path);
                } else {
                    bar.switch(self.path[0] + bar.count - 1, true);
                }
            }
            Key::Character(text) => {
                let native = event.as_web_event();
                if native.ctrl_key()
                    || native.meta_key()
                    || text == " "
                    || text.encode_utf16().count() != 1
                    || !self.accelerate(bar, current, &text)
                {
                    return;
                }
            }
            _ => return,
        }
        event.prevent_default();
        event.stop_propagation();
        event.as_web_event().stop_propagation();
    }
}
