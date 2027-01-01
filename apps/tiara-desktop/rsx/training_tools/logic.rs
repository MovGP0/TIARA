use super::schematic::schematic;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

const NAMES: &str = "ABCDEFGH";

#[derive(Serialize, Deserialize, PartialEq, Eq, Clone, Copy)]
enum View {
    #[serde(rename = "Truth table")]
    Truth,
    #[serde(rename = "Minterm / Maxterm")]
    Terms,
    #[serde(rename = "Karnaugh map")]
    Map,
    #[serde(rename = "Quine–McCluskey")]
    Primes,
    Schematic,
}

impl View {
    const fn label(self) -> &'static str {
        match self {
            Self::Truth => "Truth table",
            Self::Terms => "Minterm / Maxterm",
            Self::Map => "Karnaugh map",
            Self::Primes => "Quine–McCluskey",
            Self::Schematic => "Schematic",
        }
    }
    const fn unavailable(self, n: usize) -> Option<&'static str> {
        match self {
            Self::Map if n > 4 => Some("Karnaugh maps support up to four inputs."),
            Self::Schematic if n > 5 => Some("Schematics support up to five inputs."),
            _ => None,
        }
    }
}

#[derive(Deserialize)]
struct Analysis {
    variables: usize,
    minterms: Vec<usize>,
    maxterms: Vec<usize>,
    primes: Vec<String>,
    cover: Vec<String>,
    simplified: String,
    exact: bool,
}
#[derive(Deserialize)]
struct Results {
    result: Analysis,
    selected: Option<String>,
    view: View,
}
#[derive(Serialize)]
struct ProductEvent {
    cube: Option<String>,
}

fn bits(row: usize, width: usize) -> String {
    format!("{row:0width$b}")
}
fn covers(cube: &str, word: &str) -> bool {
    cube.bytes()
        .enumerate()
        .all(|(i, d)| d == b'-' || word.as_bytes().get(i) == Some(&d))
}
fn term(cube: &str, maxterm: bool) -> String {
    let literals = NAMES
        .chars()
        .zip(cube.bytes())
        .filter(|(_, d)| *d != b'-')
        .map(|(name, d)| {
            if (d == b'1') == maxterm {
                format!("{name}'")
            } else {
                name.to_string()
            }
        })
        .collect::<Vec<_>>();
    if maxterm {
        format!("({})", literals.join("+"))
    } else if literals.is_empty() {
        "1".into()
    } else {
        literals.concat()
    }
}
fn truth(result: &Analysis, selected: Option<&str>) -> Element {
    let n = result.variables;
    rsx! {
        table {
            aria_label:"Truth table",
            thead { tr {
                th {"Row"}
                for name in NAMES.chars().take(n) {th {"{name}"}}
                th {"Fout"}
            }}
            tbody {
                for i in 0..(1_usize<<n) {
                    {
                        let word=bits(i,n);
                        let high=result.minterms.contains(&i);
                        rsx! {
                            tr {
                                key:"{i}",
                                "data-covered":selected.map(|cube| if covers(cube, &word) { "true" } else { "false" }),
                                th {
                                    scope:"row",
                                    "{i}"
                                }
                                for digit in word.chars(){td {"{digit}"}}
                                td {
                                    "data-high":"{high}",
                                    "{u8::from(high)}"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn terms(result: &Analysis) -> Element {
    let expression = |rows: &[usize], maxterm: bool| {
        if rows.is_empty() {
            return u8::from(maxterm).to_string();
        }
        rows.iter()
            .map(|&i| term(&bits(i, result.variables), maxterm))
            .collect::<Vec<_>>()
            .join(if maxterm { " * " } else { " + " })
    };
    let rows = |values: &[usize]| {
        values
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    };
    rsx! {
        div {
            class:"logic-terms",
            h3 {"Minterms · Fout = 1"}
            p {"Σm(" {rows(&result.minterms)} ")"}
            code {{expression(&result.minterms,false)}}
            h3 {"Maxterms · Fout = 0"}
            p {"ΠM(" {rows(&result.maxterms)} ")"}
            code {{expression(&result.maxterms,true)}}
        }
    }
}
fn gray(width: usize) -> Vec<String> {
    (0..(1_usize << width))
        .map(|index| bits(index ^ (index >> 1), width))
        .collect()
}
fn karnaugh(result: &Analysis, selected: Option<&str>) -> Element {
    let split = result.variables / 2;
    let columns = gray(result.variables - split);
    let left = &NAMES[..split];
    let right = &NAMES[split..result.variables];
    rsx! {
        table {
            class:"logic-map",
            aria_label:"Veitch–Karnaugh map",
            thead {tr {
                th {"{left} ＼ {right}"}
                for col in &columns {th {"{col}"}}
            }}
            tbody {
                for row in gray(split) {
                    tr {
                        key:"{row}",
                        th {
                            scope:"row",
                            "{row}"
                        }
                        for col in &columns {
                            {
                                let word=format!("{row}{col}");
                                let index=usize::from_str_radix(&word,2).unwrap_or_default();
                                let high=result.minterms.contains(&index);
                                let output=u8::from(high);
                                rsx!{
                                    td {
                                        key:"{col}",
                                        "data-high":"{high}",
                                        "data-covered":selected.map(|cube| if covers(cube, &word) { "true" } else { "false" }),
                                        aria_label:"Row {index}, Fout {output}",
                                        small {"{index}"}
                                        "{output}"
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
fn primes(result: &Analysis) -> Element {
    if result.primes.is_empty() {
        return rsx! {p {"Fout is always low. There are no prime implicants."}};
    }
    let names = &NAMES[..result.variables];
    rsx! {
        table {
            class:"logic-primes",
            aria_label:"Prime implicants",
            thead {tr {
                th {"{names}"}
                th {"Product"}
                th {"Minterms"}
                th {"Chosen"}
            }}
            tbody {
                for cube in &result.primes {
                    {
                        let chosen=result.cover.contains(cube);
                        let rows=result.minterms.iter().filter(|&&i|covers(cube,&bits(i,result.variables)))
                            .map(usize::to_string).collect::<Vec<_>>().join(", ");
                        rsx!{
                            tr {
                                key:"{cube}",
                                td {"{cube}"}
                                td {{term(cube,false)}}
                                td {"{rows}"}
                                td {
                                    "data-high":"{chosen}",
                                    if chosen {"Yes"}else{"No"}
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

crate::instrument_view!(LogicResults, Results, ProductEvent, results);

fn results(snapshot: &Results, send: Callback<ProductEvent>) -> Element {
    let result = &snapshot.result;
    let view = snapshot.view;
    let selected = snapshot.selected.as_deref();
    let name = view.label();
    let display = match view {
        View::Truth => truth(result, selected),
        View::Terms => terms(result),
        View::Map => karnaugh(result, selected),
        View::Primes => primes(result),
        View::Schematic => schematic(&result.cover),
    };
    let rows = 1_usize << result.variables;
    let large = result.cover.len() > 2
        || result
            .cover
            .iter()
            .any(|cube| cube.bytes().filter(|&b| b != b'-').count() > 2);
    rsx! {
        div {
            class:"logic-results",
            div {
                class:"logic-display",
                role:"region",
                aria_label:"{name}",
                tabindex:"0",
                {display}
            }
            div {
                class:"logic-summary",
                role:"region",
                aria_label:"Simplified function",
                tabindex:"0",
                h3 {if result.exact {"Minimum sum of products"}else{"Simplified sum of products"}}
                if result.simplified.len()>120 {
                    details {
                        summary {"Fout · {result.cover.len()} products"}
                        code {"Fout = {result.simplified}"}
                    }
                }else{code {"Fout = {result.simplified}"}}
                if !result.exact {p {"The cover is equivalent. A smaller one may exist."}}
                p {"High on {result.minterms.len()} of {rows} rows"}
                if matches!(view,View::Truth|View::Map) && !result.cover.is_empty() {
                    h3 {"Highlight a product"}
                    div {
                        class:"logic-products",
                        for cube in &result.cover {
                            {
                                let pressed=selected==Some(cube.as_str());
                                let next=(!pressed).then(||cube.clone());
                                rsx!{
                                    button {
                                        key:"{cube}",
                                        r#type:"button",
                                        aria_pressed:"{pressed}",
                                        onclick:move |_|send.call(ProductEvent{cube:next.clone()}),
                                        {term(cube,false)}
                                    }
                                }
                            }
                        }
                    }
                }
                if view==View::Truth {p {"A is the most significant bit."}}
                if view==View::Map {p {"Rows and columns follow Gray code. The small numbers are truth table rows."}}
                if view==View::Primes {p {"Each row is a prime implicant. A dash means either input value. The chosen products cover all high rows."}}
                if view==View::Schematic {
                    p {"In the new draft, run Digital Timing Analysis with an end time of " b {"{rows}u"} " to see every input combination at 1 µs per row."}
                    if large {p {"The draft uses two-input gates to build larger AND and OR gates."}}
                }
            }
        }
    }
}

#[derive(Deserialize)]
struct Inputs {
    variables: usize,
    expression: String,
    view: View,
    ready: bool,
    failed: bool,
}
#[derive(Serialize)]
#[serde(tag = "type")]
enum DesignCommand {
    Variables { variables: usize, view: View },
    Expression { expression: String },
    Switch { view: View },
    Majority,
}
crate::instrument_view!(LogicDesignDialog, Inputs, DesignCommand, inputs);

fn inputs(input: &Inputs, send: Callback<DesignCommand>) -> Element {
    let n = input.variables;
    let view = input.view;
    let names = NAMES
        .chars()
        .take(n)
        .map(|name| name.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    rsx! {
        div {
            class:"logic-inputs",
            label {
                "Inputs"
                select {
                    value:"{n}",
                    onchange:move |event| {
                        if let Ok(variables)=event.value().parse() {
                            let next=if view.unavailable(variables).is_some(){View::Truth}else{view};
                            send.call(DesignCommand::Variables{variables,view:next});
                        }
                    },
                    for (count,last) in (2..=8).zip('B'..='H') {
                        option {
                            value:"{count}",
                            selected:n==count,
                            "{count} · A–{last}"
                        }
                    }
                }
            }
            label {
                "Fout ="
                input {
                    value:"{input.expression}",
                    spellcheck:"false",
                    autocomplete:"off",
                    placeholder:"A'B + AB'",
                    onmounted:move |event|async move {let _=event.set_focus(true).await;},
                    oninput:move |event|send.call(DesignCommand::Expression{expression:event.value()}),
                    onkeydown:move |event|if event.key()==Key::Enter {event.prevent_default();},
                }
            }
        }
        p {
            class:"logic-syntax",
            "AND " code {"AB"} " or " code {"A*B"} " · OR " code {"A+B"} " · XOR " code {"A^B"} " · NOT " code {"/A"} ", " code {"A'"} " or " code {"A\""} " · Group with " code {"( )"} " · Constants " code {"0 1"}
        }
        div {
            class:"logic-views",
            role:"group",
            aria_label:"View",
            for item in [View::Truth,View::Terms,View::Map,View::Primes,View::Schematic] {
                button {
                    r#type:"button",
                    aria_pressed:"{item==view}",
                    title:item.unavailable(n),
                    disabled:item.unavailable(n).is_some(),
                    onclick:move |_|send.call(DesignCommand::Switch{view:item}),
                    {item.label()}
                }
            }
        }
        if n>4 {
            p {
                class:"logic-limits",
                {View::Map.unavailable(n).unwrap_or_default()}
                " "
                {View::Schematic.unavailable(n).unwrap_or_default()}
            }
        }
        if input.ready {
            div {"data-rsx-slot":"results"}
        }else{
            div {
                class:"logic-empty",
                role:"status",
                if input.expression.trim().is_empty(){
                    p {"Enter a Boolean expression using {names}."}
                    button {
                        r#type:"button",
                        onclick:move |_|send.call(DesignCommand::Majority),
                        "Try a three-input majority gate"
                    }
                }else if input.failed {"Check the expression and try again."}else{"Analyzing…"}
            }
        }
    }
}
