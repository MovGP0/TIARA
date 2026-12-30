use std::io;

use tiara_flowchart::{Block, Expression, Operation as Step, TimeUnit};

use super::drawing;
use crate::{Node, NodeData, Operation, Point, Shape, mapper::encode};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BlockSpec {
    Start,
    Stop,
    Delay {
        duration: u32,
        micros: bool,
    },
    Code {
        lines: Vec<String>,
    },
    Assign {
        variable: String,
        value: u8,
    },
    Copy {
        variable: String,
        source: String,
    },
    Add {
        variable: String,
        source: String,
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
    WriteVariable {
        port: String,
        variable: String,
        mask: u8,
    },
}

/// Project only modes that can be round-tripped by the operation editor.
/// Labels can be edited separately even on unsupported operations.
#[must_use]
pub fn block_spec(block: &Block) -> Option<BlockSpec> {
    Some(match &block.operation {
        Step::Start { mode: 0, name } if name.is_empty() => BlockSpec::Start,
        Step::Stop { mode: 0, name } if name.is_empty() => BlockSpec::Stop,
        Step::Delay { duration, unit } if *unit != TimeUnit::Unknown => {
            let micros = *unit == TimeUnit::Microseconds;
            if block.drawing.captions.first()? != &delay_caption(*duration, micros) {
                return None;
            }
            BlockSpec::Delay {
                duration: *duration,
                micros,
            }
        }
        Step::Code { lines } => BlockSpec::Code {
            lines: lines.clone(),
        },
        Step::Expression {
            kind: kind @ (Expression::Assign | Expression::Arithmetic),
            mode: 0,
            modifier: Some(1),
            flag: 0,
            left,
            right,
            ..
        } => {
            let variable = left.clone();
            let source = right.clone();
            if *kind == Expression::Assign {
                BlockSpec::Copy { variable, source }
            } else {
                BlockSpec::Add { variable, source }
            }
        }
        Step::Expression {
            kind: Expression::Assign,
            mode: 0,
            modifier: Some(1),
            flag: 1,
            left,
            argument,
            ..
        } => BlockSpec::Assign {
            variable: left.clone(),
            value: u8::try_from(*argument).ok()?,
        },
        Step::Expression {
            kind: Expression::TestBit,
            bit_option: None | Some(0),
            mode: 0,
            flag: 1,
            left,
            argument,
            ..
        } if *argument < 8 => BlockSpec::TestBit {
            variable: left.clone(),
            bit: u8::try_from(*argument).ok()?,
        },
        Step::Port {
            output: false,
            mode: 0,
            left,
            right,
            mask,
            ..
        } => BlockSpec::Read {
            variable: left.clone(),
            port: right.clone(),
            mask: u8::try_from(*mask).ok()?,
        },
        Step::Port {
            output: true,
            mode: 0,
            left,
            right,
            mask,
            ..
        } => BlockSpec::WriteVariable {
            variable: right.clone(),
            port: left.clone(),
            mask: u8::try_from(*mask).ok()?,
        },
        Step::Port {
            output: true,
            mode: 1,
            left,
            argument,
            mask,
            ..
        } => BlockSpec::Write {
            port: left.clone(),
            value: u8::try_from(*argument).ok()?,
            mask: u8::try_from(*mask).ok()?,
        },
        _ => return None,
    })
}

pub(super) struct Body {
    kind: u8,
    operation: Operation,
    caption: String,
}

pub(super) fn label(id: u32) -> Vec<u8> {
    format!("flowchart_label{}", u64::from(id) + 1).into_bytes()
}

impl Body {
    pub(super) fn node(self, id: u32, at: [i32; 2], family: Option<u32>) -> Node {
        let [x, y] = at;
        Node {
            id,
            kind: self.kind,
            shapes: drawing::shapes(self.kind, at, self.caption.into_bytes()),
            anchors: [Point { x, y }, Point { x, y }],
            flags: [0; 5],
            attributes: [0; 3],
            links: [vec![], vec![]],
            family,
            marker: 0,
            data: NodeData::Block {
                label: label(id),
                user_label: vec![],
                operation: self.operation,
            },
        }
    }
}

pub(super) fn terminal(start: bool, version: u32) -> Body {
    Body {
        kind: if start { 8 } else { 9 },
        operation: Operation::Terminal((version >= 108).then(|| (0, Vec::new()))),
        caption: if start { "START" } else { "STOP" }.into(),
    }
}

fn delay_caption(duration: u32, micros: bool) -> String {
    format!("Delay {duration} {}", if micros { "us" } else { "ms" })
}

pub(super) fn delay(duration: u32, micros: bool) -> Body {
    let mut options = [0; 11];
    options[1] = u8::from(micros);
    Body {
        kind: 5,
        operation: Operation::Delay { duration, options },
        caption: delay_caption(duration, micros),
    }
}

fn identifier(value: &str) -> io::Result<Vec<u8>> {
    if !value.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        || !value.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err(io::Error::other(
            "Enter a variable or port name using letters, digits and underscores, starting with a letter or underscore.",
        ));
    }
    Ok(value.as_bytes().to_vec())
}

fn code_line(line: &str) -> io::Result<Vec<u8>> {
    if line.contains(['\n', '\r', '\0']) {
        return Err(io::Error::other(
            "Code macro lines cannot contain NUL or line breaks.",
        ));
    }
    encode(line)
}

fn variable_expression(variable: &str, source: &str, add: bool) -> io::Result<Body> {
    Ok(Body {
        kind: if add { 4 } else { 3 },
        operation: Operation::Expression {
            argument: u32::from(add),
            mode: 0,
            modifier: Some(1),
            left: identifier(variable)?,
            right: identifier(source)?,
            flag: 0,
            bit_option: None,
        },
        caption: if add {
            format!("{variable} = {variable} + {source}")
        } else {
            format!("{variable} = {source}")
        },
    })
}

fn transfer(left: &str, right: &str, mask: u8, output: bool) -> io::Result<Body> {
    Ok(Body {
        kind: if output { 7 } else { 6 },
        operation: Operation::Port {
            argument: 0,
            mode: 0,
            left: identifier(left)?,
            right: identifier(right)?,
            mask: u32::from(mask),
        },
        caption: format!("{left} <- {right}"),
    })
}

pub(super) fn body(spec: &BlockSpec, version: u32) -> io::Result<Body> {
    Ok(match spec {
        BlockSpec::Start => terminal(true, version),
        BlockSpec::Stop => terminal(false, version),
        BlockSpec::Delay { duration, micros } => delay(*duration, *micros),
        BlockSpec::Code { lines } => {
            if version != 110 {
                return Err(io::Error::other("Code macros require TFC revision 110."));
            }
            Body {
                kind: 12,
                operation: Operation::Code {
                    options: [0; 15],
                    lines: lines
                        .iter()
                        .map(|line| code_line(line))
                        .collect::<io::Result<_>>()?,
                },
                caption: "Code macro".into(),
            }
        }
        BlockSpec::Copy { variable, source } => variable_expression(variable, source, false)?,
        BlockSpec::Add { variable, source } => variable_expression(variable, source, true)?,
        BlockSpec::Assign { variable, value } => Body {
            kind: 3,
            operation: Operation::Expression {
                argument: u32::from(*value),
                mode: 0,
                modifier: Some(1),
                left: identifier(variable)?,
                right: vec![],
                flag: 1,
                bit_option: None,
            },
            caption: format!("{variable} = {value}"),
        },
        BlockSpec::TestBit { variable, bit } => {
            if *bit > 7 {
                return Err(io::Error::other("Bit index must be between 0 and 7."));
            }
            Body {
                kind: 1,
                operation: Operation::Expression {
                    argument: u32::from(*bit),
                    mode: 0,
                    modifier: None,
                    left: identifier(variable)?,
                    right: vec![],
                    flag: 1,
                    bit_option: (version == 110).then_some(0),
                },
                caption: format!("{variable}: bit{bit} On?"),
            }
        }
        BlockSpec::Read {
            variable,
            port,
            mask,
        } => transfer(variable, port, *mask, false)?,
        BlockSpec::WriteVariable {
            port,
            variable,
            mask,
        } => transfer(port, variable, *mask, true)?,
        BlockSpec::Write { port, value, mask } => Body {
            kind: 7,
            operation: Operation::Port {
                argument: u32::from(*value),
                mode: 1,
                left: identifier(port)?,
                right: vec![],
                mask: u32::from(*mask),
            },
            caption: format!("{port} <- {value}"),
        },
    })
}

pub(super) fn update(
    node: &mut Node,
    prior: &Block,
    spec: &BlockSpec,
    version: u32,
) -> io::Result<()> {
    let old = block_spec(prior).ok_or_else(|| {
        io::Error::other("This block has an unsupported operation or custom delay caption.")
    })?;
    if &old == spec {
        return Ok(());
    }
    let body = body(spec, version)?;
    if std::mem::discriminant(&old) != std::mem::discriminant(spec) {
        return Err(io::Error::other(
            "An operation edit cannot change the block type.",
        ));
    }
    let NodeData::Block { operation, .. } = &mut node.data else {
        return Err(io::Error::other("Select a block."));
    };
    // Keep inactive operands, interrupt data, macro settings and bit flags intact.
    match (operation, body.operation) {
        (Operation::Code { lines, .. }, Operation::Code { lines: new, .. }) => {
            *lines = new;
            return Ok(());
        }
        (
            Operation::Expression {
                argument,
                left,
                right,
                flag,
                ..
            },
            Operation::Expression {
                argument: new,
                left: name,
                right: source,
                ..
            },
        ) => {
            if *flag == 0 {
                *right = source;
            } else {
                *argument = new;
            }
            *left = name;
        }
        (
            Operation::Port {
                argument,
                left,
                right,
                mask,
                mode,
            },
            Operation::Port {
                argument: new,
                left: name,
                right: port,
                mask: bits,
                ..
            },
        ) => {
            *left = name;
            *mask = bits;
            if *mode == 0 {
                *right = port;
            } else {
                *argument = new;
            }
        }
        (op @ Operation::Delay { .. }, new @ Operation::Delay { .. }) => *op = new,
        _ => return Err(io::Error::other("Unsupported block operation.")),
    }
    let caption = node
        .shapes
        .iter_mut()
        .find_map(|s| match s {
            Shape::Text { caption, .. } => Some(caption),
            Shape::Path { .. } => None,
        })
        .ok_or_else(|| io::Error::other("Missing TFC block caption."))?;
    *caption = body.caption.into_bytes();
    Ok(())
}
