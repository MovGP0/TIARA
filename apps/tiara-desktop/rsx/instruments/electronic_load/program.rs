use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct List {
    cc: bool,
    unit: String,
    start: usize,
    page_size: usize,
    count: usize,
    end: String,
    repeat: bool,
}
#[derive(Serialize)]
#[serde(tag = "type")]
enum ListCommand {
    PageCommand { offset: usize },
    HoldCommand { hold: bool },
    RepeatCommand { repeat: bool },
}
crate::instrument_view!(LoadList, List, ListCommand, list);

fn list(view: &List, send: Callback<ListCommand>) -> Element {
    let start = view.start;
    let size = view.page_size;
    rsx! {
        div {class:"load-grid",
            div {"data-rsx-slot":"steps"}
            label {"After list"
                select {value:"{view.end}", disabled:view.repeat,
                    onchange:move|e|send.call(ListCommand::HoldCommand{hold:e.value()=="hold"}),
                    option{value:"off","Input off"} option{value:"hold","Hold last"}
                }
            }
            label {class:"load-check",input{r#type:"checkbox",checked:view.repeat,
                onchange:move|e|send.call(ListCommand::RepeatCommand{repeat:e.checked()})} "Continuous"}
            if !view.repeat {div {"data-rsx-slot":"cycles"}}
        }
        div {class:"load-steps","data-cc":"{view.cc}",
            span {"#"} span {"Value ({view.unit})"} span {"Dwell (s)"} if view.cc {span {"Slew (A/s)"}}
            for i in start..(start+size).min(view.count) {
                div {key:"{i}", b {"{i+1}"} div {"data-rsx-slot":"step{i}"}}
            }
        }
        if view.count>size {
            div {class:"power-keys",
                button {class:"vi-key",r#type:"button",disabled:start==0,
                    onclick:move |_|send.call(ListCommand::PageCommand{offset:start.saturating_sub(size)}),"Previous steps"}
                label {"Page"
                    select {value:"{start}",
                        onchange:move|e|if let Ok(offset)=e.value().parse(){send.call(ListCommand::PageCommand{offset})},
                        for n in 0..view.count.div_ceil(size) {option {value:"{n*size}","{n+1}"}}
                    }
                }
                button {class:"vi-key",r#type:"button",disabled:start+size>=view.count,
                    onclick:move |_|send.call(ListCommand::PageCommand{offset:start+size}),"Next steps"}
            }
        }
    }
}
