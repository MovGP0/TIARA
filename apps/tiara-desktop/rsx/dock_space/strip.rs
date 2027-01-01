use super::{
    Navigation, closest, consume,
    drag::{Escape, Gesture, Preview},
    navigate,
};
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use std::rc::Rc;

crate::instrument_view!(DocumentStrip, Snapshot, TabCommand, render);

#[derive(Deserialize)]
struct Tab {
    id: String,
    name: String,
    modified: Option<bool>,
    busy: Option<bool>,
    close: bool,
    icon: bool,
}

#[derive(Deserialize)]
struct Snapshot {
    tabs: Vec<Tab>,
    selected: String,
    primary: bool,
    disabled: bool,
    desktop: bool,
}

#[derive(Serialize)]
pub(super) enum TabCommand {
    SelectCommand(String),
    MenuCommand { id: String, x: f64, y: f64 },
    CloseCommand(String),
    DetachCommand(String),
    PreviewEvent(Preview),
    DropCommand(Preview),
    CancelCommand,
}

#[derive(Clone, Copy)]
struct Strip {
    gesture: Signal<Gesture>,
    desktop: bool,
    disabled: bool,
    send: Callback<TabCommand>,
}

fn reveal(root: &web_sys::Element) {
    if let Ok(Some(active)) = root.query_selector(".active") {
        let options = web_sys::ScrollIntoViewOptions::new();
        options.set_inline(web_sys::ScrollLogicalPosition::Nearest);
        options.set_block(web_sys::ScrollLogicalPosition::Nearest);
        active.scroll_into_view_with_scroll_into_view_options(&options);
    }
}

fn render(view: &Snapshot, send: Callback<TabCommand>) -> Element {
    let mut root = use_signal(|| None::<web_sys::Element>);
    let mut gesture = use_signal(Gesture::default);
    let _escape = use_hook(move || Rc::new(Escape::listen(gesture, send)));
    let desktop = view.desktop;
    let strip = Strip {
        gesture,
        desktop,
        disabled: view.disabled,
        send,
    };
    let selected = view.selected.clone();
    let count = view.tabs.len();
    use_effect(use_reactive((&selected, &count), move |_| {
        if let Some(list) = root.read().as_ref() {
            reveal(list);
        }
    }));
    rsx! {
        div {
            class:"dock-strip",
            div {
                class:"editor-tabs",
                role:"tablist",
                aria_label:if view.primary {"Open circuits"}else{"Split editors"},
                onmounted:move|event|root.set(Some(event.as_web_event())),
                onwheel:move|event|{
                    let wheel=event.as_web_event();
                    if wheel.delta_x()==0.0 && let Some(list)=root.peek().as_ref(){
                        list.scroll_by_with_x_and_y(wheel.delta_y(),0.);
                    }
                },
                onpointermove:move|event|gesture.write().drag(&event,false,desktop,send),
                onpointerup:move|event|gesture.write().drag(&event,true,desktop,send),
                onpointercancel:move|_|gesture.write().cancel(send),
                onlostpointercapture:move|_|gesture.write().cancel(send),
                for tab in &view.tabs {
                    div {
                        key:"{tab.id}",
                        class:"dock-tab",
                        "data-dock-tab":"{tab.id}",
                        {document(tab,tab.id==view.selected,strip)}
                        {close(tab,strip)}
                    }
                }
                if view.primary {
                    div { "data-rsx-slot":"trail" }
                }
            }
            button{
                class:"dock-options",
                r#type:"button",
                aria_label:"Tab actions",
                title:"Tab actions (Shift+F10)",
                aria_haspopup:"menu",
                disabled:view.disabled,
                onclick:move|event|{
                    if let Some(button)=closest(&event.as_web_event(),".dock-options"){
                        let rect=button.get_bounding_client_rect();
                        send.call(TabCommand::MenuCommand{id:selected.clone(),x:rect.right()-220.0,y:rect.bottom()});
                    }
                },
                "⋯"
            }
        }
    }
}

fn close(tab: &Tab, strip: Strip) -> Element {
    let id = tab.id.clone();
    let python = id == "python";
    if !python && !tab.close {
        return rsx! {};
    }
    let label = if python {
        "Close Python Shell".to_owned()
    } else {
        format!("Close {}", tab.name)
    };
    rsx! {
        button{
            class:if python{"py-close"}else{"dock-close"},
            r#type:"button",
            aria_label:"{label}",
            title:"{label} (Ctrl+W)",
            disabled:!python&&(strip.disabled||tab.busy.unwrap_or(false)),
            onclick:move|_|strip.send.call(TabCommand::CloseCommand(id.clone())),
            "×"
        }
    }
}

fn key(event: &KeyboardEvent, id: &str, strip: Strip) {
    let shift = event.as_web_event().shift_key();
    if strip.desktop && shift && event.key() == Key::F4 {
        consume(event);
        strip.send.call(TabCommand::DetachCommand(id.to_owned()));
    } else if event.key() == Key::ContextMenu || (shift && event.key() == Key::F10) {
        consume(event);
        if let Some(tab) = closest(&event.as_web_event(), ".editor-tab") {
            let rect = tab.get_bounding_client_rect();
            strip.send.call(TabCommand::MenuCommand {
                id: id.to_owned(),
                x: rect.left(),
                y: rect.bottom(),
            });
        }
    } else {
        navigate(event, Navigation::Tabs);
    }
}

fn document(tab: &Tab, selected: bool, strip: Strip) -> Element {
    let python = tab.id == "python";
    let class = format!(
        "editor-tab{}{}",
        if selected { " active" } else { "" },
        if python { " py-tab" } else { "" }
    );
    let controls = (python || tab.close).then(|| format!("{}-editor", tab.id));
    let click = tab.id.clone();
    let down = click.clone();
    let keyboard = click.clone();
    let menu = click.clone();
    let mut gesture = strip.gesture;
    rsx! {
        button{
            class,
            r#type:"button",
            role:"tab",
            "data-tab-kind":"document",
            title:"{tab.name}",
            aria_selected:"{selected}",
            aria_haspopup:"menu",
            aria_controls:controls,
            disabled:strip.disabled,
            onclick:move|event|{
                if gesture.write().click(event.as_web_event().detail()){
                    strip.send.call(TabCommand::SelectCommand(click.clone()));
                }
            },
            onpointerdown:move|event|gesture.write().begin(&event,&down),
            onkeydown:move|event|key(&event,&keyboard,strip),
            oncontextmenu:move|event|{
                event.prevent_default();
                let native=event.as_web_event();
                strip.send.call(TabCommand::MenuCommand{id:menu.clone(),x:f64::from(native.client_x()),y:f64::from(native.client_y())});
            },
            if tab.icon {
                span { "data-rsx-slot":"icon-{tab.id}" }
            }else if python{
                b { "aria-hidden":"true","</>" }
            }else{
                svg{
                    class:"icon",
                    view_box:"0 0 24 24",
                    "aria-hidden":"true",
                    fill:"none",
                    stroke:"currentColor",
                    stroke_width:"1.65",
                    stroke_linecap:"round",
                    stroke_linejoin:"round",
                    path{d:"M3 5h18v14H3z M7 9h4v6H7z M15 9h2m-2 3h2m-2 3h2"}
                }
            }
            span { "{tab.name}" }
            if tab.modified.unwrap_or(false){
                span { class:"dirty-dot",aria_label:"Unsaved changes" }
            }
        }
    }
}
