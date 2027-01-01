use super::super::fields::choice;
use crate::instruments::controls::{key, slot};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Trigger compatibility, replay, acquisition and trace availability vary independently"
)]
struct Search {
    slope: String,
    filter: Option<String>,
    stopped: bool,
    captured: bool,
    replay: bool,
    math: bool,
    invalid: Option<String>,
    count: usize,
    selected: usize,
    can_import: bool,
    can_export: bool,
    hit: Option<String>,
}
#[derive(Serialize, Clone)]
#[serde(tag = "type")]
enum Command {
    FindCommand { pulse: bool },
    SlopeCommand { slope: String },
    WidthCommand { test: String },
    PreviousCommand,
    NextCommand,
    ImportCommand,
    ExportCommand,
}
crate::instrument_view!(AnalysisSearch, Search, Command, search);
fn search(view: &Search, send: Callback<Command>) -> Element {
    let pulse = view.filter.is_some();
    let slope = move |slope| send.call(Command::SlopeCommand { slope });
    rsx! {
        div {class:"sa-grid",
            {slot("source")}
            {choice("Find",if pulse {"pulse"}else{"edge"},[("edge","Edge"),("pulse","Pulse width")],move|s|send.call(Command::FindCommand{pulse:s=="pulse"}))}
            if pulse {{choice("Polarity",&view.slope,[("rising","Positive"),("falling","Negative")],slope)}}
            else {{choice("Direction",&view.slope,[("rising","Rising"),("falling","Falling"),("either","Either")],slope)}}
            {slot("level")}
            if let Some(filter)=&view.filter{
                {choice("Width filter",filter,[("less","Less than"),("greater","Greater than"),("inside","Inside")],move|test|send.call(Command::WidthCommand{test}))}
                {slot("min")} {slot("max")}
            }
        }
        if !view.stopped {small {"Stop the sweep to search a capture."}}
        else if !view.captured {small {"No captured samples for this source."}}
        else if let Some(step)=&view.invalid {small {role:"alert","Order limits between one sample ({step}) and 10 s."}}
        else {
            div {class:"sa-result",
                if let Some(hit)=&view.hit {
                    output {"Match {view.selected} of {view.count}"} span {"{hit}"}
                    div {class:"sa-grid",
                        {key("Previous hit",None,view.selected<=1,send,Command::PreviousCommand)}
                        {key("Next hit",None,view.selected>=view.count,send,Command::NextCommand)}
                    }
                } else {output {"No matches"}}
            }
        }
        small {"Times relative to trigger or record centre. Pulse markers show the trailing edge. Width bounds are strict."}
        div {class:"sa-grid",
            {key("From trigger",None,!view.can_import,send,Command::ImportCommand)}
            {key("To trigger",None,!view.can_export,send,Command::ExportCommand)}
        }
        if !view.can_import {small {"Match the trigger and search types. Import requires DC coupling with noise rejection off."}}
        if view.math {small {"Math traces cannot drive a trigger."}}
        if view.replay {small {"Exit replay to edit the trigger."}}
    }
}
