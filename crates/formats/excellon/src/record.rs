// SPDX-License-Identifier: MIT
//! External Excellon entities in source order. They keep numbers as written,
//! so no unit, digit format or zero mode has been applied yet.

/// Units named by `METRIC`, `INCH`, `M71` or `M72`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Unit {
    Millimetre,
    Inch,
}

impl Unit {
    /// Millimetres per source unit.
    #[must_use]
    pub const fn millimetres(self) -> f64 {
        match self {
            Self::Millimetre => 1.0,
            Self::Inch => 25.4,
        }
    }
}

/// Zeros kept by coordinates written without a decimal point.
/// `LZ` keeps leading zeros and `TZ` keeps trailing zeros.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ZeroMode {
    Leading,
    Trailing,
}

/// Digits before and after the implied decimal point of a fixed coordinate.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FixedFormat {
    pub integer: u8,
    pub decimal: u8,
}

/// A number as written. `fraction` is `None` when no decimal point was written;
/// `integer` then holds every digit.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Number {
    pub negative: bool,
    pub integer: String,
    pub fraction: Option<String>,
}

/// Axes written on one line. A missing axis keeps its previous value.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Position {
    pub x: Option<Number>,
    pub y: Option<Number>,
}

/// A tool parameter other than the diameter, such as feed `F` or speed `S`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ToolParameter {
    pub letter: char,
    pub value: Number,
}

/// `T<number>C<diameter>` with its other parameters in source order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ToolDefinition {
    pub number: u32,
    pub diameter: Number,
    pub parameters: Vec<ToolParameter>,
}

/// One recognised statement, or the unknown text the mapper must refuse.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Statement {
    /// Text after `;` on a line without a statement.
    Comment(String),
    /// `;FILE_FORMAT=I:D`, or the `FORMAT={I:D/ ...}` comment that `KiCad` writes.
    FileFormat {
        format: FixedFormat,
        text: String,
    },
    /// `METRIC` or `INCH` with optional `LZ`, `TZ` and `000.000` options.
    Units {
        unit: Unit,
        zeros: Option<ZeroMode>,
        format: Option<FixedFormat>,
    },
    /// `M71` or `M72`.
    UnitCode(Unit),
    /// `FMAT,n`.
    FormatVersion(u8),
    /// `ICI,ON` or `ICI,OFF`.
    IncrementalInput(bool),
    /// Machine set-up without geometry, such as `VER,1` or `ATC,ON`.
    Directive(String),
    /// `M47,` operator message.
    Message(String),
    /// `G90`.
    Absolute,
    /// `G91`.
    Incremental,
    /// `G05`.
    DrillMode,
    ToolDefinition(ToolDefinition),
    /// `T<number>`. `T0` unloads the tool.
    ToolSelect(u32),
    /// A drill hit at a position.
    Hit(Position),
    /// `<start>G85<end>`, a slot cut along a line with the current tool.
    Slot {
        start: Position,
        end: Position,
    },
    /// Any other command, kept verbatim.
    Unknown(String),
}

/// One non-blank source line. `comment` is text after `;` behind a statement.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Line {
    pub number: usize,
    pub statement: Statement,
    pub comment: Option<String>,
}

/// How the header ended.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeaderEnd {
    /// `%`
    Percent,
    /// `M95`
    EndOfHeader,
}

/// The program end code.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EndCode {
    /// `M30`
    Rewind,
    /// `M00`
    Stop,
}

/// Where the program ended.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProgramEnd {
    pub line: usize,
    pub code: EndCode,
}

/// A drill file split at `M48`, the header end and the program end.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DrillFile {
    /// Comment lines before `M48`.
    pub preamble: Vec<Line>,
    pub header: Vec<Line>,
    pub header_end: HeaderEnd,
    pub body: Vec<Line>,
    /// `None` when the text stops without `M30` or `M00`.
    pub end: Option<ProgramEnd>,
    /// Lines after the program end.
    pub trailer: Vec<Line>,
}
