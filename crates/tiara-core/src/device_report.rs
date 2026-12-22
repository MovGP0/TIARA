//! Writing out what is known about the device being worked on.
//!
//! Five things are recorded — what it is called, what it is, where its data
//! sheet is, and who modelled and documented it — and all five come from the
//! one device the application currently holds. The document is built whether
//! or not there is anywhere to put it, and only then is the folder looked at.

/// What the document's one element is called.
///
/// Part of Ghidra function `FUN_01302300` at `0x01302300`.
///
/// Spelled as it is here, with the `c` missing. The file it is written to
/// spells the same word correctly, so the tag and the name it is saved under
/// disagree — kept, because a reader written against the original looks for
/// the misspelling.
pub const ROOT_ELEMENT: &str = "desription";

/// What the file name begins with, after the folder.
///
/// Part of Ghidra function `FUN_01302300` at `0x01302300`.
pub const REPORT_PREFIX: &str = r"\report_";

/// And what it ends with, before the extension.
///
/// Part of Ghidra function `FUN_01302300` at `0x01302300`.
pub const REPORT_SUFFIX: &str = "description";

/// The extension it is saved under.
///
/// Part of Ghidra function `FUN_01302300` at `0x01302300`.
pub const REPORT_EXTENSION: &str = ".xml";

/// One of the five things recorded about a device.
///
/// Part of Ghidra function `FUN_01302300` at `0x01302300`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceField {
    /// What the device is called.
    Name,
    /// What it is.
    Description,
    /// Where its data sheet is.
    DatasheetReference,
    /// Who made the model.
    ModelledBy,
    /// Who wrote it up.
    DocumentedBy,
}

impl DeviceField {
    /// All five, in the order they are written.
    pub const ALL: [Self; 5] = [
        Self::Name,
        Self::Description,
        Self::DatasheetReference,
        Self::ModelledBy,
        Self::DocumentedBy,
    ];

    /// What the attribute is called in the document.
    #[must_use]
    pub const fn attribute(self) -> &'static str {
        match self {
            Self::Name => "devName",
            Self::Description => "devDescription",
            Self::DatasheetReference => "datasheetReference",
            Self::ModelledBy => "modelledBy",
            Self::DocumentedBy => "documentedBy",
        }
    }
}

/// The document as it stands before it is saved.
///
/// Part of Ghidra function `FUN_01302300` at `0x01302300`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceReport {
    /// What the one element is called.
    pub element: &'static str,
    /// Its attributes, in the order they were set.
    pub attributes: Vec<(&'static str, String)>,
}

/// Implements part of Ghidra function `FUN_01302300` at `0x01302300`.
///
/// Where the report for one device goes.
///
/// The middle of the name is a constant that did not survive, so it comes from
/// the caller; everything around it is recovered. The folder is joined with a
/// separator that is part of the prefix rather than added, so a folder already
/// ending in one produces two.
#[must_use]
pub fn report_path(folder: &str, middle: &str) -> String {
    format!("{folder}{REPORT_PREFIX}{middle}{REPORT_SUFFIX}{REPORT_EXTENSION}")
}

/// What writing the report needs of the application.
///
/// Part of Ghidra function `FUN_01302300` at `0x01302300`.
pub trait DeviceReportHost {
    /// What the current device says for one of the five.
    fn device_field(&mut self, field: DeviceField) -> String;

    /// Where reports are kept.
    fn report_folder(&mut self) -> String;

    /// Whether that folder is there.
    fn folder_exists(&self, folder: &str) -> bool;

    /// Puts the document at one path.
    fn save(&mut self, path: &str, report: &DeviceReport);
}

/// Implements Ghidra function `FUN_01302300` at `0x01302300`.
///
/// Writes what is known about the current device, if there is anywhere to put
/// it.
///
/// The document is built first and the folder looked at second, so the five
/// fields are read from the device every time whether or not anything is
/// saved. When the folder is not there nothing is written and nothing is
/// said — the work is simply thrown away.
///
/// The folder is read twice: once to test and once to build the path. Both
/// reads go to the same control, so the two agree unless something changes it
/// in between.
///
/// Returns whether the report was saved.
pub fn write_device_report<Host: DeviceReportHost>(host: &mut Host, middle: &str) -> bool {
    let attributes = DeviceField::ALL
        .into_iter()
        .map(|field| (field.attribute(), host.device_field(field)))
        .collect();
    let report = DeviceReport {
        element: ROOT_ELEMENT,
        attributes,
    };

    let folder = host.report_folder();
    if !host.folder_exists(&folder) {
        return false;
    }

    let path = report_path(&host.report_folder(), middle);
    host.save(&path, &report);
    true
}

#[cfg(test)]
#[path = "device_report_tests.rs"]
mod device_report_tests;
