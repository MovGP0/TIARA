mod diagram;
mod dtb;
mod generated;
mod inspector;
mod python;
mod terminal;
mod time_plot;

use serde::{Deserialize, Serialize};

#[derive(Clone, Deserialize, Serialize)]
struct Font {
    family: String,
    size: f64,
    bold: bool,
    italic: bool,
}

impl Font {
    const fn weight(&self) -> &'static str {
        if self.bold { "bold" } else { "normal" }
    }

    const fn style(&self) -> &'static str {
        if self.italic { "italic" } else { "normal" }
    }
}

fn number(value: f64) -> String {
    js_sys::Number::from(value)
        .to_string_with_radix(10)
        .map_or_else(|_| value.to_string(), String::from)
}
