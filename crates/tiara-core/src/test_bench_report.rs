//! The report a test bench writes when it has finished running.
//!
//! One node per test case, each carrying a long list of attributes, with
//! further nodes beneath it for the conditions that were varied, the parameters
//! that were changed, and every measurement that was compared. Recovering it is
//! recovering the file format: anything reading these reports has to know these
//! names, and the names are not guessable because three of them are wrong.
//!
//! Two are misspelled and one is capitalised inconsistently with its own pair.
//! They are reproduced exactly. A reader that corrects them silently would read
//! nothing, which is the whole reason to write them down.

/// Which node an attribute is written on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Node {
    /// The test case itself.
    Case,
    /// One measurement that was compared.
    Measurement,
    /// One condition that was varied.
    Condition,
    /// One parameter that was changed.
    Parameter,
}

/// Every attribute the report writes, in the order it writes them.
///
/// Implements Ghidra function `FUN_0130ea10` at `0x0130EA10`.
pub const ATTRIBUTES: [(Node, &str); 48] = [
    (Node::Case, "index"),
    (Node::Case, "name"),
    (Node::Case, "status"),
    (Node::Case, "message"),
    (Node::Case, "mode"),
    (Node::Case, "description"),
    (Node::Case, "limitations"),
    (Node::Case, "spiceUnitsNum"),
    (Node::Case, "spiceUnitsUnit"),
    (Node::Case, "points"),
    (Node::Case, "simulationTime"),
    (Node::Case, "results"),
    (Node::Case, "comparisonMode"),
    (Node::Case, "referencePlaceInDatsheet"),
    (Node::Case, "refrencePicture"),
    (Node::Case, "circuitPreviewPicture"),
    (Node::Case, "testResultPicture"),
    (Node::Case, "figurePicture"),
    (Node::Measurement, "symbol"),
    (Node::Measurement, "referenceValue"),
    (Node::Measurement, "minimumValue"),
    (Node::Measurement, "typicalValue"),
    (Node::Measurement, "maximumValue"),
    (Node::Measurement, "comparisonPass"),
    (Node::Measurement, "referenceUnit"),
    (Node::Measurement, "accuracy"),
    (Node::Measurement, "simUnit"),
    (Node::Measurement, "testCurveAverageVal"),
    (Node::Measurement, "testCurveAverageValUnit"),
    (Node::Measurement, "errorVal"),
    (Node::Measurement, "errorUnit"),
    (Node::Measurement, "referenceType"),
    (Node::Measurement, "compRangeFrom"),
    (Node::Measurement, "compRangeFromPar"),
    (Node::Measurement, "compRangeTo"),
    (Node::Measurement, "compRangeToPar"),
    (Node::Measurement, "LTspice"),
    (Node::Measurement, "PSpice"),
    (Node::Measurement, "SIMetrix"),
    (Node::Measurement, "LTSpiceResult"),
    (Node::Measurement, "PSpiceResult"),
    (Node::Measurement, "SIMetrixResult"),
    (Node::Condition, "changed"),
    (Node::Condition, "condition"),
    (Node::Condition, "proc"),
    (Node::Parameter, "changedNum"),
    (Node::Parameter, "parameterName"),
    (Node::Parameter, "parameterValue"),
];

/// Implements part of Ghidra function `FUN_0130ea10` at `0x0130EA10`.
///
/// Every attribute written on one node.
#[must_use]
pub fn attributes_on(node: Node) -> Vec<&'static str> {
    ATTRIBUTES
        .iter()
        .filter(|(held, _)| *held == node)
        .map(|(_, name)| *name)
        .collect()
}

/// The attributes whose names are wrong.
///
/// Part of Ghidra function `FUN_0130ea10` at `0x0130EA10`.
///
/// Two misspellings, both in the same area of the report and both about the
/// reference a test is compared against. Anything that reads these files has to
/// misspell them the same way.
pub const MISSPELLED: [(&str, &str); 2] = [
    ("refrencePicture", "referencePicture"),
    ("referencePlaceInDatsheet", "referencePlaceInDatasheet"),
];

/// The three other simulators a test can be compared against.
///
/// Part of Ghidra function `FUN_0130ea10` at `0x0130EA10`.
///
/// Each gets two attributes: one naming it and one holding what it produced.
/// The names of the two do not agree for one of the three — see
/// [`spelt_two_ways`].
pub const OTHER_SIMULATORS: [(&str, &str); 3] = [
    ("LTspice", "LTSpiceResult"),
    ("PSpice", "PSpiceResult"),
    ("SIMetrix", "SIMetrixResult"),
];

/// Implements part of Ghidra function `FUN_0130ea10` at `0x0130EA10`.
///
/// The simulators whose two attributes spell the name differently.
///
/// One of the three. The attribute naming it has a small s and the one holding
/// its result has a capital, so a reader matching the two by prefix finds
/// nothing for that one.
#[must_use]
pub fn spelt_two_ways() -> Vec<&'static str> {
    OTHER_SIMULATORS
        .iter()
        .filter(|(named, result)| !result.starts_with(*named))
        .map(|(named, _)| *named)
        .collect()
}

/// What a test case can end up as.
///
/// Part of Ghidra function `FUN_0130ea10` at `0x0130EA10`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// It ran and the comparison held.
    Succeeded,
    /// It ran and the comparison did not.
    Failed,
    /// It was stopped part way.
    Cancelled,
    /// It was stopped because it took too long.
    TimedOut,
    /// The simulation itself would not run.
    SimulationError,
    /// The comparison could not be made.
    ComparisonError,
}

/// What the report writes as the status for each outcome.
///
/// Part of Ghidra function `FUN_0130ea10` at `0x0130EA10`.
///
/// The status and the message are separate attributes and they do not carry the
/// same information: every outcome that went wrong writes the same status and a
/// different message, so a reader that looks only at the status can tell a pass
/// from a failure but cannot tell why.
pub const STATUS_WORDS: [(Outcome, &str, &str); 6] = [
    (Outcome::Succeeded, "Success", "Comparison OK"),
    (Outcome::Failed, "Failed", ""),
    (Outcome::Cancelled, "Failed", "Cancelled"),
    (Outcome::TimedOut, "Failed", "Cancelled (timeout at %d%%)"),
    (
        Outcome::SimulationError,
        "Failed",
        "Simulation error, %s in circuit",
    ),
    (Outcome::ComparisonError, "Failed", "Comparison error, %s"),
];

/// Implements part of Ghidra function `FUN_0130ea10` at `0x0130EA10`.
///
/// The status word one outcome is written with.
#[must_use]
pub fn status_for(outcome: Outcome) -> Option<&'static str> {
    STATUS_WORDS
        .iter()
        .find(|(held, _, _)| *held == outcome)
        .map(|(_, status, _)| *status)
}

/// Implements part of Ghidra function `FUN_0130ea10` at `0x0130EA10`.
///
/// The message one outcome is written with.
#[must_use]
pub fn message_for(outcome: Outcome) -> Option<&'static str> {
    STATUS_WORDS
        .iter()
        .find(|(held, _, _)| *held == outcome)
        .map(|(_, _, message)| *message)
}

/// The note written when a test was checked against a picture rather than
/// numbers.
///
/// Part of Ghidra function `FUN_0130ea10` at `0x0130EA10`.
pub const COMPARED_AGAINST_A_FIGURE: &str = "Reference figure used";

/// What the comparison mode says when that happens.
///
/// Part of Ghidra function `FUN_0130ea10` at `0x0130EA10`.
pub const FIGURE_MODE: &str = "figure";

/// The endings of the files a run leaves behind.
///
/// Part of Ghidra function `FUN_0130ea10` at `0x0130EA10`.
///
/// Three analyses, and for each one a file from the run and a file from the
/// reference, distinguished by one word in the middle of the name rather than
/// by the folder they sit in.
pub const RESULT_SUFFIXES: [(&str, &str, &str); 3] = [
    ("Transient", ".testresult.tr", ".refresult.tr"),
    ("AC", ".testresult.ac", ".refresult.ac"),
    ("DC", ".testresult.dc", ".refresult.dc"),
];

/// The endings of the pictures.
///
/// Part of Ghidra function `FUN_0130ea10` at `0x0130EA10`.
pub const PICTURE_SUFFIXES: [&str; 2] = [" Figure.jpg", " Preview.jpg"];

/// What is added to an analysis name to say which kind of circuit it ran on.
///
/// Part of Ghidra function `FUN_0130ea10` at `0x0130EA10`.
pub const CIRCUIT_KINDS: [&str; 2] = [" (analog)", " (mixed)"];

/// Implements part of Ghidra function `FUN_0130ea10` at `0x0130EA10`.
///
/// What the mode attribute is written as.
#[must_use]
pub fn mode_text(analysis: &str, mixed: Option<bool>) -> String {
    match mixed {
        Some(true) => format!("{analysis}{}", CIRCUIT_KINDS[1]),
        Some(false) => format!("{analysis}{}", CIRCUIT_KINDS[0]),
        None => analysis.to_owned(),
    }
}

#[cfg(test)]
#[path = "test_bench_report_tests.rs"]
mod test_bench_report_tests;
