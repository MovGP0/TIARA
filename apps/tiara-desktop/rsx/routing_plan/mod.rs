use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(RoutingPlan, Plan, PlanCommand, plan);
crate::instrument_view!(RoutePreview, Preview, PreviewCommand, preview);

type Selection = BTreeSet<String>;
const PAGE_SIZE: usize = 50;

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Layer {
    Front,
    Back,
}

#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
struct Picker {
    filter: String,
    limit: usize,
}

impl Default for Picker {
    fn default() -> Self {
        Self {
            filter: String::new(),
            limit: PAGE_SIZE,
        }
    }
}

fn use_picker(initial: Option<&Picker>, persist: impl Fn(Picker) + 'static) -> Signal<Picker> {
    let state = use_signal(|| initial.cloned().unwrap_or_default());
    use_effect(move || persist(state.read().clone()));
    state
}

struct NetList<'a> {
    names: &'a [&'a str],
    selected: Rc<Selection>,
    counts: Option<&'a BTreeMap<&'a str, usize>>,
}

fn picker(mut state: Signal<Picker>, list: &NetList<'_>, change: Callback<Selection>) -> Element {
    let options = state.read();
    let needle = options.filter.to_lowercase();
    let mut filtered = list
        .names
        .iter()
        .copied()
        .filter(|name| needle.is_empty() || name.to_lowercase().contains(&needle));
    let visible: Vec<_> = filtered.by_ref().take(options.limit).collect();
    let more = filtered.next().is_some();
    let count = list.selected.len();
    let total = list.names.len();
    let all: Selection = list.names.iter().map(|name| (*name).to_owned()).collect();
    rsx! {
        div { class: "pcb-net-picker",
            div { class: "pcb-row",
                strong { "{count} of {total}" }
                button {
                    r#type: "button",
                    disabled: count == total,
                    onclick: move |_| change.call(all.clone()),
                    "Select all"
                }
                button {
                    r#type: "button",
                    disabled: count == 0,
                    onclick: move |_| change.call(Selection::new()),
                    "Clear"
                }
            }
            if total > 8 {
                input {
                    r#type: "search",
                    aria_label: "Filter nets",
                    placeholder: "Filter nets",
                    value: "{options.filter}",
                    oninput: move |event| state.set(Picker { filter: event.value(), limit: PAGE_SIZE }),
                    onkeydown: move |event| if event.key() == Key::Enter { event.prevent_default(); },
                }
            }
            div { class: "pcb-net-list",
                for name in &visible {
                    {net_row(name, list, change)}
                }
                if visible.is_empty() { small { "No matching nets." } }
                if more {
                    button {
                        r#type: "button",
                        onclick: move |_| state.write().limit += PAGE_SIZE,
                        "Show more"
                    }
                }
            }
        }
    }
}

fn net_row(name: &str, list: &NetList<'_>, change: Callback<Selection>) -> Element {
    let selected = Rc::clone(&list.selected);
    let checked = selected.contains(name);
    let key = name.to_owned();
    let tracks = list.counts.and_then(|counts| counts.get(name));
    rsx! {
        label { key: "{name}",
            input {
                r#type: "checkbox",
                aria_label: "{name}",
                checked,
                onchange: move |event| {
                    let mut updated = (*selected).clone();
                    if event.checked() {
                        updated.insert(key.clone());
                    } else {
                        updated.remove(&key);
                    }
                    change.call(updated);
                },
            }
            "{name}"
            if let Some(&count) = tracks {
                span { "{count} track" if count != 1 { "s" } }
            }
        }
    }
}

#[derive(Deserialize)]
struct Plan {
    initial: Layer,
    highlighted: String,
    busy: bool,
    picker: Option<Picker>,
    issues: Option<Issues>,
    layers: usize,
    pads: Vec<Pad>,
}

#[derive(Deserialize)]
struct Pad {
    net: Option<String>,
    kind: String,
}

#[derive(Deserialize)]
struct Issues {
    front: String,
    back: String,
}

#[derive(Clone, PartialEq, Eq, Serialize)]
struct PlannedRoutes {
    layer: Layer,
    nets: Vec<String>,
    issue: String,
}

#[derive(Serialize)]
#[serde(untagged)]
enum PlanCommand {
    Picker { picker: Picker },
    Plan(PlannedRoutes),
}

// The original selectors use JavaScript's UTF-16 ordering, including for non-BMP names.
fn sort_names(names: &mut [&str]) {
    names.sort_unstable_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
}

impl Plan {
    fn eligible(&self, layer: Layer) -> Vec<&str> {
        let mut counts = BTreeMap::new();
        for pad in &self.pads {
            if (layer == Layer::Front || pad.kind == "thru_hole")
                && let Some(net) = pad.net.as_deref().filter(|net| !net.is_empty())
            {
                *counts.entry(net).or_insert(0_usize) += 1;
            }
        }
        let mut names: Vec<_> = counts
            .into_iter()
            .filter_map(|(name, count)| (count >= 2).then_some(name))
            .collect();
        sort_names(&mut names);
        names
    }
}

fn plan(view: &Plan, send: Callback<PlanCommand>) -> Element {
    let mut layer = use_signal(|| view.initial);
    let mut selection = use_signal(|| None::<Selection>);
    let state = use_picker(view.picker.as_ref(), move |picker| {
        send.call(PlanCommand::Picker { picker });
    });
    let change = use_callback(move |nets| selection.set(Some(nets)));
    let side = *layer.read();
    let names = view.eligible(side);
    let selection = selection.read();
    let nets: Vec<_> = names
        .iter()
        .copied()
        .filter(|&name| {
            selection.as_ref().map_or_else(
                || view.highlighted.is_empty() || name == view.highlighted,
                |chosen| chosen.contains(name),
            )
        })
        .map(str::to_owned)
        .collect();
    let selected = Rc::new(nets.iter().cloned().collect());
    let issue = view
        .issues
        .as_ref()
        .map_or_else(String::new, |issues| match side {
            Layer::Front => issues.front.clone(),
            Layer::Back => issues.back.clone(),
        });
    let planned = PlannedRoutes {
        layer: side,
        nets,
        issue,
    };
    use_effect(use_reactive((&planned,), move |(result,)| {
        send.call(PlanCommand::Plan(result));
    }));
    let external = view.issues.is_some();
    let list = NetList {
        names: &names,
        selected,
        counts: None,
    };
    rsx! {
        label { class: "pcb-row",
            "Routing layer"
            select {
                value: if side == Layer::Front { "front" } else { "back" },
                onmounted: move |event| async move { let _ = event.set_focus(true).await; },
                onchange: move |event| layer.set(if event.value() == "front" { Layer::Front } else { Layer::Back }),
                option {
                    value: "front",
                    selected: side == Layer::Front,
                    "Front copper"
                }
                if view.layers > 1 {
                    option {
                        value: "back",
                        selected: side == Layer::Back,
                        "Back copper"
                    }
                }
            }
        }
        p {
            if external { "Topola routes on an empty face. Existing tracks on the other face stay in place." }
            else { "The built-in router keeps existing tracks and attempts the remaining connections." }
        }
        h3 { "Choose nets" }
        small {
            if side == Layer::Back { "Only nets with at least two plated through-hole pads are shown." }
            else { "Only nets with at least two pads on this face are shown." }
        }
        {picker(state, &list, change)}
        p { role: "status",
            if view.busy && external { "Running Topola. This may take up to 30 seconds." }
            else { "Review the proposed tracks before making changes." }
        }
    }
}

#[derive(Deserialize)]
struct Preview {
    proposal: Proposal,
    selected: Selection,
    requested: Vec<String>,
    net: String,
    picker: Option<Picker>,
}

#[derive(Deserialize)]
struct Proposal {
    engine: String,
    tracks: Vec<Track>,
    layer: Layer,
    length: f64,
    nets: usize,
    issues: Vec<String>,
}

#[derive(Deserialize)]
struct Track {
    net: String,
    points: Vec<[f64; 2]>,
}

#[derive(Serialize)]
#[serde(untagged)]
enum PreviewCommand {
    Picker { picker: Picker },
    Highlight { highlight: String },
    Selection { selection: Selection },
    Action(RouteCommand),
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum RouteCommand {
    AcceptRoutes { nets: Vec<String> },
    DiscardRoutes,
}

struct Totals<'a> {
    counts: BTreeMap<&'a str, usize>,
    tracks: usize,
    length: f64,
}

impl Preview {
    fn totals(&self) -> Totals<'_> {
        let mut counts = BTreeMap::new();
        let mut tracks = 0;
        let mut length = 0.0;
        for track in &self.proposal.tracks {
            *counts.entry(track.net.as_str()).or_default() += 1;
            if self.selected.contains(&track.net) {
                tracks += 1;
                for pair in track.points.windows(2) {
                    length += (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]);
                }
            }
        }
        if self.selected.len() == self.proposal.nets {
            length = self.proposal.length;
        }
        Totals {
            counts,
            tracks,
            length,
        }
    }
}

fn preview(view: &Preview, send: Callback<PreviewCommand>) -> Element {
    let model = use_context::<Signal<Preview>>();
    let state = use_picker(view.picker.as_ref(), move |picker| {
        send.call(PreviewCommand::Picker { picker });
    });
    let change = use_callback(move |selection: Selection| {
        if !selection.contains(&model.peek().net) {
            send.call(PreviewCommand::Highlight {
                highlight: String::new(),
            });
        }
        send.call(PreviewCommand::Selection { selection });
    });
    let totals = view.totals();
    let mut names: Vec<_> = totals.counts.keys().copied().collect();
    sort_names(&mut names);
    let list = NetList {
        names: &names,
        selected: Rc::new(view.selected.clone()),
        counts: Some(&totals.counts),
    };
    let skipped: Vec<_> = view
        .requested
        .iter()
        .map(String::as_str)
        .filter(|name| !totals.counts.contains_key(name))
        .collect();
    let skipped_label = skipped.join(", ");
    let title = if view.proposal.engine == "topola" {
        "Topola preview"
    } else {
        "Auto-route preview"
    };
    let side = if view.proposal.layer == Layer::Front {
        "Front"
    } else {
        "Back"
    };
    let issues = &view.proposal.issues;
    let count = view.selected.len();
    let accepted: Vec<_> = names
        .iter()
        .copied()
        .filter(|name| view.selected.contains(*name))
        .map(str::to_owned)
        .collect();
    rsx! {
        div {
            class: "pcb-inspector pcb-route-preview",
            role: "region",
            aria_label: "{title}",
            section {
                h3 { "{title} " span { "{side} copper" } }
                small { "Checked nets appear in cyan. Apply adds their tracks in one undo step." }
                dl {
                    dt { "New tracks" }
                    dd { "{totals.tracks}" }
                    dt { "Routed nets" }
                    dd { "{count}" }
                    dt { "Added length" }
                    dd { "{totals.length:.3} mm" }
                }
                select {
                    aria_label: "Highlight proposed net",
                    value: "{view.net}",
                    onchange: move |event| send.call(PreviewCommand::Highlight { highlight: event.value() }),
                    option {
                        value: "",
                        selected: view.net.is_empty(),
                        "All proposed nets"
                    }
                    for name in &accepted {
                        option {
                            value: "{name}",
                            selected: name == &view.net,
                            "{name}"
                        }
                    }
                }
                {picker(state, &list, change)}
                div { class: "pcb-row",
                    button {
                        onclick: move |_| send.call(PreviewCommand::Action(RouteCommand::DiscardRoutes)),
                        "Discard"
                    }
                    button {
                        class: "primary",
                        disabled: count == 0,
                        onclick: move |_| send.call(PreviewCommand::Action(RouteCommand::AcceptRoutes { nets: accepted.clone() })),
                        "Apply"
                    }
                }
                if !skipped.is_empty() { small { "No new tracks for {skipped_label}." } }
            }
            {problems(issues, count != view.proposal.nets)}
        }
    }
}

fn problems(issues: &[String], subset: bool) -> Element {
    rsx! {
        section {
            h3 { "Problems for full proposal " span { "{issues.len()}" } }
            if subset {
                small { "TIARA will recheck the selected subset when you apply it." }
            }
            if issues.is_empty() {
                small { "No reported problems." }
            } else {
                ul { for issue in issues { li { "{issue}" } } }
            }
        }
    }
}
