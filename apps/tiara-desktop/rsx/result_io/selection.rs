use super::{
    Fields, Reply, Trace, error, object, result_cell_label as label, row, selected, traces,
};
use js_sys::{Array, Object};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn clipboard_plots(query: &JsValue, helpers: &JsValue) -> Reply<Array> {
    let plots = query.items("plots");
    let run = query.field("run");
    let all = query.field("all").is_truthy();
    let result = Array::new();
    for index in 0..plots.length() {
        if !all && query.field("active").as_f64() != Some(f64::from(index)) {
            continue;
        }
        let plot = plots.get(index);
        let mut state = query.field("states").at(index);
        if state.is_null_or_undefined() {
            state = helpers.invoke("initialPlot", &[&plot, &run.field("curveWidth")])?;
        }
        let indexes = Array::new();
        for trace in 0..traces(&plot).length() {
            if all || selected(&state, trace) {
                indexes.push(&trace.into());
            }
        }
        if indexes.length() == 0 {
            continue;
        }
        let copy: JsValue = Object::assign(&Object::new(), plot.unchecked_ref()).into();
        let entry = object();
        let mut figures = JsValue::UNDEFINED;
        if all {
            figures = state.field("drawings");
            if figures.is_null_or_undefined() {
                figures = plot.field("savedFigures");
            }
            entry.put(
                "annotations",
                query.field("session").invoke("getText", &[])?.at(index),
            )?;
        }
        copy.put("savedFigures", figures)?;
        let mut groups = state.field("groups");
        if groups.is_null_or_undefined() {
            groups = run.field("curveGroups");
        }
        entry.put("groups", groups)?;
        entry.put("plot", copy)?;
        entry.put("state", state)?;
        entry.put("indexes", indexes)?;
        result.push(&entry);
    }
    Ok(result)
}

#[wasm_bindgen]
pub fn comparison_curves(entries: &Array, helpers: &JsValue) -> Reply<Array> {
    let result = Array::new();
    for entry in entries.iter() {
        let plot = entry.field("plot");
        if plot.field("digital").is_truthy() {
            continue;
        }
        let state = entry.field("state");
        for index in entry.items("indexes").iter() {
            let curve = js_sys::Reflect::get(&plot.field("curves"), &index)?;
            let mut style = js_sys::Reflect::get(&state.field("styles"), &index)?;
            if style.is_null_or_undefined() {
                style = helpers.invoke(
                    "curveStyle",
                    &[
                        &curve.field("name"),
                        &state.field("birthWidth"),
                        &curve.field("pen"),
                    ],
                )?;
            }
            let copy = object();
            copy.put("style", style)?;
            copy.put("points", curve.field("points"))?;
            result.push(&copy);
        }
    }
    Ok(result)
}

struct ClipboardText {
    output: String,
    units: usize,
}

impl ClipboardText {
    fn line(&mut self, text: &str) -> Reply<()> {
        self.units += text.encode_utf16().count() + 2;
        if self.units > 32 * 1024 * 1024 {
            return Err(error(
                "Too many values for the clipboard. Select fewer curves.",
            ));
        }
        self.output.push_str("\r\n");
        self.output.push_str(text);
        Ok(())
    }
}

impl Trace {
    fn headings(&self, x: &str, cells: &mut Vec<String>) {
        cells.push(label(x));
        if let Some(format) = self.display.field("format").as_string() {
            cells.push(label(&format!("{} ({format})", self.title)));
        }
        let names = self.display.items("members");
        if names.length() > 0 {
            let members = String::from(names.join(", "));
            cells.push(label(&format!("{} ({members})", self.title)));
        } else {
            cells.push(label(&self.title));
        }
    }

    fn append(&self, index: u32, cells: &mut Vec<String>) -> Reply<()> {
        let sample = self.samples.get(index);
        let formatted = self.display.field("format").is_truthy();
        if sample.is_null_or_undefined() {
            cells.push(self.amplitude.get(index).at(0).sample());
            cells.push(String::new());
            if formatted {
                cells.push(String::new());
            }
        } else if self.display.is_truthy() {
            let raw = sample.field("value");
            cells.push(sample.field("time").sample());
            if formatted {
                cells.push(label(&self.display.invoke("value", &[&raw])?.sample()));
            }
            cells.push(label(&self.display.invoke("select", &[&raw])?.sample()));
        } else {
            cells.push(sample.at(0).sample());
            cells.push(sample.at(1).sample());
        }
        Ok(())
    }
}

#[wasm_bindgen]
pub fn clipboard_values(name: &str, entries: &Array, helpers: &JsValue) -> Reply<String> {
    let output = label(name);
    let mut text = ClipboardText {
        units: output.encode_utf16().count(),
        output,
    };
    for entry in entries.iter() {
        let plot = entry.field("plot");
        let state = entry.field("state");
        text.line(&label(&plot.text("title")))?;
        let mut columns = Vec::new();
        let mut cells = Vec::new();
        let x = plot.text("xLabel");
        for column in entry.items("indexes").iter() {
            let index = column.unchecked_into::<js_sys::Number>().value_of();
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "Trace indexes are array positions from clipboard_plots"
            )]
            let trace = Trace::read(&plot, &state, index as u32, helpers)?;
            trace.headings(&x, &mut cells);
            columns.push(trace);
        }
        text.line(&row(cells))?;
        let count = columns
            .iter()
            .map(|t| t.samples.length())
            .max()
            .unwrap_or_default();
        for index in 0..count {
            let mut cells = Vec::new();
            for trace in &columns {
                trace.append(index, &mut cells)?;
            }
            text.line(&row(cells))?;
        }
    }
    Ok(text.output)
}

#[wasm_bindgen]
pub fn phasor_values(run: &JsValue, session: &JsValue) -> Reply<String> {
    let diagram = run.field("phasorDiagram");
    if !diagram.is_truthy() {
        return Err(error("No phasor page is active."));
    }
    let styles = session.invoke("getPhasor", &[])?.field("styles");
    let mut output = String::from("Vector\tReal part\tImaginary part\tAmplitude\tPhase [°]\tUnit");
    let vectors = diagram.items("vectors");
    for i in 0..vectors.length() {
        let v = vectors.get(i);
        let name = styles
            .at(i)
            .field("name")
            .as_string()
            .unwrap_or_else(|| v.text("name"));
        output.push_str("\r\n");
        output.push_str(&row([
            label(&name),
            v.field("real").sample(),
            v.field("imaginary").sample(),
            v.field("amplitude").sample(),
            v.field("phase").sample(),
            label(&v.text("unit")),
        ]));
    }
    Ok(output)
}
