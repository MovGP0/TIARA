use super::{Actions, DrawingCommand, Item, Kind, Layer, Plane, shape, translated};
use dioxus::prelude::*;
use dioxus_web::WebEventExt;

crate::instrument_view!(ResultDrawings, Layer, DrawingCommand, render);

impl Kind {
    const fn label(self) -> &'static str {
        match self {
            Self::Line => "Line",
            Self::Circle => "Circle",
        }
    }

    const fn code(self) -> &'static str {
        match self {
            Self::Line => "line",
            Self::Circle => "circle",
        }
    }
}

fn render(model: &Layer, send: Callback<DrawingCommand>) -> Element {
    let mut actions = Actions {
        model: use_context::<Signal<Layer>>(),
        send,
        placement: use_signal(|| None),
        motion: use_signal(|| None),
        focus: use_signal(|| None),
    };
    let curve = model.plane.curve();
    let class = match model.plane {
        Plane::Curve { .. } => "curve-drawing-interactions",
        Plane::Phasor {
            labels_armed: true, ..
        } => "phasor-drawings is-label-armed",
        Plane::Phasor { .. } => "phasor-drawings",
    };
    let [width, height] = model.plane.size();
    rsx! {
        g {
            class,
            ondoubleclick:move |event|if curve {event.as_web_event().stop_propagation();},
            onpointerdown:move |event|if curve {event.as_web_event().stop_propagation();},
            onpointercancel:move |_|actions.cancel(),
            if !curve || model.tool.is_none(){
                for item in &model.items{
                    {drawing(item,model.plane,actions)}
                }
            }
            if let Some(tool)=&model.tool{
                {preview(model,actions)}
                rect {
                    class:"phasor-drawing-target",
                    "data-curve-drawing-tool":curve.then_some(tool.kind.code()),
                    width:"{width}",
                    height:"{height}",
                    onpointerdown:move |event|actions.place(&event),
                    onpointermove:move |event|actions.preview(&event,false),
                    onpointerup:move |event|actions.preview(&event,true),
                    onlostpointercapture:move |event|actions.lost(&event),
                    ondoubleclick:move |_| {
                        if curve && actions.placement.peek().as_ref().is_some_and(|p|p.pointer.is_none()){
                            actions.finish();
                        }
                    },
                    oncontextmenu:move |event|{
                        event.prevent_default();
                        event.as_web_event().stop_propagation();
                        if actions.placement.peek().as_ref().is_some_and(|p|p.pointer.is_none()) {
                            actions.finish();
                        } else if curve {
                            actions.placement.set(None);
                            actions.send.call(DrawingCommand::Finish);
                        }
                    },
                }
            }
        }
    }
}

fn preview(model: &Layer, actions: Actions) -> Element {
    let slot = actions.placement.read();
    let (Some(tool), Some(placement)) = (&model.tool, slot.as_ref()) else {
        return rsx! {};
    };
    let curve = model.plane.curve();
    let mut points = if curve {
        placement.points.clone()
    } else if tool.kind == Kind::Line {
        placement.points.last().copied().into_iter().collect()
    } else {
        return rsx! {};
    };
    if tool.kind == Kind::Line {
        points.push(placement.preview);
    }
    let screen = points
        .into_iter()
        .map(|point| model.plane.project(point))
        .collect::<Vec<_>>();
    rsx! {
        g{
            class:if curve{"phasor-drawing-preview"}else{"phasor-drawing-preview color-0"},
            "aria-hidden":(!curve).then_some("true"),
            style:tool.pen.color.as_ref().map(|value|format!("color:{value}")),
            {shape::draw(tool.kind,&tool.pen,&screen,false)}
        }
    }
}

fn drawing(item: &Item, plane: Plane, mut actions: Actions) -> Element {
    let id = item.id;
    let key = item.key;
    let curve = plane.curve();
    let moving = actions.motion.read().filter(|motion| motion.id == id);
    let points = moving.map(|motion| translated(&item.points, motion.delta, motion.vertex));
    let screen = points
        .as_deref()
        .unwrap_or(&item.points)
        .iter()
        .map(|&point| plane.project(point))
        .collect::<Vec<_>>();
    let handles = curve && *actions.focus.read() == Some(id);
    let label = item.kind.label();
    let suffix = if curve { "drawing" } else { "annotation" };
    rsx! {
        g{
            key:"{key}",
            "role":"group",
            "tabindex":"0",
            "aria-label":"{label} {suffix}",
            "data-drawing-id":"{id}",
            "data-edit-figure":curve.then(||id.to_string()),
            "data-drawing-kind":(!curve).then_some(item.kind.code()),
            class:if curve{"phasor-drawing"}else{"phasor-drawing color-0"},
            style:item.pen.color.as_ref().map(|value|format!("color:{value}")),
            onfocus:move |_|actions.focus.set(Some(id)),
            onblur:move |_|actions.focus.set(None),
            onpointerdown:move |event|actions.start(&event,id),
            onpointermove:move |event|actions.drag(&event,false),
            onpointerup:move |event|actions.drag(&event,true),
            onlostpointercapture:move |_|actions.motion.set(None),
            onkeydown:move |event|actions.key(&event,id),
            ondoubleclick:move |_|{
                if actions.model.peek().editable(){actions.send.call(DrawingCommand::Edit{id});}
            },
            oncontextmenu:move |event|{
                event.prevent_default();
                let native=event.as_web_event();
                native.stop_propagation();
                let point=Some([f64::from(native.client_x()),f64::from(native.client_y())]);
                actions.send.call(DrawingCommand::Menu{id,point});
            },
            {shape::draw(item.kind,&item.pen,&screen,true)}
            if !curve || moving.is_some(){
                {shape::draw(item.kind,&item.pen,&screen,false)}
            }
            if handles{
                for (vertex,point) in screen.iter().enumerate(){
                    if let [Some(cx),Some(cy)]=point{
                        circle {
                            key:"{vertex}",
                            "data-vertex":"{vertex}",
                            cx:"{cx}",
                            cy:"{cy}",
                            r:"4",
                            fill:"white",
                            stroke:"currentColor",
                            cursor:"move",
                        }
                    }
                }
            }
        }
    }
}
