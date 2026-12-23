//! Turning an old settings file into the test-bench document the rest reads.
//!
//! The bench was once described by an ini file and is now described by a
//! document. This is the bridge, and it is a one-way one: the document is
//! written back over the file it was read from, so a bench is converted once
//! and is a document ever after.
//!
//! The shape it produces is the shape everything downstream expects — a
//! `testbench` element holding a `testcase` for every entry of every section
//! but the first — so reading this is the quickest way to see what the
//! readers are reading.

use std::io;
use tiara_format_ini::{self as ini, Encoding, Ending, IniFile, Item, Line};
use tiara_format_ports::{Export, ExportMapper, Import, ImportMapper};

/// The element everything hangs from.
///
/// Part of Ghidra function `FUN_012f2c80` at `0x012F2C80`.
pub const DOCUMENT_ELEMENT: &str = "testbench";

/// The element each entry becomes.
///
/// Part of Ghidra function `FUN_012f2c80` at `0x012F2C80`.
pub const CASE_ELEMENT: &str = "testcase";

/// What the document declares itself to be.
///
/// Part of Ghidra function `FUN_012f2c80` at `0x012F2C80`.
pub const XML_DECLARATION: &str = "version=\"1.0\" encoding=\"UTF-8\"";

/// The section the folders are read from.
///
/// Part of Ghidra function `FUN_012f2c80` at `0x012F2C80`.
pub const MAIN_SECTION: &str = "Main";

/// What the bench's own folder is called in the file.
///
/// Part of Ghidra function `FUN_012f2c80` at `0x012F2C80`.
pub const ROOT_FOLDER_KEY: &str = "RootFolder";

/// And in the document.
///
/// Part of Ghidra function `FUN_012f2c80` at `0x012F2C80`.
pub const ROOT_FOLDER_ATTRIBUTE: &str = "rootFolder";

/// What the results folder is called in the file.
///
/// Part of Ghidra function `FUN_012f2c80` at `0x012F2C80`.
pub const RESULT_FOLDER_KEY: &str = "ResultFolder";

/// And in the document.
///
/// Part of Ghidra function `FUN_012f2c80` at `0x012F2C80`.
pub const RESULT_FOLDER_ATTRIBUTE: &str = "resultFolder";

/// What a case's section becomes.
///
/// Part of Ghidra function `FUN_012f2c80` at `0x012F2C80`.
pub const FOLDER_ATTRIBUTE: &str = "folder";

/// What its entry name becomes.
///
/// Part of Ghidra function `FUN_012f2c80` at `0x012F2C80`.
pub const CIRCUIT_ATTRIBUTE: &str = "circuit";

/// How many sections are passed over before the cases begin.
///
/// Part of Ghidra function `FUN_012f2c80` at `0x012F2C80`.
///
/// One — and by position rather than by name. The section holding the folders
/// is skipped because it is first, not because it is called `Main`, so a file
/// whose sections come in another order loses its first section's cases and
/// gains a folder called `Main`.
pub const SKIPPED_SECTIONS: usize = 1;

/// One test case as the document records it.
///
/// Part of Ghidra function `FUN_012f2c80` at `0x012F2C80`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BenchCase {
    /// The section the entry came from.
    pub folder: String,
    /// The entry's own name.
    pub circuit: String,
    /// The entry's value, which says what to do with the circuit.
    ///
    /// Handed on to Ghidra function `FUN_012f2780` at `0x012F2780`, which
    /// takes it apart into further attributes of the same element. That is a
    /// separate port; this carries the text to it.
    pub command: String,
}

/// A whole bench as the document records it.
///
/// Part of Ghidra function `FUN_012f2c80` at `0x012F2C80`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BenchDocument {
    /// Where the bench keeps its circuits.
    pub root_folder: String,
    /// Where it puts what it produces.
    pub result_folder: String,
    /// Every case, in the order the sections and entries came in.
    pub cases: Vec<BenchCase>,
}

/// What reading the old file needs.
///
/// Part of Ghidra function `FUN_012f2c80` at `0x012F2C80`.
pub trait BenchIniHost {
    /// Every section, in the order they appear.
    fn sections(&self) -> Vec<String>;

    /// Every entry name of one section, in order.
    fn keys(&self, section: &str) -> Vec<String>;

    /// One entry's value, empty where there is none.
    fn read_string(&self, section: &str, key: &str) -> String;
}

/// Implements Ghidra function `FUN_012f2c80` at `0x012F2C80`.
///
/// Reads the old settings file and builds the document that replaces it.
///
/// The results folder falls back to the bench's own when the file does not say
/// — and it falls back to the *attribute already written*, read back out of
/// the half-built document rather than out of the variable it came from, so
/// the two are the same by construction rather than by copying.
///
/// Every section but the first becomes a folder, and every entry of it a case.
/// The skip is by position: the first section is passed over whatever it is
/// called, which is only the same as skipping `Main` while `Main` comes first.
pub fn convert_bench_settings<Host: BenchIniHost>(host: &Host) -> BenchDocument {
    let root_folder = host.read_string(MAIN_SECTION, ROOT_FOLDER_KEY);
    let named_result = host.read_string(MAIN_SECTION, RESULT_FOLDER_KEY);
    let sections = host.sections();
    let mut cases = Vec::new();
    for folder in sections.into_iter().skip(SKIPPED_SECTIONS) {
        for circuit in host.keys(&folder) {
            let command = host.read_string(&folder, &circuit);
            cases.push(BenchCase {
                folder: folder.clone(),
                circuit,
                command,
            });
        }
    }

    document(root_folder, named_result, cases)
}

fn document(root_folder: String, named_result: String, cases: Vec<BenchCase>) -> BenchDocument {
    let result_folder = if named_result.is_empty() {
        root_folder.clone()
    } else {
        named_result
    };
    BenchDocument {
        root_folder,
        result_folder,
        cases,
    }
}

/// Legacy settings adapter. Export is explicit and never replaces an input file.
pub struct BenchIni;

impl ImportMapper<IniFile, BenchDocument> for BenchIni {
    type Error = io::Error;

    fn to_model(&self, file: &IniFile) -> io::Result<BenchDocument> {
        let mut sections = 0;
        let mut folder = "";
        let mut root = None;
        let mut result = None;
        let mut cases = Vec::new();
        for item in file.items()? {
            match item {
                Item::Section(name) => {
                    sections += 1;
                    folder = name;
                }
                Item::Entry { key, value } => {
                    if folder.eq_ignore_ascii_case(MAIN_SECTION) {
                        if key.eq_ignore_ascii_case(ROOT_FOLDER_KEY) {
                            root.get_or_insert(value);
                        } else if key.eq_ignore_ascii_case(RESULT_FOLDER_KEY) {
                            result.get_or_insert(value);
                        }
                    }
                    if sections > SKIPPED_SECTIONS {
                        cases.push(BenchCase {
                            folder: folder.to_owned(),
                            circuit: key.to_owned(),
                            command: value.to_owned(),
                        });
                    }
                }
                Item::Blank | Item::Comment(_) => {}
            }
        }
        if sections == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "No test bench sections.",
            ));
        }
        Ok(document(
            root.unwrap_or_default().into(),
            result.unwrap_or_default().into(),
            cases,
        ))
    }
}

impl Import<BenchDocument> for BenchIni {
    type Error = io::Error;
    fn import(&self, bytes: &[u8]) -> io::Result<BenchDocument> {
        self.to_model(&ini::decode(bytes)?)
    }
}

impl ExportMapper<BenchDocument, IniFile> for BenchIni {
    type Error = io::Error;
    fn to_record(&self, model: &BenchDocument) -> io::Result<IniFile> {
        let mut lines = Vec::new();
        let mut push = |text| {
            lines.push(Line {
                text,
                ending: Ending::CrLf,
            });
        };
        push(format!("[{MAIN_SECTION}]"));
        push(format!("{ROOT_FOLDER_KEY}={}", model.root_folder));
        push(format!("{RESULT_FOLDER_KEY}={}", model.result_folder));
        let mut folder = None;
        for case in &model.cases {
            if folder != Some(&case.folder) {
                folder = Some(&case.folder);
                push(format!("[{}]", case.folder));
            }
            push(format!("{}={}", case.circuit, case.command));
        }
        let file = IniFile {
            encoding: Encoding::Utf8Bom,
            lines,
        };
        if self.to_model(&file)? != *model {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Test bench cannot round-trip through INI.",
            ));
        }
        Ok(file)
    }
}

impl Export<BenchDocument> for BenchIni {
    type Error = io::Error;
    fn export(&self, model: &BenchDocument, output: &mut dyn io::Write) -> io::Result<()> {
        output.write_all(&ini::encode(&self.to_record(model)?)?)
    }
}

#[cfg(test)]
#[path = "bench_ini_import_tests.rs"]
mod bench_ini_import_tests;
