use super::Action;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
pub struct Fields {
    pub label: String,
    pub port: String,
    pub mask: String,
    pub variable: String,
    pub source: String,
    pub value: String,
    pub duration: String,
    pub micros: bool,
    pub bit: String,
    pub code: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Kind {
    Start,
    Stop,
    Delay,
    Code,
    Assign,
    TestBit,
    Read,
    Write,
    Interrupt,
    Arithmetic,
    Compare,
    Copy,
    Add,
    WriteVariable,
}

impl Kind {
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Start => "Start",
            Self::Stop => "Stop",
            Self::Delay => "Delay",
            Self::Code => "Code",
            Self::Assign => "Assignment",
            Self::TestBit => "Bit test",
            Self::Read => "Read port",
            Self::Write => "Write port",
            Self::Interrupt => "Interrupt",
            Self::Arithmetic => "Arithmetic",
            Self::Compare => "Comparison",
            Self::Copy => "Copy",
            Self::Add => "Add",
            Self::WriteVariable => "Write variable",
        }
    }

    pub(super) fn placement(self) -> Value {
        json!({"kind":self,"name":self.name()})
    }

    pub(super) fn initial(self) -> Value {
        match self {
            Self::Delay => json!({"kind":self,"duration":10,"micros":false}),
            Self::Assign => json!({"kind":self,"variable":"value","value":0}),
            Self::Copy | Self::Add => json!({"kind":self,"variable":"result","source":"value"}),
            Self::TestBit => json!({"kind":self,"variable":"value","bit":0}),
            Self::Read => json!({"kind":self,"variable":"value","port":"PORTA","mask":255}),
            Self::Write => json!({"kind":self,"port":"PORTB","mask":255,"value":1}),
            Self::WriteVariable => {
                json!({"kind":self,"variable":"result","port":"PORTB","mask":255})
            }
            Self::Code => json!({"kind":self,"lines":["NOP"]}),
            _ => json!({"kind":self}),
        }
    }
}

pub(super) const PALETTE: [Kind; 11] = [
    Kind::Delay,
    Kind::Assign,
    Kind::Copy,
    Kind::Add,
    Kind::TestBit,
    Kind::Read,
    Kind::Write,
    Kind::WriteVariable,
    Kind::Code,
    Kind::Start,
    Kind::Stop,
];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Block {
    pub id: u64,
    pub kind: Kind,
    pub label: String,
    pub user_label: String,
    pub x: f64,
    pub y: f64,
    pub paths: Value,
    pub captions: Vec<String>,
    pub spec: Option<Spec>,
}

#[derive(Deserialize)]
pub(super) struct Spec {
    pub kind: Kind,
    #[serde(default)]
    port: Option<String>,
    mask: Option<u32>,
    variable: Option<String>,
    source: Option<String>,
    value: Option<u32>,
    duration: Option<u32>,
    micros: Option<bool>,
    bit: Option<u32>,
    lines: Option<Vec<String>>,
}

impl Block {
    pub(super) fn caption(&self) -> &str {
        self.captions
            .first()
            .filter(|s| !s.is_empty())
            .map_or_else(|| self.kind.name(), String::as_str)
    }

    pub(super) fn description(&self) -> String {
        let title = if self.user_label.is_empty() {
            self.caption()
        } else {
            &self.user_label
        };
        format!("{title} · #{}", self.id)
    }

    pub(super) fn fields(&self) -> Fields {
        let spec = self.spec.as_ref();
        let number = |v: Option<u32>| v.map_or_else(String::new, |n| n.to_string());
        Fields {
            label: self.user_label.clone(),
            port: spec
                .and_then(|s| s.port.clone())
                .unwrap_or_else(|| "PORTA".to_owned()),
            mask: number(spec.and_then(|s| s.mask)),
            variable: spec.and_then(|s| s.variable.clone()).unwrap_or_default(),
            source: spec.and_then(|s| s.source.clone()).unwrap_or_default(),
            value: number(spec.and_then(|s| s.value)),
            duration: number(spec.and_then(|s| s.duration)),
            micros: spec.is_some_and(|s| s.micros == Some(true)),
            bit: number(spec.and_then(|s| s.bit)),
            code: spec
                .and_then(|s| s.lines.as_ref())
                .map_or_else(String::new, |v| v.join("\n")),
        }
    }

    pub(super) fn changes(&self, draft: &Fields, target: &str) -> Result<Vec<Action>, String> {
        let mut actions = Vec::new();
        let id = self.id;
        let mut before = self.fields();
        before.label.clone_from(&draft.label);
        if let Some(spec) = &self.spec
            && &before != draft
        {
            actions.push(Action::Update {
                id,
                block: draft.updated(spec.kind, target)?,
            });
        }
        if draft.label != self.user_label {
            actions.push(Action::Label {
                id,
                text: draft.label.clone(),
            });
        }
        Ok(actions)
    }
}

// Preserve raw text until Apply. In particular, an empty numeric field is never zero.
fn integer(input: &str, name: &str, max: u32) -> Result<u32, String> {
    input
        .parse::<u32>()
        .ok()
        .filter(|value| *value <= max && input.bytes().all(|b| b.is_ascii_digit()))
        .ok_or_else(|| format!("{name} must be a whole number between 0 and {max}."))
}

impl Fields {
    fn updated(&self, kind: Kind, target: &str) -> Result<Value, String> {
        let variable = &self.variable;
        let port = &self.port;
        let mut block = json!({"kind":kind});
        match kind {
            Kind::Delay => {
                let duration = integer(&self.duration, "Duration", u32::MAX)?;
                block = json!({"kind":kind,"duration":duration,"micros":self.micros});
            }
            Kind::Code => block["lines"] = json!(self.code.split('\n').collect::<Vec<_>>()),
            Kind::TestBit => {
                let bit = integer(&self.bit, "Bit", 7)?;
                block = json!({"kind":kind,"variable":variable,"bit":bit});
            }
            Kind::Assign => {
                let value = integer(&self.value, "Value", 255)?;
                block = json!({"kind":kind,"variable":variable,"value":value});
            }
            Kind::Copy | Kind::Add => {
                block = json!({"kind":kind,"variable":variable,"source":self.source});
            }
            Kind::Read | Kind::WriteVariable => {
                let mask = integer(&self.mask, "Mask", 255)?;
                block = json!({"kind":kind,"port":port,"mask":mask,"variable":variable});
            }
            Kind::Write => {
                let max = match (port.as_str(), target) {
                    ("PORTA", "PIC16F73") => 63,
                    ("PORTA", _) => 31,
                    _ => 255,
                };
                let mask = integer(&self.mask, "Mask", 255)?;
                let value = integer(&self.value, "Value", max)?;
                block = json!({"kind":kind,"port":port,"mask":mask,"value":value});
            }
            _ => {}
        }
        Ok(block)
    }
}
