//! How a circuit answers at each of a run of frequencies.
//!
//! The same modified nodal analysis as [`crate::dc_solver`], in complex
//! numbers: a resistor is itself, a capacitor is `jwC`, an inductor is
//! `1/(jwL)`. Each frequency is its own matrix, solved the same way, and
//! the answer at each node is a size and an angle - which is what a Bode
//! plot draws.
//!
//! Independent voltage and current sources use their declared AC magnitude
//! and phase. A source without an AC field uses its own scalar value, which
//! preserves the port's netlist convention.
//!
//! Only what a sweep needs is implemented here, arithmetic included: there
//! is no general complex type and no dependency for one.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::dc_solver::{Error, Part, ends_of, nodes_of, read_netlist};
use crate::independent_source::{Waveform, read};
use crate::simulator::Table;
use crate::spice_netlist::{GROUND, Netlist, Sweep};

#[path = "ac_transfer.rs"]
mod transfer;
pub use transfer::voltage_transfer;

/// A number with a real and an imaginary part.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Complex {
    real: f64,
    imaginary: f64,
}

#[derive(Debug, Default)]
struct Excitations {
    voltages: Vec<Complex>,
    currents: Vec<Complex>,
}

impl Complex {
    const ZERO: Self = Self {
        real: 0.0,
        imaginary: 0.0,
    };

    const fn of(real: f64) -> Self {
        Self {
            real,
            imaginary: 0.0,
        }
    }

    fn polar(magnitude: f64, phase: f64) -> Self {
        if magnitude == 0.0 {
            return Self::ZERO;
        }
        let (sine, cosine) = phase.rem_euclid(360.0).to_radians().sin_cos();
        Self {
            real: magnitude * cosine,
            imaginary: magnitude * sine,
        }
    }

    const fn plus(self, other: Self) -> Self {
        Self {
            real: self.real + other.real,
            imaginary: self.imaginary + other.imaginary,
        }
    }

    const fn minus(self, other: Self) -> Self {
        Self {
            real: self.real - other.real,
            imaginary: self.imaginary - other.imaginary,
        }
    }

    fn times(self, other: Self) -> Self {
        Self {
            real: self
                .real
                .mul_add(other.real, -(self.imaginary * other.imaginary)),
            imaginary: self
                .real
                .mul_add(other.imaginary, self.imaginary * other.real),
        }
    }

    fn over(self, other: Self) -> Self {
        let below = other
            .real
            .mul_add(other.real, other.imaginary * other.imaginary);
        if below == 0.0 {
            return Self::ZERO;
        }
        Self {
            real: self
                .real
                .mul_add(other.real, self.imaginary * other.imaginary)
                / below,
            imaginary: self
                .imaginary
                .mul_add(other.real, -(self.real * other.imaginary))
                / below,
        }
    }

    fn size(self) -> f64 {
        self.real.hypot(self.imaginary)
    }

    /// The angle in degrees, which is what a Bode plot shows.
    fn angle(self) -> f64 {
        self.imaginary.atan2(self.real).to_degrees()
    }
}

/// Sweeps a circuit over frequency.
///
/// The answer carries a size and an angle per node - `V(2)` and `P(2)` -
/// so an amplitude plot and a phase plot are both drawn from it.
///
/// # Errors
///
/// The same as [`crate::dc_solver::operating_point`], and
/// [`Error::DoesNotSettle`] where the sweep itself makes no sense.
pub fn ac_sweep(
    netlist: &Netlist,
    sweep: Sweep,
    points: u32,
    from: f64,
    to: f64,
) -> Result<Table, Error> {
    solve_frequencies(netlist, sweep, points, from, to, false)
}

/// Solves an explicitly sampled AC frequency grid in hertz.
/// # Errors
/// Reports an invalid grid or the same circuit failures as an AC sweep.
pub fn ac_sweep_at(netlist: &Netlist, grid: &[f64]) -> Result<Table, Error> {
    if grid.is_empty()
        || grid
            .iter()
            .any(|frequency| !frequency.is_finite() || *frequency <= 0.0)
        || grid.windows(2).any(|pair| pair[0] >= pair[1])
    {
        return Err(Error::DoesNotSettle);
    }
    solve_grid(netlist, grid, false)
}

/// Solves one AC frequency and reports voltage-branch currents.
///
/// The result includes the zero-volt branches used by ammeters.
/// Currents are RMS, positive from the card's first terminal to its second.
///
/// # Errors
/// Reports the same failures as an AC sweep.
pub fn ac_nodal(netlist: &Netlist, frequency: f64) -> Result<Table, Error> {
    solve_frequencies(netlist, Sweep::Linear, 1, frequency, frequency, true)
}

/// Resolves the shared frequency of draft sinusoidal generators and supplies
/// their RMS cosine-basis AC fields when the cards have no explicit AC fields.
///
/// # Errors
/// Names invalid, nonharmonic or conflicting generators.
pub fn prepare_harmonic_sources(netlist: &mut Netlist) -> Result<f64, String> {
    let mut frequency = None;
    for line in &mut netlist.lines {
        let Some(name) = line.split_whitespace().next() else {
            continue;
        };
        if !name.starts_with(['V', 'v', 'I', 'i']) {
            continue;
        }
        let source = read(line).map_err(|why| why.to_string())?;
        let (rms, phase) = match source.waveform {
            Some(Waveform::Sinusoidal(tone)) => {
                let (hertz, amplitude, phase) = tone
                    .harmonic()
                    .ok_or_else(|| format!("{name}: delayed or damped sinusoidal generator."))?;
                if amplitude != 0.0 || source.magnitude != 0.0 {
                    if frequency.is_some_and(|first: f64| first.to_bits() != hertz.to_bits()) {
                        return Err(format!(
                            "{name}: generator frequency differs from the preceding AC generators."
                        ));
                    }
                    frequency = Some(hertz);
                }
                (
                    amplitude * std::f64::consts::FRAC_1_SQRT_2,
                    phase.to_degrees() - 90.0,
                )
            }
            Some(_) => return Err(format!("{name}: the generator is not sinusoidal.")),
            None => (0.0, 0.0),
        };
        if !source.explicit_ac {
            let (_, end) = crate::independent_source::source_fields(line);
            let mut clause = String::new();
            let _ = write!(clause, " AC {rms:e} {phase:e} ");
            line.insert_str(end, &clause);
        }
    }
    frequency
        .ok_or_else(|| "Phasor Diagram needs a sinusoidal generator with a saved frequency.".into())
}

/// Voltage-card names in modified nodal branch order.
pub fn voltage_branches(netlist: &Netlist) -> impl Iterator<Item = &str> {
    netlist
        .lines
        .iter()
        .filter_map(|line| line.split_whitespace().next())
        .filter(|name| name.starts_with(['V', 'v']))
}

fn solve_frequencies(
    netlist: &Netlist,
    sweep: Sweep,
    points: u32,
    from: f64,
    to: f64,
    include_currents: bool,
) -> Result<Table, Error> {
    let sensible = from.is_finite() && to.is_finite() && from > 0.0 && to >= from && points > 0;
    if !sensible {
        return Err(Error::DoesNotSettle);
    }
    solve_grid(
        netlist,
        &frequencies(sweep, points, from, to),
        include_currents,
    )
}

pub(crate) fn solve_grid(
    netlist: &Netlist,
    grid: &[f64],
    include_currents: bool,
) -> Result<Table, Error> {
    if crate::parallel::cancelled() {
        return Err(Error::Cancelled);
    }
    // Solve nonlinear input loads once at the DC operating point, before
    // evaluating any frequencies. The original source cards still drive AC.
    if let Some(model) = crate::editable_netlist::schematic_models(netlist)? {
        return model.schematic_ac(grid, include_currents);
    }
    let parts = crate::dc_solver::small_signal_parts(netlist)?;
    let driving = driving(&netlist.lines)?;
    let labels = crate::linear::labels(&parts);
    let linear = crate::linear::Linear::new(&parts, &labels, false)?;
    let sources = phasors(&parts, &labels, &driving)?;
    // Both solvers use nodes_of's ordinals. Share one column layout across
    // all workers, and only build the fallback matrix index if needed.
    let fallback = std::sync::LazyLock::new(|| nodes_of(&parts));
    let names = linear.as_ref().map_or_else(
        || {
            let mut names = vec![""; fallback.len()];
            for (name, &index) in fallback.iter() {
                names[index] = name;
            }
            names
        },
        |model| model.nodes.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    let mut columns = vec!["frequency".to_owned()];
    for name in &names {
        columns.extend([format!("V({name})"), format!("P({name})")]);
    }
    let mut branch_count = 0;
    if include_currents {
        for name in voltage_branches(netlist) {
            columns.extend([format!("Re(I({name}))"), format!("Im(I({name}))")]);
            branch_count += 1;
        }
    }

    crate::dc_solver::check_table_size("AC", grid.len(), columns.len())?;
    let rows = crate::parallel::map_ordered(grid, |frequency| -> Result<_, Error> {
        let solution = linear
            .as_ref()
            .map(|model| linear_response(model, frequency, &sources))
            .transpose()?
            .flatten();
        let answer = match solution {
            Some(values) => values,
            None => at_frequency(&parts, &driving, frequency, &fallback)?,
        };
        let mut row = Vec::with_capacity(columns.len());
        row.push(frequency);
        let (voltages, currents) = answer.split_at(names.len());
        for value in voltages {
            row.push(value.size());
            row.push(value.angle());
        }
        for value in currents.iter().take(branch_count) {
            row.extend([value.real, value.imaginary]);
        }
        Ok(row)
    })?;

    Ok(Table { columns, rows })
}

/// The frequencies a sweep visits.
///
/// A linear sweep spreads its points evenly. A logarithmic one puts that
/// many in each decade or octave, which is how a Bode plot is drawn and why
/// the count means something different there.
#[must_use]
pub fn frequencies(sweep: Sweep, points: u32, from: f64, to: f64) -> Vec<f64> {
    let count = points.max(1);
    match sweep {
        Sweep::Linear => {
            // One point, or a range of none, is one frequency.
            if count == 1 || (to - from).abs() < f64::EPSILON {
                return vec![from];
            }
            let step = (to - from) / f64::from(count - 1);
            (0..count)
                .map(|at| f64::from(at).mul_add(step, from))
                .collect()
        }
        Sweep::Decade | Sweep::Octave => {
            let per = if matches!(sweep, Sweep::Decade) {
                10.0_f64
            } else {
                2.0_f64
            };
            let spans = (to / from).log(per);
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a sweep of four thousand million points is never asked for"
            )]
            let total = (spans * f64::from(count)).round().max(1.0) as u32;
            (0..=total)
                .map(|at| from * per.powf(f64::from(at) / f64::from(count)))
                .collect()
        }
    }
}

/// The generator and its cosine phase in degrees when the deck has a single
/// active independent AC source.
#[must_use]
pub fn single_ac_reference(netlist: &Netlist) -> Option<(&str, f64)> {
    let mut reference = None;
    for line in &netlist.lines {
        let Some(name) = line.split_whitespace().next() else {
            continue;
        };
        if !matches!(
            name.as_bytes().first().map(u8::to_ascii_uppercase),
            Some(b'V' | b'I')
        ) {
            continue;
        }
        let source = crate::independent_source::read(line).ok()?;
        if source.magnitude == 0.0 {
            continue;
        }
        if reference.is_some() {
            return None;
        }
        let sign_phase = if source.magnitude < 0.0 { 180.0 } else { 0.0 };
        reference = Some((name, source.phase.rem_euclid(360.0) + sign_phase));
    }
    reference
}

pub(crate) fn source_phasor(
    source: &crate::independent_source::Excitation,
) -> tiara_spice::Complex64 {
    let phasor = Complex::polar(source.magnitude, source.phase);
    tiara_spice::Complex64::new(phasor.real, phasor.imaginary)
}

/// Independent sources in device order, using the same scalar fallback and
/// cosine phase convention for both linear and biased AC analyses.
pub(crate) fn named_drives(lines: &[String]) -> Result<Vec<(&str, tiara_spice::Complex64)>, Error> {
    let mut drives = Vec::new();
    for line in lines {
        let Some(name) = line.split_whitespace().next() else {
            continue;
        };
        if name.starts_with(['V', 'v', 'I', 'i']) {
            let source = read(line)?;
            drives.push((name, source_phasor(&source)));
        }
    }
    Ok(drives)
}

fn driving(lines: &[String]) -> Result<Excitations, Error> {
    let mut found = Excitations::default();
    for (name, value) in named_drives(lines)? {
        let excitation = Complex {
            real: value.re,
            imaginary: value.im,
        };
        if name.starts_with(['V', 'v']) {
            found.voltages.push(excitation);
        } else {
            found.currents.push(excitation);
        }
    }
    Ok(found)
}

// TIARA already supplies RMS values. A linear solve preserves the amplitude
// convention of its input, so no peak-to-RMS conversion belongs here.
fn phasors<'a>(
    parts: &[Part],
    labels: &'a [String],
    driving: &Excitations,
) -> Result<Vec<(&'a str, tiara_spice::Complex64)>, Error> {
    let mut voltages = driving.voltages.iter();
    let mut currents = driving.currents.iter();
    let mut sources = Vec::new();
    for (part, name) in parts.iter().zip(labels) {
        let value = match part {
            Part::Voltage { .. } => voltages.next(),
            Part::Current { .. } => currents.next(),
            _ => continue,
        }
        .ok_or(Error::DoesNotSettle)?;
        sources.push((
            name.as_str(),
            tiara_spice::Complex64::new(value.real, value.imaginary),
        ));
    }
    Ok(sources)
}

fn linear_response(
    model: &crate::linear::Linear<'_>,
    frequency: f64,
    sources: &[(&str, tiara_spice::Complex64)],
) -> Result<Option<Vec<Complex>>, Error> {
    let point = match model.circuit.ac(frequency, sources) {
        Ok(point) => point,
        // Small-signal bias checks can reject an AC-only connection, e.g.
        // a capacitive divider. Let the frequency-domain matrix decide.
        Err(tiara_spice::Error::Singular(_)) => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let answer = model
        .values(&point)?
        .into_iter()
        .map(|value| Complex {
            real: value.re,
            imaginary: value.im,
        })
        .collect();
    Ok(Some(answer))
}

/// One frequency in the same node order as the linear model.
fn at_frequency(
    parts: &[Part],
    driving: &Excitations,
    frequency: f64,
    nodes: &BTreeMap<String, usize>,
) -> Result<Vec<Complex>, Error> {
    if !parts.iter().flat_map(ends_of).any(|name| name == GROUND) {
        return Err(Error::NoGround);
    }

    let matrix = frequency_matrix(parts, driving, frequency, nodes)?;
    let size = matrix.len();
    eliminate(matrix, size)
}

fn frequency_matrix(
    parts: &[Part],
    driving: &Excitations,
    frequency: f64,
    nodes: &BTreeMap<String, usize>,
) -> Result<Vec<Vec<Complex>>, Error> {
    let sources = parts
        .iter()
        .filter(|part| matches!(part, Part::Voltage { .. } | Part::Vcvs { .. }))
        .count();
    let size = nodes.len() + sources;
    if size == 0 {
        return Err(Error::DoesNotSettle);
    }

    crate::dc_solver::check_dense_size(size)?;
    let mut matrix = vec![vec![Complex::ZERO; size + 1]; size];
    let angular = std::f64::consts::TAU * frequency;

    for part in parts {
        if let Part::Vccs {
            from,
            to,
            sense_from,
            sense_to,
            gain,
        } = part
        {
            for (output, sign) in [(from, 1.0), (to, -1.0)] {
                let Some(&row) = nodes.get(output) else {
                    continue;
                };
                for (input, value) in [(sense_from, sign * gain), (sense_to, -sign * gain)] {
                    if let Some(&column) = nodes.get(input) {
                        matrix[row][column].real += value;
                    } else if input != GROUND {
                        return Err(Error::Unreadable(format!(
                            "Unconnected AC control node {input}"
                        )));
                    }
                }
            }
            continue;
        }
        if matches!(part, Part::Vcvs { .. }) {
            continue;
        }
        let Some(admittance) = ac_admittance(part, angular)? else {
            continue;
        };
        stamp_admittance(part, admittance, nodes, &mut matrix);
    }

    stamp_voltage_sources(parts, &driving.voltages, nodes, size, &mut matrix)?;
    stamp_current_sources(parts, &driving.currents, nodes, size, &mut matrix)?;
    Ok(matrix)
}

fn ac_admittance(part: &Part, angular: f64) -> Result<Option<Complex>, Error> {
    match part {
        Part::Resistor { ohms, .. } => {
            if *ohms == 0.0 {
                return Err(Error::DoesNotSettle);
            }
            Ok(Some(Complex::of(1.0 / ohms)))
        }
        Part::Capacitor { farads, .. } => Ok(Some(Complex {
            real: 0.0,
            imaginary: angular * farads,
        })),
        Part::Inductor { henries, .. } => {
            if angular * henries == 0.0 {
                return Err(Error::DoesNotSettle);
            }
            Ok(Some(Complex {
                real: 0.0,
                imaginary: -1.0 / (angular * henries),
            }))
        }
        // Sources do not add a passive admittance.
        Part::Current { .. } | Part::Voltage { .. } => Ok(None),
        Part::Diode { .. } => Err(Error::Beyond("a diode".to_owned())),
        Part::Transistor { .. } => Err(Error::Beyond("a transistor".to_owned())),
        Part::Vccs { .. } | Part::Vcvs { .. } => {
            Err(Error::Beyond("a controlled source".to_owned()))
        }
    }
}

fn stamp_admittance(
    part: &Part,
    admittance: Complex,
    nodes: &BTreeMap<String, usize>,
    matrix: &mut [Vec<Complex>],
) {
    let [from, to] = ends_of(part);
    stamp_two_terminal(
        [nodes.get(from).copied(), nodes.get(to).copied()],
        admittance,
        matrix,
    );
}

fn stamp_two_terminal(
    [a, b]: [Option<usize>; 2],
    admittance: Complex,
    matrix: &mut [Vec<Complex>],
) {
    if let Some(a) = a {
        matrix[a][a] = matrix[a][a].plus(admittance);
    }
    if let Some(b) = b {
        matrix[b][b] = matrix[b][b].plus(admittance);
    }
    if let (Some(a), Some(b)) = (a, b) {
        matrix[a][b] = matrix[a][b].minus(admittance);
        matrix[b][a] = matrix[b][a].minus(admittance);
    }
}

#[path = "port_impedance.rs"]
mod port_impedance;
pub use port_impedance::{ComplexQuantity, ImpedanceNetwork, PortImpedance};

fn stamp_voltage_sources(
    parts: &[Part],
    driving: &[Complex],
    nodes: &BTreeMap<String, usize>,
    size: usize,
    matrix: &mut [Vec<Complex>],
) -> Result<(), Error> {
    for (which, part) in parts
        .iter()
        .filter(|part| matches!(part, Part::Voltage { .. }))
        .chain(
            parts
                .iter()
                .filter(|part| matches!(part, Part::Vcvs { .. })),
        )
        .enumerate()
    {
        let [from, to] = ends_of(part);
        let row = nodes.len() + which;
        if let Some(a) = nodes.get(from).copied() {
            matrix[row][a] = matrix[row][a].plus(Complex::of(1.0));
            matrix[a][row] = matrix[a][row].plus(Complex::of(1.0));
        }
        if let Some(b) = nodes.get(to).copied() {
            matrix[row][b] = matrix[row][b].minus(Complex::of(1.0));
            matrix[b][row] = matrix[b][row].minus(Complex::of(1.0));
        }
        if let Part::Vcvs {
            sense_from,
            sense_to,
            gain,
            ..
        } = part
        {
            if let Some(&a) = nodes.get(sense_from) {
                matrix[row][a].real -= gain;
            }
            if let Some(&b) = nodes.get(sense_to) {
                matrix[row][b].real += gain;
            }
        } else {
            matrix[row][size] = driving.get(which).copied().ok_or(Error::DoesNotSettle)?;
        }
    }
    Ok(())
}

fn stamp_current_sources(
    parts: &[Part],
    driving: &[Complex],
    nodes: &BTreeMap<String, usize>,
    size: usize,
    matrix: &mut [Vec<Complex>],
) -> Result<(), Error> {
    for (which, part) in parts
        .iter()
        .filter(|part| matches!(part, Part::Current { .. }))
        .enumerate()
    {
        let excitation = driving.get(which).copied().ok_or(Error::DoesNotSettle)?;
        let [from, to] = ends_of(part);
        // Positive current leaves the first node and enters the second.
        if let Some(from) = nodes.get(from).copied() {
            matrix[from][size] = matrix[from][size].minus(excitation);
        }
        if let Some(to) = nodes.get(to).copied() {
            matrix[to][size] = matrix[to][size].plus(excitation);
        }
    }
    Ok(())
}

/// The same elimination as the steady solver, in complex numbers.
fn eliminate(mut matrix: Vec<Vec<Complex>>, size: usize) -> Result<Vec<Complex>, Error> {
    for column in 0..size {
        let mut biggest = column;
        for row in column + 1..size {
            if matrix[row][column].size() > matrix[biggest][column].size() {
                biggest = row;
            }
        }
        matrix.swap(column, biggest);

        let pivot = matrix[column][column];
        if pivot.size() < 1e-14 {
            return Err(Error::DoesNotSettle);
        }
        for row in column + 1..size {
            let factor = matrix[row][column].over(pivot);
            if factor == Complex::ZERO {
                continue;
            }
            let (above, below) = matrix.split_at_mut(row);
            let pivot_row = &above[column];
            for (taken, cell) in below[0].iter_mut().enumerate().skip(column) {
                *cell = cell.minus(factor.times(pivot_row[taken]));
            }
        }
    }

    let mut answer = vec![Complex::ZERO; size];
    for row in (0..size).rev() {
        let mut left = matrix[row][size];
        for column in row + 1..size {
            left = left.minus(matrix[row][column].times(answer[column]));
        }
        answer[row] = left.over(matrix[row][row]);
        if !answer[row].real.is_finite() || !answer[row].imaginary.is_finite() {
            return Err(Error::DoesNotSettle);
        }
    }
    Ok(answer)
}

#[path = "ac_noise.rs"]
mod ac_noise;
pub(crate) use ac_noise::thermal_spectra;

#[cfg(test)]
#[path = "ac_solver_tests.rs"]
mod ac_solver_tests;
