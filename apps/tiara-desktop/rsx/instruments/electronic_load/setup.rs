use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub(super) enum Mode {
    CC,
    CV,
    CR,
    CP,
}
#[derive(Deserialize)]
pub(super) struct Program {
    state: String,
    step: Option<usize>,
    cycle: Option<u64>,
    level: Option<String>,
    value: Option<f64>,
}

use super::{
    LoadCommand, Panel, diagnostics,
    model::{Controller, Settings},
    numbers,
    program::StepEditor,
};
use crate::instruments::units::reading;

#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent device interlocks"
)]
struct Snapshot<'a> {
    source: &'a super::Snapshot,
    panel: &'a Panel,
    mode: Mode,
    active_mode: Mode,
    labels: &'static [&'static str],
    range: &'a str,
    enabled: bool,
    ready: bool,
    short: bool,
    locked: bool,
    dynamic: bool,
    list: bool,
    test: Option<&'static str>,
    kind: &'a str,
    trigger: &'a str,
    static_slew: bool,
    separate_fall: bool,
    latch: bool,
    has_start: bool,
    armed: bool,
    restore: Option<String>,
    can_start: bool,
}

pub(super) fn controls(
    source: &super::Snapshot,
    panel: &Panel,
    enabled: bool,
    edit: Controller,
    send: Callback<LoadCommand>,
) -> Element {
    let settings = &source.settings;
    let limits = settings.limits();
    let test = settings.test.as_ref().map(diagnostics::Test::kind);
    let charger_cv =
        test == Some("charger") && panel.test.as_ref().is_some_and(|t| t.phase == "cv");
    let program = settings.program.as_ref();
    let first = panel.readings.first();
    let ready = source.panel.is_some();
    let view = Snapshot {
        source,
        panel,
        enabled,
        ready,
        test,
        mode: settings.mode,
        active_mode: if charger_cv { Mode::CV } else { settings.mode },
        labels: limits.labels,
        range: settings.range.as_deref().unwrap_or("auto"),
        short: panel.short,
        locked: !ready || panel.short || (enabled && settings.automated()),
        dynamic: settings.dynamic,
        list: settings.list().is_some(),
        kind: program.map_or("continuous", |p| p.kind.as_str()),
        trigger: program.map_or("manual", |p| p.trigger.as_str()),
        static_slew: settings.static_slew.is_some(),
        separate_fall: program.is_some_and(|p| p.fall_amperes_per_second.is_some()),
        latch: settings.von_latch.unwrap_or_default(),
        has_start: settings.von_volts.unwrap_or_default() != 0.,
        armed: first.is_some_and(|r| r.state == "armed"),
        restore: settings
            .restore()
            .then(|| reading(settings.setpoint(), limits.unit)),
        can_start: source.connected && first.is_none_or(|r| r.trip.is_none()),
    };
    render(&view, edit, send)
}

fn render(view: &Snapshot<'_>, edit: Controller, send: Callback<LoadCommand>) -> Element {
    let settings = &view.source.settings;
    let checked = view.test.is_some();
    let dynamic = view.dynamic;
    let list = view.list;
    let mode = view.mode;
    let gated = match view.test {
        Some("charger" | "factory") => false,
        Some(_) => true,
        None => !dynamic && !list && matches!(mode, Mode::CC | Mode::CR),
    };
    rsx! {
        fieldset {class:"load-controls",disabled:!view.ready || view.short,
            if view.short {
                div {class:"load-status", "data-failure":"true",role:"status",
                    b {"SHORT · 44 A ceiling"} span {"Release Short to return to {mode:?}"}
                }
            }
            if dynamic || list { {program(view,send)} }
            if checked { {diagnostics::report(settings,view.panel.test.as_ref())} }
            div {class:"power-keys",
                for value in [Mode::CC,Mode::CV,Mode::CR,Mode::CP] {
                    button {class:"vi-key",r#type:"button",aria_pressed:"{value == view.active_mode}",disabled:checked || list || dynamic,
                        onclick:move |_|edit.edit(move |s| s.mode=value),
                        span {class:"vi-lamp",aria_hidden:"true"} "{value:?}" }
                }
                button {class:"vi-key",r#type:"button",aria_pressed:"{dynamic}",disabled:mode!=Mode::CC || view.enabled || checked || list,
                    onclick:move |_|edit.edit(|s| {s.dynamic = !s.dynamic; s.program_mut();}),
                    span {class:"vi-lamp",aria_hidden:"true"} "Dynamic" }
                button {class:"vi-key",r#type:"button",aria_pressed:"{list}",disabled:view.enabled || dynamic || checked,
                    onclick:move |_|edit.edit(Settings::toggle_list),
                    span {class:"vi-lamp",aria_hidden:"true"} "List" }
            }
            if let Some(value) = &view.restore { small {"Returning to static {mode:?} restores Auto range for {value}."} }
            fieldset { disabled:view.enabled,
                div {class:"load-grid",
                    if let [low,high] = view.labels {
                        label {"Range"
                            select {value:"{view.range}", onchange:move |e| edit.edit(move |s| s.range=Some(e.value())),
                                option {value:"auto","Auto"} option {value:"low","Low · {low}"} option {value:"high","High · {high}"}
                            }
                        }
                    }
                    if list { {trigger_menu(view,edit)} }
                    else if !dynamic {
                        label {"Source test"
                            select {value:view.test.unwrap_or_default(), onchange:move |e|edit.edit(move |s| s.select_test(&e.value())),
                                option {value:"","None"} option {value:"ocp","OCP test"} option {value:"opp","OPP test"}
                                option {value:"battery","Battery discharge"} option {value:"charger","CC + CV charger"}
                                option {value:"factory","Factory test"}
                            }
                        }
                    }
                }
                if list {
                    StepEditor {
                        settings: settings.clone(),
                        change: edit.0,
                    }
                }
                else if dynamic {{levels(view,edit)}}
                else if let Some(kind)=view.test {
                    for identity in [kind] {
                        div {
                            key:"{identity}",
                            style:"display:contents",
                            {diagnostics::controls(settings,view.source.clock_seconds,edit)}
                        }
                    }
                }
            }
            if !dynamic && !list && !checked {
                div {class:"power-fields",
                    {numbers::dial(&view.source.id,settings,!view.ready || view.short,edit)}
                    if mode == Mode::CC {
                        div {class:"load-cutoff",
                            label { input {r#type:"checkbox", checked:view.static_slew,
                                onchange:move |e|edit.edit(move |s| s.static_slew=e.checked().then_some(s.slew_amperes_per_second))} "Static slew" }
                            if view.static_slew {{numbers::setting(settings,numbers::Field::StaticSlew,edit)}} else {small {"Immediate"}}
                        }
                    }
                }
            }
            if gated {
                fieldset {disabled:view.enabled,
                    div {class:"load-grid",
                        {numbers::setting(settings,numbers::Field::Start,edit)}
                        label {class:"load-check",input {r#type:"checkbox",checked:view.latch,disabled:!view.has_start,
                            onchange:move |e|edit.edit(move |s| s.von_latch=Some(e.checked()))} "Von latch"}
                    }
                    if view.armed {small {"Input armed · waiting for start voltage"}}
                }
            }
            fieldset {class:"load-protection",disabled:view.locked,
                span {"Load protection"}
                {numbers::protection(&view.source.id,settings,view.locked,edit)}
            }
        }
    }
}

fn program(view: &Snapshot<'_>, send: Callback<LoadCommand>) -> Element {
    let trigger = view.trigger.to_owned();
    let unit = view.source.settings.limits().unit;
    let status = view.panel.program.as_ref();
    let state = status.map_or("idle", |s| s.state.as_str());
    let ready = if view.enabled {
        state == "armed" || (view.list && state == "holding")
    } else {
        view.list && view.can_start
    };
    let label = match view.trigger {
        "bus" => "Send bus trigger",
        "digital" => "Pulse digital input",
        _ => "Trigger",
    };
    rsx! {
        div {class:"load-status",
            b {role:"status","{state.to_uppercase()}"}
            if let Some(s)=status {
                if let Some(step)=s.step { span {"Step {step}" if let Some(cycle)=s.cycle {" · Cycle {cycle}"} } }
                if let Some(level)=&s.level {span {"Level {level.to_uppercase()}"}}
                if let Some(value)=s.value {span {{reading(value,unit)}}}
            }
            if view.list || view.kind!="continuous" {
                button {class:"vi-key",r#type:"button",disabled:!ready,onclick:move |_|send.call(LoadCommand::Trigger(trigger.clone())),
                    if view.list && !view.enabled {"Start list · "} "{label}"
                }
            }
        }
    }
}

fn trigger_menu(view: &Snapshot<'_>, edit: Controller) -> Element {
    rsx! {
        label {"Trigger source"
            select {value:"{view.trigger}",onchange:move |e|edit.edit(move |s| s.program_mut().trigger=e.value()),
                option {value:"manual","Manual"} option {value:"bus","Bus"} option {value:"digital","Simulated digital"}
            }
        }
    }
}

fn levels(view: &Snapshot<'_>, edit: Controller) -> Element {
    let settings = &view.source.settings;
    rsx! {
        div {class:"load-grid",
            label {"Transient"
                select {value:"{view.kind}",onchange:move |e|edit.edit(move |s| s.program_mut().kind=e.value()),
                    option {value:"continuous","Continuous"} option {value:"pulsed","Pulsed"} option {value:"toggled","Toggled"}
                }
            }
            if view.kind!="continuous" {{trigger_menu(view,edit)}}
        }
        div {class:"load-grid",
            {numbers::setting(settings,numbers::Field::Low,edit)} {numbers::setting(settings,numbers::Field::High,edit)}
            if view.kind=="continuous" {{numbers::setting(settings,numbers::Field::LowTime,edit)}}
            if view.kind!="toggled" {{numbers::setting(settings,numbers::Field::HighTime,edit)}}
        }
        div {class:"load-grid",
            {numbers::setting(settings,numbers::Field::Slew,edit)}
            div {class:"load-cutoff",
                label {input {r#type:"checkbox",checked:view.separate_fall,
                    onchange:move |e|edit.edit(move |s| {let rate=e.checked().then_some(s.slew_amperes_per_second);s.program_mut().fall_amperes_per_second=rate;})} "Separate fall"}
                if view.separate_fall { {numbers::setting(settings,numbers::Field::Fall,edit)} } else {small {"Same as rise"}}
            }
        }
        small {"Starts at B (low). Slew rate sets the rise to A (high)."
            if view.kind=="pulsed" {" Each trigger pulses A then returns to B."}
            if view.kind=="toggled" {" Each trigger switches levels."}
        }
    }
}
