//! Virtualized HDL gutter. The sibling source element remains one selectable
//! block, with viewport height and scroll offsets measured by the browser.
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::rc::Rc;

crate::instrument_view!(HdlSourcePane, Snapshot, SourceCommand, render);

#[derive(Deserialize)]
struct Point {
    line: usize,
    column: usize,
}

#[derive(Deserialize)]
struct Unit {
    source: String,
    statements: Vec<Point>,
}

#[derive(Deserialize)]
struct Snapshot {
    unit: Option<Unit>,
    line: usize,
    current: Option<Point>,
    breaks: BTreeSet<usize>,
    start: usize,
    count: usize,
    measurement: u32,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum SourceCommand {
    ToggleCommand { line: usize },
    ViewportResponse { lines: usize, measurement: u32 },
}

struct Listing {
    text: String,
    offsets: Vec<usize>,
    executable: BTreeSet<usize>,
}

impl Listing {
    fn new(unit: Option<&Unit>) -> Self {
        let text = unit.map_or_else(String::new, |unit| {
            unit.source.replace("\r\n", "\n").replace('\r', "\n")
        });
        let offsets = std::iter::once(0)
            .chain(text.match_indices('\n').map(|(index, _)| index + 1))
            .collect();
        let executable = unit
            .into_iter()
            .flat_map(|unit| unit.statements.iter().map(|s| s.line))
            .collect();
        Self {
            text,
            offsets,
            executable,
        }
    }

    fn prefix(&self, point: &Point) -> String {
        let Some(&offset) = self.offsets.get(point.line.saturating_sub(1)) else {
            return String::new();
        };
        // The compiler counts Unicode scalar values. CSS measures tabs and
        // variable-width glyphs using the same font as the source.
        self.text[offset..]
            .chars()
            .take_while(|&ch| ch != '\n')
            .take(point.column.saturating_sub(1))
            .collect()
    }
}

fn render(snapshot: &Snapshot, send: Callback<SourceCommand>) -> Element {
    let listing = use_hook(|| Rc::new(Listing::new(snapshot.unit.as_ref())));
    let lines = listing.offsets.len();
    let start = snapshot.start.min(lines);
    let end = start.saturating_add(snapshot.count).min(lines);
    let prefix = snapshot.current.as_ref().map(|point| listing.prefix(point));
    use_effect(use_reactive(
        (&snapshot.measurement,),
        move |(measurement,)| {
            send.call(SourceCommand::ViewportResponse { lines, measurement });
        },
    ));
    rsx! {
        div {
            class: "hdl-lines",
            style: "height:{lines}lh;padding-top:{start}lh",
            for line in start + 1..=end {
                div {
                    key: "{line}",
                    class: "hdl-row",
                    "data-selected": "{line == snapshot.line}",
                    "data-break": "{snapshot.breaks.contains(&line)}",
                    aria_current: snapshot.current.as_ref().is_some_and(|point| point.line == line).then_some("step"),
                    button {
                        r#type: "button",
                        class: "hdl-gutter",
                        disabled: !listing.executable.contains(&line),
                        aria_pressed: "{snapshot.breaks.contains(&line)}",
                        aria_label: "Toggle breakpoint at line {line}",
                        title: if listing.executable.contains(&line) { "Toggle breakpoint" } else { "No executable statement" },
                        onclick: move |_| send.call(SourceCommand::ToggleCommand { line }),
                        span { if snapshot.current.as_ref().is_some_and(|point| point.line == line) { "▶" } }
                        span {
                            if snapshot.breaks.contains(&line) { "●" }
                            else if listing.executable.contains(&line) { "○" }
                        }
                        "{line}"
                    }
                    if snapshot.current.as_ref().is_some_and(|point| point.line == line) {
                        span {
                            class: "hdl-offset",
                            aria_hidden: "true",
                            span {
                                style: "visibility:hidden",
                                {prefix.as_deref()}
                            }
                            span {}
                        }
                    }
                }
            }
        }
    }
}
