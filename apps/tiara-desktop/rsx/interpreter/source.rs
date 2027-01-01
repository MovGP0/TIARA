//! Text selection and line numbers follow the live textarea. Only explicit
//! editor commands replace its value, preserving composition and native undo.
use super::{Direction, InterpreterCommand, Range, View};
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::HtmlTextAreaElement;

struct Binding {
    area: HtmlTextAreaElement,
    change: Closure<dyn Fn(web_sys::Event)>,
}

impl Drop for Binding {
    fn drop(&mut self) {
        for name in ["select", "selectionchange", "scroll"] {
            let _ = self
                .area
                .remove_event_listener_with_callback(name, self.change.as_ref().unchecked_ref());
        }
    }
}

fn selection(area: &HtmlTextAreaElement) -> Option<Range> {
    let direction = match area.selection_direction().ok().flatten().as_deref() {
        Some("forward") => Direction::Forward,
        Some("backward") => Direction::Backward,
        _ => Direction::None,
    };
    Some(Range {
        start: area.selection_start().ok()?? as usize,
        end: area.selection_end().ok()?? as usize,
        direction,
    })
}

fn bind(
    area: HtmlTextAreaElement,
    view: Signal<View>,
    send: Callback<InterpreterCommand>,
) -> Binding {
    let change = Closure::wrap(Box::new(move |event: web_sys::Event| {
        let Some(area) = event
            .target()
            .and_then(|t| t.dyn_into::<HtmlTextAreaElement>().ok())
        else {
            return;
        };
        if event.type_() == "scroll" {
            if let Some(gutter) = area.previous_element_sibling() {
                gutter.set_scroll_top(area.scroll_top());
            }
            return;
        }
        let Some(range) = selection(&area) else {
            return;
        };
        let changed = {
            let current = view.peek();
            !current.menu.busy
                && range != current.editor.range
                && area.value() == current.editor.source
        };
        if changed {
            send.call(InterpreterCommand::SelectionEvent { range });
        }
    }) as Box<dyn Fn(web_sys::Event)>);
    for name in ["select", "selectionchange", "scroll"] {
        let _ = area.add_event_listener_with_callback(name, change.as_ref().unchecked_ref());
    }
    Binding { area, change }
}

fn restore(area: &HtmlTextAreaElement, source: &str, range: Range) {
    if area.value() != source {
        area.set_value(source);
    }
    let direction = match range.direction {
        Direction::Forward => "forward",
        Direction::Backward => "backward",
        Direction::None => "none",
    };
    let _ = area.focus();
    let (Ok(start), Ok(end)) = (u32::try_from(range.start), u32::try_from(range.end)) else {
        return;
    };
    let _ = area.set_selection_range_with_direction(start, end, direction);
    let Some(style) = web_sys::window().and_then(|w| w.get_computed_style(area).ok().flatten())
    else {
        return;
    };
    let Ok(height) = style.get_property_value("line-height") else {
        return;
    };
    let Ok(height) = height.trim_end_matches("px").parse::<i32>() else {
        return;
    };
    let line = source
        .encode_utf16()
        .take(range.start)
        .filter(|&c| c == 10)
        .count();
    let Ok(line) = i32::try_from(line) else {
        return;
    };
    let top = line.saturating_mul(height);
    let visible = area.client_height();
    if top < area.scroll_top() || top + 2 * height > area.scroll_top() + visible {
        area.set_scroll_top((top - visible / 2).max(0));
    }
}

pub(super) fn render(view: &View, send: Callback<InterpreterCommand>, gutter: String) -> Element {
    let mut field = use_signal(|| None::<Binding>);
    let state: Signal<View> = use_context();
    use_effect(use_reactive(
        (&view.visible, &view.activation),
        move |(visible, _)| {
            if visible && let Some(binding) = field.read().as_ref() {
                let _ = binding.area.focus();
            }
        },
    ));
    use_effect(use_reactive((&view.editor.caret,), move |(caret,)| {
        if caret > 0
            && let Some(binding) = field.read().as_ref()
        {
            let current = state.peek();
            restore(&binding.area, &current.editor.source, current.editor.range);
        }
    }));
    rsx! {
        div {
            class: "interpreter-source",
            div {
                aria_hidden: "true",
                class: "interpreter-gutter",
                {gutter}
            }
            textarea {
                aria_label: "Interpreter source",
                spellcheck: "false",
                "autocorrect": "off",
                "autocapitalize": "off",
                wrap: "off",
                readonly: view.menu.busy,
                initial_value: "{view.editor.source}",
                placeholder: "Enter a program and press F9 to run it.",
                onmounted: move |event| {
                    if let Ok(area) = event.as_web_event().dyn_into::<HtmlTextAreaElement>() {
                        field.set(Some(bind(area, state, send)));
                        send.call(InterpreterCommand::MountedEvent);
                    }
                },
                oninput: move |_| {
                    if let Some(binding) = field.peek().as_ref()
                        && let Some(range) = selection(&binding.area)
                    {
                        send.call(InterpreterCommand::InputEvent {
                            source: binding.area.value(),
                            range,
                        });
                    }
                },
            }
        }
    }
}
