//! Shared SMPS converter catalogue filtering and example selection.
//! This owns data and file reads; each UI shell supplies its own controls.

use std::cmp::Ordering;
use std::fmt;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::numeric_format::{format_display_value, parse_engineering_number};
use serde::{Deserialize, Serialize};
use xmltree::{Element as XmlElement, XMLNode};

const STATUS: &str = "Converter selection";
const ALL_MANUFACTURERS: &str = "All Manufacturers";
const BASE_CATALOG_FILE: &str = "converters.xml";
const EXTENDED_CATALOG_FILE: &str = "converters.ext.xml";
const EXAMPLE_FILE_SEPARATOR: &str = "\r\n";
pub const CONVERTER_ADD_ON_URL: &str = "https://order.tina.com/download/Converters%20Add-on.exe";
const NUMERIC_FIELD_COUNT: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Topology {
    Buck,
    Boost,
    BuckBoost,
    Inverting,
}

impl Topology {
    pub const ALL: [Self; 4] = [Self::Buck, Self::Boost, Self::BuckBoost, Self::Inverting];

    const fn code(self) -> u32 {
        match self {
            Self::Buck => 1,
            Self::Boost => 2,
            Self::BuckBoost => 3,
            Self::Inverting => 4,
        }
    }

    fn from_code(code: u32) -> Result<Self, ConverterError> {
        Self::ALL
            .get(code.saturating_sub(1) as usize)
            .copied()
            .ok_or(ConverterError::InvalidTopology(code))
    }
}

impl fmt::Display for Topology {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Buck => "Buck",
            Self::Boost => "Boost",
            Self::BuckBoost => "Buck-Boost",
            Self::Inverting => "Inverting",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConverterRow {
    pub file_names: String,
    pub manufacturer: String,
    pub name: String,
    pub topology: Topology,
    pub input_voltage: String,
    pub output_voltage: String,
    pub output_current: String,
    pub frequency: String,
}

#[derive(Debug, Clone, PartialEq)]
struct ConverterEntry {
    file_names: String,
    manufacturer: String,
    name: String,
    topology_code: u32,
    automotive: bool,
    pmbus: bool,
    vinmin: f64,
    vinmax: f64,
    voutmin: f64,
    voutmax: f64,
    iout: f64,
    freqmin: f64,
    freqmax: f64,
}

impl ConverterEntry {
    fn from_xml(manufacturer: &XmlElement, converter: &XmlElement) -> Result<Self, ConverterError> {
        Ok(Self {
            file_names: converter
                .get_text()
                .map_or_else(String::new, |value| value.trim().to_owned()),
            manufacturer: attribute(manufacturer, "name").to_owned(),
            name: attribute(converter, "name").to_owned(),
            topology_code: integer_attribute(converter, "topology", 1),
            automotive: integer_attribute(converter, "auto", 0) == 1,
            pmbus: integer_attribute(converter, "pmbus", 0) == 1,
            vinmin: numeric_attribute(converter, "vinmin")?,
            vinmax: numeric_attribute(converter, "vinmax")?,
            voutmin: numeric_attribute(converter, "voutmin")?,
            voutmax: numeric_attribute(converter, "voutmax")?,
            iout: numeric_attribute(converter, "iout")?,
            freqmin: numeric_attribute(converter, "freqmin")?,
            freqmax: numeric_attribute(converter, "freqmax")?,
        })
    }

    fn into_row(self) -> Result<ConverterRow, ConverterError> {
        Ok(ConverterRow {
            file_names: self.file_names,
            manufacturer: self.manufacturer,
            name: self.name,
            topology: Topology::from_code(self.topology_code)?,
            input_voltage: format_range(self.vinmin, self.vinmax, "V"),
            output_voltage: format_range(self.voutmin, self.voutmax, "V"),
            output_current: format!("{}A", format_display_value(self.iout, 2)),
            frequency: format_range(self.freqmin, self.freqmax, "Hz"),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct NumericFilters {
    minimum_input: Option<f64>,
    maximum_input: Option<f64>,
    output: Option<f64>,
    current: Option<f64>,
    minimum_frequency: Option<f64>,
    maximum_frequency: Option<f64>,
}

impl NumericFilters {
    fn parse(values: &[String; NUMERIC_FIELD_COUNT]) -> Result<Self, ConverterError> {
        Ok(Self {
            minimum_input: optional_number(&values[0], "Min Input Voltage")?,
            maximum_input: optional_number(&values[1], "Max Input Voltage")?,
            output: optional_number(&values[2], "Output Voltage")?,
            current: optional_number(&values[3], "Max Output Current")?,
            minimum_frequency: optional_number(&values[4], "Min Frequency")?,
            maximum_frequency: optional_number(&values[5], "Max Frequency")?,
        })
    }

    fn matches(self, converter: &ConverterEntry) -> bool {
        self.minimum_input
            .is_none_or(|value| converter.vinmin <= value)
            && self
                .maximum_input
                .is_none_or(|value| value <= converter.vinmax)
            && self
                .output
                .is_none_or(|value| converter.voutmin <= value && value <= converter.voutmax)
            && self.current.is_none_or(|value| value <= converter.iout)
            && self
                .minimum_frequency
                .is_none_or(|value| converter.freqmin <= value)
            && self
                .maximum_frequency
                .is_none_or(|value| value <= converter.freqmax)
    }
}

#[derive(Debug)]
pub enum ConverterError {
    Io(std::io::Error),
    InvalidNumber { field: String, value: String },
    InvalidTopology(u32),
}

impl fmt::Display for ConverterError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => error.fmt(formatter),
            Self::InvalidNumber { field, value } => {
                write!(formatter, "The {field} value {value:?} is not valid.")
            }
            Self::InvalidTopology(code) => {
                write!(
                    formatter,
                    "Converter topology code {code} is not supported."
                )
            }
        }
    }
}

impl std::error::Error for ConverterError {}

impl From<std::io::Error> for ConverterError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RebuildState {
    Idle,
    Busy,
}

#[derive(Debug, Clone)]
pub struct Selection {
    values: [String; NUMERIC_FIELD_COUNT],
    topology: Topology,
    manufacturers: Vec<String>,
    selected_manufacturer: usize,
    automotive: bool,
    pmbus: bool,
    rows: Vec<ConverterRow>,
    selected_row: Option<usize>,
    catalog_directory: PathBuf,
    examples_directory: PathBuf,
    selected_paths: Vec<PathBuf>,
    pending_example_names: Vec<String>,
    pending_missing_example: Option<String>,
    modal_result: u8,
    download_request: Option<&'static str>,
    rebuild_state: RebuildState,
    status: String,
}

impl Default for Selection {
    fn default() -> Self {
        Self {
            values: std::array::from_fn(|_| String::new()),
            topology: Topology::Buck,
            manufacturers: vec![ALL_MANUFACTURERS.to_owned()],
            selected_manufacturer: 0,
            automotive: false,
            pmbus: false,
            rows: Vec::new(),
            selected_row: None,
            catalog_directory: PathBuf::from("."),
            examples_directory: PathBuf::from("Examples"),
            selected_paths: Vec::new(),
            pending_example_names: Vec::new(),
            pending_missing_example: None,
            modal_result: 0,
            download_request: None,
            rebuild_state: RebuildState::Idle,
            status: STATUS.to_owned(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    TextChanged(usize, String),
    TopologySelected(Topology),
    ManufacturerSelected(String),
    AutomotiveToggled(bool),
    PmbusToggled(bool),
    Search,
    Open,
    RowSelected(usize),
    MissingExampleDecision(bool),
}

impl Selection {
    #[must_use]
    pub fn at(catalog_directory: PathBuf, examples_directory: PathBuf) -> Self {
        Self {
            catalog_directory,
            examples_directory,
            ..Self::default()
        }
    }

    /// Borrows the current data without exposing mutable selection state.
    #[must_use]
    pub fn data(&self) -> SelectionData<'_> {
        SelectionData {
            values: &self.values,
            topology: self.topology,
            manufacturers: &self.manufacturers,
            selected_manufacturer: self.selected_manufacturer,
            automotive: self.automotive,
            pmbus: self.pmbus,
            rows: &self.rows,
            selected_row: self.selected_row,
            pending_missing_example: self.pending_missing_example.as_deref(),
            selected_paths: &self.selected_paths,
            modal_result: self.modal_result,
            rebuilding: self.rebuild_state == RebuildState::Busy,
            status: &self.status,
        }
    }

    /// Consumes only the request. A UI shell decides how to open the fixed URL.
    pub const fn take_download_request(&mut self) -> Option<&'static str> {
        self.download_request.take()
    }

    pub fn update(&mut self, message: Message) {
        match message {
            Message::TextChanged(index, value) => {
                if let Some(field) = self.values.get_mut(index) {
                    *field = value;
                }
            }
            Message::TopologySelected(topology) => self.topology = topology,
            Message::ManufacturerSelected(manufacturer) => {
                if let Some(index) = self
                    .manufacturers
                    .iter()
                    .position(|candidate| candidate == &manufacturer)
                {
                    self.selected_manufacturer = index;
                }
            }
            Message::AutomotiveToggled(value) => self.automotive = value,
            Message::PmbusToggled(value) => self.pmbus = value,
            Message::Search => self.search_button_click(),
            Message::Open => self.begin_open_selected(),
            Message::RowSelected(index) => {
                if index < self.rows.len() {
                    self.selected_row = Some(index);
                }
            }
            Message::MissingExampleDecision(download) => {
                self.resolve_missing_example(download);
            }
        }
    }

    /// Implements Ghidra function `FUN_01c4a760` at `0x01C4A760`.
    ///
    /// The string is retained as trace data. `xmltree` does not provide `XPath`,
    /// so the search worker applies the same manufacturer restriction while it
    /// walks the element tree.
    #[must_use]
    pub fn manufacturer_query(&self) -> String {
        if self.manufacturers.len() <= 1 || self.selected_manufacturer == 0 {
            return "manufacturer/converter".to_owned();
        }
        let selected = self
            .manufacturers
            .get(self.selected_manufacturer)
            .map_or(ALL_MANUFACTURERS, String::as_str);
        format!("manufacturer[@name='{selected}']/converter")
    }

    /// Implements Ghidra function `FUN_01c4a8f0` at `0x01C4A8F0`.
    ///
    /// The existing `tiara-core` engineering parser supplies the optional
    /// numeric inputs. An empty iced text control disables only its test.
    ///
    /// # Errors
    ///
    /// Returns the first invalid nonempty numeric filter.
    fn matches_filters(&self, converter: &ConverterEntry) -> Result<bool, ConverterError> {
        let selected_topology = self.topology.code();
        if converter.topology_code & selected_topology != selected_topology {
            return Ok(false);
        }
        if self.automotive && !converter.automotive {
            return Ok(false);
        }
        if self.pmbus && !converter.pmbus {
            return Ok(false);
        }
        Ok(NumericFilters::parse(&self.values)?.matches(converter))
    }

    /// Implements Ghidra function `FUN_01c4aec0` at `0x01C4AEC0`.
    ///
    /// The selection state machine sets the modal result before it rebuilds the
    /// selected path list. It resolves CRLF-separated names under the Examples
    /// directory and pauses on each missing file for a user decision.
    pub fn begin_open_selected(&mut self) {
        self.begin_open_selected_with(Path::exists);
    }

    fn begin_open_selected_with(&mut self, path_exists: impl Fn(&Path) -> bool) {
        self.modal_result = 1;
        self.selected_paths.clear();
        self.pending_example_names.clear();
        self.pending_missing_example = None;
        self.download_request = None;
        let Some(row) = self.selected_row.and_then(|index| self.rows.get(index)) else {
            return;
        };
        self.pending_example_names = row
            .file_names
            .split(EXAMPLE_FILE_SEPARATOR)
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect();
        self.process_examples_until_missing(&path_exists);
    }

    /// Implements Ghidra function `FUN_01c4b320` at `0x01C4B320`.
    ///
    /// This iced event wrapper delegates the complete operation to the shared
    /// catalog worker and only converts an error into status text.
    pub fn search_button_click(&mut self) {
        let directory = self.catalog_directory.clone();
        match self.search_catalog(&directory) {
            Ok(_) => STATUS.clone_into(&mut self.status),
            Err(error) => self.status = error.to_string(),
        }
    }

    /// Implements Ghidra function `FUN_01c4b330` at `0x01C4B330`.
    ///
    /// Standard-library binary search uses Unicode lowercase keys to provide a
    /// deterministic case-insensitive Manufacturer-then-Name order.
    #[must_use]
    pub fn find_insertion_index(rows: &[ConverterRow], manufacturer: &str, name: &str) -> usize {
        rows.binary_search_by(|row| compare_row(row, manufacturer, name))
            .unwrap_or_else(|index| index)
    }

    /// Implements Ghidra function `FUN_01c4b490` at `0x01C4B490`.
    ///
    /// `Vec::insert` supplies the recovered downward row shift and writes the
    /// new owned row into the requested position.
    pub fn insert_row(rows: &mut Vec<ConverterRow>, index: usize, row: ConverterRow) {
        rows.insert(index.min(rows.len()), row);
    }

    /// Implements Ghidra function `FUN_01c4b500` at `0x01C4B500`.
    ///
    /// `std::fs` selects the extended catalog when it exists, and `xmltree`
    /// supplies the maintained XML traversal. The method clears prior results,
    /// populates manufacturer choices once, filters and sorts matching rows,
    /// and selects the first row on normal completion.
    ///
    /// # Errors
    ///
    /// Returns a file, numeric, or unsupported-topology error. These errors
    /// retain the recovered partial busy and redraw-disabled state.
    pub fn search_catalog(&mut self, directory: &Path) -> Result<usize, ConverterError> {
        let path = select_catalog_path(directory, directory.join(EXTENDED_CATALOG_FILE).exists());
        self.begin_rebuild();
        let file = File::open(path)?;
        self.rebuild_from_reader_after_begin(file)
    }

    #[cfg(test)]
    fn rebuild_from_reader(&mut self, reader: impl Read) -> Result<usize, ConverterError> {
        self.begin_rebuild();
        self.rebuild_from_reader_after_begin(reader)
    }

    fn rebuild_from_reader_after_begin(
        &mut self,
        reader: impl Read,
    ) -> Result<usize, ConverterError> {
        let Ok(document) = XmlElement::parse(reader) else {
            self.finish_rebuild();
            return Ok(0);
        };
        let manufacturers = manufacturer_elements(&document);
        if self.manufacturers.len() == 1 {
            self.manufacturers.extend(
                manufacturers
                    .iter()
                    .map(|manufacturer| attribute(manufacturer, "name").to_owned()),
            );
        }
        let selected_manufacturer = if self.manufacturer_query() == "manufacturer/converter" {
            ALL_MANUFACTURERS.to_owned()
        } else {
            self.manufacturers
                .get(self.selected_manufacturer)
                .map_or(ALL_MANUFACTURERS, String::as_str)
                .to_owned()
        };
        for manufacturer in manufacturers {
            let manufacturer_name = attribute(manufacturer, "name");
            if selected_manufacturer != ALL_MANUFACTURERS
                && selected_manufacturer != manufacturer_name
            {
                continue;
            }
            for converter in child_elements(manufacturer, "converter") {
                let entry = ConverterEntry::from_xml(manufacturer, converter)?;
                if self.matches_filters(&entry)? {
                    let row = entry.into_row()?;
                    let index =
                        Self::find_insertion_index(&self.rows, &row.manufacturer, &row.name);
                    Self::insert_row(&mut self.rows, index, row);
                }
            }
        }
        self.finish_rebuild();
        Ok(self.rows.len())
    }

    fn begin_rebuild(&mut self) {
        self.rebuild_state = RebuildState::Busy;
        self.rows.clear();
        self.selected_row = None;
    }

    fn finish_rebuild(&mut self) {
        self.rebuild_state = RebuildState::Idle;
        self.selected_row = (!self.rows.is_empty()).then_some(0);
    }

    fn resolve_missing_example(&mut self, download: bool) {
        self.resolve_missing_example_with(download, Path::exists);
    }

    fn resolve_missing_example_with(
        &mut self,
        download: bool,
        path_exists: impl Fn(&Path) -> bool,
    ) {
        if self.pending_missing_example.take().is_none() {
            return;
        }
        if download {
            self.download_request = Some(CONVERTER_ADD_ON_URL);
        } else {
            self.modal_result = 0;
        }
        self.process_examples_until_missing(&path_exists);
    }

    fn process_examples_until_missing(&mut self, path_exists: &impl Fn(&Path) -> bool) {
        while !self.pending_example_names.is_empty() {
            let name = self.pending_example_names.remove(0);
            let path = self.examples_directory.join(&name);
            if path_exists(&path) {
                self.selected_paths.push(path);
            } else {
                self.pending_missing_example = Some(name);
                return;
            }
        }
    }
}

#[derive(Debug)]
pub struct SelectionData<'a> {
    pub values: &'a [String; NUMERIC_FIELD_COUNT],
    pub topology: Topology,
    pub manufacturers: &'a [String],
    pub selected_manufacturer: usize,
    pub automotive: bool,
    pub pmbus: bool,
    pub rows: &'a [ConverterRow],
    pub selected_row: Option<usize>,
    pub pending_missing_example: Option<&'a str>,
    pub selected_paths: &'a [PathBuf],
    pub modal_result: u8,
    pub rebuilding: bool,
    pub status: &'a str,
}

fn select_catalog_path(directory: &Path, extended_exists: bool) -> PathBuf {
    directory.join(if extended_exists {
        EXTENDED_CATALOG_FILE
    } else {
        BASE_CATALOG_FILE
    })
}

fn manufacturer_elements(document: &XmlElement) -> Vec<&XmlElement> {
    if document.name == "manufacturer" {
        vec![document]
    } else {
        child_elements(document, "manufacturer")
    }
}

fn child_elements<'a>(element: &'a XmlElement, name: &str) -> Vec<&'a XmlElement> {
    element
        .children
        .iter()
        .filter_map(|child| match child {
            XMLNode::Element(element) if element.name == name => Some(element),
            _ => None,
        })
        .collect()
}

fn attribute<'a>(element: &'a XmlElement, name: &str) -> &'a str {
    element.attributes.get(name).map_or("", String::as_str)
}

fn integer_attribute(element: &XmlElement, name: &str, default: u32) -> u32 {
    element
        .attributes
        .get(name)
        .and_then(|value| value.parse().ok())
        .unwrap_or(default)
}

fn numeric_attribute(element: &XmlElement, name: &str) -> Result<f64, ConverterError> {
    let value = element.attributes.get(name).map_or("0", String::as_str);
    parse_engineering_number(value).map_err(|_| ConverterError::InvalidNumber {
        field: name.to_owned(),
        value: value.to_owned(),
    })
}

fn optional_number(source: &str, field: &str) -> Result<Option<f64>, ConverterError> {
    if source.is_empty() {
        return Ok(None);
    }
    parse_engineering_number(source)
        .map(Some)
        .map_err(|_| ConverterError::InvalidNumber {
            field: field.to_owned(),
            value: source.to_owned(),
        })
}

fn compare_row(row: &ConverterRow, manufacturer: &str, name: &str) -> Ordering {
    row.manufacturer
        .to_lowercase()
        .cmp(&manufacturer.to_lowercase())
        .then_with(|| row.name.to_lowercase().cmp(&name.to_lowercase()))
}

fn format_range(minimum: f64, maximum: f64, unit: &str) -> String {
    format!(
        "{}{unit} - {}{unit}",
        format_display_value(minimum, 2),
        format_display_value(maximum, 2)
    )
}

#[cfg(test)]
#[path = "converter_catalogue_tests.rs"]
mod converter_catalogue_tests;
