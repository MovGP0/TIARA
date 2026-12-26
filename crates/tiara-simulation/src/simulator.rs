//! Handing a netlist to a simulator, and reading back what it says.
//!
//! TIARA uses its built-in solvers first. This adapter can run a separately
//! installed RSpice-compatible CLI for analyses that require an external
//! engine. The executable must accept the requested commands and produce
//! compatible tables.
//!
//! What this does not do is decide what a waveform means. It runs the
//! program, reads the table back, and hands it on.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::dc_solver::initial_voltage::{VoltageForest, VoltagePreset};
use crate::spice_netlist::{Analysis, GROUND, NATIVE_NODESET, Netlist, TransientInitialState};
use crate::transient_timing::TransientTiming;

#[path = "simulator_csv.rs"]
mod result_csv;
#[path = "simulator_transient_start.rs"]
mod transient_start;
#[path = "simulator_waveform.rs"]
mod waveform;
pub use result_csv::TableCsv;

/// What the engine is called, and what to look for on the path.
pub const PROGRAM: &str = "rspice";

/// The variable that says where it is, when it is not on the path.
pub const HOME_VARIABLE: &str = "TIARA_SPICE";

/// The format asked for, which every engine of this kind can write.
pub const FORMAT: &str = "csv";

static NEXT_REQUEST: AtomicU64 = AtomicU64::new(0);

/// The files of one external request. The directory is reserved atomically.
#[derive(Debug)]
struct RequestFiles {
    directory: PathBuf,
    circuit: PathBuf,
    results: PathBuf,
    separate_results: Vec<PathBuf>,
    integration_method: Option<&'static str>,
}

impl Drop for RequestFiles {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.circuit);
        let _ = std::fs::remove_file(&self.results);
        for path in &self.separate_results {
            let _ = std::fs::remove_file(path);
        }
        // Do not remove unexpected files or any other request's directory.
        let _ = std::fs::remove_dir(&self.directory);
    }
}

/// What can go wrong between the netlist and the answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// No simulator was found, so nothing could be run.
    NoSimulator,
    /// The program could not be started. The text is the system's own.
    Io(String),
    /// The circuit is incomplete, or the external program refused it.
    Refused(String),
    /// It ran and wrote something that could not be read back.
    Unreadable(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoSimulator => write!(f, "no simulator was found"),
            Self::Io(what) | Self::Refused(what) | Self::Unreadable(what) => write!(f, "{what}"),
        }
    }
}

impl std::error::Error for Error {}

/// A table of results: a column per thing measured, a row per point.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Table {
    /// What each column is - `time`, `V(1)`, `I(R1)`.
    pub columns: Vec<String>,
    /// The rows, each as long as [`Self::columns`].
    pub rows: Vec<Vec<f64>>,
}

/// A batch can stop at an exact transfer null after exporting its earlier points.
pub(crate) struct NoiseSamples {
    pub(crate) table: Table,
    pub(crate) transfer_null: Option<usize>,
}

impl Table {
    /// One column by name.
    #[must_use]
    pub fn column(&self, named: &str) -> Option<Vec<f64>> {
        let at = self.columns.iter().position(|it| it == named)?;
        Some(
            self.rows
                .iter()
                .filter_map(|row| row.get(at).copied())
                .collect(),
        )
    }

    /// Whether anything was measured.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}

/// A simulator that is run as a program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Simulator {
    /// The program itself.
    pub program: PathBuf,
}

impl Simulator {
    /// The simulator this machine has, if it has one.
    ///
    /// Try the explicit override, the application directory, then PATH.
    #[must_use]
    pub fn found() -> Option<Self> {
        for path in candidates() {
            if path.is_file() {
                return Some(Self { program: path });
            }
        }
        // On the path, which `Command` will resolve for us. There is no way
        // to ask without running it, so this is checked by asking it for
        // its version.
        let named = PathBuf::from(with_extension(PROGRAM));
        Self { program: named }.answers().then(|| Self {
            program: PathBuf::from(with_extension(PROGRAM)),
        })
    }

    /// Whether the program is there and answers.
    #[must_use]
    pub fn answers(&self) -> bool {
        Command::new(&self.program)
            .arg("--version")
            .output()
            .is_ok_and(|done| done.status.success())
    }

    /// Asks it whether a netlist makes sense, without simulating it.
    ///
    /// # Errors
    ///
    /// [`Error::Io`] if it cannot be run, and [`Error::Refused`] with what
    /// it said if it does not like the circuit.
    pub fn check(&self, netlist: &Netlist) -> Result<(), Error> {
        if let Some((state, _)) = transient_start::request(netlist) {
            let (request, initial) = transient_start::prepare(netlist, state)?;
            self.check_deck(&request)?;
            if let Some(initial) = initial {
                self.check_deck(&initial.deck)?;
            }
            return Ok(());
        }
        self.check_deck(netlist)
    }

    fn check_deck(&self, netlist: &Netlist) -> Result<(), Error> {
        let written = write_beside_nothing(netlist)?;
        let done = Command::new(&self.program)
            .arg("check")
            .arg(&written.circuit)
            .output()
            .map_err(|error| Error::Io(error.to_string()))?;

        if done.status.success() {
            return Ok(());
        }
        Err(Error::Refused(said(&done.stderr, &done.stdout)))
    }

    /// Runs a netlist and reads the table back.
    ///
    /// # Errors
    ///
    /// [`Error::Io`] if it cannot be run, [`Error::Refused`] if it will not
    /// simulate the circuit, and [`Error::Unreadable`] if what it wrote is
    /// not a table.
    pub fn run(&self, netlist: &Netlist) -> Result<Table, Error> {
        if let Some(Analysis::TransientConfigured {
            step,
            start,
            stop,
            max_step: Some(max_step),
            initial_state,
            integration,
        }) = &netlist.asking
        {
            let time = |value: &str| {
                crate::expression::evaluate(value).map_err(|error| {
                    Error::Refused(format!("Invalid transient time {value:?}: {error}"))
                })
            };
            let (output_interval, display_start, final_time, ceiling) =
                (time(step)?, time(start)?, time(stop)?, time(max_step)?);
            let timing = TransientTiming::new(output_interval, display_start, final_time, ceiling)
                .map_err(Error::Refused)?;
            // RSpice requires positive TSTEP even when TIARA displays every
            // accepted sample without an output grid.
            let print_step = if output_interval == 0.0 {
                ceiling.min(final_time)
            } else {
                output_interval
            };
            // Read the full range before filtering or interpolating.
            let request = netlist.clone().asking_for(Analysis::TransientConfigured {
                step: print_step.to_string(),
                stop: final_time.to_string(),
                start: "0".into(),
                // A step longer than the entire run cannot bind. Passing that
                // value to the CLI can suppress early source breakpoints.
                // Keep the user's limit in the original request and timing checks.
                max_step: (ceiling <= final_time).then(|| ceiling.to_string()),
                initial_state: *initial_state,
                integration: *integration,
            });
            let mut table = self.run_transient_deck(&request, *initial_state, true)?;
            let incoming = waveform::publish_edges(self, &request, &mut table)?;
            return timing
                .sample_with_edges(table, &incoming)
                .map_err(Error::Unreadable);
        }
        if let Some((state, start)) = transient_start::request(netlist) {
            let include_zero = crate::expression::evaluate(start).is_ok_and(|at| at == 0.0);
            let mut table = self.run_transient_deck(netlist, state, include_zero)?;
            waveform::publish_edges(self, netlist, &mut table)?;
            return Ok(table);
        }
        self.run_deck(netlist)
    }

    fn run_transient_deck(
        &self,
        netlist: &Netlist,
        state: TransientInitialState,
        include_zero: bool,
    ) -> Result<Table, Error> {
        let (mut request, initial) = transient_start::prepare(netlist, state)?;
        let Some(initial) = initial else {
            return self.run_deck(&request);
        };
        let solve_initial = || {
            self.run_deck(&initial.deck)
                .map_err(|why| initial.could_not_solve(why))
        };
        let bias_sample = if let Some(bias) = &initial.bias {
            external_integration(&request)?;
            let fixed = solve_initial()?;
            bias.seed(&mut request, &fixed)?;
            Some(fixed)
        } else {
            None
        };
        let mut table = self.run_deck(&request)?;
        if include_zero {
            let fixed = bias_sample.map_or_else(solve_initial, Ok)?;
            initial.replace_first_sample(&mut table, &fixed)?;
        }
        Ok(table)
    }

    fn run_deck(&self, netlist: &Netlist) -> Result<Table, Error> {
        let written = write_beside_nothing(netlist)?;
        self.run_written(&written)?;
        if matches!(netlist.asking, Some(Analysis::OperatingPoint)) {
            read_csv(&written.results, operating_point_of)
        } else {
            read_table(&written.results)
        }
    }

    /// Runs one deck containing an AC directive at each exact frequency.
    ///
    /// # Errors
    /// Reports invalid requests, simulator failures, and missing or incorrect sample files.
    pub fn run_ac_grid(&self, netlist: &Netlist, frequencies: &[f64]) -> Result<Table, Error> {
        let mut deck = netlist.clone();
        // TIARA scalar sources drive AC with their value when no AC clause was provided.
        // Make that excitation explicit for engines using ordinary SPICE defaults.
        for line in &mut deck.lines {
            if let Ok(source) = crate::independent_source::read(line)
                && !source.explicit_ac
                && source.waveform.is_none()
            {
                let (_, end) = crate::independent_source::source_fields(line);
                line.insert_str(
                    end,
                    &format!(" AC {:e} {:e}", source.magnitude, source.phase),
                );
            }
        }
        self.run_excited_ac_grid(deck, frequencies)
    }

    /// Preserve explicitly prepared excitations, including silent bias sources.
    pub(crate) fn run_excited_ac_grid(
        &self,
        mut deck: Netlist,
        frequencies: &[f64],
    ) -> Result<Table, Error> {
        if !deck.wanting.is_empty() {
            return Err(Error::Refused(deck.wanting.join("\n")));
        }
        if frequencies.is_empty()
            || frequencies
                .iter()
                .any(|frequency| !frequency.is_finite() || *frequency <= 0.0)
            || frequencies.windows(2).any(|pair| pair[0] >= pair[1])
        {
            return Err(Error::Refused(
                "The AC grid must have positive, distinct and increasing frequencies.".into(),
            ));
        }
        deck.asking = None;
        deck.lines.extend(
            frequencies
                .iter()
                .map(|frequency| format!(".AC LIN 1 {frequency:e} {frequency:e}")),
        );
        let mut written = write_beside_nothing(&deck)?;
        let count = frequencies.len();
        if count > 1 {
            written.separate_results = (1..=count)
                .map(|index| {
                    written
                        .results
                        .with_extension(format!("ac-{index:03}.{FORMAT}"))
                })
                .collect();
        }
        self.run_written(&written)?;
        let paths = if count == 1 {
            std::slice::from_ref(&written.results)
        } else {
            &written.separate_results
        };
        read_ac_grid(paths, frequencies)
    }

    /// Reads the completed CSV tables from a deck of one-point noise directives.
    pub(crate) fn run_noise_samples(
        &self,
        netlist: &Netlist,
        frequencies: &[f64],
    ) -> Result<NoiseSamples, Error> {
        let count = frequencies.len();
        if count == 0 {
            return Err(Error::Unreadable("No noise points were requested.".into()));
        }
        let mut written = write_beside_nothing(netlist)?;
        if count > 1 {
            written.separate_results = (1..=count)
                .map(|index| {
                    written
                        .results
                        .with_extension(format!("noise-{index:03}.{FORMAT}"))
                })
                .collect();
        }
        let transfer_null = match self.run_written(&written) {
            Ok(()) => None,
            Err(error) => Some(noise_transfer_null(&error, frequencies).ok_or(error)?),
        };
        let paths = if count == 1 {
            std::slice::from_ref(&written.results)
        } else {
            &written.separate_results
        };
        let table = read_noise_prefix(&paths[..transfer_null.unwrap_or(count)])?;
        Ok(NoiseSamples {
            table,
            transfer_null,
        })
    }

    fn run_written(&self, written: &RequestFiles) -> Result<(), Error> {
        let mut command = Command::new(&self.program);
        command
            .arg("run")
            .arg(&written.circuit)
            .arg("--output")
            .arg(&written.results)
            .arg("--format")
            .arg(FORMAT);
        if let Some(method) = written.integration_method {
            command.arg("--integration-method").arg(method);
        }
        let done = command
            .output()
            .map_err(|error| Error::Io(error.to_string()))?;

        if !done.status.success() {
            return Err(Error::Refused(said(&done.stderr, &done.stdout)));
        }

        Ok(())
    }
}

fn noise_transfer_null(error: &Error, frequencies: &[f64]) -> Option<usize> {
    let Error::Refused(details) = error else {
        return None;
    };
    let mut errors = details.lines().filter(|line| line.starts_with("Error:"));
    let diagnostic = errors
        .next()?
        .strip_prefix("Error: Circuit error: Input-referred noise is undefined for '")?;
    if errors.next().is_some() {
        return None;
    }
    let (_, point) = diagnostic.rsplit_once("' at ")?;
    let frequency = point.strip_suffix(" Hz because the physical input-to-output transfer is zero while output noise is positive")?.parse::<f64>().ok()?;
    frequencies
        .iter()
        .position(|sample| sample.to_bits() == frequency.to_bits())
}

fn read_noise_prefix(paths: &[PathBuf]) -> Result<Table, Error> {
    let Some((first, rest)) = paths.split_first() else {
        return Ok(Table::default());
    };
    let mut result = read_one_noise_sample(first)?;
    for path in rest {
        let point = read_one_noise_sample(path)?;
        if point.columns != result.columns {
            return Err(Error::Unreadable(
                "The simulator changed columns between noise points.".into(),
            ));
        }
        result.rows.extend(point.rows);
    }
    Ok(result)
}

fn read_ac_grid(paths: &[PathBuf], frequencies: &[f64]) -> Result<Table, Error> {
    let mut result = Table::default();
    for (path, &frequency) in paths.iter().zip(frequencies) {
        let point = read_table(path)
            .map_err(|error| Error::Unreadable(format!("{}: {error}", path.display())))?;
        if point
            .columns
            .first()
            .is_none_or(|name| !name.eq_ignore_ascii_case("frequency"))
            || !matches!(point.rows.as_slice(), [row] if row.len() == point.columns.len()
                && row[0].to_bits() == frequency.to_bits()
                && row.iter().all(|value| value.is_finite()))
        {
            return Err(Error::Unreadable(format!(
                "{} must contain one complete AC sample at {frequency} Hz.",
                path.display()
            )));
        }
        if result.columns.is_empty() {
            if point.columns.len().saturating_mul(frequencies.len())
                > crate::run_results::MAX_TABLE_CELLS
            {
                return Err(Error::Unreadable(
                    "The external AC result exceeds the table size limit.".into(),
                ));
            }
            result.columns = point.columns;
        } else if point.columns != result.columns {
            return Err(Error::Unreadable(
                "The simulator changed columns between AC points.".into(),
            ));
        }
        result.rows.extend(point.rows);
    }
    Ok(result)
}

fn read_table(path: &Path) -> Result<Table, Error> {
    read_csv(path, table_of)
}

fn read_csv(path: &Path, parse: impl FnOnce(&str) -> Result<Table, Error>) -> Result<Table, Error> {
    let text =
        std::fs::read_to_string(path).map_err(|error| Error::Unreadable(error.to_string()))?;
    parse(&text)
}

fn read_one_noise_sample(path: &Path) -> Result<Table, Error> {
    let mut table = read_table(path)
        .map_err(|error| Error::Unreadable(format!("{}: {error}", path.display())))?;
    let [row] = table.rows.as_mut_slice() else {
        return Err(Error::Unreadable(format!(
            "{} must contain one noise sample.",
            path.display()
        )));
    };
    if table.columns == ["frequency", "onoise_spectrum"] && row.len() == 2 {
        // Newer RSpice omits the input column at an exact null. The noise
        // adapter re-solves every zero input entry on the unit-drive AC grid
        // before publication, preserving nonzero gain and undefined inputs.
        table.columns.push("inoise_spectrum".into());
        row.push(0.0);
    }
    Ok(table)
}

/// Where a simulator might be, in the order they are tried.
fn candidates() -> Vec<PathBuf> {
    let mut found = Vec::new();
    if let Some(named) = std::env::var_os(HOME_VARIABLE) {
        let named = PathBuf::from(named);
        // The variable may name the program or the folder holding it.
        found.push(named.clone());
        found.push(named.join(with_extension(PROGRAM)));
    }
    if let Ok(application) = std::env::current_exe()
        && let Some(beside) = application.parent()
    {
        found.push(beside.join(with_extension(PROGRAM)));
    }
    found
}

/// A program's name with whatever ending this system puts on one.
#[must_use]
pub fn with_extension(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_owned()
    }
}

/// Whatever the program said, preferring what it said went wrong.
fn said(stderr: &[u8], stdout: &[u8]) -> String {
    let complaint = String::from_utf8_lossy(stderr).trim().to_owned();
    if complaint.is_empty() {
        String::from_utf8_lossy(stdout).trim().to_owned()
    } else {
        complaint
    }
}

fn external_integration(netlist: &Netlist) -> Result<Option<&'static str>, Error> {
    use tiara_circuit::schematic_file::TransientIntegrationMethod::{Gear, Trapezoidal};
    let Some(integration) = netlist
        .asking
        .as_ref()
        .and_then(crate::spice_netlist::Analysis::transient_integration)
    else {
        return Ok(None);
    };
    integration.validate().map_err(Error::Refused)?;
    // RSpice's explicit CLI override takes precedence over deck options.
    // First order is backward Euler in both TIARA method families.
    match (integration.method, integration.order) {
        (_, 1) => Ok(Some("euler")),
        (Trapezoidal, 2) => Ok(Some("trap")),
        (Gear, 2) => Ok(Some("gear")),
        _ => Err(Error::Refused(format!(
            "{integration} has no verified external simulator mapping."
        ))),
    }
}

/// Writes a netlist somewhere the simulator can read it.
fn write_beside_nothing(netlist: &Netlist) -> Result<RequestFiles, Error> {
    let mut translated = external_nodesets(netlist)?;
    for (index, line) in netlist.lines.iter().enumerate() {
        let mut words = line.split_whitespace();
        if let Some(name) = words.next() {
            if name.eq_ignore_ascii_case(crate::spice_netlist::NATIVE_INITIAL_VOLTAGE) {
                let device = words.next().unwrap_or(name);
                return Err(Error::Refused(format!(
                    "{device}: its startup voltage constraint has no verified external simulator mapping."
                )));
            }
            if let Some(shape) = waveform::native_shape(line) {
                let replacement = waveform::translate(netlist, line, name, shape)?;
                translated.get_or_insert_with(|| netlist.clone()).lines[index] = replacement;
            }
        }
    }
    write_to_directory(
        &std::env::temp_dir(),
        translated.as_ref().unwrap_or(netlist),
    )
}

fn external_nodesets(netlist: &Netlist) -> Result<Option<Netlist>, Error> {
    let use_hints = transient_start::request(netlist)
        .is_none_or(|(state, _)| state == TransientInitialState::OperatingPoint);
    let mut translated = None;
    let mut nodesets = Vec::new();
    for (index, line) in netlist.lines.iter().enumerate() {
        let mut words = line.split_whitespace();
        if !words
            .next()
            .is_some_and(|word| word.eq_ignore_ascii_case(NATIVE_NODESET))
        {
            continue;
        }
        let name = words.next().unwrap_or(NATIVE_NODESET);
        let words = line.split_whitespace().collect::<Vec<_>>();
        if let Some(mut hint) = VoltagePreset::read(&words, line, NATIVE_NODESET)
            .map_err(|why| Error::Refused(format!("{name}: invalid Nodeset hint ({why})")))?
        {
            translated.get_or_insert_with(|| netlist.clone()).lines[index].clear();
            hint.normalize_spice_nodes();
            nodesets.push(hint);
        }
    }
    if let Some(deck) = &mut translated
        && use_hints
    {
        for hint in
            VoltageForest::independent(&nodesets).map_err(|why| Error::Refused(why.to_string()))?
        {
            let VoltagePreset {
                from, to, volts, ..
            } = hint;
            let target = if to == GROUND {
                from.clone()
            } else {
                format!("{from},{to}")
            };
            deck.lines.push(format!(".NODESET V({target})={volts:e}"));
        }
    }
    Ok(translated)
}

fn write_to_directory(directory: &Path, netlist: &Netlist) -> Result<RequestFiles, Error> {
    let integration_method = external_integration(netlist)?;
    if !netlist.wanting.is_empty() {
        return Err(Error::Refused(netlist.wanting.join("\n")));
    }
    let written = loop {
        let sequence = NEXT_REQUEST.fetch_add(1, Ordering::Relaxed);
        let name = format!("tiara-{}-{sequence}", std::process::id());
        let reserved = directory.join(name);
        match std::fs::create_dir(&reserved) {
            Ok(()) => {
                break RequestFiles {
                    circuit: reserved.join("circuit.cir"),
                    results: reserved.join(format!("circuit.{FORMAT}")),
                    directory: reserved,
                    separate_results: Vec::new(),
                    integration_method,
                };
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(Error::Io(error.to_string())),
        }
    };
    std::fs::write(
        &written.circuit,
        netlist.simulator_text().map_err(Error::Refused)?,
    )
    .map_err(|error| Error::Io(error.to_string()))?;
    Ok(written)
}

/// A table out of what the simulator wrote.
///
/// # Errors
///
/// [`Error::Unreadable`] if there is no header row.
pub fn table_of(text: &str) -> Result<Table, Error> {
    tiara_format_ports::Import::import(&TableCsv, text.as_bytes())
}

fn operating_point_of(text: &str) -> Result<Table, Error> {
    let mut lines = csv_without_layout(text)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty());
    if !lines
        .next()
        .is_some_and(|header| header.eq_ignore_ascii_case("signal,value"))
    {
        return table_of(text);
    }
    let mut columns = Vec::new();
    let mut row = Vec::new();
    let mut seen = BTreeSet::new();
    for line in lines {
        let invalid = || Error::Unreadable(format!("Invalid operating-point result row {line:?}."));
        let (signal, value) = line.rsplit_once(',').ok_or_else(invalid)?;
        let signal = signal.trim();
        let signal = if let Some(quoted) = signal.strip_prefix('"') {
            quoted.strip_suffix('"').ok_or_else(invalid)?
        } else {
            if signal.contains([',', '"']) {
                return Err(invalid());
            }
            signal
        };
        let value = value.trim().parse::<f64>().map_err(|_| invalid())?;
        if signal.is_empty() || !value.is_finite() || !seen.insert(signal.to_ascii_lowercase()) {
            return Err(invalid());
        }
        columns.push(signal.to_owned());
        row.push(value);
    }
    if row.is_empty() {
        return Err(Error::Unreadable(
            "The simulator wrote no operating-point signals.".into(),
        ));
    }
    Ok(Table {
        columns,
        rows: vec![row],
    })
}

fn csv_without_layout(text: &str) -> &str {
    // RSpice adds a final record describing the physical columns. The
    // coordinate and numeric signal cells still use the ordinary CSV layout.
    let Some((data, last)) = text.trim_end().rsplit_once('\n') else {
        return text;
    };
    if last.starts_with("# RSpiceTableLayoutV1,") || last.starts_with("# RSpiceTableLayoutV2,") {
        data
    } else {
        text
    }
}

/// Everything a run wants, gathered in one place.
///
/// The netlist it would be given and what is missing from it, so that the
/// interface can say why a circuit cannot be simulated without running
/// anything.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Readiness {
    /// Whether a simulator was found at all.
    pub have_a_simulator: bool,
    /// What the netlist is short of. See [`Netlist::wanting`].
    pub wanting: Vec<String>,
}

impl Readiness {
    /// Whether a run could be attempted.
    #[must_use]
    pub const fn can_run(&self) -> bool {
        self.have_a_simulator && self.wanting.is_empty()
    }

    /// Why not, in one line, for the status bar.
    #[must_use]
    pub fn why_not(&self) -> Option<String> {
        if !self.have_a_simulator {
            return Some("no simulator was found".to_owned());
        }
        let first = self.wanting.first()?;
        Some(match self.wanting.len() {
            1 => first.clone(),
            more => format!("{first}, and {} more", more - 1),
        })
    }
}

/// What stands between a circuit and a run.
#[must_use]
pub fn readiness(netlist: &Netlist, simulator: Option<&Simulator>) -> Readiness {
    Readiness {
        have_a_simulator: simulator.is_some(),
        wanting: netlist.wanting.clone(),
    }
}

/// The columns of a table, as a name to its numbers.
#[must_use]
pub fn by_name(table: &Table) -> BTreeMap<String, Vec<f64>> {
    table
        .columns
        .iter()
        .filter_map(|name| table.column(name).map(|values| (name.clone(), values)))
        .collect()
}

#[cfg(test)]
#[path = "simulator_tests.rs"]
mod simulator_tests;
