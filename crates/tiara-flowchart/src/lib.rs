//! MCU flowcharts. IDs belong to one document. Branch order matters, but
//! cycles, multiple entry points and shared destination ports are legal.
#![forbid(unsafe_code)]

mod generate;
pub use generate::{Generated, Target, generate, generate_at, generate_for};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Graph {
    pub blocks: Vec<Block>,
    pub connections: Vec<Connection>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Connection {
    /// Direct pin pairs have no drawn connector record.
    pub id: Option<u32>,
    pub source: u32,
    pub branch: u32,
    pub destination: u32,
    pub input: u32,
    pub drawing: Drawing,
}

/// Absolute polylines in diagram coordinates, including pins and arrowheads.
/// Captions are in drawing order (main text followed by branch labels).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drawing {
    pub paths: Vec<Vec<[i32; 2]>>,
    pub captions: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub id: u32,
    pub label: String,
    pub user_label: String,
    pub operation: Operation,
    pub drawing: Drawing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expression {
    TestBit,
    Compare,
    Assign,
    Arithmetic,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimeUnit {
    Milliseconds,
    Microseconds,
    Unknown,
}

/// Retain operand modes separately. A numeric operand can coexist with
/// inactive text from an earlier edit. The painted caption isn't the program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Operation {
    Code {
        lines: Vec<String>,
    },
    Expression {
        kind: Expression,
        left: String,
        right: String,
        argument: u32,
        mode: u8,
        modifier: Option<u8>,
        bit_option: Option<u8>,
        flag: u8,
    },
    Port {
        output: bool,
        left: String,
        right: String,
        argument: u32,
        mode: u8,
        mask: u32,
    },
    Delay {
        duration: u32,
        unit: TimeUnit,
    },
    Start {
        mode: u8,
        name: String,
    },
    Stop {
        mode: u8,
        name: String,
    },
    Interrupt {
        name: String,
        parameter: u32,
    },
}

impl Block {
    /// Update the value and the visible caption together. Preserve custom
    /// and localized captions by refusing edits we cannot render faithfully.
    ///
    /// # Errors
    /// The block must be a delay with a known unit and standard caption.
    pub fn set_delay(&mut self, value: u32) -> Result<(), &'static str> {
        let Operation::Delay { duration, unit } = &mut self.operation else {
            return Err("Select a delay block.");
        };
        let suffix = match unit {
            TimeUnit::Milliseconds => "ms",
            TimeUnit::Microseconds => "us",
            TimeUnit::Unknown => return Err("Unknown delay unit."),
        };
        let Some(caption) = self.drawing.captions.first_mut() else {
            return Err("Missing delay caption.");
        };
        if *caption != format!("Delay {duration} {suffix}") {
            return Err("Cannot rewrite a custom delay caption.");
        }
        *caption = format!("Delay {value} {suffix}");
        *duration = value;
        Ok(())
    }
}
