use dioxus::prelude::*;
use serde::Deserialize;

crate::instrument_view!(ComponentChanges, Changes, (), render);

#[derive(Deserialize)]
#[serde(transparent)]
struct Changes(Vec<ComponentChange>);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ComponentChange {
    label: String,
    previous: String,
    value: String,
    display_previous: Option<String>,
    display_value: Option<String>,
}

fn render(changes: &Changes, _: Callback<()>) -> Element {
    table_view(&changes.0)
}

pub(super) fn table_view(changes: &[ComponentChange]) -> Element {
    rsx! {
        div {
            class: "design-table component-changes",
            table {
                aria_label: "Proposed changes",
                thead {
                    tr {
                        th { "Component" }
                        th { "Current" }
                        th { "Proposed" }
                    }
                }
                tbody {
                    for change in changes {
                        tr {
                            key: "{change.label}",
                            td { "{change.label}" }
                            td {
                                title: "{change.previous}",
                                {change.display_previous.as_deref().unwrap_or(&change.previous)}
                            }
                            td {
                                title: "{change.value}",
                                {change.display_value.as_deref().unwrap_or(&change.value)}
                            }
                        }
                    }
                }
            }
        }
    }
}
