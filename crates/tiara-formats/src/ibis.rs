//! The recovered IBIS model library: its data model and its file reader.
//!
//! IBIS files describe the electrical behaviour of a chip's I/O buffers as
//! measured tables rather than as a circuit, which is what lets a simulator
//! use a vendor's real buffer without being told how it is built. A file is a
//! flat sequence of bracketed keywords, each opening a section whose
//! continuation lines belong to it until the next keyword.
//!
//! Nearly every electrical quantity in the format comes as three numbers
//! rather than one — typical, minimum and maximum — so that a single file
//! describes a part across its whole process and temperature range. That
//! triple is [`TypMinMax`], and it runs through the entire model.

use std::fmt;

mod adapter;
mod receiver;
mod selection;
pub use adapter::{Ibis, IbisExport};
pub use receiver::{DeviceLibrary, Driver, Receiver, Sample, Terminator};
pub use selection::{Corner, Parasitics, SelectedPin};

/// A quantity measured at the three process corners.
///
/// The reader always takes all three, in this order, with no spelling for a
/// missing corner.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TypMinMax {
    /// The typical corner.
    pub typical: f64,
    /// The slow/minimum corner.
    pub minimum: f64,
    /// The fast/maximum corner.
    pub maximum: f64,
}

impl TypMinMax {
    /// Builds a triple from the three corners in the order the reader takes
    /// them.
    #[must_use]
    pub const fn new(typical: f64, minimum: f64, maximum: f64) -> Self {
        Self {
            typical,
            minimum,
            maximum,
        }
    }
}

/// One of the four current-voltage tables a buffer model carries.
///
/// The two clamps describe the protection diodes to each supply rail and the
/// two drivers the transistors that pull the pin, which together are what let
/// a simulator reproduce the buffer without a transistor model of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IvTable {
    /// The clamp diode to the supply rail.
    PowerClamp,
    /// The clamp diode to ground.
    GroundClamp,
    /// The pull-up driver.
    Pullup,
    /// The pull-down driver.
    Pulldown,
}

impl IvTable {
    /// The index the recovered code stores each table under.
    ///
    /// Part of Ghidra function `FUN_01bbdba0` at `0x01BBDBA0`.
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::PowerClamp => 0,
            Self::GroundClamp => 1,
            Self::Pullup => 2,
            Self::Pulldown => 3,
        }
    }

    /// Recovers a table from its index.
    #[must_use]
    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::PowerClamp),
            1 => Some(Self::GroundClamp),
            2 => Some(Self::Pullup),
            3 => Some(Self::Pulldown),
            _ => None,
        }
    }

    /// Every table, in the recovered index order.
    pub const ALL: [Self; 4] = [
        Self::PowerClamp,
        Self::GroundClamp,
        Self::Pullup,
        Self::Pulldown,
    ];
}

/// Implements Ghidra function `FUN_01bbaaa0` at `0x01BBAAA0`.
///
/// Reports whether a keyword is the two-word keyword built from these words.
///
/// The format lets a two-word keyword be written with either separator
/// between the words, so `MODEL SELECTOR` and `MODEL_SELECTOR` are the same
/// keyword. The recovered helper builds both spellings and compares against
/// each, which is why every two-word keyword in the reader goes through here
/// rather than being compared directly.
///
/// The two separator characters are read from data rather than compiled in,
/// so they are the caller's to supply; the recovered call sites always pass
/// the same pair.
#[must_use]
pub fn keyword_matches_pair(
    keyword: &str,
    first: &str,
    second: &str,
    separators: [char; 2],
) -> bool {
    separators
        .iter()
        .any(|separator| matches_with_separator(keyword, first, second, *separator))
}

fn matches_with_separator(keyword: &str, first: &str, second: &str, separator: char) -> bool {
    let Some(rest) = keyword.strip_prefix(first) else {
        return false;
    };
    let Some(rest) = rest.strip_prefix(separator) else {
        return false;
    };
    rest == second
}

/// The separator pair the recovered reader passes for every two-word keyword.
///
/// The characters themselves are data references rather than literals, so
/// these are the conventional spellings rather than recovered values; the
/// recovered fact is that there are exactly two and that either is accepted.
pub const KEYWORD_SEPARATORS: [char; 2] = [' ', '_'];

/// Implements Ghidra function `FUN_01bbdba0` at `0x01BBDBA0`.
///
/// Recognises the keyword that opens one of the four current-voltage tables.
///
/// The keyword is upper-cased before matching, so the file's own casing does
/// not matter. The two clamp keywords are two-word ones and so accept either
/// separator; the two driver keywords are single words.
///
/// Returns `None` for anything else, which is how the reader tells a table
/// keyword from every other keyword it might be looking at.
#[must_use]
pub fn iv_table_for_keyword(keyword: &str) -> Option<IvTable> {
    let upper = keyword.to_uppercase();

    if keyword_matches_pair(&upper, "POWER", "CLAMP", KEYWORD_SEPARATORS) {
        return Some(IvTable::PowerClamp);
    }
    if keyword_matches_pair(&upper, "GND", "CLAMP", KEYWORD_SEPARATORS) {
        return Some(IvTable::GroundClamp);
    }
    match upper.as_str() {
        "PULLUP" => Some(IvTable::Pullup),
        "PULLDOWN" => Some(IvTable::Pulldown),
        _ => None,
    }
}

/// A point of one current-voltage table.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct IvPoint {
    /// The voltage the currents were measured at.
    pub voltage: f64,
    /// The current at each corner.
    pub current: TypMinMax,
}

/// A point of a rising or falling ramp.
///
/// A ramp is given as a voltage change over a time, both at three corners,
/// rather than as a slew rate, so the reader keeps the two separately.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RampPoint {
    /// The voltage change at each corner.
    pub voltage: TypMinMax,
    /// The time it takes at each corner.
    pub time: TypMinMax,
}

/// Which edge a ramp describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RampEdge {
    /// The rising edge, `dV/dt_r`.
    Rising,
    /// The falling edge, `dV/dt_f`.
    Falling,
}

impl RampEdge {
    /// Recognises the sub-keyword that opens a ramp.
    ///
    /// Part of Ghidra function `FUN_01bbc650` at `0x01BBC650`.
    #[must_use]
    pub fn from_keyword(keyword: &str) -> Option<Self> {
        match keyword {
            "dV/dt_r" => Some(Self::Rising),
            "dV/dt_f" => Some(Self::Falling),
            _ => None,
        }
    }
}

/// One buffer model.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Model {
    /// The name the file gives it.
    pub name: String,
    /// What kind of buffer it is — `Model_type`.
    pub model_type: String,
    /// Whether it inverts — `Polarity`.
    pub polarity: String,
    /// The input low threshold, kept as the text the file gave.
    pub input_low: String,
    /// The input high threshold, kept as the text the file gave.
    pub input_high: String,
    /// The die capacitance, `C_comp`.
    pub die_capacitance: Option<TypMinMax>,
    /// The supply range the model was measured over.
    pub voltage_range: Option<TypMinMax>,
    /// Explicit clamp references and corner-dependent input thresholds.
    pub receiver: ReceiverParameters,
    /// The four current-voltage tables, indexed by [`IvTable::index`].
    pub iv_tables: [Vec<IvPoint>; 4],
    /// The rising ramp.
    pub rising_ramp: Vec<RampPoint>,
    /// The falling ramp.
    pub falling_ramp: Vec<RampPoint>,
}

impl Model {
    /// Starts a model with a name and nothing else.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    /// The points of one table.
    #[must_use]
    pub fn table(&self, table: IvTable) -> &[IvPoint] {
        &self.iv_tables[table.index()]
    }

    /// Adds a point to one table.
    pub fn push_point(&mut self, table: IvTable, point: IvPoint) {
        self.iv_tables[table.index()].push(point);
    }

    /// Adds a point to one ramp.
    pub fn push_ramp(&mut self, edge: RampEdge, point: RampPoint) {
        match edge {
            RampEdge::Rising => self.rising_ramp.push(point),
            RampEdge::Falling => self.falling_ramp.push(point),
        }
    }
}

/// A named choice between models, used where one pin can be driven by any of
/// several buffers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModelSelector {
    /// The name the file gives it.
    pub name: String,
    /// Each choice: the model's name and the text describing it.
    pub choices: Vec<(String, String)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ReceiverParameters {
    pub ground_reference: Option<CornerValues>,
    pub power_reference: Option<CornerValues>,
    pub input_low: Option<CornerValues>,
    pub input_high: Option<CornerValues>,
}

/// A measured quantity with a required typical value. Missing bounds remain
/// explicit so editing the library never invents measured values.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CornerValues {
    pub typical: f64,
    pub minimum: Option<f64>,
    pub maximum: Option<f64>,
}

/// Package defaults use the same three columns as receiver parameters.
pub type PackageValues = CornerValues;

/// Each missing pin value independently inherits the package default.
/// The three columns are quantities in ohms, henries and farads.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PinParasitics {
    pub resistance: Option<f64>,
    pub inductance: Option<f64>,
    pub capacitance: Option<f64>,
}

/// One package parasitic, named and measured at three corners.
#[derive(Debug, Clone, PartialEq)]
pub struct PackageParasitic {
    /// Which parasitic it is, as the file names it.
    pub name: String,
    /// Its value at each corner.
    pub value: PackageValues,
}

/// The parasitics of a component's package.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Package {
    /// The name the file gives it.
    pub name: String,
    /// Each named parasitic.
    pub parasitics: Vec<PackageParasitic>,
}

/// One pin of a component.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Pin {
    /// The pin's designator.
    pub name: String,
    /// The signal it carries.
    pub signal: String,
    /// The model that drives it.
    pub model: String,
    /// Its own parasitics, when the file gives the longer form.
    pub parasitics: PinParasitics,
}

/// One component of a library.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Component {
    /// The name the file gives it.
    pub name: String,
    /// Its package, if the file declared one.
    pub package: Option<Package>,
    /// Its pins, in file order.
    pub pins: Vec<Pin>,
}

/// Everything one IBIS file describes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Library {
    /// The components, in file order.
    pub components: Vec<Component>,
    /// The models, in file order.
    pub models: Vec<Model>,
    /// The model selectors, in file order.
    pub selectors: Vec<ModelSelector>,
}

impl Library {
    /// Implements Ghidra function `FUN_01bbbe00` at `0x01BBBE00`.
    ///
    /// Adds a named component and hands back the index of it.
    ///
    /// The recovered helper appends unconditionally, so a file that names the
    /// same component twice ends up with two of them rather than one being
    /// merged into the other or replacing it.
    pub fn add_component(&mut self, name: impl Into<String>) -> usize {
        self.components.push(Component {
            name: name.into(),
            ..Component::default()
        });
        self.components.len() - 1
    }

    /// Implements Ghidra function `FUN_01bbbe90` at `0x01BBBE90`.
    ///
    /// Finds a component by name.
    ///
    /// The comparison is exact rather than case-folded, unlike the keyword
    /// matching above — a component named in one case cannot be found in
    /// another.
    ///
    /// Because [`Self::add_component`] keeps duplicates, this returns the
    /// first of them.
    #[must_use]
    pub fn find_component(&self, name: &str) -> Option<&Component> {
        self.components
            .iter()
            .find(|component| component.name == name)
    }

    /// Adds a named model and hands back the index of it.
    pub fn add_model(&mut self, name: impl Into<String>) -> usize {
        self.models.push(Model::new(name));
        self.models.len() - 1
    }

    /// Adds a named model selector and hands back the index of it.
    pub fn add_selector(&mut self, name: impl Into<String>) -> usize {
        self.selectors.push(ModelSelector {
            name: name.into(),
            choices: Vec::new(),
        });
        self.selectors.len() - 1
    }
}

/// Why a file could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IbisError {
    /// The file named does not exist. The recovered reader reports the path
    /// with it.
    FileNotFound(String),
    /// A section that describes a component was reached before any component
    /// had been declared.
    MissingComponent,
    /// A table keyword was expected and something else was found.
    UnknownTable,
    /// The component has no pin carrying the named signal.
    PinNotFound(String),
    /// Neither candidate model is in the library.
    ModelNotFound(String),
}

impl fmt::Display for IbisError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FileNotFound(path) => write!(formatter, "File not found: {path}"),
            Self::MissingComponent => formatter.write_str("Missing component"),
            Self::UnknownTable => formatter.write_str("GetClamp"),
            Self::PinNotFound(signal) => write!(formatter, "{signal}: pin not found"),
            Self::ModelNotFound(model) => write!(formatter, "{model}: model not found"),
        }
    }
}

impl std::error::Error for IbisError {}

/// Implements Ghidra function `FUN_01bbc400` at `0x01BBC400`.
///
/// Turns a reader failure into the error the recovered code raises.
///
/// The recovered helper raises rather than collecting, so the first bad line
/// abandons the whole file — a partially built library is never handed back.
/// It also takes the reader as its first argument and never looks at it,
/// which is why this takes only the failure.
#[must_use]
pub const fn parse_error(error: IbisError) -> IbisError {
    error
}

/// The keyword that opens a section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keyword {
    /// `[Comment Char]` — changes the character that starts a comment.
    CommentChar,
    /// `[Component]` — starts a component.
    Component,
    /// `[Manufacturer]`.
    Manufacturer,
    /// `[Package]` — the package parasitics of the current component.
    Package,
    /// `[Pin]` — the pin list of the current component.
    Pin,
    /// `[Model]` — starts a buffer model.
    Model,
    /// `[Model Selector]` — starts a choice between models.
    ModelSelector,
    /// `[Voltage Range]` — the supply range of the current model.
    VoltageRange,
    /// `[Ramp]` — the edge rates of the current model.
    Ramp,
    /// One of the four current-voltage tables.
    Table(IvTable),
}

impl Keyword {
    /// Recognises a keyword, which the reader has already upper-cased.
    ///
    /// Part of Ghidra function `FUN_01bbc650` at `0x01BBC650`.
    ///
    /// The recovered reader tests these in order and does not stop at the
    /// first match — each test is a separate `if` — so a keyword is compared
    /// against every spelling even once it has been recognised. Ordering them
    /// here changes nothing, because no two of the spellings overlap.
    #[must_use]
    pub fn classify(keyword: &str) -> Option<Self> {
        if keyword_matches_pair(keyword, "COMMENT", "CHAR", KEYWORD_SEPARATORS) {
            return Some(Self::CommentChar);
        }
        if keyword_matches_pair(keyword, "MODEL", "SELECTOR", KEYWORD_SEPARATORS) {
            return Some(Self::ModelSelector);
        }
        if keyword_matches_pair(keyword, "VOLTAGE", "RANGE", KEYWORD_SEPARATORS) {
            return Some(Self::VoltageRange);
        }
        if let Some(table) = iv_table_for_keyword(keyword) {
            return Some(Self::Table(table));
        }
        match keyword {
            "COMPONENT" => Some(Self::Component),
            "MANUFACTURER" => Some(Self::Manufacturer),
            "PACKAGE" => Some(Self::Package),
            "PIN" => Some(Self::Pin),
            "MODEL" => Some(Self::Model),
            "RAMP" => Some(Self::Ramp),
            _ => None,
        }
    }

    /// Reports whether this keyword's section describes the current
    /// component, so reaching it without one is the failure the recovered
    /// reader raises.
    ///
    /// Part of Ghidra function `FUN_01bbc650` at `0x01BBC650`.
    ///
    /// `[Component]` itself is not one of these, because it is what declares
    /// the component the others need. `[Comment Char]` is not either — it
    /// changes how the file is read rather than describing anything in it.
    #[must_use]
    pub const fn needs_component(&self) -> bool {
        matches!(
            self,
            Self::Manufacturer
                | Self::Package
                | Self::Pin
                | Self::Model
                | Self::ModelSelector
                | Self::VoltageRange
        )
    }
}

/// Implements part of Ghidra function `FUN_01bbc650` at `0x01BBC650`.
///
/// Reads the comment character out of a `[Comment Char]` argument.
///
/// The format spells the argument as the new character followed by a fixed
/// suffix, so the reader cuts the argument at that suffix and takes the first
/// character of what is left. An argument with no suffix, or an empty one,
/// leaves the comment character alone.
///
/// The suffix itself is a data reference rather than a literal, so the caller
/// supplies it; the recovered call site always passes the same one.
#[must_use]
pub fn comment_char(argument: &str, suffix: &str) -> Option<char> {
    argument
        .find(suffix)
        .map_or(argument, |end| &argument[..end])
        .chars()
        .next()
}

/// The suffix the format writes after the comment character.
pub const COMMENT_CHAR_SUFFIX: &str = "_char";

/// The character a file starts with to open a keyword.
pub const KEYWORD_OPEN: char = '[';

/// The comment character a file uses until `[Comment Char]` changes it.
pub const DEFAULT_COMMENT_CHAR: char = '|';

/// How many parasitics a `[Package]` line carries, and how many corners each
/// of the reader's triples takes.
pub const CORNERS: usize = 3;

/// The tokenizer the reader drives.
///
/// The recovered reader does not tokenize the file itself — it borrows the
/// application's shared text parser and calls into it line by line, which is
/// why this is an adapter rather than a parser of its own. Each method stands
/// for one of the recovered parser's entry points.
pub trait IbisSource {
    /// Whether the file exists. The recovered reader asks before opening and
    /// reports the path when it does not.
    fn exists(&mut self, path: &str) -> bool;

    /// Loads the file and reports how many lines it holds.
    fn open(&mut self, path: &str) -> usize;

    /// Positions the tokenizer at the start of one line.
    fn begin_line(&mut self, index: usize);

    /// The first character of the current line, or `None` when it is empty.
    fn first_char(&mut self) -> Option<char>;

    /// Reads the keyword out of a line that opens one, without its brackets.
    fn read_keyword(&mut self) -> String;

    /// Reads one identifier.
    fn read_word(&mut self) -> String;

    /// Reads one quoted or bare string.
    fn read_text(&mut self) -> String;

    /// Reads one number.
    fn read_number(&mut self) -> f64;

    /// Reads a number at each of the three corners.
    fn read_triple(&mut self) -> TypMinMax;

    /// Reads a voltage and a time at each of the three corners.
    fn read_ramp_point(&mut self) -> RampPoint;

    /// Whether the current line has been consumed.
    fn at_end_of_line(&mut self) -> bool;

    /// Whether this keyword is one the reader passes over.
    ///
    /// The recovered predicate is a function of its own and is not part of
    /// this port; the reader calls it before looking at any keyword and skips
    /// the whole section when it answers yes.
    fn ignores_keyword(&mut self, keyword: &str) -> bool;
}

/// Implements Ghidra function `FUN_01bbc650` at `0x01BBC650`.
///
/// Reads an IBIS file into a library.
///
/// The file is a flat list of lines and the reader keeps no stack: a line
/// that opens a keyword replaces whatever section was current, and every
/// other line belongs to that section. What a continuation line means
/// therefore depends entirely on which keyword last appeared, which is why
/// the same three numbers are a package parasitic under one keyword and a
/// die capacitance under another.
///
/// Sections that describe a component require one to have been declared, and
/// reaching them without one abandons the file rather than skipping the
/// section — the recovered reader raises, so a half-built library is never
/// handed back. The same is true of a file that is not there.
///
/// The comment character is itself settable from inside the file, so the
/// reader cannot decide what is a comment until it has read the line that
/// says so.
///
/// # Errors
///
/// Returns [`IbisError::FileNotFound`] when the path does not exist and
/// [`IbisError::MissingComponent`] when a section that describes a component
/// is reached before one has been declared.
pub fn read_library(source: &mut impl IbisSource, path: &str) -> Result<Library, IbisError> {
    if !source.exists(path) {
        return Err(parse_error(IbisError::FileNotFound(path.to_owned())));
    }

    let mut library = Library::default();
    let mut state = ReaderState::default();
    let line_count = source.open(path);

    for index in 0..line_count {
        source.begin_line(index);

        let Some(first) = source.first_char() else {
            continue;
        };
        if first == state.comment_char {
            continue;
        }

        if first == KEYWORD_OPEN {
            read_keyword_line(source, &mut library, &mut state)?;
        } else {
            read_continuation_line(source, &mut library, &state);
        }
    }

    Ok(library)
}

/// What the reader carries from one line to the next.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ReaderState {
    comment_char: char,
    section: Option<Keyword>,
    component: Option<usize>,
    model: Option<usize>,
    selector: Option<usize>,
}

impl Default for ReaderState {
    fn default() -> Self {
        Self {
            comment_char: DEFAULT_COMMENT_CHAR,
            section: None,
            component: None,
            model: None,
            selector: None,
        }
    }
}

fn read_keyword_line(
    source: &mut impl IbisSource,
    library: &mut Library,
    state: &mut ReaderState,
) -> Result<(), IbisError> {
    let keyword = source.read_keyword().to_uppercase();

    if source.ignores_keyword(&keyword) {
        state.section = None;
        return Ok(());
    }

    let Some(section) = Keyword::classify(&keyword) else {
        state.section = None;
        return Ok(());
    };

    if section.needs_component() && state.component.is_none() {
        return Err(parse_error(IbisError::MissingComponent));
    }

    match &section {
        Keyword::CommentChar => {
            let argument = source.read_word();
            if let Some(character) = comment_char(&argument, COMMENT_CHAR_SUFFIX) {
                state.comment_char = character;
            }
        }
        Keyword::Component => {
            let name = source.read_word();
            state.component = Some(library.add_component(name));
        }
        Keyword::Package => {
            if let Some(component) = state
                .component
                .and_then(|index| library.components.get_mut(index))
            {
                component.package = Some(Package::default());
            }
        }
        Keyword::Model => {
            let name = source.read_word();
            state.model = Some(library.add_model(name));
        }
        Keyword::ModelSelector => {
            let name = source.read_word();
            state.selector = Some(library.add_selector(name));
        }
        Keyword::VoltageRange => {
            let range = source.read_triple();
            if let Some(model) = state.model.and_then(|index| library.models.get_mut(index)) {
                model.voltage_range = Some(range);
            }
        }
        Keyword::Manufacturer | Keyword::Pin | Keyword::Ramp | Keyword::Table(_) => {}
    }

    state.section = Some(section);
    Ok(())
}

fn read_continuation_line(
    source: &mut impl IbisSource,
    library: &mut Library,
    state: &ReaderState,
) {
    let Some(section) = state.section else {
        return;
    };

    match section {
        Keyword::Package => read_package_continuation(source, library, state),
        Keyword::Pin => read_pin_continuation(source, library, state),
        Keyword::Model => read_model_property(source, library, state),
        Keyword::ModelSelector => read_selector_continuation(source, library, state),
        Keyword::Ramp => read_ramp_continuation(source, library, state),
        Keyword::Table(table) => read_table_continuation(source, library, state, table),
        Keyword::CommentChar
        | Keyword::Component
        | Keyword::Manufacturer
        | Keyword::VoltageRange => {}
    }
}

fn read_package_continuation(
    source: &mut impl IbisSource,
    library: &mut Library,
    state: &ReaderState,
) {
    let name = source.read_word();
    let triple = source.read_triple();
    let value = PackageValues {
        typical: triple.typical,
        minimum: Some(triple.minimum),
        maximum: Some(triple.maximum),
    };
    if let Some(package) = state
        .component
        .and_then(|index| library.components.get_mut(index))
        .and_then(|component| component.package.as_mut())
    {
        package.parasitics.push(PackageParasitic { name, value });
    }
}

fn read_pin_continuation(source: &mut impl IbisSource, library: &mut Library, state: &ReaderState) {
    let pin = Pin {
        name: source.read_word(),
        signal: source.read_word(),
        model: source.read_word(),
        parasitics: if source.at_end_of_line() {
            PinParasitics::default()
        } else {
            // The recovered reader returns three consecutive columns.
            let triple = source.read_triple();
            PinParasitics {
                resistance: Some(triple.typical),
                inductance: Some(triple.minimum),
                capacitance: Some(triple.maximum),
            }
        },
    };
    if let Some(component) = state
        .component
        .and_then(|index| library.components.get_mut(index))
    {
        component.pins.push(pin);
    }
}

fn read_selector_continuation(
    source: &mut impl IbisSource,
    library: &mut Library,
    state: &ReaderState,
) {
    let name = source.read_word();
    let description = source.read_text();
    if let Some(selector) = state
        .selector
        .and_then(|index| library.selectors.get_mut(index))
    {
        selector.choices.push((name, description));
    }
}

fn read_ramp_continuation(
    source: &mut impl IbisSource,
    library: &mut Library,
    state: &ReaderState,
) {
    let edge_keyword = source.read_word();
    if let Some(edge) = RampEdge::from_keyword(&edge_keyword) {
        let point = source.read_ramp_point();
        if let Some(model) = state.model.and_then(|index| library.models.get_mut(index)) {
            model.push_ramp(edge, point);
        }
    }
}

fn read_table_continuation(
    source: &mut impl IbisSource,
    library: &mut Library,
    state: &ReaderState,
    table: IvTable,
) {
    let point = IvPoint {
        voltage: source.read_number(),
        current: source.read_triple(),
    };
    if let Some(model) = state.model.and_then(|index| library.models.get_mut(index)) {
        model.push_point(table, point);
    }
}

/// Reads one `keyword = value` line inside a `[Model]` section.
///
/// Part of Ghidra function `FUN_01bbc650` at `0x01BBC650`.
///
/// The two threshold properties are kept as the text the file gave rather
/// than as numbers, because the recovered reader formats the parsed value
/// back into a string through the application's number format before storing
/// it — so what the model carries is a rendering of the value, not the value.
fn read_model_property(source: &mut impl IbisSource, library: &mut Library, state: &ReaderState) {
    let property = source.read_word();
    let Some(model) = state.model.and_then(|index| library.models.get_mut(index)) else {
        return;
    };

    match property.as_str() {
        "Model_type" => model.model_type = source.read_word(),
        "Polarity" => model.polarity = source.read_word(),
        "C_comp" => model.die_capacitance = Some(source.read_triple()),
        "Vinl" => model.input_low = source.read_text(),
        "Vinh" => model.input_high = source.read_text(),
        _ => {}
    }
}

#[cfg(test)]
#[path = "ibis_tests.rs"]
mod ibis_tests;
