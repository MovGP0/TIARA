use super::{
    model::{Controller, Settings, Update},
    setup::Mode,
};
use crate::instruments::power::PowerNumber;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize, Clone, PartialEq)]
pub(super) struct StepList {
    steps: Vec<Step>,
    cycles: Option<u32>,
    end: String,
}

#[derive(Deserialize, Serialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Step {
    value: f64,
    dwell_seconds: f64,
    slew_amperes_per_second: Option<f64>,
}

impl StepList {
    pub fn new(s: &Settings) -> Self {
        let step = Step {
            value: s.setpoint(),
            dwell_seconds: 1.,
            slew_amperes_per_second: (s.mode == Mode::CC).then_some(s.slew_amperes_per_second),
        };
        Self {
            steps: vec![step; 2],
            cycles: Some(1),
            end: "off".into(),
        }
    }
}

impl Controller {
    fn list(self, update: impl FnOnce(&mut StepList) + 'static) {
        self.edit(move |s| {
            if let Some(list) = s.program_mut().list.as_mut() {
                update(list);
            }
        });
    }
    fn step(self, index: usize, update: impl FnOnce(&mut Step) + 'static) {
        self.list(move |list| {
            if let Some(row) = list.steps.get_mut(index) {
                update(row);
            }
        });
    }
}

const SIZE: usize = 4;

#[component]
pub(super) fn StepEditor(settings: Settings, change: Callback<Update>) -> Element {
    let mut offset = use_signal(|| 0usize);
    let Some(list) = settings.list() else {
        return rsx! {};
    };
    let edit = Controller(change);
    let count = list.steps.len();
    let start = offset().min(count.saturating_sub(1) / SIZE * SIZE);
    let repeat = list.cycles.is_none();
    let cc = settings.mode == Mode::CC;
    let unit = settings.limits().unit;
    rsx! {
        div {class:"load-grid",
            PowerNumber {
                label:"Steps",
                compact:false,
                unit:"",
                min:2.,
                max:512.,
                value:f64::from(u32::try_from(count).unwrap_or_default()),
                change:move |v:f64|{
                    if let Ok(n)=v.to_string().parse::<usize>(){
                        offset.set(0);
                        edit.list(move |list|if let Some(&last)=list.steps.last(){
                            list.steps.resize(n,last);
                        });
                    }
                },
            }
            label {"After list"
                select {
                    value:"{list.end}",
                    disabled:repeat,
                    onchange:move|e|edit.list(move |list|list.end=e.value()),
                    option{value:"off","Input off"}
                    option{value:"hold","Hold last"}
                }
            }
            label {
                class:"load-check",
                input{
                    r#type:"checkbox",
                    checked:repeat,
                    onchange:move|e|edit.list(move |list|list.cycles=(!e.checked()).then_some(1)),
                }
                "Continuous"
            }
            if let Some(cycles)=list.cycles {
                PowerNumber {
                    label:"Cycles",
                    compact:false,
                    unit:"",
                    min:1.,
                    max:99999.,
                    value:f64::from(cycles),
                    change:move |v:f64|edit.list(move |list|list.cycles=v.to_string().parse().ok()),
                }
            }
        }
        div {
            class:"load-steps",
            "data-cc":"{cc}",
            span {"#"} span {"Value ({unit})"} span {"Dwell (s)"} if cc {span {"Slew (A/s)"}}
            for i in start..(start+SIZE).min(count) {
                div {
                    key:"{i}",
                    b {"{i+1}"}
                    {row(&settings,i,list.steps[i],edit)}
                }
            }
        }
        if count>SIZE { {pages(count,start,offset)} }
    }
}

fn pages(count: usize, start: usize, mut offset: Signal<usize>) -> Element {
    rsx! {
        div { class:"power-keys",
            button {
                class:"vi-key",
                r#type:"button",
                disabled:start==0,
                onclick:move |_|offset.set(start.saturating_sub(SIZE)),
                "Previous steps"
            }
            label {"Page"
                select {
                    value:"{start}",
                    onchange:move|e|if let Ok(page)=e.value().parse(){offset.set(page)},
                    for n in 0..count.div_ceil(SIZE) {option {value:"{n*SIZE}","{n+1}"}}
                }
            }
            button {
                class:"vi-key",
                r#type:"button",
                disabled:start+SIZE>=count,
                onclick:move |_|offset.set(start+SIZE),
                "Next steps"
            }
        }
    }
}

fn row(settings: &Settings, i: usize, step: Step, edit: Controller) -> Element {
    let limits = settings.limits();
    let name = format!("Step {}", i + 1);
    rsx! {
        PowerNumber {
            label:"{name} value",
            compact:true,
            unit:limits.unit.to_owned(),
            min:limits.min,
            max:limits.max,
            value:step.value,
            change:move |v|edit.step(i,move |row|row.value=v),
        }
        PowerNumber {
            label:"{name} dwell",
            compact:true,
            unit:"s",
            min:50e-6,
            max:3600.,
            value:step.dwell_seconds,
            change:move |v|edit.step(i,move |row|row.dwell_seconds=v),
        }
        if settings.mode==Mode::CC {
            PowerNumber {
                label:"{name} slew",
                compact:true,
                unit:"A/s",
                min:1000.,
                max:2_500_000.,
                value:step.slew_amperes_per_second.unwrap_or(settings.slew_amperes_per_second),
                change:move |v|edit.step(i,move |row|row.slew_amperes_per_second=Some(v)),
            }
        }
    }
}
