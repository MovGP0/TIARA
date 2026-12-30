//! Working a circuit out as algebra rather than numbers.
//!
//! The same modified nodal analysis again, with one change: an entry in the
//! matrix is a ratio of polynomials in `s` rather than a number. A resistor
//! is `1/R`, a capacitor is `sC`, an inductor is `1/(sL)`, and eliminating
//! the matrix leaves the answer at each node as a **transfer function** -
//! what comes out over what goes in, as an expression in `s`.
//!
//! That is what `Analysis > Symbolic Analysis > Semi-symbolic AC transfer`
//! means, and the poles and zeros are simply the roots of the two halves.
//!
//! **Semi-symbolic, not fully symbolic.** The component values are numbers
//! and only `s` is carried as a symbol. Fully symbolic - `R1` and `C1` left
//! standing in the answer - wants polynomials in many symbols at once and
//! grows explosively with the size of the circuit; TINA offers both and
//! this is the half that is worth having for a circuit anyone draws.
//!
//! Storage only: a diode or a transistor has no transfer function until it
//! is linearised about an operating point, and this does not work one out,
//! so it refuses them by name.

use std::collections::BTreeMap;

use crate::dc_solver::{Error, Part, ends_of, nodes_of, read_netlist};
use crate::spice_netlist::{GROUND, Netlist};

/// A polynomial in `s`, lowest power first.
///
/// `[1.0, 2.0]` is `1 + 2s`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Polynomial(pub Vec<f64>);

impl Polynomial {
    /// The polynomial that is just this number.
    #[must_use]
    pub fn of(value: f64) -> Self {
        Self(vec![value])
    }

    /// `s` itself, times a number.
    #[must_use]
    pub fn s_times(value: f64) -> Self {
        Self(vec![0.0, value])
    }

    /// Nothing at all.
    #[must_use]
    pub const fn zero() -> Self {
        Self(Vec::new())
    }

    /// How small a coefficient has to be, beside the largest, to be
    /// nothing at all.
    ///
    /// Judged against the largest rather than against zero. Eliminating a
    /// matrix leaves dust in the high powers - a term of 1e-20 beside one
    /// of 1e-3 - and counting that dust as a real term gives an RC low
    /// pass three poles where it has one.
    const DUST: f64 = 1e-12;

    /// The largest coefficient there is.
    fn largest(&self) -> f64 {
        self.0.iter().fold(0.0_f64, |most, it| most.max(it.abs()))
    }

    /// Whether it is nothing at all.
    #[must_use]
    pub fn is_zero(&self) -> bool {
        self.largest() < 1e-300
    }

    /// Its highest power, or nothing where it is zero.
    #[must_use]
    pub fn degree(&self) -> Option<usize> {
        let dust = self.largest() * Self::DUST;
        self.0.iter().rposition(|it| it.abs() > dust)
    }

    fn plus(&self, other: &Self) -> Self {
        let mut found = vec![0.0; self.0.len().max(other.0.len())];
        for (at, value) in self.0.iter().chain(std::iter::empty()).enumerate() {
            found[at] += value;
        }
        for (at, value) in other.0.iter().enumerate() {
            found[at] += value;
        }
        Self(found)
    }

    fn minus(&self, other: &Self) -> Self {
        let mut found = vec![0.0; self.0.len().max(other.0.len())];
        for (at, value) in self.0.iter().enumerate() {
            found[at] += value;
        }
        for (at, value) in other.0.iter().enumerate() {
            found[at] -= value;
        }
        Self(found)
    }

    fn times(&self, other: &Self) -> Self {
        if self.is_zero() || other.is_zero() {
            return Self::zero();
        }
        let mut found = vec![0.0; self.0.len() + other.0.len() - 1];
        for (at, one) in self.0.iter().enumerate() {
            for (and, two) in other.0.iter().enumerate() {
                found[at + and] = one.mul_add(*two, found[at + and]);
            }
        }
        Self(found)
    }

    /// What it comes to at a value of `s`, given as a pair.
    #[must_use]
    pub fn at(&self, real: f64, imaginary: f64) -> (f64, f64) {
        let (mut sum_real, mut sum_imaginary) = (0.0_f64, 0.0_f64);
        for value in self.0.iter().rev() {
            let next_real = sum_real.mul_add(real, -(sum_imaginary * imaginary)) + value;
            let next_imaginary = sum_real.mul_add(imaginary, sum_imaginary * real);
            sum_real = next_real;
            sum_imaginary = next_imaginary;
        }
        (sum_real, sum_imaginary)
    }

    /// The same polynomial with its highest coefficient made one.
    #[must_use]
    pub fn normalised(&self) -> Self {
        let Some(top) = self.degree() else {
            return Self::zero();
        };
        let by = self.0[top];
        Self(self.0[..=top].iter().map(|it| it / by).collect())
    }
}

/// One polynomial over another.
#[derive(Debug, Clone, PartialEq)]
pub struct Ratio {
    pub above: Polynomial,
    pub below: Polynomial,
}

/// Cancels only exactly equal, finite, nonzero factors before expansion.
fn same_factor(one: &Polynomial, other: &Polynomial) -> bool {
    one == other
        && one.0.iter().all(|value| value.is_finite())
        && one.0.iter().any(|value| *value != 0.0)
}

impl Default for Ratio {
    fn default() -> Self {
        Self::zero()
    }
}

impl Ratio {
    fn known_zero(&self) -> bool {
        self.above.0.iter().all(|value| *value == 0.0) && same_factor(&self.below, &self.below)
    }
    /// Nothing at all.
    #[must_use]
    pub fn zero() -> Self {
        Self {
            above: Polynomial::zero(),
            below: Polynomial::of(1.0),
        }
    }

    /// This number.
    #[must_use]
    pub fn of(value: f64) -> Self {
        Self {
            above: Polynomial::of(value),
            below: Polynomial::of(1.0),
        }
    }

    /// Whether it is nothing at all.
    #[must_use]
    pub fn is_zero(&self) -> bool {
        self.above.is_zero()
    }

    fn plus(&self, other: &Self) -> Self {
        if self.known_zero() {
            return other.clone();
        }
        if other.known_zero() {
            return self.clone();
        }
        if same_factor(&self.below, &other.below) {
            return Self {
                above: self.above.plus(&other.above),
                below: self.below.clone(),
            };
        }
        Self {
            above: self
                .above
                .times(&other.below)
                .plus(&other.above.times(&self.below)),
            below: self.below.times(&other.below),
        }
    }

    fn minus(&self, other: &Self) -> Self {
        if other.known_zero() {
            return self.clone();
        }
        if same_factor(&self.above, &other.above) && same_factor(&self.below, &other.below) {
            return Self::zero();
        }
        if same_factor(&self.below, &other.below) {
            return Self {
                above: self.above.minus(&other.above),
                below: self.below.clone(),
            };
        }
        Self {
            above: self
                .above
                .times(&other.below)
                .minus(&other.above.times(&self.below)),
            below: self.below.times(&other.below),
        }
    }

    fn times(&self, other: &Self) -> Self {
        if self.known_zero() && same_factor(&other.below, &other.below) {
            return Self::zero();
        }
        if other.known_zero() && same_factor(&self.below, &self.below) {
            return Self::zero();
        }
        let cancel_left = same_factor(&self.above, &other.below);
        let cancel_right = same_factor(&self.below, &other.above);
        if cancel_left && cancel_right {
            return Self::of(1.0);
        }
        if cancel_left {
            return Self {
                above: other.above.clone(),
                below: self.below.clone(),
            };
        }
        if cancel_right {
            return Self {
                above: self.above.clone(),
                below: other.below.clone(),
            };
        }
        Self {
            above: self.above.times(&other.above),
            below: self.below.times(&other.below),
        }
    }

    fn over(&self, other: &Self) -> Self {
        if self.known_zero()
            && same_factor(&other.above, &other.above)
            && same_factor(&other.below, &other.below)
        {
            return Self::zero();
        }
        let cancel_above = same_factor(&self.above, &other.above);
        let cancel_below = same_factor(&self.below, &other.below);
        if cancel_above && cancel_below {
            return Self::of(1.0);
        }
        if cancel_above {
            return Self {
                above: other.below.clone(),
                below: self.below.clone(),
            };
        }
        if cancel_below {
            return Self {
                above: self.above.clone(),
                below: other.above.clone(),
            };
        }
        Self {
            above: self.above.times(&other.below),
            below: self.below.times(&other.above),
        }
    }

    /// How big it is at a value of `s`, for choosing a pivot.
    fn size_at(&self, real: f64) -> f64 {
        let (above, _) = self.above.at(real, 0.0);
        let (below, _) = self.below.at(real, 0.0);
        if below.abs() < 1e-300 {
            return f64::INFINITY;
        }
        (above / below).abs()
    }
}

/// The transfer function from a source to a node.
///
/// `V(node) / V(source)`, as a ratio of polynomials in `s`.
///
/// # Errors
///
/// [`Error::Beyond`] for a part with no transfer function of its own - a
/// diode, a transistor, a subcircuit - and [`Error::NoGround`] or
/// [`Error::DoesNotSettle`] as the other solvers give them.
pub fn transfer(netlist: &Netlist, node: &str) -> Result<Ratio, Error> {
    let parts = read_netlist(netlist)?;
    if !parts.iter().flat_map(ends_of).any(|name| name == GROUND) {
        return Err(Error::NoGround);
    }

    let nodes = nodes_of(&parts);
    let sources = parts
        .iter()
        .filter(|part| matches!(part, Part::Voltage { .. }))
        .count();
    let size = nodes.len() + sources;
    if size == 0 {
        return Err(Error::DoesNotSettle);
    }

    crate::dc_solver::check_dense_size(size)?;
    let mut matrix = vec![vec![Ratio::zero(); size + 1]; size];

    for part in &parts {
        let Some(admittance) = symbolic_admittance(part)? else {
            continue;
        };
        stamp_symbolic_admittance(part, &admittance, &nodes, &mut matrix);
    }

    // The one source drives with one, so what comes out is the transfer
    // function itself rather than a voltage.
    stamp_symbolic_voltage_sources(&parts, &nodes, size, &mut matrix);

    let answer = eliminate(matrix, size)?;
    let at = nodes
        .get(node)
        .copied()
        .ok_or_else(|| Error::Beyond(node.to_owned()))?;
    Ok(answer[at].clone())
}

fn symbolic_admittance(part: &Part) -> Result<Option<Ratio>, Error> {
    match part {
        Part::Resistor { ohms, .. } => {
            if *ohms == 0.0 {
                return Err(Error::DoesNotSettle);
            }
            Ok(Some(Ratio::of(1.0 / ohms)))
        }
        Part::Capacitor { farads, .. } => Ok(Some(Ratio {
            above: Polynomial::s_times(*farads),
            below: Polynomial::of(1.0),
        })),
        Part::Inductor { henries, .. } => Ok(Some(Ratio {
            above: Polynomial::of(1.0),
            below: Polynomial::s_times(*henries),
        })),
        Part::Current { .. } | Part::Voltage { .. } => Ok(None),
        Part::Diode { .. } => Err(Error::Beyond("a diode".to_owned())),
        Part::Transistor { .. } => Err(Error::Beyond("a transistor".to_owned())),
        Part::Vccs { .. } | Part::Vcvs { .. } => {
            Err(Error::Beyond("a controlled source".to_owned()))
        }
    }
}

fn stamp_symbolic_admittance(
    part: &Part,
    admittance: &Ratio,
    nodes: &BTreeMap<String, usize>,
    matrix: &mut [Vec<Ratio>],
) {
    let [from, to] = ends_of(part);
    let (a, b) = (nodes.get(from).copied(), nodes.get(to).copied());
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

fn stamp_symbolic_voltage_sources(
    parts: &[Part],
    nodes: &BTreeMap<String, usize>,
    size: usize,
    matrix: &mut [Vec<Ratio>],
) {
    for (which, part) in parts
        .iter()
        .filter(|part| matches!(part, Part::Voltage { .. }))
        .enumerate()
    {
        let [from, to] = ends_of(part);
        let row = nodes.len() + which;
        if let Some(a) = nodes.get(from).copied() {
            matrix[row][a] = matrix[row][a].plus(&Ratio::of(1.0));
            matrix[a][row] = matrix[a][row].plus(&Ratio::of(1.0));
        }
        if let Some(b) = nodes.get(to).copied() {
            matrix[row][b] = matrix[row][b].minus(&Ratio::of(1.0));
            matrix[b][row] = matrix[b][row].minus(&Ratio::of(1.0));
        }
        matrix[row][size] = Ratio::of(if which == 0 { 1.0 } else { 0.0 });
    }
}

/// Elimination over ratios of polynomials.
fn eliminate(mut matrix: Vec<Vec<Ratio>>, size: usize) -> Result<Vec<Ratio>, Error> {
    // Pivoting is judged at a value of `s` well away from any root, so
    // that a row which happens to vanish at one frequency is not chosen.
    const JUDGED_AT: f64 = 1.0;

    for column in 0..size {
        let mut biggest = column;
        for row in column + 1..size {
            if matrix[row][column].size_at(JUDGED_AT) > matrix[biggest][column].size_at(JUDGED_AT) {
                biggest = row;
            }
        }
        matrix.swap(column, biggest);

        if matrix[column][column].is_zero() {
            return Err(Error::DoesNotSettle);
        }
        for row in column + 1..size {
            if matrix[row][column].is_zero() {
                continue;
            }
            let factor = matrix[row][column].over(&matrix[column][column]);
            let (above, below) = matrix.split_at_mut(row);
            let pivot_row = &above[column];
            for (taken, cell) in below[0].iter_mut().enumerate().skip(column) {
                *cell = cell.minus(&factor.times(&pivot_row[taken]));
            }
        }
    }

    let mut answer = vec![Ratio::zero(); size];
    for row in (0..size).rev() {
        let mut left = matrix[row][size].clone();
        for column in row + 1..size {
            left = left.minus(&matrix[row][column].times(&answer[column]));
        }
        answer[row] = left.over(&matrix[row][row]);
    }
    Ok(answer)
}

/// A root, which may be a complex pair.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Root {
    pub real: f64,
    pub imaginary: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootError {
    NonFiniteCoefficients,
    UnrepresentableScale,
    NoConvergence,
}

impl std::fmt::Display for RootError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::NonFiniteCoefficients => "polynomial coefficients are not finite",
            Self::UnrepresentableScale => {
                "polynomial root scaling exceeds the supported numeric range"
            }
            Self::NoConvergence => "polynomial roots did not converge to a verified result",
        })
    }
}

impl std::error::Error for RootError {}

/// The roots of a polynomial, by Durand-Kerner.
///
/// Every root is moved at once, each away from where the others already
/// are, until none of them moves any further. It wants no starting guess
/// worth the name and finds complex roots as readily as real ones, which a
/// search along the real line cannot.
/// # Errors
/// Refuses non-finite coefficients, unrepresentable scaling and failed residual checks.
pub fn roots(polynomial: &Polynomial) -> Result<Vec<Root>, RootError> {
    if polynomial.0.iter().any(|value| !value.is_finite()) {
        return Err(RootError::NonFiniteCoefficients);
    }
    // Coefficients of different powers have different physical units. A small
    // leading coefficient is not evidence that its power can be discarded.
    let Some(degree) = polynomial.0.iter().rposition(|value| *value != 0.0) else {
        return Ok(Vec::new());
    };
    let zero_count = polynomial.0[..degree]
        .iter()
        .take_while(|value| **value == 0.0)
        .count();
    let mut found = vec![
        Root {
            real: 0.0,
            imaginary: 0.0
        };
        zero_count
    ];
    let coefficients = &polynomial.0[zero_count..=degree];
    if coefficients.len() == 1 {
        return Ok(found);
    }
    let (scaled, radius) = scaled_root_polynomial(coefficients)?;
    for root in solve_scaled_roots(&scaled, coefficients.len() - 1)? {
        let real = root.real * radius;
        let imaginary = root.imaginary * radius;
        if !real.is_finite() || !imaginary.is_finite() {
            return Err(RootError::UnrepresentableScale);
        }
        found.push(Root { real, imaginary });
    }
    Ok(found)
}

#[allow(
    clippy::cast_precision_loss,
    reason = "polynomial coefficient counts cannot approach the integer precision limit of f64"
)]
fn scaled_root_polynomial(coefficients: &[f64]) -> Result<(Polynomial, f64), RootError> {
    let degree = coefficients.len() - 1;
    let leading = coefficients[degree];
    let leading_log = leading.abs().ln();
    let radius_log = coefficients[..degree]
        .iter()
        .enumerate()
        .filter(|(_, value)| **value != 0.0)
        .map(|(index, value)| (value.abs().ln() - leading_log) / (degree - index) as f64)
        .fold(f64::NEG_INFINITY, f64::max)
        + std::f64::consts::LN_2;
    let radius = radius_log.exp();
    if !radius.is_finite() || radius <= 0.0 {
        return Err(RootError::UnrepresentableScale);
    }
    let mut scaled = Vec::with_capacity(coefficients.len());
    for (index, value) in coefficients[..degree].iter().enumerate() {
        let coefficient = if *value == 0.0 {
            0.0
        } else {
            ((degree - index) as f64)
                .mul_add(-radius_log, value.abs().ln() - leading_log)
                .exp()
                * value.signum()
                * leading.signum()
        };
        if !coefficient.is_finite() || (*value != 0.0 && coefficient == 0.0) {
            return Err(RootError::UnrepresentableScale);
        }
        scaled.push(coefficient);
    }
    scaled.push(1.0);
    Ok((Polynomial(scaled), radius))
}

fn solve_scaled_roots(made_one: &Polynomial, degree: usize) -> Result<Vec<Root>, RootError> {
    // Spread the first guesses around a circle so that none of them starts
    // on top of another, which would leave them nowhere to push apart to.
    let mut found: Vec<Root> = (0..degree)
        .map(|at| {
            #[allow(
                clippy::cast_precision_loss,
                reason = "a polynomial of more than a few terms is not met here"
            )]
            let angle = 0.4 + 2.0 * std::f64::consts::PI * at as f64 / degree as f64;
            Root {
                real: angle.cos(),
                imaginary: angle.sin(),
            }
        })
        .collect();

    for _ in 0..500 {
        let mut converged = true;
        for at in 0..degree {
            let here = found[at];
            let (mut above_real, mut above_imaginary) = made_one.at(here.real, here.imaginary);

            let (mut below_real, mut below_imaginary) = (1.0_f64, 0.0_f64);
            for (and, other) in found.iter().enumerate() {
                if and == at {
                    continue;
                }
                let (real, imaginary) = (here.real - other.real, here.imaginary - other.imaginary);
                let next_real = below_real.mul_add(real, -(below_imaginary * imaginary));
                below_imaginary = below_real.mul_add(imaginary, below_imaginary * real);
                below_real = next_real;
            }

            let size = below_real.mul_add(below_real, below_imaginary * below_imaginary);
            if size < 1e-300 {
                converged = false;
                continue;
            }
            let step_real =
                above_real.mul_add(below_real, above_imaginary * below_imaginary) / size;
            let step_imaginary =
                above_imaginary.mul_add(below_real, -(above_real * below_imaginary)) / size;

            above_real = here.real - step_real;
            above_imaginary = here.imaginary - step_imaginary;
            if !above_real.is_finite() || !above_imaginary.is_finite() {
                return Err(RootError::NoConvergence);
            }
            if step_real.hypot(step_imaginary)
                > 1e-12 * above_real.hypot(above_imaginary).max(f64::MIN_POSITIVE)
            {
                converged = false;
            }
            found[at] = Root {
                real: above_real,
                imaginary: above_imaginary,
            };
        }
        if converged {
            break;
        }
    }

    for root in &found {
        let (real, imaginary) = made_one.at(root.real, root.imaginary);
        let magnitude = root.real.hypot(root.imaginary);
        let scale = made_one
            .0
            .iter()
            .rev()
            .fold(0.0_f64, |sum, value| sum.mul_add(magnitude, value.abs()));
        if !scale.is_finite() || scale <= 0.0 || real.hypot(imaginary) > scale * 1e-8 {
            return Err(RootError::NoConvergence);
        }
    }
    Ok(found)
}

/// How close two roots must be to count as the same root.
///
/// A thousandth of how far out they are, so that a pole at a million and
/// one at a millionth are each judged on their own scale.
///
/// It has to be this loose. A root that a polynomial carries more than once
/// cannot be found precisely - the arithmetic that finds it is working on
/// differences that have cancelled - and the several copies come back
/// spread around the true value by about its size times the cube root of
/// the machine's precision. An RC low pass's pole at -1000 comes back three
/// times, spread by some thousandths; anything tighter than this would fail
/// to see they are one root.
///
/// What it costs: two genuinely different poles closer together than a
/// thousandth of their size are taken for one. That is a circuit deliberately
/// built on the edge of a degeneracy, and it is written here rather than
/// left to be discovered.
pub const ROOT_MATCH_TOLERANCE: f64 = 1e-3;

/// The poles and zeros of a transfer function.
///
/// The zeros are where what comes out is nothing and the poles where it
/// runs away - the roots of the two halves, **less any that stand in the
/// same place**.
///
/// That last part is not tidying. Eliminating the matrix multiplies both
/// halves by whatever it pivots on, so the answer comes out carrying
/// factors that belong to neither: an RC low pass has one pole, and the
/// elimination hands back three of them with two cancelled by zeros
/// standing on top. A pole and a zero at the same place are nothing at
/// all, the circuit not noticing them, so they are struck out in pairs and
/// what is left is what the circuit actually does.
/// # Errors
/// Returns the numerical root error without publishing partial root lists.
pub fn poles_and_zeros(ratio: &Ratio) -> Result<(Vec<Root>, Vec<Root>), RootError> {
    let mut poles = gathered(&roots(&ratio.below)?);
    let mut zeros = gathered(&roots(&ratio.above)?);

    // A pole and a zero standing together cancel, however many of each.
    for (pole, how_many) in &mut poles {
        let Some((_, and)) = zeros
            .iter_mut()
            .find(|(zero, _)| stand_together(*pole, *zero))
        else {
            continue;
        };
        let struck = (*how_many).min(*and);
        *how_many -= struck;
        *and -= struck;
    }

    Ok((spread(&poles), spread(&zeros)))
}

/// Roots gathered into the places they stand, with how many stand there.
///
/// A root a polynomial carries more than once comes back as several
/// answers spread around the true one, because the arithmetic that finds
/// it is working on differences that have cancelled. Gathering them and
/// taking the middle recovers the root far better than any one of them,
/// since the spread falls either side of it.
fn gathered(found: &[Root]) -> Vec<(Root, usize)> {
    let mut places: Vec<(Root, usize)> = Vec::new();
    for root in found {
        if let Some((place, how_many)) = places
            .iter_mut()
            .find(|(place, _)| stand_together(*place, *root))
        {
            // The running middle of everything gathered here so far.
            #[allow(
                clippy::cast_precision_loss,
                reason = "a polynomial of more than a few terms is not met here"
            )]
            let was = *how_many as f64;
            place.real = place.real.mul_add(was, root.real) / (was + 1.0);
            place.imaginary = place.imaginary.mul_add(was, root.imaginary) / (was + 1.0);
            *how_many += 1;
            continue;
        }
        places.push((*root, 1));
    }
    places
}

/// The gathered roots laid back out, one for each that stands there.
fn spread(places: &[(Root, usize)]) -> Vec<Root> {
    places
        .iter()
        .flat_map(|(root, how_many)| std::iter::repeat_n(*root, *how_many))
        .collect()
}

/// Whether two roots are the same root.
fn stand_together(one: Root, two: Root) -> bool {
    let apart = (one.real - two.real).hypot(one.imaginary - two.imaginary);
    let scale = one
        .real
        .hypot(one.imaginary)
        .max(two.real.hypot(two.imaginary));
    apart <= scale * ROOT_MATCH_TOLERANCE
}

#[cfg(test)]
#[path = "symbolic_tests.rs"]
mod symbolic_tests;
