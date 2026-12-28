//! Recovered Bill of Materials rows, grid projection, and text output.
//! This module has no window, native dialog, or report presenter dependency.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fmt;
use std::io::{self, Write};

use serde::{Deserialize, Serialize};

mod collector;
pub use collector::from_document;

const EMPTY_GRID_ROW_COUNT: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReportField {
    Label,
    Value,
    Footprint,
    Parameter1,
    Parameter2,
    Parameter3,
    Parameter4,
}

impl ReportField {
    pub const ALL: [Self; 7] = [
        Self::Label,
        Self::Value,
        Self::Footprint,
        Self::Parameter1,
        Self::Parameter2,
        Self::Parameter3,
        Self::Parameter4,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Label => 0,
            Self::Value => 1,
            Self::Footprint => 2,
            Self::Parameter1 => 3,
            Self::Parameter2 => 4,
            Self::Parameter3 => 5,
            Self::Parameter4 => 6,
        }
    }

    #[must_use]
    pub const fn heading(self) -> &'static str {
        match self {
            Self::Label => "Label",
            Self::Value => "Value",
            Self::Footprint => "Footprint",
            Self::Parameter1 => "Parameter 1",
            Self::Parameter2 => "Parameter 2",
            Self::Parameter3 => "Parameter 3",
            Self::Parameter4 => "Parameter 4",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OrderBy {
    #[default]
    Label,
    Value,
    Footprint,
    Parameter1,
    Parameter2,
    Parameter3,
    Parameter4,
}

impl OrderBy {
    pub const ALL: [Self; 7] = [
        Self::Label,
        Self::Value,
        Self::Footprint,
        Self::Parameter1,
        Self::Parameter2,
        Self::Parameter3,
        Self::Parameter4,
    ];

    #[must_use]
    pub const fn field(self) -> ReportField {
        match self {
            Self::Label => ReportField::Label,
            Self::Value => ReportField::Value,
            Self::Footprint => ReportField::Footprint,
            Self::Parameter1 => ReportField::Parameter1,
            Self::Parameter2 => ReportField::Parameter2,
            Self::Parameter3 => ReportField::Parameter3,
            Self::Parameter4 => ReportField::Parameter4,
        }
    }
}

impl fmt::Display for OrderBy {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.field().heading())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentRecord {
    pub eligible: bool,
    pub fields: [String; 7],
}

impl ComponentRecord {
    fn field(&self, field: ReportField) -> &str {
        &self.fields[field.index()]
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReportSettings {
    pub single_component_per_line: bool,
    pub eliminate_extra_commas: bool,
    pub included_fields: [bool; 7],
    pub order_by: OrderBy,
}

impl Default for ReportSettings {
    fn default() -> Self {
        Self {
            single_component_per_line: true,
            eliminate_extra_commas: true,
            included_fields: [true; 7],
            order_by: OrderBy::Label,
        }
    }
}

impl ReportSettings {
    #[must_use]
    pub const fn includes(&self, field: ReportField) -> bool {
        self.included_fields[field.index()]
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ReportGrid {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

impl ReportGrid {
    #[must_use]
    pub fn row_count(&self) -> usize {
        (self.rows.len() + 1).max(EMPTY_GRID_ROW_COUNT)
    }

    #[must_use]
    pub const fn column_count(&self) -> usize {
        self.headers.len()
    }
}

/// Ports Ghidra function `FUN_01983580` at `0x01983580`.
///
/// The first tab-separated field is returned and removed with its separator.
/// Without a separator, the complete remaining string is returned and cleared.
pub fn take_first_tab_field(source: &mut String) -> String {
    let Some(separator) = source.find('\t') else {
        return std::mem::take(source);
    };
    let remaining = source.split_off(separator + 1);
    let mut field = std::mem::replace(source, remaining);
    field.truncate(separator);
    field
}

/// Ports Ghidra function `FUN_019a63f0` at `0x019A63F0`.
///
/// Eligible components become sorted tab-separated rows. Single mode emits
/// one quantity-one row per component. Grouped mode combines equal selected
/// fields and prefixes each group with its count.
#[must_use]
pub fn generate_report_rows(records: &[ComponentRecord], settings: &ReportSettings) -> Vec<String> {
    let mut prepared = records
        .iter()
        .filter(|record| record.eligible)
        .map(|record| {
            let selected_fields: Vec<String> = ReportField::ALL
                .into_iter()
                .filter(|field| settings.includes(*field))
                .map(|field| cleaned_field(record.field(field), settings.eliminate_extra_commas))
                .collect();
            PreparedRow {
                sort_key: record.field(settings.order_by.field()).to_owned(),
                body: selected_fields.join("\t"),
            }
        })
        .collect::<Vec<_>>();

    prepared.sort_by(compare_prepared_rows);
    if settings.single_component_per_line {
        return prepared
            .into_iter()
            .map(|row| format!("1\t{}", row.body))
            .collect();
    }

    let mut groups = BTreeMap::<String, (String, usize)>::new();
    for row in prepared {
        let group = groups.entry(row.body).or_insert((row.sort_key, 0));
        group.1 += 1;
    }
    let mut groups = groups
        .into_iter()
        .map(|(body, (sort_key, quantity))| GroupedRow {
            sort_key,
            body,
            quantity,
        })
        .collect::<Vec<_>>();
    groups.sort_by(|left, right| {
        left.sort_key
            .cmp(&right.sort_key)
            .then_with(|| left.body.cmp(&right.body))
    });
    groups
        .into_iter()
        .map(|row| format!("{}\t{}", row.quantity, row.body))
        .collect()
}

#[derive(Debug)]
struct PreparedRow {
    sort_key: String,
    body: String,
}

#[derive(Debug)]
struct GroupedRow {
    sort_key: String,
    body: String,
    quantity: usize,
}

fn compare_prepared_rows(left: &PreparedRow, right: &PreparedRow) -> Ordering {
    left.sort_key
        .cmp(&right.sort_key)
        .then_with(|| left.body.cmp(&right.body))
}

fn cleaned_field(value: &str, eliminate_extra_commas: bool) -> String {
    if eliminate_extra_commas
        && value
            .chars()
            .all(|character| matches!(character, ' ' | ','))
    {
        String::new()
    } else {
        value.to_owned()
    }
}

/// Resolved display captions. Parameter keys and sort order remain positional.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct ParameterHeadings([String; 4]);

impl ParameterHeadings {
    #[must_use]
    pub fn from_preferences(names: &[String; 4]) -> Self {
        Self(std::array::from_fn(|index| {
            let name = &names[index];
            if name.trim().is_empty() || name.contains(char::is_control) {
                ReportField::ALL[ReportField::Parameter1.index() + index]
                    .heading()
                    .to_owned()
            } else {
                name.clone()
            }
        }))
    }

    fn caption(&self, field: ReportField) -> &str {
        match field.index().checked_sub(ReportField::Parameter1.index()) {
            Some(index) => &self.0[index],
            None => field.heading(),
        }
    }
}

impl Default for ParameterHeadings {
    fn default() -> Self {
        Self::from_preferences(&[const { String::new() }; 4])
    }
}

#[must_use]
pub fn build_report_grid(rows: &[String], settings: &ReportSettings) -> ReportGrid {
    // The original grid loop (FUN_01983650) stops at CheckBox6.
    project_grid(
        rows,
        settings,
        &ParameterHeadings::default(),
        &ReportField::ALL[..6],
    )
}

/// The editor and its print view include all four values present in a saved
/// report. Filter by field identity before projecting the user's captions.
#[must_use]
pub fn build_report_grid_with_headings(
    rows: &[String],
    settings: &ReportSettings,
    headings: &ParameterHeadings,
) -> ReportGrid {
    project_grid(rows, settings, headings, &ReportField::ALL)
}

fn project_grid(
    rows: &[String],
    settings: &ReportSettings,
    headings: &ParameterHeadings,
    visible_fields: &[ReportField],
) -> ReportGrid {
    let mut headers = vec!["#".to_owned(), "Quantity".to_owned()];
    headers.extend(
        ReportField::ALL
            .into_iter()
            .filter(|field| settings.includes(*field))
            .map(|field| headings.caption(field).to_owned()),
    );

    let visible_rows = rows
        .iter()
        .enumerate()
        .map(|(row_index, source)| {
            let mut source = source.clone();
            let mut cells = vec![String::new(); headers.len()];
            cells[0] = (row_index + 1).to_string();
            cells[1] = take_first_tab_field(&mut source);
            let mut column_index = 2;
            for &field in visible_fields {
                if settings.includes(field) {
                    cells[column_index] = take_first_tab_field(&mut source);
                    column_index += 1;
                }
            }
            cells
        })
        .collect();
    ReportGrid {
        headers,
        rows: visible_rows,
    }
}

use tiara_format_ports::{Export, ExportMapper, Import, ImportMapper};
use tiara_format_text::Report;
pub use tiara_format_text::write_report_text;

/// Converts the visible grid including its generated number column.
#[derive(Debug, Clone, Copy)]
pub struct ReportText;

impl ImportMapper<Report, ReportGrid> for ReportText {
    type Error = io::Error;
    fn to_model(&self, record: &Report) -> io::Result<ReportGrid> {
        record.validate()?;
        let rows = record
            .rows
            .iter()
            .enumerate()
            .map(|(i, row)| {
                std::iter::once((i + 1).to_string())
                    .chain(row.split('\t').map(str::to_owned))
                    .collect()
            })
            .collect();
        Ok(ReportGrid {
            headers: record.headers.clone(),
            rows,
        })
    }
}
impl ExportMapper<ReportGrid, Report> for ReportText {
    type Error = io::Error;
    fn to_record(&self, grid: &ReportGrid) -> io::Result<Report> {
        let mut rows = Vec::with_capacity(grid.rows.len());
        for (i, cells) in grid.rows.iter().enumerate() {
            if cells.len() != grid.headers.len()
                || cells.first() != Some(&(i + 1).to_string())
                || cells.iter().any(|cell| cell.contains('\t'))
            {
                return Err(io::Error::other(format!(
                    "invalid report grid row {}",
                    i + 1
                )));
            }
            rows.push(cells[1..].join("\t"));
        }
        let record = Report {
            headers: grid.headers.clone(),
            rows,
        };
        record.validate()?;
        Ok(record)
    }
}
impl Import<ReportGrid> for ReportText {
    type Error = io::Error;
    fn import(&self, bytes: &[u8]) -> io::Result<ReportGrid> {
        self.to_model(&tiara_format_text::decode(bytes)?)
    }
}
impl Export<ReportGrid> for ReportText {
    type Error = io::Error;
    fn export(&self, grid: &ReportGrid, output: &mut dyn Write) -> io::Result<()> {
        tiara_format_text::encode(&self.to_record(grid)?, output)
    }
}

#[cfg(test)]
#[path = "bill_of_materials_tests.rs"]
mod tests;
