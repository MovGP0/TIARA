//! Resolve each axis to the original numeric token. A case overrides its
//! number during binding, without editing the text or shifting source ranges.
use super::{Analyses, BTreeMap, Diagnostic, Program, Target, bind_cards, source};

#[derive(Debug, Default)]
pub(super) struct Axes {
    text: Option<String>,
    temperatures: super::Temperatures,
    numerical: super::strict::NumericalOptions,
    slots: BTreeMap<String, usize>,
}

fn family(kind: &str) -> String {
    match kind.to_ascii_uppercase().as_str() {
        "RES" => "R",
        "CAP" => "C",
        "IND" => "L",
        name => name,
    }
    .to_owned()
}

fn field(kind: &str, param: &str) -> String {
    match (kind, param.to_ascii_uppercase().as_str()) {
        ("R", "RES") => "R",
        ("R" | "C", "W") => "DEFW",
        ("R" | "C", "L") => "DEFL",
        ("C", "COX") => "CJ",
        ("C", "CAPSW") => "CJSW",
        ("D", "JS") => "IS",
        ("D", "VB" | "VRB" | "VAR") => "BV",
        ("D", "IB") => "IBV",
        ("D", "CJ0" | "CJ") => "CJO",
        ("D", "PB") => "VJ",
        ("D", "MJ") => "M",
        ("D", name) => return super::diode::canonical(name),
        ("NJF" | "PJF" | "NMOS" | "PMOS", name) => return super::model::canonical_fet(name),
        ("NPN" | "PNP", name) => return super::bipolar::canonical(name),
        (_, name) => name,
    }
    .to_owned()
}

impl Axes {
    pub fn bind(text: &str, program: &Program) -> Result<Self, Diagnostic> {
        let mut axes = Self::default();
        let Some(dc) = &program.analyses.requests.dc else {
            return Ok(axes);
        };
        let error = |message: String| Diagnostic {
            bytes: program
                .analyses
                .locations
                .iter()
                .find(|l| l.keyword.eq_ignore_ascii_case(".dc"))
                .map_or(0..0, |l| l.bytes.clone()),
            message,
        };
        for axis in std::iter::once(&dc.main).chain(&dc.nested) {
            let Target::ModelParameter {
                model_type,
                model,
                parameter,
            } = &axis.target
            else {
                continue;
            };
            let definition = program
                .models
                .iter()
                .find(|m| m.name.text.eq_ignore_ascii_case(model))
                .ok_or_else(|| error(format!("Unknown local model {model}.")))?;
            let kind = family(model_type);
            if !definition.family.text.eq_ignore_ascii_case(&kind) {
                return Err(error(format!(
                    "Model {model} has type {}, expected {kind}.",
                    definition.family.text
                )));
            }
            if !program.elements.iter().any(|e| {
                e.model
                    .as_ref()
                    .is_some_and(|n| n.text.eq_ignore_ascii_case(model))
            }) {
                return Err(error(format!("No device uses local model {model}.")));
            }
            let key = field(&kind, parameter);
            let slot = definition
                .parameters
                .iter()
                .find(|p| field(&kind, &p.name.text) == key)
                .ok_or_else(|| error(format!("Model {model} does not declare {parameter}.")))?
                .bytes
                .start;
            if axes.slots.values().any(|&s| s == slot) {
                return Err(error(
                    "Main sweep and Nested sweep must use different targets.".into(),
                ));
            }
            axes.slots
                .insert(format!("{model_type} {model}({parameter})"), slot);
        }
        if !axes.slots.is_empty() {
            axes.text = Some(text.to_owned());
            axes.temperatures = program.analyses.temperatures;
            axes.numerical = program.analyses.numerical;
        }
        Ok(axes)
    }

    pub fn active(&self, name: &str) -> bool {
        self.slots.contains_key(name)
    }

    pub fn cards(&self) -> Result<Option<source::Source<'_>>, Diagnostic> {
        self.text
            .as_deref()
            .map(source::scan)
            .transpose()
            .map_err(super::problem)
    }

    pub fn trial(
        &self,
        cards: &source::Source<'_>,
        inputs: &mut [Option<(&str, f64)>; 2],
    ) -> Result<Program, String> {
        let mut overrides = Vec::with_capacity(2);
        for input in inputs {
            if let Some((name, value)) = *input
                && let Some(&slot) = self.slots.get(name)
            {
                overrides.push((slot, value));
                *input = None;
            }
        }
        bind_cards(
            cards,
            Analyses {
                temperatures: self.temperatures,
                numerical: self.numerical,
                ..Analyses::default()
            },
            &overrides,
        )
        .map_err(|why| why.message)
    }
}
