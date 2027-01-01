use super::{
    Fields, Reply, Trace, decimal, error, object, result_cell_label as label, row, selected, space,
    traces,
};
use js_sys::Array;
use wasm_bindgen::prelude::*;

struct Export {
    separator: String,
    output: String,
    lines: usize,
}

impl Export {
    fn number(&self, value: &JsValue) -> String {
        value.as_f64().filter(|v| v.is_finite()).map_or_else(
            || value.as_string().unwrap_or_default(),
            |n| decimal(n).replacen('.', &self.separator, 1),
        )
    }

    fn line(&mut self, text: &str) {
        self.output.push_str(text);
        self.output.push_str("\r\n");
        self.lines += 1;
    }

    fn block(&mut self, header: &str) {
        if self.lines != 0 {
            self.line("");
        }
        self.line(header);
    }

    fn finish(self, curve: bool) -> Reply<JsValue> {
        if self.lines < 2 {
            return Err(error("No values are available to export."));
        }
        let result = object();
        result.put("target", if curve { "curve" } else { "diagram" })?;
        result.put("text", self.output)?;
        Ok(result)
    }

    fn table(&mut self, table: &JsValue) {
        self.line(&row(table
            .items("columns")
            .iter()
            .map(|name| label(&name.sample()))));
        for record in table.items("rows").iter() {
            let values = record.unchecked_ref::<Array>();
            self.line(&row(values.iter().map(|cell| self.number(&cell))));
        }
    }

    fn noise(&mut self, x: &str, table: &JsValue, indexes: &[u32], columns: &[Trace]) {
        self.line(&row(
            std::iter::once(x.to_owned()).chain(columns.iter().map(|column| label(&column.title)))
        ));
        for record in table.items("rows").iter() {
            let values = std::iter::once(0).chain(indexes.iter().map(|i| i + 1));
            self.line(&row(values.map(|i| self.number(&record.at(i)))));
        }
    }

    fn digital_row(&mut self, lane: &Trace, time: &JsValue, value: &JsValue) -> Reply<()> {
        if lane.members > 0 && value.sample().encode_utf16().count() != lane.members as usize {
            return Err(error("Missing digital bus states."));
        }
        let cells = lane
            .display
            .invoke("cells", &[value])?
            .dyn_into::<Array>()?;
        self.line(&row(
            std::iter::once(self.number(time)).chain(cells.iter().map(|v| label(&v.sample())))
        ));
        Ok(())
    }

    // Diagrams include both ends of a held interval. The table keeps only
    // original transitions, including multiple transitions at a single time.
    fn digital(&mut self, x: &str, lane: &Trace, end: Option<f64>) -> Reply<()> {
        let names = lane.display.items("columns");
        let titles = if names.length() == 0 {
            label(&lane.title)
        } else {
            row(names.iter().map(|n| label(&n.sample())))
        };
        self.block(&format!("{x}\t{titles}"));
        let mut last = None::<JsValue>;
        for event in lane.samples.iter() {
            let time = event.field("time");
            if end.is_some()
                && let Some(previous) = &last
            {
                self.digital_row(lane, &time, &previous.field("value"))?;
            }
            self.digital_row(lane, &time, &event.field("value"))?;
            last = Some(event);
        }
        if let (Some(last), Some(end)) = (last, end)
            && last.field("time").as_f64().is_some_and(|t| end > t)
        {
            self.digital_row(lane, &end.into(), &last.field("value"))?;
        }
        Ok(())
    }

    fn analog(&mut self, x: &str, group: &[Trace], caption: &str) {
        let Some(first) = group.first() else {
            return;
        };
        let columns = if caption.is_empty() {
            row(group.iter().map(|column| label(&column.title)))
        } else {
            label(caption)
        };
        self.block(&format!("{x}\t{columns}"));
        for i in 0..first.samples.length() {
            let mut frequency = first.samples.get(i).at(0);
            if frequency.is_null_or_undefined() {
                frequency = first.amplitude.get(i).at(0);
            }
            let values = group
                .iter()
                .map(|column| self.number(&column.samples.get(i).at(1)));
            self.line(&row(std::iter::once(self.number(&frequency)).chain(values)));
        }
    }
}

fn same_grid(first: &Trace, next: &Trace) -> bool {
    first.samples.length() == next.samples.length()
        && (0..first.samples.length()).all(|i| first.grid(i) == next.grid(i))
}

fn last_time(plot: &JsValue) -> f64 {
    plot.field("xRange").at(1).as_f64().unwrap_or_else(|| {
        plot.items("digital")
            .iter()
            .map(|lane| {
                let events = lane.items("events");
                events
                    .get(events.length().saturating_sub(1))
                    .field("time")
                    .as_f64()
                    .unwrap_or_default()
            })
            .fold(f64::NEG_INFINITY, f64::max)
    })
}

fn axis_label(plot: &JsValue, state: &JsValue, table: bool, all: bool) -> String {
    let mut axis = plot.text("xLabel");
    if axis.is_empty() {
        axis.push('X');
    }
    if table {
        return label(&axis);
    }
    let title = state.field("axes").field("x").text("title");
    if !title.is_empty() {
        axis = title;
    }
    let short = axis
        .split(['[', '('])
        .next()
        .unwrap_or_default()
        .trim_matches(space);
    let prefix = if all { "*" } else { "" };
    format!("{prefix}{}", label(short))
}

#[wasm_bindgen]
pub fn result_export_text(query: &JsValue, helpers: &JsValue) -> Reply<JsValue> {
    let run = query.field("run");
    let table = query.field("table").is_truthy();
    let data = run.field("table");
    let mut export = Export {
        separator: query.text("decimal"),
        output: String::new(),
        lines: 0,
    };
    if run.field("phasorDiagram").is_truthy() {
        let values = super::selection::phasor_values(&run, &query.field("session"))?;
        let result = object();
        result.put("target", "diagram")?;
        result.put("text", format!("{values}\r\n"))?;
        return Ok(result);
    }
    // Fourier plots omit source harmonics and precision. Export the table.
    if run.field("archive").is_falsy()
        && (table
            || run.field("fourierSeries").is_truthy()
            || matches!(run.text("domain").as_str(), "point" | "smith"))
    {
        export.table(&data);
        return export.finish(false);
    }
    let plot = query.field("plot");
    let state = query.field("state");
    if plot.is_falsy() || state.is_falsy() {
        return Err(error("No result diagram is active."));
    }
    let count = traces(&plot).length();
    let chosen = if table {
        let index = query.field("tableIndex").as_f64().unwrap_or(-1.0);
        if index >= f64::from(count) {
            return Err(error("The result has no matching curves."));
        }
        if index >= 0.0 && index.fract() == 0.0 {
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "Only nonnegative integers below the array length are converted"
            )]
            let position = index as u32;
            Some(position)
        } else {
            None
        }
    } else {
        (0..count).find(|i| selected(&state, *i))
    };
    let indexes = chosen.map_or_else(|| (0..count).collect::<Vec<_>>(), |i| vec![i]);
    if indexes.is_empty() {
        return Err(error("The result has no matching curves."));
    }
    let x = axis_label(&plot, &state, table, chosen.is_none());
    let columns = indexes
        .iter()
        .map(|i| Trace::read(&plot, &state, *i, helpers))
        .collect::<Reply<Vec<_>>>()?;
    let width = data.items("columns").length();
    if run.field("noiseAnalysis").text("diagram") == "signalToNoise"
        && indexes.iter().all(|i| i + 1 < width)
    {
        export.noise(&x, &data, &indexes, &columns);
    } else if plot.field("digital").is_truthy() {
        let end = (!table).then(|| last_time(&plot));
        for column in &columns {
            export.digital(&x, column, end)?;
        }
    } else {
        let mut start = 0;
        while start < columns.len() {
            let mut end = start + 1;
            while end < columns.len() && same_grid(&columns[start], &columns[end]) {
                end += 1;
            }
            let caption = if table {
                helpers
                    .invoke("amplitudeCaption", &[&plot, &state, &indexes[start].into()])?
                    .sample()
            } else {
                String::new()
            };
            export.analog(&x, &columns[start..end], &caption);
            start = end;
        }
    }
    export.finish(chosen.is_some())
}
