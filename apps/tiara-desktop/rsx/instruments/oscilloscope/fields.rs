//! Scope editors commit on blur. Incoming sweep frames must not cancel an edit.
use crate::instruments::controls::{commit_on_enter, input_element};
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use wasm_bindgen::JsCast;

pub(super) fn number(
    label: &str,
    value: f64,
    min: Option<f64>,
    max: Option<f64>,
    integer: bool,
    set: impl Fn(f64) + 'static,
) -> Element {
    let set = Callback::new(set);
    let step = if integer { "1" } else { "any" };
    rsx! {
        label { "{label}"
            for id in [format!("{label}:{value}")] {
                input { key:"{id}", r#type:"number", required:true, initial_value:"{value}",step,
                    min:min.map(|v|v.to_string()),max:max.map(|v|v.to_string()),
                    onkeydown:move |event| {
                        if event.key()==Key::Escape {
                            if let Some(input)=event.as_web_event().target().and_then(|el|el.dyn_into::<web_sys::HtmlInputElement>().ok()){
                                input.set_value(&value.to_string());
                            }
                            event.stop_propagation();
                        }
                        commit_on_enter(&event);
                    },
                    onblur:move |event| {
                        let Some(input)=input_element(&event) else {return};
                        let next=input.value_as_number();
                        if !input.check_validity() || !next.is_finite() {
                            input.set_value(&value.to_string());
                        } else if next.to_bits()!=value.to_bits() {set.call(next);}
                    }
                }
            }
        }
    }
}

pub(super) fn choice<L: AsRef<str>, V: ToString>(
    label: &str,
    current: &str,
    options: impl IntoIterator<Item = (V, L)>,
    set: impl Fn(String) + 'static,
) -> Element {
    rsx! {
        label { "{label}"
            select { aria_label:label,value:current,onchange:move |event|set(event.value()),
                for (value,name) in options {
                    option { value:value.to_string(),selected:value.to_string()==current, {name.as_ref()} }
                }
            }
        }
    }
}
pub(super) fn list<S: AsRef<str>>(
    label: &str,
    current: &str,
    options: &[S],
    set: impl Fn(String) + 'static,
) -> Element {
    choice(
        label,
        current,
        options.iter().map(|name| (name.as_ref(), name.as_ref())),
        set,
    )
}
