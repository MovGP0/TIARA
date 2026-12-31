//! The webview can request one edit, never replace the native graph,
//! provide generated firmware or select a filesystem path.
use serde::{Deserialize, Serialize};
use tiara_flowchart::{Block, Connection, Expression, Graph, Operation, TimeUnit};
use tiara_format_tfc::{BlockSpec, Change, block_spec, center};

#[derive(Serialize, Deserialize)]
#[serde(
    remote = "BlockSpec",
    tag = "kind",
    rename_all = "camelCase",
    deny_unknown_fields
)]
enum Spec {
    Start,
    Stop,
    Delay {
        duration: u32,
        micros: bool,
    },
    Code {
        lines: Vec<String>,
    },
    Copy {
        variable: String,
        source: String,
    },
    Add {
        variable: String,
        source: String,
    },
    WriteVariable {
        port: String,
        variable: String,
        mask: u8,
    },
    Assign {
        variable: String,
        value: u8,
    },
    TestBit {
        variable: String,
        bit: u8,
    },
    Read {
        variable: String,
        port: String,
        mask: u8,
    },
    Write {
        port: String,
        value: u8,
        mask: u8,
    },
}

#[derive(Deserialize)]
#[serde(
    remote = "Change",
    tag = "type",
    rename_all = "camelCase",
    deny_unknown_fields
)]
enum Edit {
    Add {
        x: i32,
        y: i32,
        #[serde(with = "Spec")]
        block: BlockSpec,
    },
    Update {
        id: u32,
        #[serde(with = "Spec")]
        block: BlockSpec,
    },
    Label {
        id: u32,
        text: String,
    },
    Move {
        id: u32,
        x: i32,
        y: i32,
    },
    Delete {
        id: u32,
    },
    Connect {
        source: u32,
        branch: u32,
        destination: u32,
    },
    Disconnect {
        source: u32,
        branch: u32,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub session: Option<String>,
    pub revision: u32,
    pub action: Action,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Action {
    New {
        discard: bool,
    },
    Open {
        discard: bool,
    },
    OpenMcu {
        owner: String,
        id: u32,
        discard: bool,
    },
    Close {
        discard: bool,
    },
    Save,
    SaveAs,
    Undo,
    Redo,
    Target {
        target: Target,
    },
    Export {
        format: Format,
    },
    #[serde(untagged)]
    Modify(#[serde(with = "Edit")] Change),
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Target {
    Pic16F84A,
    Pic16F73,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Asm,
    Lst,
    Hex,
}

impl Format {
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Asm => "asm",
            Self::Lst => "lst",
            Self::Hex => "hex",
        }
    }
    pub fn select(self, output: &tiara_flowchart::Generated) -> &str {
        match self {
            Self::Asm => &output.asm,
            Self::Lst => &output.lst,
            Self::Hex => &output.hex,
        }
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    pub owner: String,
    pub id: u32,
    pub component: String,
    pub frequency_hz: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub version: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<Link>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated_circuit: Option<Box<crate::Snapshot>>,
    pub target: Target,
    pub session: String,
    pub revision: u32,
    pub name: String,
    pub dirty: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    pub notice: String,
    pub problem: String,
    pub generated: Option<Output>,
    pub blocks: Vec<BlockView>,
    pub connections: Vec<Edge>,
}

#[derive(Serialize)]
pub struct Output {
    asm: String,
    lst: String,
    hex: String,
}

impl From<tiara_flowchart::Generated> for Output {
    fn from(g: tiara_flowchart::Generated) -> Self {
        Self {
            asm: g.asm,
            lst: g.lst,
            hex: g.hex,
        }
    }
}

#[derive(Serialize)]
struct Editable(#[serde(with = "Spec")] BlockSpec);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockView {
    id: u32,
    kind: &'static str,
    label: String,
    user_label: String,
    paths: Vec<Vec<[i32; 2]>>,
    captions: Vec<String>,
    delay: Option<u32>,
    unit: &'static str,
    lines: Vec<String>,
    x: i32,
    y: i32,
    spec: Option<Editable>,
}

impl From<Block> for BlockView {
    fn from(b: Block) -> Self {
        let [x, y] = center(&b);
        let spec = block_spec(&b).map(Editable);
        let mut delay = None;
        let mut unit = "";
        let mut lines = Vec::new();
        let kind = match b.operation {
            Operation::Start { .. } => "start",
            Operation::Stop { .. } => "stop",
            Operation::Code { lines: code } => {
                lines = code;
                "code"
            }
            Operation::Interrupt { .. } => "interrupt",
            Operation::Port { output: true, .. } => "write",
            Operation::Port { output: false, .. } => "read",
            Operation::Expression { kind, .. } => match kind {
                Expression::TestBit => "testBit",
                Expression::Compare => "compare",
                Expression::Assign => "assign",
                Expression::Arithmetic => "arithmetic",
            },
            Operation::Delay {
                duration,
                unit: scale,
            } => {
                delay = Some(duration);
                unit = match scale {
                    TimeUnit::Milliseconds => "ms",
                    TimeUnit::Microseconds => "us",
                    TimeUnit::Unknown => "",
                };
                "delay"
            }
        };
        let kind = match &spec {
            Some(Editable(BlockSpec::Copy { .. })) => "copy",
            Some(Editable(BlockSpec::Add { .. })) => "add",
            Some(Editable(BlockSpec::WriteVariable { .. })) => "writeVariable",
            _ => kind,
        };
        Self {
            id: b.id,
            kind,
            label: b.label,
            user_label: b.user_label,
            paths: b.drawing.paths,
            captions: b.drawing.captions,
            delay,
            unit,
            lines,
            x,
            y,
            spec,
        }
    }
}

#[derive(Serialize)]
pub struct Edge {
    source: u32,
    destination: u32,
    branch: u32,
    input: u32,
    paths: Vec<Vec<[i32; 2]>>,
}

impl From<Connection> for Edge {
    fn from(c: Connection) -> Self {
        Self {
            source: c.source,
            destination: c.destination,
            branch: c.branch,
            input: c.input,
            paths: c.drawing.paths,
        }
    }
}

pub fn generate(
    target: Target,
    oscillator_hz: u32,
    graph: &Graph,
    chart: &tiara_format_tfc::Flowchart,
) -> Result<tiara_flowchart::Generated, String> {
    if chart
        .nodes
        .iter()
        .any(|n| n.family.is_some_and(|id| id != 1))
    {
        return Err(
            "The chart targets a different MCU family. Generation supports PIC16F84A and PIC16F73."
                .into(),
        );
    }
    let device = match target {
        Target::Pic16F84A => tiara_flowchart::Target::Pic16F84A,
        Target::Pic16F73 => tiara_flowchart::Target::Pic16F73,
    };
    tiara_flowchart::generate_at(graph, device, oscillator_hz)
}
