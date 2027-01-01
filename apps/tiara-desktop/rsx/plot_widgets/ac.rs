use super::{
    axes::Axes,
    curves::{Curve, Stems},
    smith::Smith,
};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Plot {
    title: String,
    y_label: String,
    #[serde(default)]
    harmonic_stems: bool,
    samples: Vec<SampleInfo>,
    rows: Vec<Row>,
}

#[derive(Deserialize)]
struct SampleInfo {
    count: usize,
    gap: bool,
}

#[derive(Deserialize)]
struct Row {
    clip: String,
    annotations: bool,
    selected: bool,
    axes: Option<Axes>,
    smith: Option<Smith>,
    curves: Vec<Trace>,
    legend: Vec<Item>,
}

#[derive(Deserialize)]
struct Trace {
    #[serde(flatten)]
    item: Item,
    path: Option<Curve>,
    stems: Option<Stems>,
}

#[derive(Deserialize)]
struct Item {
    index: usize,
    title: String,
    checked: bool,
    color: Option<String>,
}

impl Item {
    fn style(&self) -> Option<String> {
        self.color.as_ref().map(|value| format!("color:{value}"))
    }
}

#[derive(Serialize)]
struct VisibilityCommand {
    plot: usize,
    index: usize,
    visible: bool,
}

#[derive(Deserialize)]
#[serde(transparent)]
struct Plots(Vec<Plot>);

crate::instrument_view!(AcPlots, Plots, VisibilityCommand, plots);

fn plots(view: &Plots, send: Callback<VisibilityCommand>) -> Element {
    rsx! {
        div {
            class: "run-results ac-plots",
            if view.0.is_empty() {
                p { "No diagrams were selected. Use the table to inspect all values." }
            }
            for (plot, source) in view.0.iter().enumerate() {
                for row in &source.rows {
                    section {
                        key: "{row.clip}",
                        class: "ac-plot",
                        aria_label: "{source.title} diagram",
                        h3 { "{source.title}" }
                        {row.diagram(&source.title)}
                        div {
                            class: "curve-legend",
                            aria_label: "{source.title} visible curves",
                            for item in &row.legend {
                                {legend(item, plot, send)}
                            }
                        }
                        {notes(source)}
                    }
                }
            }
        }
    }
}

fn legend(item: &Item, plot: usize, send: Callback<VisibilityCommand>) -> Element {
    let index = item.index;
    rsx! {
        label {
            class: "color-{index % 8}",
            style: item.style(),
            input {
                r#type: "checkbox",
                checked: item.checked,
                onchange: move |event| send.call(VisibilityCommand {
                    plot,
                    index,
                    visible: event.checked(),
                }),
            }
            "{item.title}"
        }
    }
}

impl Row {
    fn diagram(&self, title: &str) -> Element {
        let projected = self.axes.is_some() || self.smith.is_some();
        if !projected && !self.annotations {
            return rsx! {
                p {
                    if self.selected {
                        "No defined values are available in the supported plot range. Use the table."
                    } else {
                        "Select a curve to draw."
                    }
                }
            };
        }
        rsx! {
            svg {
                view_box: "0 0 880 210",
                "role": "img",
                "aria-label": "{title}",
                if projected {
                    defs {
                        clipPath {
                            id: "{self.clip}",
                            rect {
                                x: "78",
                                y: "22",
                                width: "740",
                                height: "132",
                            }
                        }
                    }
                    if let Some(smith) = &self.smith {
                        g {
                            clip_path: "url(#{self.clip})",
                            {smith.render()}
                        }
                    } else if let Some(axes) = &self.axes {
                        {axes.compact()}
                    }
                    g {
                        clip_path: "url(#{self.clip})",
                        for trace in &self.curves {
                            g {
                                class: "color-{trace.item.index % 8}",
                                style: trace.item.style(),
                                title { "{trace.item.title}" }
                                if let Some(stems) = &trace.stems {
                                    {stems.render()}
                                } else if let Some(path) = &trace.path {
                                    {path.render()}
                                }
                            }
                        }
                    }
                }
                g { "data-rsx-slot": "{self.clip}" }
            }
        }
    }
}

fn notes(source: &Plot) -> Element {
    rsx! {
        if source.title == "Bode amplitude" && source.y_label == "Amplitude [dBV]" {
            p { "Bode amplitude uses 1 V as its reference (dBV)." }
        }
        if source.title == "Bode amplitude" && source.y_label == "Amplitude [dB re 1 A]" {
            p { "Bode amplitude uses 1 A as its reference." }
        }
        if source.title == "Group Delay" {
            p { "Delay is estimated from sampled phase. Use a finer sweep near sharp phase changes." }
        }
        if source.samples.iter().any(|sample| sample.gap) {
            p { "Undefined values leave gaps. Phase and delay are undefined at zero magnitude." }
        }
        if !source.harmonic_stems && source.samples.iter().any(|sample| sample.count > 2000) {
            p { "Curves show up to 2,000 points. The table contains all source values." }
        }
    }
}
