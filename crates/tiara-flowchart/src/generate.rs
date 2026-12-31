//! Flowchart to PIC translation. The source, listing and INHX8M image
//! share one sequence of resolved instructions.

use std::collections::{BTreeMap, BTreeSet};

pub use self::pic::Target;
use self::pic::{Op, PORT_A, PORT_B, PORT_C, Program, STATUS};
use crate::{Block, Expression, Graph, Operation, TimeUnit};

mod pic;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Generated {
    pub asm: String,
    pub lst: String,
    pub hex: String,
}

type Variables = BTreeMap<String, u8>;
type Exits = BTreeMap<(u32, u32), u32>;

/// Generate MPASM source, an address and opcode listing, and Intel HEX for a
/// PIC16F84A at 4 MHz. Values wrap as unsigned bytes. RAM starts at zero.
/// A Stop holds the outputs by looping in place.
///
/// # Errors
/// Returns a diagnostic for malformed graphs, unsupported block or operand
/// semantics, and programs outside the processor's RAM or flash budget.
pub fn generate(graph: &Graph) -> Result<Generated, String> {
    generate_for(graph, Target::Pic16F84A)
}

/// Generate for the selected 4 MHz target. All variables and counters
/// use bank zero. Code is restricted to page zero for direct jumps.
///
/// # Errors
/// Returns a diagnostic for malformed graphs, unsupported block or operand
/// semantics, and programs outside the target's RAM or page budget.
pub fn generate_for(graph: &Graph, target: Target) -> Result<Generated, String> {
    generate_at(graph, target, 4_000_000)
}

/// Generate at an explicit PIC oscillator frequency. A machine cycle takes
/// four clock periods. Never silently round an unrepresentable delay.
///
/// # Errors
/// Returns a diagnostic for an unsupported clock, a fractional instruction
/// delay, or any of the graph or instruction errors from [`generate_for`].
pub fn generate_at(graph: &Graph, target: Target, oscillator_hz: u32) -> Result<Generated, String> {
    let (entry, exits) = validate(graph)?;
    let vars = variables(&graph.blocks, target)?;
    let mut program = Program::new(target, oscillator_hz)?;
    if target == Target::Pic16F73 {
        // ADCON1 (0x9F) PCFG=110 selects digital I/O on all PORTA pins.
        program.push(Op::Load(6));
        banked(&mut program, Op::Store(0x1f));
    }
    for reg in vars.values().copied().chain(target.shadows()) {
        program.push(Op::Clear(reg));
    }
    program.goto(entry);
    for block in &graph.blocks {
        program.label(format!("fc_{}", block.id));
        compile(&mut program, block, &exits, &vars)
            .map_err(|why| format!("Block {} — {why}", block.id))?;
        if program.full() {
            return Err(format!(
                "Block {} exceeds the PIC{} page-zero limit of {} words.",
                block.id,
                target.name(),
                target.limit()
            ));
        }
    }
    program.finish(&vars)
}

const fn branches(op: &Operation) -> u32 {
    match op {
        Operation::Stop { .. } => 0,
        Operation::Expression {
            kind: Expression::TestBit | Expression::Compare,
            ..
        } => 2,
        _ => 1,
    }
}

fn validate(graph: &Graph) -> Result<(u32, Exits), String> {
    let mut entry = None;
    let mut blocks = BTreeMap::new();
    for block in &graph.blocks {
        let id = block.id;
        if blocks.insert(id, branches(&block.operation)).is_some() {
            return Err(format!("Duplicate block {id}."));
        }
        match &block.operation {
            Operation::Start { mode: 0, name } if name.is_empty() => {
                if entry.replace(id).is_some() {
                    return Err("Only one Start is supported.".into());
                }
            }
            Operation::Stop { mode: 0, name } if name.is_empty() => {}
            Operation::Start { .. } | Operation::Stop { .. } | Operation::Interrupt { .. } => {
                return Err(format!("Block {id} uses unsupported interrupt control."));
            }
            _ => {}
        }
    }
    let entry = entry.ok_or("A Start block is required.")?;
    let mut exits = BTreeMap::new();
    for c in &graph.connections {
        if !blocks.contains_key(&c.destination) || !blocks.contains_key(&c.source) {
            return Err(format!(
                "Missing endpoint on link {} to {}.",
                c.source, c.destination
            ));
        }
        if c.branch >= blocks[&c.source]
            || exits.insert((c.source, c.branch), c.destination).is_some()
        {
            return Err(format!(
                "Block {} has an invalid or repeated output {}.",
                c.source, c.branch
            ));
        }
    }
    let mut seen = BTreeSet::new();
    let mut pending = vec![entry];
    while let Some(id) = pending.pop() {
        if !seen.insert(id) {
            continue;
        }
        for branch in 0..blocks[&id] {
            let target = exits
                .get(&(id, branch))
                .ok_or_else(|| format!("Connect output {branch} of block {id}."))?;
            pending.push(*target);
        }
    }
    if let Some(id) = blocks.keys().find(|id| !seen.contains(id)) {
        return Err(format!("Block {id} is unreachable from Start."));
    }
    Ok((entry, exits))
}

fn variables(blocks: &[Block], target: Target) -> Result<Variables, String> {
    let mut vars = Variables::new();
    let first = target.shadows().end + 6;
    let mut next = first;
    for block in blocks {
        let (Operation::Expression {
            kind: Expression::Assign | Expression::Arithmetic,
            left: name,
            ..
        }
        | Operation::Port {
            output: false,
            left: name,
            ..
        }) = &block.operation
        else {
            continue;
        };
        if !name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
            || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            || matches!(
                name.to_ascii_uppercase().as_str(),
                "W" | "STATUS"
                    | "PCL"
                    | "PCLATH"
                    | "INDF"
                    | "FSR"
                    | "TMR0"
                    | "INTCON"
                    | "OPTION_REG"
                    | "EEDATA"
                    | "EEADR"
                    | "EECON1"
                    | "EECON2"
                    | "PORTA"
                    | "PORTB"
                    | "PORTC"
                    | "PORTD"
                    | "PORTE"
                    | "TRISA"
                    | "TRISB"
                    | "TRISC"
                    | "TRISD"
                    | "TRISE"
                    | "CMCON"
                    | "VRCON"
                    | "CVRCON"
                    | "ADCON1"
                    | "ADCON0"
                    | "ADRES"
                    | "CCP1CON"
                    | "CCPR1L"
            )
        {
            return Err(format!(
                "Block {} has an unsupported variable or register {name:?}.",
                block.id
            ));
        }
        if !vars.contains_key(name) {
            if next > target.last_var() {
                return Err(format!(
                    "PIC{} variable memory is full ({} bytes).",
                    target.name(),
                    target.last_var() - first + 1
                ));
            }
            vars.insert(name.clone(), next);
            next += 1;
        }
    }
    Ok(vars)
}

fn variable(vars: &Variables, name: &str) -> Result<u8, String> {
    vars.get(name)
        .copied()
        .ok_or_else(|| format!("Unknown variable {name:?}."))
}

fn literal(value: u32) -> Result<u8, String> {
    u8::try_from(value).map_err(|_| format!("Value {value} exceeds eight bits."))
}

fn operand(vars: &Variables, flag: u8, arg: u32, right: &str) -> Result<Op, String> {
    match flag {
        1 => Ok(Op::Load(literal(arg)?)),
        0 => Ok(Op::Read(variable(vars, right)?)),
        _ => Err(format!("Unsupported operand selector {flag}.")),
    }
}

fn compile(p: &mut Program, b: &Block, exits: &Exits, vars: &Variables) -> Result<(), String> {
    let target = |branch| exits[&(b.id, branch)];
    match &b.operation {
        Operation::Start { .. } => {}
        Operation::Stop { .. } => {
            p.goto(b.id);
            return Ok(());
        }
        Operation::Interrupt { .. } => return Err("Interrupts are unsupported.".into()),
        Operation::Code { lines } => inline(p, lines)?,
        Operation::Delay { duration, unit } => {
            let scale = match unit {
                TimeUnit::Microseconds => 1,
                TimeUnit::Milliseconds => 1000,
                TimeUnit::Unknown => return Err("Unknown delay unit.".into()),
            };
            p.delay(u64::from(*duration) * scale)?;
        }
        Operation::Port {
            output,
            left,
            right,
            argument,
            mode,
            mask,
        } => {
            let mask = literal(*mask)?;
            if *output {
                let value = operand(vars, *mode, *argument, right)?;
                write_port(p, left, mask, value)?;
            } else {
                if *mode != 0 {
                    return Err(format!("Unsupported input mode {mode}."));
                }
                let (reg, _, valid) = port(p.target, right, mask)?;
                p.push(Op::Load(valid));
                banked(p, Op::OrFile(reg));
                p.push(Op::Read(reg));
                p.push(Op::And(valid));
                p.push(Op::Store(variable(vars, left)?));
            }
        }
        Operation::Expression {
            kind,
            left,
            right,
            flag,
            mode,
            modifier,
            argument,
            bit_option,
        } => {
            let reg = variable(vars, left)?;
            match (kind, *mode, *modifier) {
                (Expression::Assign, 0, Some(1)) => {
                    p.push(operand(vars, *flag, *argument, right)?);
                    p.push(Op::Store(reg));
                }
                (Expression::Arithmetic, m, Some(1)) => {
                    let value = if matches!(m, 0..=3) {
                        Some(operand(vars, *flag, *argument, right)?)
                    } else {
                        None
                    };
                    arithmetic(p, reg, m, value)?;
                }
                (Expression::TestBit, 0, None) if *argument < 8 => {
                    let bit = literal(*argument)?;
                    p.push(match bit_option {
                        None | Some(0) => Op::SkipClear(reg, bit),
                        Some(1) => Op::SkipSet(reg, bit),
                        _ => return Err("Unsupported bit polarity.".into()),
                    });
                }
                (Expression::Compare, m, None) => {
                    p.push(operand(vars, *flag, *argument, right)?);
                    p.push(Op::Compare(reg));
                    match m {
                        0 => p.push(Op::SkipClear(STATUS, 2)),
                        5 => p.push(Op::SkipSet(STATUS, 2)),
                        1 => {
                            p.push(Op::SkipClear(STATUS, 2));
                            p.goto(target(1));
                            p.push(Op::SkipClear(STATUS, 0));
                        }
                        _ => return Err(format!("Unsupported comparison {m}.")),
                    }
                }
                _ => return Err(format!("Unsupported {kind:?} mode, modifier or operand.")),
            }
        }
    }
    p.goto(target(0));
    if branches(&b.operation) == 2 {
        p.goto(target(1));
    }
    Ok(())
}

fn arithmetic(p: &mut Program, reg: u8, mode: u8, value: Option<Op>) -> Result<(), String> {
    match (mode, value) {
        (0 | 1, Some(op)) => {
            p.push(op);
            p.push(if mode == 0 {
                Op::Add(reg)
            } else {
                Op::Sub(reg)
            });
        }
        (4, _) => p.push(Op::Swap(reg)),
        (2 | 3, Some(Op::Load(2))) | (12 | 13, _) => {
            p.push(Op::Reset(STATUS, 0));
            p.push(if matches!(mode, 3 | 12) {
                Op::Left(reg)
            } else {
                Op::Right(reg)
            });
        }
        _ => return Err(format!("Unsupported arithmetic mode {mode} or operand.")),
    }
    Ok(())
}

fn port(target: Target, name: &str, mask: u8) -> Result<(u8, u8, u8), String> {
    let base = target.shadows().start;
    let (reg, shadow, bits) = match name.to_ascii_uppercase().as_str() {
        "PORTA" => (
            PORT_A,
            base,
            if target == Target::Pic16F73 {
                0x3f
            } else {
                0x1f
            },
        ),
        "PORTB" => (PORT_B, base + 1, 0xff),
        "PORTC" if target == Target::Pic16F73 => (PORT_C, base + 2, 0xff),
        _ => return Err(format!("PIC{} has no port {name:?}.", target.name())),
    };
    if mask == 0 || (mask != 0xff && mask & !bits != 0) {
        return Err(format!("Invalid {name} mask 0x{mask:02X}."));
    }
    Ok((reg, shadow, mask & bits))
}

fn banked(p: &mut Program, op: Op) {
    p.push(Op::Set(STATUS, 5));
    p.push(op);
    p.push(Op::Reset(STATUS, 5));
}

// Use a software latch rather than reading the pin voltage back for a
// masked update. Configure direction after loading the desired output.
fn write_port(p: &mut Program, name: &str, mask: u8, value: Op) -> Result<(), String> {
    let (reg, shadow, bits) = port(p.target, name, mask)?;
    p.push(Op::Load(!bits));
    p.push(Op::AndFile(shadow));
    p.push(value);
    p.push(Op::And(bits));
    p.push(Op::OrFile(shadow));
    p.push(Op::Read(shadow));
    p.push(Op::Store(reg));
    p.push(Op::Load(!bits));
    banked(p, Op::AndFile(reg));
    Ok(())
}

fn inline(p: &mut Program, lines: &[String]) -> Result<(), String> {
    for (index, line) in lines.iter().enumerate() {
        let text = line
            .split(';')
            .next()
            .unwrap_or_default()
            .trim()
            .to_ascii_uppercase();
        if text.is_empty() {
            continue;
        }
        let error = || format!("Unsupported inline PIC instruction on line {}.", index + 1);
        let mut tokens = text.split_whitespace();
        match (tokens.next(), tokens.next(), tokens.next()) {
            (Some("NOP"), None, None) => p.push(Op::Nop),
            (Some("MOVLW"), Some(arg), None) => {
                let value = arg.strip_prefix('.').map_or_else(
                    || {
                        u8::from_str_radix(
                            arg.strip_prefix("0X")
                                .or_else(|| arg.strip_suffix('H'))
                                .unwrap_or(arg),
                            16,
                        )
                    },
                    str::parse::<u8>,
                );
                p.push(Op::Load(value.map_err(|_| error())?));
            }
            (Some("MOVWF"), Some(port_name), None) => {
                let (reg, shadow, _) = port(p.target, port_name, 0xff)?;
                p.push(Op::Store(reg));
                p.push(Op::Store(shadow));
            }
            _ => return Err(error()),
        }
        if p.full() {
            return Err("Inline code exceeds available program memory.".into());
        }
    }
    Ok(())
}
