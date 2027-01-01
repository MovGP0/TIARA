use super::{Drawing, Mode, Tool, Window, commands::Action};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(ResultsToolbar, Window, Action, toolbar);
crate::instrument_view!(ResultsControls, Controls, ControlCommand, controls);

struct Button<'a> {
    name: &'static str,
    command: Action,
    disabled: bool,
    pressed: Option<bool>,
    title: Option<&'a str>,
}

const fn button<'a>(name: &'static str, command: Action, disabled: bool) -> Button<'a> {
    Button {
        name,
        command,
        disabled,
        pressed: None,
        title: None,
    }
}

impl<'a> Button<'a> {
    const fn press(mut self, pressed: bool) -> Self {
        self.pressed = Some(pressed);
        self
    }
    const fn title(mut self, title: Option<&'a str>) -> Self {
        self.title = title;
        self
    }
}

impl Window {
    fn buttons(&self) -> Vec<Button<'_>> {
        use self::Action::{
            AutoLabelCommand, CircleCommand, CopyCommand, CursorsCommand, GridCommand,
            LegendCommand, LineCommand, ListCommand, NormalCommand, OpenCommand, PlaybackCommand,
            PointerCommand, ReferenceCommand, SaveCommand, SelectCommand, TextCommand,
            ZoomInCommand, ZoomOutCommand,
        };
        let grid = if !self.plot {
            "No diagram grid available"
        } else if self.reference {
            "Choose grid reference axes"
        } else {
            "Display grid"
        };
        let mut buttons = vec![
            button("Open", OpenCommand, self.busy)
                .title(Some("Open result files (.tdr, .csd, .s2p)")),
            button("Save", SaveCommand, self.busy || !self.can_save)
                .title(self.save_reason.as_deref()),
            button("Copy", CopyCommand, !self.can_copy),
            button("Select", SelectCommand, false).press(
                self.tool == Tool::Select
                    && !self.auto_label
                    && self.drawing.is_none()
                    && !self.pending,
            ),
            button("Zoom in", ZoomInCommand, !self.graph).press(self.tool == Tool::Zoom),
            button("Zoom out", ZoomOutCommand, !self.graph),
            button("100%", NormalCommand, !self.plot || self.digital),
            button(
                "Grid",
                if self.reference {
                    ReferenceCommand
                } else {
                    GridCommand
                },
                self.busy || !self.plot,
            )
            .press(self.plot && self.grid)
            .title(Some(grid)),
            button("Text", TextCommand, !self.can_annotate || self.busy).press(self.pending),
        ];
        if !self.phasor && !self.digital {
            buttons.push(
                button(
                    "Pointer",
                    PointerCommand,
                    !self.graph || self.comparing || self.busy || !self.annotations,
                )
                .press(self.tool == Tool::Pointer),
            );
        }
        if self.phasor {
            let disabled = self.mode != Mode::Curves || !self.defaults;
            buttons.push(button("Legend", LegendCommand, disabled));
            buttons.push(button("Auto label", AutoLabelCommand, disabled).press(self.auto_label));
        }
        if self.phasor || (self.plot && !self.digital) {
            let disabled = self.mode != Mode::Curves
                || self.busy
                || (!self.phasor && (!self.graph || self.comparing));
            buttons.push(
                button("Line", LineCommand, disabled).press(self.drawing == Some(Drawing::Line)),
            );
            buttons.push(
                button("Circle", CircleCommand, disabled)
                    .press(self.drawing == Some(Drawing::Circle)),
            );
        }
        buttons.push(button("Curve", ListCommand, !self.plot).press(self.list));
        buttons.push(button("Cursor", CursorsCommand, !self.plot).press(self.cursors));
        let reason = if self.playing {
            Some("Stop sound")
        } else if self.playable {
            None
        } else {
            Some("Select a speaker curve with audio in the visible time range.")
        };
        buttons.push(
            button(
                "Play sound",
                PlaybackCommand,
                !self.playing && !self.playable,
            )
            .press(self.playing)
            .title(reason),
        );
        buttons
    }
}

fn toolbar(view: &Window, send: Callback<Action>) -> Element {
    rsx! {
        div {
            class: "results-window-toolbar",
            role: "toolbar",
            aria_label: "Results tools",
            for item in view.buttons() {
                button {
                    key: "{item.name}",
                    disabled: item.disabled,
                    title: item.title.unwrap_or(if item.disabled { "This results workflow is not available yet." } else { item.name }).to_owned(),
                    "aria-pressed": item.pressed.map(|value| value.to_string()),
                    onclick: move |_| send.call(item.command),
                    "{item.name}"
                }
            }
        }
    }
}

#[derive(Deserialize)]
struct Binding {
    index: usize,
    x: String,
    y: String,
    names: Vec<String>,
}

#[derive(Deserialize)]
struct Controls {
    mode: Mode,
    available: bool,
    diagrams: Vec<Vec<usize>>,
    titles: Vec<String>,
    bindings: Vec<Binding>,
    plot: usize,
    rows: usize,
    row: usize,
    axis: Option<String>,
    digital: bool,
    lane: Option<usize>,
    lanes: Vec<Option<String>>,
    busy: bool,
}

#[derive(Serialize)]
#[allow(
    clippy::enum_variant_names,
    reason = "Each tag describes a typed interop command"
)]
enum ControlCommand {
    TableCommand,
    CurvesCommand,
    BindingCommand(usize),
    RowCommand(usize),
    AxisCommand(String),
    LaneCommand(usize),
    PropertiesCommand,
    AutomaticCommand,
}

fn controls(view: &Controls, send: Callback<ControlCommand>) -> Element {
    let diagram = view
        .diagrams
        .iter()
        .find(|group| group.contains(&view.plot))
        .and_then(|group| group.first())
        .copied()
        .unwrap_or_default();
    rsx! {
        div {
            class: "results-window-controls",
            div {
                role: "tablist",
                aria_label: "Analysis result views",
                button {
                    role: "tab",
                    disabled: !view.available,
                    aria_selected: "{view.mode == Mode::Curves}",
                    onclick: move |_| send.call(ControlCommand::CurvesCommand),
                    "Curves"
                }
                button {
                    role: "tab",
                    aria_selected: "{view.mode == Mode::Table}",
                    onclick: move |_| send.call(ControlCommand::TableCommand),
                    "Table"
                }
            }
            if !view.titles.is_empty() {
                label {
                    "Diagram"
                    select {
                        aria_label: "Result diagram",
                        value: "{diagram}",
                        onchange: move |event| {
                            if let Ok(index) = event.value().parse() { send.call(ControlCommand::BindingCommand(index)); }
                        },
                        for group in &view.diagrams {
                            if let Some(first) = group.first() {
                                option {
                                    key: "{first}",
                                    value: "{first}",
                                    {group.iter().filter_map(|&i| view.titles.get(i).map(String::as_str)).collect::<Vec<_>>().join(" / ")}
                                }
                            }
                        }
                    }
                }
            }
            if view.bindings.len() > 1 {
                label {
                    "Axes"
                    select {
                        aria_label: "Axis binding",
                        value: "{view.plot}",
                        onchange: move |event| {
                            if let Ok(index) = event.value().parse() { send.call(ControlCommand::BindingCommand(index)); }
                        },
                        for item in &view.bindings {
                            option {
                                key: "{item.index}",
                                value: "{item.index}",
                                "{item.x} / {item.y} · "
                                {item.names.join(", ")}
                            }
                        }
                    }
                }
            }
            if view.rows != 0 {
                label {
                    "Row"
                    select {
                        aria_label: "Result row",
                        value: "{view.row}",
                        onchange: move |event| {
                            if let Ok(index) = event.value().parse() { send.call(ControlCommand::RowCommand(index)); }
                        },
                        for row in 0..view.rows {
                            option { value: "{row}", "{row + 1}" }
                        }
                    }
                }
            }
            if let Some(axis) = &view.axis {
                {axis_options(view, axis, send)}
            }
        }
    }
}

fn axis_options(view: &Controls, axis: &str, send: Callback<ControlCommand>) -> Element {
    let selected = view
        .lane
        .map_or_else(|| axis.to_owned(), |lane| format!("lane-{lane}"));
    rsx! {
        label {
            "Axis"
            select {
                aria_label: "Result axis",
                value: selected,
                onchange: move |event| {
                    let choice = event.value();
                    if let Some(index) = choice.strip_prefix("lane-").and_then(|s| s.parse().ok()) {
                        send.call(ControlCommand::LaneCommand(index));
                    } else {
                        send.call(ControlCommand::AxisCommand(choice));
                    }
                },
                option { value: "x", "X" }
                if !view.digital { option { value: "y", "Y" } }
                for (index, label) in view.lanes.iter().enumerate() {
                    if let Some(name) = label {
                        option {
                            key: "{index}",
                            value: "lane-{index}",
                            "Lane {index + 1} · {name}"
                        }
                    }
                }
            }
        }
        button {
            disabled: view.busy,
            onclick: move |_| send.call(ControlCommand::PropertiesCommand),
            "Axis properties..."
        }
        button {
            disabled: view.lane.is_some(),
            onclick: move |_| send.call(ControlCommand::AutomaticCommand),
            "Automatic axis range"
        }
    }
}
