use super::{Camera, Point, Rectangle};
use dioxus::prelude::*;
use serde::Deserialize;

#[derive(Deserialize)]
struct SheetGrid {
    id: String,
    grid: f64,
    camera: Camera,
    visible: bool,
}

crate::instrument_view!(SchematicGrid, SheetGrid, (), render_grid);
fn render_grid(view: &SheetGrid, _send: Callback<()>) -> Element {
    let step = view.grid * view.camera.scale;
    rsx! {
        defs {
            pattern {
                id:"{view.id}",
                width:step,
                height:step,
                x:view.camera.x,
                y:view.camera.y,
                "patternUnits":"userSpaceOnUse",
                circle {cx:"0",cy:"0",r:"0.85",class:"grid-dot"}
            }
        }
        rect {
            class:"grid-fill",
            width:"100%",
            height:"100%",
            fill:"url(#{view.id})",
            visibility:if view.visible {"visible"} else {"hidden"},
        }
    }
}

#[derive(Deserialize)]
struct Logic {
    name: String,
    at: Point,
    color: String,
    symbol: String,
}

#[derive(Deserialize)]
struct Guides {
    grid: f64,
    scale: f64,
    pins: Vec<Point>,
    markers: Vec<Logic>,
    start: Option<Point>,
    cursor: Point,
    route: Option<Vec<Rectangle>>,
    auto: bool,
    bus: bool,
    warning: bool,
}

impl Guides {
    fn path(&self, start: Point) -> String {
        let grid = self.grid;
        if let Some(route) = &self.route {
            return route
                .iter()
                .map(|line| {
                    format!(
                        "M{} {} L{} {}",
                        line.from.x * grid,
                        line.from.y * grid,
                        line.to.x * grid,
                        line.to.y * grid
                    )
                })
                .collect::<Vec<_>>()
                .join(" ");
        }
        let x = self.cursor.x * grid;
        let y = start.y * grid;
        let bend = if self.auto {
            format!("L{x} {y} ")
        } else {
            String::new()
        };
        format!(
            "M{} {y} {bend}L{x} {}",
            start.x * grid,
            self.cursor.y * grid
        )
    }
}

crate::instrument_view!(SchematicGuides, Guides, (), render_guides);
fn render_guides(view: &Guides, _send: Callback<()>) -> Element {
    let grid = view.grid;
    rsx! {
        for pin in &view.pins {
            circle {
                cx:pin.x*grid,
                cy:pin.y*grid,
                r:5,
                stroke:"var(--accent-bright)",
                stroke_width:2,
                fill:"none",
                pointer_events:"none",
                "aria-hidden":"true",
            }
        }
        for marker in &view.markers {
            g {
                pointer_events:"none",
                role:"img",
                "aria-label":"{marker.name}",
                transform:format!("translate({} {}) scale({})",marker.at.x*grid,marker.at.y*grid,view.scale.recip()),
                rect {
                    x:"-7", y:"-17",width:"14",height:"16",rx:"2",
                    fill:"{marker.color}",
                    stroke:"white"
                }
                text {
                    y:"-5",
                    text_anchor:"middle",
                    fill:"white",
                    font_size:"11",
                    font_weight:"bold",
                    "{marker.symbol}"
                }
            }
        }
        if let Some(start)=view.start {
            path {
                class:"wire-preview",
                fill:"none",
                style:format!("{}{}",if view.bus {"stroke-width:4;"} else {""},if view.warning {"stroke:var(--warning);"} else {""}),
                d:view.path(start),
            }
        }
    }
}

#[derive(Deserialize)]
struct Marquee {
    grid: f64,
    selection: Option<Rectangle>,
    zoom: Option<Rectangle>,
}

crate::instrument_view!(SchematicMarquee, Marquee, (), render_marquee);
fn render_marquee(view: &Marquee, _send: Callback<()>) -> Element {
    rsx! {
        if let Some(region)=view.selection.or(view.zoom) {
            rect {
                "data-selection-rectangle":view.selection.map(|_|"true"),
                "data-zoom-rectangle":view.zoom.map(|_|"true"),
                class:"selection-rectangle",
                x:region.from.x.min(region.to.x)*view.grid,
                y:region.from.y.min(region.to.y)*view.grid,
                width:(region.to.x-region.from.x).abs()*view.grid,
                height:(region.to.y-region.from.y).abs()*view.grid,
            }
        }
    }
}
