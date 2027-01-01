use dioxus::prelude::*;
use serde::Deserialize;

#[derive(Deserialize)]
struct Preview {
    cover: Vec<String>,
}

crate::instrument_view!(LogicSchematicPreview, Preview, (), render);

fn render(preview: &Preview, _: Callback<()>) -> Element {
    schematic(&preview.cover)
}

fn inputs(cube: &str) -> impl Iterator<Item = (char, bool)> + '_ {
    ('A'..='H')
        .zip(cube.bytes())
        .filter(|(_, bit)| *bit != b'-')
        .map(|(name, bit)| (name, bit == b'0'))
}

pub(super) fn schematic(cover: &[String]) -> Element {
    let rows = cover.len().max(1);
    let pitch = cover
        .iter()
        .map(|cube| inputs(cube).count())
        .max()
        .unwrap_or_default()
        .max(2)
        * 24
        + 24;
    let height = rows * pitch;
    let middle = height / 2;
    let gate_height = height - pitch + 44;
    let constant = cover
        .first()
        .is_none_or(|cube| inputs(cube).next().is_none());
    let start = if constant {
        68
    } else if rows > 1 {
        298
    } else {
        248
    };
    rsx! {
        svg {
            class:"logic-preview",
            role:"img",
            "aria-label":"Sum of products gate preview",
            width:"376",
            height:"{height}",
            view_box:"0 0 376 {height}",
            text_anchor:"middle",
            if constant {
                text {
                    x:"54",
                    y:"{middle}",
                    if cover.is_empty() {"0"}else{"1"}
                }
            }else{
                for (i,cube) in cover.iter().enumerate() {
                    g {
                        key:"{cube}",
                        transform:"translate(0 {i*pitch+pitch/2})",
                        {product(cube)}
                    }
                }
            }
            if rows>1 {
                rect {
                    x:"248",
                    y:"{middle-gate_height/2}",
                    width:"50",
                    height:"{gate_height}",
                }
                text {
                    x:"273",
                    y:"{middle}",
                    "≥1"
                }
            }
            path { d:"M{start},{middle} H326" }
            text {
                x:"350",
                y:"{middle}",
                "Fout"
            }
        }
    }
}

fn product(cube: &str) -> Element {
    let count = inputs(cube).count();
    let half = i32::try_from(count).unwrap_or_default() * 12;
    rsx! {
        for (index,(name,inverted)) in (0_i32..).zip(inputs(cube)) {
            {
                let y=index*24-half+12;
                let x=if count==1 && !inverted {248}else{102};
                let end=if inverted{x-10}else{x};
                rsx! {
                    g {
                        key:"{name}",
                        text {
                            x:"30",
                            y:"{y}",
                            "{name}"
                        }
                        if count==1 && inverted {
                            path {d:"M44,0 H102 M162,0 H248"}
                            rect {
                                x:"102",
                                y:"-18",
                                width:"50",
                                height:"36",
                            }
                            text {
                                x:"127",
                                y:"0",
                                "1"
                            }
                            circle {
                                cx:"157",
                                cy:"0",
                                r:"5",
                            }
                        }else{
                            path {d:"M44,{y} H{end}"}
                            if inverted {
                                circle {
                                    cx:"{x-5}",
                                    cy:"{y}",
                                    r:"5",
                                }
                            }
                        }
                    }
                }
            }
        }
        if count>1 {
            rect {
                x:"102",
                y:"{-half}",
                width:"50",
                height:"{2*half}",
            }
            text {
                x:"127",
                y:"0",
                "&"
            }
            path {d:"M152,0 H248"}
        }
    }
}
