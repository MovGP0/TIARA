use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;

use crate::instruments::{power::PowerNumber, units::editable};

#[derive(Deserialize, Serialize, Clone)]
struct Condition {
    comparison: String,
    value: f64,
}

#[derive(Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Response {
    warning: bool,
    beeper: bool,
    output_off: bool,
}

#[derive(Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Rule {
    enabled: bool,
    voltage: Condition,
    current: Condition,
    power: Condition,
    after_voltage: String,
    after_current: String,
    response: Response,
}

struct Term<'a> {
    key: &'static str,
    title: &'static str,
    unit: &'static str,
    max: f64,
    condition: &'a Condition,
    join: Option<&'a str>,
}

impl Rule {
    fn new(rating: f64) -> Self {
        Self {
            voltage: Condition {
                comparison: "above".into(),
                value: rating / 2.0,
            },
            current: Condition {
                comparison: "off".into(),
                value: 1.5,
            },
            power: Condition {
                comparison: "off".into(),
                value: rating * 0.75,
            },
            after_voltage: "and".into(),
            after_current: "and".into(),
            response: Response {
                warning: true,
                beeper: true,
                output_off: true,
            },
            enabled: false,
        }
    }

    fn terms(&self, rating: f64) -> [Term<'_>; 3] {
        [
            Term {
                key: "voltage",
                title: "Voltage",
                unit: "V",
                max: rating,
                condition: &self.voltage,
                join: Some(&self.after_voltage),
            },
            Term {
                key: "current",
                title: "Current",
                unit: "A",
                max: 3.0,
                condition: &self.current,
                join: Some(&self.after_current),
            },
            Term {
                key: "power",
                title: "Power",
                unit: "W",
                max: rating * 3.0,
                condition: &self.power,
                join: None,
            },
        ]
    }

    const fn condition_mut(&mut self, index: usize) -> &mut Condition {
        match index {
            0 => &mut self.voltage,
            1 => &mut self.current,
            _ => &mut self.power,
        }
    }

    fn changed(&self, command: Command) -> Self {
        let mut next = self.clone();
        match command {
            Command::ToggleMonitorCommand => next.enabled = !next.enabled,
            Command::CompareCommand { index, comparison } => {
                next.condition_mut(index).comparison = comparison;
            }
            Command::ThresholdCommand { index, value } => next.condition_mut(index).value = value,
            Command::JoinCommand { index, join } => {
                if index == 0 {
                    next.after_voltage = join;
                } else {
                    next.after_current = join;
                }
            }
            Command::ResponseCommand { key, enabled } => match key {
                "warning" => next.response.warning = enabled,
                "beeper" => next.response.beeper = enabled,
                _ => next.response.output_off = enabled,
            },
        }
        next
    }
}

fn expression(rows: &[Term<'_>]) -> String {
    let mut groups = Vec::new();
    let mut group = Vec::new();
    for row in rows {
        let op = match row.condition.comparison.as_str() {
            "off" => continue,
            "above" => ">",
            _ => "<",
        };
        group.push(format!(
            "{} {op} {}",
            row.title,
            editable(row.condition.value, row.unit)
        ));
        if row.join == Some("or") {
            groups.push(std::mem::take(&mut group));
        }
    }
    if !group.is_empty() {
        groups.push(group);
    }
    groups
        .iter()
        .map(|g| {
            let text = g.join(" AND ");
            if groups.len() > 1 && g.len() > 1 {
                format!("({text})")
            } else {
                text
            }
        })
        .collect::<Vec<_>>()
        .join(" OR ")
}

#[derive(Deserialize)]
struct Snapshot {
    selected: usize,
    disabled: bool,
    rule: Option<Rule>,
}

enum Command {
    ToggleMonitorCommand,
    CompareCommand { index: usize, comparison: String },
    ThresholdCommand { index: usize, value: f64 },
    JoinCommand { index: usize, join: String },
    ResponseCommand { key: &'static str, enabled: bool },
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum MonitorCommand {
    UpdateMonitorCommand { rule: Rule },
}

crate::instrument_view!(SupplyMonitor, Snapshot, MonitorCommand, render);

fn render(view: &Snapshot, update: Callback<MonitorCommand>) -> Element {
    let rating = if view.selected == 2 { 5.0 } else { 30.0 };
    let rule = view.rule.clone().unwrap_or_else(|| Rule::new(rating));
    let source = rule.clone();
    let send = use_callback(move |command| {
        update.call(MonitorCommand::UpdateMonitorCommand {
            rule: source.changed(command),
        });
    });
    let enabled = rule.enabled;
    let channel = view.selected + 1;
    let rows = rule.terms(rating);
    let summary = expression(&rows);
    let response = &rule.response;
    let ready = !summary.is_empty() && (response.warning || response.beeper || response.output_off);
    let state = if enabled { "Monitoring" } else { "Off" };
    let choices = [
        ("warning", "Warning", response.warning),
        ("beeper", "Beeper", response.beeper),
        ("outputOff", "Output off", response.output_off),
    ];
    rsx! {
        section { class: "supply-monitor", aria_label: "CH{channel} monitor",
            div { class: "power-keys",
                button { class:"vi-key", r#type:"button", aria_pressed: "{enabled}", disabled: view.disabled || !ready,
                    onclick: move |event| {
                        if !enabled && let Some(input) = event.as_web_event().target()
                            .and_then(|el|el.dyn_into::<web_sys::Element>().ok())
                            .and_then(|el|el.closest(".supply-monitor").ok().flatten())
                            .and_then(|form|form.query_selector("input[aria-invalid=true]").ok().flatten())
                            .and_then(|el|el.dyn_into::<web_sys::HtmlInputElement>().ok()) {
                                let _ = input.focus();
                                return;
                        }
                        send.call(Command::ToggleMonitorCommand);
                    },
                    span { class: "vi-lamp", aria_hidden: "true" } "Monitor on"
                }
                strong { "CH{channel} · {state}" }
                small { if enabled { "Switch off to edit" } else { "Uses measured outputs" } }
            }
            fieldset { disabled: view.disabled || enabled,
                for (index,row) in rows.iter().enumerate() {
                    div { class: "monitor-term",
                        label { "{row.title}"
                            select { aria_label: "{row.title} comparison", value: "{row.condition.comparison}",
                                onchange: move |e| send.call(Command::CompareCommand { index, comparison: e.value() }),
                                option { value: "off", "Off" }
                                option { value: "above", "> Above" }
                                option { value: "below", "< Below" }
                            }
                        }
                        fieldset { disabled: row.condition.comparison == "off", PowerNumber {
                            label: format!("{} threshold",row.title),
                            compact: false,
                            min: 0.0,
                            max: row.max,
                            unit: row.unit.to_owned(),
                            value: row.condition.value,
                            change: move |value| send.call(Command::ThresholdCommand { index, value }),
                        } }
                        if let Some(join) = &row.join {
                            label { "Join"
                                select { disabled: row.condition.comparison == "off" || !rows[index+1..].iter().any(|r| r.condition.comparison != "off"), aria_label: "After {row.key}", value: "{join}",
                                    onchange: move |e| send.call(Command::JoinCommand { index, join: e.value() }),
                                    option { value: "and", "AND" } option { value: "or", "OR" }
                                }
                            }
                        }
                    }
                }
                div { class: "monitor-rule", if summary.is_empty() { "Select at least one comparison." } else { "{summary}" } }
                div { class: "monitor-response",
                    for (key,name,checked) in choices {
                        label { input { r#type: "checkbox", checked,
                            onchange: move |e| send.call(Command::ResponseCommand { key, enabled: e.checked() })
                        } "{name}" }
                    }
                }
                if !summary.is_empty() && !ready { small { role: "alert", "Select at least one response." } }
            }
        }
    }
}

#[derive(Deserialize)]
struct Alert {
    warning: bool,
    channel: u8,
    #[serde(rename = "outputOff")]
    output_off: bool,
    reading: super::Reading,
    unavailable: bool,
}

crate::instrument_view!(SupplyAlert, Alert, (), alert);

fn alert(view: &Alert, _: Callback<()>) -> Element {
    if !view.warning && !view.output_off && !view.unavailable {
        return rsx! {};
    }
    let event = view.reading.trip.as_ref().map_or_else(
        || {
            if view.output_off {
                "Output off".into()
            } else {
                "Warning".into()
            }
        },
        |trip| format!("{} trip", trip.to_uppercase()),
    );
    let values = view.reading.values().join(" · ");
    rsx! {
        div { class: "monitor-alert", role: if view.warning {"alert"} else {"status"},
            b { "CH{view.channel} monitor · {event}" }
            span { "{values}" }
            if view.unavailable { small { "Monitor sound unavailable" } }
        }
    }
}
