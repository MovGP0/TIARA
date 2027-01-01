use super::super::{Bar, Drawing, Font, Link, Run};
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};

crate::instrument_view!(EquationSvg, Snapshot, EquationEvent, render);

#[derive(Deserialize)]
struct Glyphs {
    text: String,
    scale: f64,
    font: Option<Font>,
    encoded: Option<String>,
}

impl Glyphs {
    fn display(&self) -> &str {
        let fallback = if self.text.is_empty() {
            "Mgj"
        } else {
            self.text.as_str()
        };
        self.encoded.as_deref().unwrap_or(fallback)
    }
}

#[derive(Deserialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent font decorations supplied by the editor"
)]
struct TextFont {
    family: String,
    bold: bool,
    italic: bool,
    underline: bool,
    strikeout: bool,
}

#[derive(Deserialize)]
struct Output {
    layout: Drawing,
    baselines: Vec<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    font: Option<TextFont>,
    symbol_family: Option<String>,
    probes: Vec<Glyphs>,
    output: Option<Output>,
    error: Option<String>,
    links: bool,
}

#[derive(Serialize, Clone)]
enum EquationEvent {
    LayoutEvent,
    LinkEvent(String),
}

impl Snapshot {
    fn family(&self, font: Option<Font>) -> &str {
        if font == Some(Font::Symbol) {
            self.symbol_family.as_deref().unwrap_or_default()
        } else {
            self.font
                .as_ref()
                .map_or("Arial, sans-serif", |f| f.family.as_str())
        }
    }

    fn style(&self, scale: f64, underlined: bool) -> String {
        let font = self.font.as_ref();
        let size = 11.0 * scale;
        let weight = if font.is_some_and(|f| f.bold) {
            "bold"
        } else {
            "normal"
        };
        let slant = if font.is_some_and(|f| f.italic) {
            "italic"
        } else {
            "normal"
        };
        let decoration = match (
            underlined || font.is_some_and(|f| f.underline),
            font.is_some_and(|f| f.strikeout),
        ) {
            (true, true) => "underline line-through",
            (true, false) => "underline",
            (false, true) => "line-through",
            (false, false) => "none",
        };
        format!(
            "font-size:{size}px;font-weight:{weight};font-style:{slant};text-decoration:{decoration};white-space:pre;stroke:none;fill:currentColor"
        )
    }

    fn probe(&self, probe: &Glyphs) -> Element {
        let family = if probe.font == Some(Font::Symbol) {
            "Symbol"
        } else {
            "Text"
        };
        let sample = probe.text.is_empty();
        let text = probe.display();
        rsx! {
            text {
                "data-equation-sample": sample.then_some("true"),
                "data-equation-probe": (!sample).then_some("true"),
                "data-equation-scale": "{probe.scale}",
                "data-equation-font": family,
                "data-equation-source": "{probe.text}",
                font_family: self.family(probe.font),
                style: self.style(probe.scale,false),
                "{text}"
            }
        }
    }

    fn run(&self, run: &Run, baseline: f64) -> Element {
        let text = if !run.text.is_empty() && run.font == Some(Font::Symbol) {
            self.probes
                .iter()
                .find(|p| p.font == run.font && p.text == run.text)
                .and_then(|p| p.encoded.as_deref())
                .unwrap_or_default()
        } else {
            &run.text
        };
        rsx! {
            text {
                x: "{run.x}",
                y: "{run.y+baseline}",
                dominant_baseline: "alphabetic",
                "data-annotation-hit": "true",
                font_family: self.family(run.font),
                style: self.style(run.scale.unwrap_or(1.0),run.underlined.unwrap_or_default()),
                "{text}"
            }
        }
    }
}

fn fraction(bar: &Bar) -> Element {
    rsx! {
        g {
            for (color,weight) in [("currentColor","1"),("transparent","6")] {
                line {
                    x1: "{bar.x}",
                    y1: "{bar.y}",
                    x2: "{bar.x+bar.width}",
                    y2: "{bar.y}",
                    stroke: color,
                    stroke_width: weight,
                    "data-annotation-hit": (color=="transparent").then_some("true"),
                }
            }
        }
    }
}

fn link(item: &Link, send: Callback<EquationEvent>) -> Element {
    let click = EquationEvent::LinkEvent(item.destination.clone());
    let enter = click.clone();
    rsx! {
        rect {
            "data-equation-link": "true",
            x: "{item.x}",
            y: "{item.y}",
            width: "{item.width}",
            height: "{item.height}",
            fill: "transparent",
            stroke: "none",
            "pointer-events": "all",
            "role": "link",
            "tabindex": "0",
            "aria-label": "{item.label}",
            onclick: move |event|{
                if event.as_web_event().detail()<=1 {send.call(click.clone());}
            },
            onkeydown: move |event|{
                if event.key()==Key::Enter {
                    event.prevent_default();
                    event.stop_propagation();
                    if !event.as_web_event().repeat(){send.call(enter.clone());}
                }
            },
        }
    }
}

fn render(view: &Snapshot, send: Callback<EquationEvent>) -> Element {
    if let Some(error) = &view.error {
        return rsx! {
            text {
                "data-annotation-hit": "true",
                font_family: view.family(None),
                style: view.style(1.0,false),
                onmounted: move |_|send.call(EquationEvent::LayoutEvent),
                "{error}"
            }
        };
    }
    let Some(output) = &view.output else {
        return rsx! {
            for probe in &view.probes {
                {view.probe(probe)}
            }
        };
    };
    let layout = &output.layout;
    rsx! {
        g {
            onmounted: move |_|send.call(EquationEvent::LayoutEvent),
            for (run,baseline) in layout.runs.iter().zip(&output.baselines) {
                {view.run(run,*baseline)}
            }
            for bar in &layout.bars { {fraction(bar)} }
            if view.links {
                for item in &layout.links { {link(item,send)} }
            }
            if layout.width==0.0 {
                rect {
                    "data-annotation-hit": "true",
                    width: "11",
                    height: if layout.height==0.0 {"11".to_owned()}else{layout.height.to_string()},
                    fill: "transparent",
                    stroke: "none",
                }
            }
        }
    }
}
