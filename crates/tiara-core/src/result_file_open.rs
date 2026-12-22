//! Opening the result file that belongs to one test case.
//!
//! Which file that is follows entirely from what is on screen: the analysis
//! chosen, whether corners are being run, whether the reference or the run's
//! own results are wanted, and where the case sits. Nothing is looked up and
//! nothing is remembered — the name is rebuilt from those four every time, so
//! changing any of them changes which file is opened with no further step.

use crate::range_axis_units::AxisUnit;
use crate::test_bench::{BenchAnalysis, ResultRole, result_file_suffix};

/// Implements part of Ghidra function `FUN_01301c40` at `0x01301C40`.
///
/// Where one case's result file sits.
///
/// A case whose folder is nothing but the separator sits directly under the
/// root and is joined without one of its own — the same idiom the bench's
/// case paths are built with, and for the same reason.
#[must_use]
pub fn result_file_path(
    root: &str,
    folder: &str,
    case_name: &str,
    separator: &str,
    suffix: &str,
) -> String {
    if folder == separator {
        format!("{root}{separator}{case_name}{suffix}")
    } else {
        format!("{root}{separator}{folder}{separator}{case_name}{suffix}")
    }
}

/// What opening a result file needs of the window around it.
///
/// Part of Ghidra function `FUN_01301c40` at `0x01301C40`.
pub trait ResultFileHost {
    /// Which analysis the window is set to, as a recovered mode.
    fn analysis_mode(&mut self) -> i32;

    /// Whether corners are being run.
    fn corner_test(&mut self) -> bool;

    /// Where results are kept.
    fn result_root(&mut self) -> String;

    /// The folder the case sits in.
    fn case_folder(&mut self) -> String;

    /// The case's own name.
    fn case_name(&mut self) -> String;

    /// Opens one file, told which analysis it holds.
    fn open(&mut self, path: &str, kind: u8);
}

/// Implements Ghidra function `FUN_01301c40` at `0x01301C40`.
///
/// Opens the result file for one case, reference or test.
///
/// An analysis mode that is none of the three leaves the name without an
/// analysis of its own and the kind number unset — the recovered code never
/// assigns either, and passes whatever was on the stack to the open. Here
/// nothing is opened at all, which is the nearest defined thing to it.
///
/// Returns whether a file was opened.
pub fn open_result_file<Host: ResultFileHost>(
    host: &mut Host,
    separator: &str,
    test: bool,
) -> bool {
    let Some(unit) = AxisUnit::from_mode(host.analysis_mode()) else {
        return false;
    };

    let analysis = BenchAnalysis::from_axis_unit(unit);
    let role = if test {
        ResultRole::Test
    } else {
        ResultRole::Reference
    };
    let suffix = result_file_suffix(analysis, role, host.corner_test());

    let root = host.result_root();
    let folder = host.case_folder();
    let case = host.case_name();
    let path = result_file_path(&root, &folder, &case, separator, &suffix);

    host.open(&path, analysis.kind_code());
    true
}

#[cfg(test)]
#[path = "result_file_open_tests.rs"]
mod result_file_open_tests;
