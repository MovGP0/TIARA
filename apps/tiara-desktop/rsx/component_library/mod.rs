//! Shared library drawings, pin controls, pickers and registry editing.
mod bonds;
mod drawing;
mod fields;
mod functions;
mod names;
mod picker;
mod power;
mod tree;

use serde::Deserialize;

#[derive(Default, Deserialize)]
#[serde(default)]
struct Pin {
    number: String,
    name: String,
    electrical: String,
    shape: String,
    hidden: bool,
    position_nm: [f64; 2],
    angle: f64,
    length_nm: f64,
    number_size_nm: f64,
    name_size_nm: f64,
    show_stack_numbers: bool,
    functions: Option<Vec<Role>>,
    function: Option<usize>,
}

#[derive(Deserialize)]
struct Role {
    name: String,
    electrical: String,
    shape: String,
}

impl Pin {
    fn roles(&self) -> &[Role] {
        self.functions.as_deref().unwrap_or_default()
    }

    fn label(&self) -> &str {
        if self.name.is_empty() {
            "Unnamed"
        } else {
            &self.name
        }
    }
}
