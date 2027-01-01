use super::number;
use dioxus::prelude::*;
use serde::Deserialize;

crate::instrument_view!(StoredDtb, Filter, (), render);

#[derive(Deserialize)]
struct Filter {
    description: String,
    order: usize,
    gain: f64,
    encoding: String,
    sections: Vec<Vec<f64>>,
}

fn coefficient(value: f64) -> String {
    let rounded = js_sys::Number::from(value)
        .to_precision(6)
        .ok()
        .and_then(|text| String::from(text).parse().ok())
        .unwrap_or(value);
    number(rounded)
}

fn render(filter: &Filter, _: Callback<()>) -> Element {
    rsx! {
        section {
            class: "filter-results filter-dtb",
            aria_label: "Imported DTB",
            h3 {
                if filter.description.is_empty() { "Imported filter" }
                else { "{filter.description}" }
            }
            div {
                class: "filter-summary",
                strong { "Original DTB" }
                span { "Order {filter.order}" }
                span { "Gain {number(filter.gain)}" }
                span { "{filter.encoding}" }
            }
            div { "data-rsx-slot": "magnitude" }
            div {
                class: "filter-parts",
                table {
                    aria_label: "Original DTB coefficients",
                    thead {
                        tr {
                            th { "Section" }
                            for label in ["b₂", "b₁", "b₀", "a₂", "a₁", "a₀"] {
                                th { "{label}" }
                            }
                        }
                    }
                    tbody {
                        for (i, row) in filter.sections.iter().enumerate() {
                            tr {
                                td { "{i+1}" }
                                for &value in row {
                                    td {
                                        title: number(value),
                                        {coefficient(value)}
                                    }
                                }
                            }
                        }
                    }
                }
            }
            p { "The curve shows the original coefficients. Dashed lines mark the stricter limits in the file. Hover over a coefficient for its full precision." }
            p { "Check and Build use the current limits to synthesize a fresh circuit. Save DTB preserves the original coefficients when the filter is unchanged." }
        }
    }
}
