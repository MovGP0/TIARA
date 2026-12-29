//! Independent source cards shared by the built-in solvers.

use std::{f64::consts::TAU, ops::Range};

use crate::dc_solver::Error;
use crate::spice_netlist::{
    NATIVE_PULSE_CLAUSE, NATIVE_PWL_CLAUSE, NATIVE_TRAPEZOID_CLAUSE, NATIVE_UNIT_STEP_CLAUSE,
};

#[path = "independent_source_advanced.rs"]
mod advanced;
#[path = "independent_source_periodic.rs"]
mod periodic;
#[path = "independent_source_program.rs"]
mod program;
use advanced::Analytic;
use periodic::PeriodicLinear;
pub use program::{biased, read_with_programs};

/// Numeric properties of a draft source, as interpreted by the solver.
#[derive(Debug, Clone, Copy)]
pub struct SourceParameters {
    pub dc: f64,
    /// Explicit small-signal magnitude and phase in degrees.
    pub ac: Option<[f64; 2]>,
    /// Offset, peak amplitude, frequency in Hz and phase in degrees.
    pub sine: Option<[f64; 4]>,
}

/// Parse the value field of a draft voltage or current source.
///
/// # Errors
/// Rejects invalid or unsupported source clauses.
pub fn source_parameters(value: &str) -> Result<SourceParameters, Error> {
    let source = read(&format!("Vsource 1 0 {value}"))?;
    Ok(SourceParameters {
        dc: source.dc,
        ac: source
            .explicit_ac
            .then_some([source.magnitude, source.phase]),
        sine: match source.waveform {
            Some(Waveform::Sinusoidal(sine)) => Some([
                sine.offset,
                sine.amplitude,
                sine.frequency,
                sine.phase.to_degrees(),
            ]),
            _ => None,
        },
    })
}

#[derive(Debug, Clone)]
pub struct Excitation {
    pub dc: f64,
    pub magnitude: f64,
    pub phase: f64,
    pub waveform: Option<Waveform>,
    pub explicit_ac: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Waveform {
    Program(std::sync::Arc<program::ProgramDrive>),
    Pwl(LinearPwl),
    RepeatingPwl {
        prefix: LinearPwl,
        cycle: PeriodicLinear,
    },
    Sinusoidal(Sinusoid),
    Analytic(Analytic),
    Periodic(PeriodicLinear),
    TwoLevels {
        start: f64,
        stop: Option<f64>,
        low: f64,
        high: f64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinearPwl {
    points: Vec<(f64, f64)>,
    jumps: Vec<f64>,
}

impl LinearPwl {
    fn new(points: Vec<(f64, f64)>) -> Self {
        let jumps = points
            .chunk_by(|a, b| (a.0 - b.0) == 0.0)
            .filter_map(|group| {
                let ((time, first), (_, last)) = (group.first()?, group.last()?);
                (first.to_bits() != last.to_bits()).then_some(*time)
            })
            .collect();
        Self { points, jumps }
    }

    fn sample(&self, time: f64, right_limit: bool) -> f64 {
        pwl_sample(&self.points, time, right_limit)
    }

    fn next_breakpoint(&self, time: f64) -> Option<f64> {
        self.points
            .get(self.points.partition_point(|&(point, _)| point <= time))
            .map(|&(time, _)| time)
    }

    fn next_jump(&self, time: f64) -> Option<f64> {
        self.jumps
            .get(self.jumps.partition_point(|&point| point <= time))
            .copied()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sinusoid {
    offset: f64,
    amplitude: f64,
    frequency: f64,
    delay: f64,
    damping: f64,
    phase: f64,
}

impl Sinusoid {
    pub const fn harmonic(self) -> Option<(f64, f64, f64)> {
        if self.delay != 0.0 || self.damping != 0.0 {
            return None;
        }
        Some((self.frequency, self.amplitude, self.phase))
    }

    fn at(self, time: f64) -> f64 {
        // A delayed SPICE sine holds its phase-shifted first value up to TD.
        let elapsed = (time - self.delay).max(0.0);
        let cycles = self.frequency * elapsed;
        let fraction = if cycles.is_finite() {
            cycles.fract()
        } else {
            (elapsed % self.frequency.recip()) * self.frequency
        };
        let sine = TAU.mul_add(fraction, self.phase).sin();
        let envelope = (-self.damping * elapsed).exp();
        self.amplitude.mul_add(envelope * sine, self.offset)
    }
}

impl Waveform {
    pub(crate) fn nominal_period(&self) -> Option<f64> {
        match self {
            Self::Sinusoidal(sine) if sine.frequency > 0.0 => Some(sine.frequency.recip()),
            Self::Periodic(cycle) | Self::RepeatingPwl { cycle, .. } => Some(cycle.period()),
            _ => None,
        }
    }

    pub(crate) fn between(start: (f64, f64), end: (f64, f64)) -> Self {
        Self::Pwl(LinearPwl::new(vec![start, end]))
    }

    pub fn at(&self, time: f64) -> f64 {
        self.value_at(time, true)
    }

    // Current cutsets need the right derivative at the actual boundary.
    // Avoid differencing across a jump or choosing an arbitrary time step.
    pub(crate) fn right_slope(&self, time: f64) -> Result<f64, Error> {
        Ok(match self {
            Self::Program(program) => return Err(program.derivative_error()),
            Self::TwoLevels { .. } => 0.,
            Self::Sinusoidal(tone) => {
                if time < tone.delay {
                    return Ok(0.);
                }
                let elapsed = time - tone.delay;
                let angle = TAU.mul_add((tone.frequency * elapsed).fract(), tone.phase);
                let (s, c) = angle.sin_cos();
                let rate = (TAU * tone.frequency).mul_add(c, -tone.damping * s);
                tone.amplitude * (-tone.damping * elapsed).exp() * rate
            }
            Self::Analytic(shape) => shape.right_slope(time),
            Self::Pwl(_) | Self::RepeatingPwl { .. } | Self::Periodic(_) => {
                self.next_breakpoint(time).map_or(0., |end| {
                    (self.approaching(end) - self.at(time)) / (end - time)
                })
            }
        })
    }

    pub(crate) fn checked_at(&self, time: f64, right_limit: bool) -> Result<f64, Error> {
        if let Self::Program(program) = self {
            return program.at(time);
        }
        Ok(self.value_at(time, right_limit))
    }

    pub fn approaching(&self, time: f64) -> f64 {
        self.value_at(time, false)
    }

    pub(crate) fn adaptive_step_limit(&self, time: f64) -> f64 {
        // A source can oscillate without changing stored energy. Sample its
        // period (and exponential envelope) even in a purely resistive circuit.
        match self {
            Self::Sinusoidal(tone) if time >= tone.delay && tone.amplitude != 0.0 => {
                tone.frequency.recip().min(tone.damping.recip()) / 32.0
            }
            Self::Analytic(shape) => shape.step_limit(time),
            _ => f64::INFINITY,
        }
    }

    fn value_at(&self, time: f64, right_limit: bool) -> f64 {
        match *self {
            Self::Program(ref program) => program.at(time).unwrap_or(f64::NAN),
            Self::Pwl(ref points) => points.sample(time, right_limit),
            Self::RepeatingPwl {
                ref prefix,
                ref cycle,
            } => {
                if time < cycle.shift() || (!right_limit && (time - cycle.shift()) == 0.0) {
                    prefix.sample(time, right_limit)
                } else {
                    cycle.value_at(time, right_limit)
                }
            }
            Self::Sinusoidal(tone) => tone.at(time),
            Self::Analytic(shape) => shape.at(time),
            Self::Periodic(ref shape) => shape.value_at(time, right_limit),
            Self::TwoLevels {
                start,
                stop,
                low,
                high,
            } => {
                let active = if right_limit {
                    time >= start && stop.is_none_or(|stop| time < stop)
                } else {
                    time > start && stop.is_none_or(|stop| time <= stop)
                };
                if active { high } else { low }
            }
        }
    }

    pub fn next_breakpoint(&self, time: f64) -> Option<f64> {
        match self {
            Self::Program(_) => None,
            Self::Pwl(points) => points.next_breakpoint(time),
            Self::RepeatingPwl { prefix, cycle } => prefix
                .next_breakpoint(time)
                .or_else(|| cycle.next_breakpoint(time)),
            Self::Sinusoidal(tone) => (tone.delay > time).then_some(tone.delay),
            Self::Periodic(shape) => shape.next_breakpoint(time),
            Self::Analytic(shape) => shape.next_breakpoint(time),
            Self::TwoLevels { .. } => self.next_jump(time),
        }
    }

    pub fn next_jump(&self, time: f64) -> Option<f64> {
        match *self {
            Self::Pwl(ref points) => points.next_jump(time),
            Self::RepeatingPwl {
                ref prefix,
                ref cycle,
            } => prefix
                .next_jump(time)
                .or_else(|| {
                    (time < cycle.shift()
                        && prefix.sample(cycle.shift(), false).to_bits()
                            != cycle.value_at(cycle.shift(), true).to_bits())
                    .then(|| cycle.shift())
                })
                .or_else(|| cycle.next_jump(time)),
            Self::Periodic(ref shape) => shape.next_jump(time),
            Self::TwoLevels {
                start,
                stop,
                low,
                high,
            } if (high - low).abs() > 0.0 && stop.is_none_or(|stop| stop > start) => {
                if start > time {
                    Some(start)
                } else {
                    stop.filter(|stop| *stop > time)
                }
            }
            _ => None,
        }
    }

    fn default_dc(&self) -> f64 {
        match *self {
            Self::Pwl(_) | Self::RepeatingPwl { .. } | Self::Sinusoidal(_) | Self::Analytic(_) => {
                self.at(0.0)
            }
            Self::Program(_) => unreachable!("programs have an explicit DC value"),
            Self::Periodic(ref shape) => shape.baseline(),
            Self::TwoLevels { low, .. } => low,
        }
    }
}

fn pwl_sample(points: &[(f64, f64)], time: f64, right_limit: bool) -> f64 {
    let next = points.partition_point(|&(point, _)| {
        if right_limit {
            point <= time
        } else {
            point < time
        }
    });
    match (
        next.checked_sub(1).map(|previous| points[previous]),
        points.get(next),
    ) {
        (Some((t0, v0)), Some(&(t1, v1))) => {
            let fraction = (time - t0) / (t1 - t0);
            v0.mul_add(1.0 - fraction, v1 * fraction)
        }
        (Some((_, value)), None) | (None, Some(&(_, value))) => value,
        (None, None) => unreachable!("a verified waveform has at least one point"),
    }
}

pub fn read(line: &str) -> Result<Excitation, Error> {
    let (fields, _) = source_fields(line);
    let words: Vec<_> = fields.into_iter().map(|field| &line[field]).collect();
    let invalid = || Error::Unreadable(line.to_owned());
    if words.len() < 4
        || !matches!(
            words[0].as_bytes().first().map(u8::to_ascii_uppercase),
            Some(b'V' | b'I')
        )
    {
        return Err(invalid());
    }
    let values = &words[3..];
    let mut dc = None;
    let mut ac = None;
    let mut waveform = None;
    let mut at = clause_index(values);
    if at != 0 {
        dc = Some(number(&values[..at].join(" ")).ok_or_else(invalid)?);
    }
    while at < values.len() {
        let word = values[at];
        let start = at + 1;
        let end = start + clause_index(&values[start..]);
        let fields = &values[start..end];
        let fields = fields.strip_prefix(&["="]).unwrap_or(fields);
        match source_clause(word).to_ascii_uppercase().as_str() {
            "DC" if dc.is_none() && !fields.is_empty() => {
                dc = Some(number(&fields.join(" ")).ok_or_else(invalid)?);
            }
            "AC" if ac.is_none() => {
                ac = Some(match fields {
                    [magnitude] => (number(magnitude).ok_or_else(invalid)?, 0.0),
                    [magnitude, phase] => (
                        number(magnitude).ok_or_else(invalid)?,
                        number(phase).ok_or_else(invalid)?,
                    ),
                    _ => return Err(invalid()),
                });
            }
            "PWL" | NATIVE_PWL_CLAUSE if waveform.is_none() => {
                waveform = Some(read_pwl(words[0], word, fields)?);
            }
            clause @ ("SIN" | "SINE") if waveform.is_none() => {
                waveform = Some(read_sinusoid(words[0], clause, word, fields)?);
            }
            clause @ ("EXP" | "SFAM" | "SFFM") if waveform.is_none() => {
                waveform = Some(Waveform::Analytic(Analytic::read(
                    words[0], clause, word, fields,
                )?));
            }
            "PULSE" if waveform.is_none() => {
                waveform = Some(read_pulse(words[0], word, fields)?);
            }
            clause @ (NATIVE_UNIT_STEP_CLAUSE | NATIVE_PULSE_CLAUSE) if waveform.is_none() => {
                waveform = Some(read_two_levels(words[0], clause, word, fields)?);
            }
            NATIVE_TRAPEZOID_CLAUSE if waveform.is_none() => {
                waveform = Some(read_trapezoid(words[0], word, fields)?);
            }
            "DC"
            | "AC"
            | "PWL"
            | NATIVE_PWL_CLAUSE
            | crate::spice_netlist::NATIVE_SIGNAL_CLAUSE
            | "PULSE"
            | "EXP"
            | "SFAM"
            | "SFFM"
            | "SIN"
            | "SINE"
            | NATIVE_UNIT_STEP_CLAUSE
            | NATIVE_PULSE_CLAUSE
            | NATIVE_TRAPEZOID_CLAUSE => {
                return Err(invalid());
            }
            clause => {
                return Err(Error::Beyond(format!(
                    "{}: {clause} source clause",
                    words[0]
                )));
            }
        }
        at = end;
    }
    let dc = dc.unwrap_or_else(|| waveform.as_ref().map_or(0.0, Waveform::default_dc));
    // TIARA's scalar source cards drive AC with their own value unless an
    // explicit AC field is present. A waveform needs separate AC excitation.
    let (magnitude, phase) = ac.unwrap_or_else(|| (if waveform.is_some() { 0.0 } else { dc }, 0.0));
    Ok(Excitation {
        dc,
        magnitude,
        phase,
        waveform,
        explicit_ac: ac.is_some(),
    })
}

fn number(text: &str) -> Option<f64> {
    crate::expression::evaluate(text)
        .ok()
        .filter(|value| value.is_finite())
}

fn clause_index(fields: &[&str]) -> usize {
    fields
        .iter()
        .position(|word| starts_source_clause(word))
        .unwrap_or(fields.len())
}

fn read_pwl(source: &str, word: &str, fields: &[&str]) -> Result<Waveform, Error> {
    let options_error = || Error::Beyond(format!("{source}: PWL source options"));
    let clause = source_clause(word);
    let native = clause.eq_ignore_ascii_case(NATIVE_PWL_CLAUSE);
    let (group, options) = match (word.get(clause.len()..), fields) {
        (Some(""), [group, options @ ..]) => (*group, options),
        (Some(group), options) if !group.is_empty() => (group, options),
        _ => return Err(options_error()),
    };
    let repeat_at = match options {
        [] => None,
        [key, "=", value] if key.eq_ignore_ascii_case("R") => {
            let repeat_at = number(value)
                .filter(|value| native || *value == 0.0)
                .ok_or_else(options_error)?;
            Some(repeat_at)
        }
        _ => return Err(options_error()),
    };
    let invalid = || Error::Unreadable(format!("{source}: invalid PWL time/value pairs"));
    let list = group
        .strip_prefix('(')
        .and_then(|list| list.strip_suffix(')'))
        .ok_or_else(invalid)?;
    let (fields, end) = source_fields(list);
    let (pairs, remainder) = fields.as_chunks::<2>();
    if end != list.len() || fields.is_empty() || !remainder.is_empty() {
        return Err(invalid());
    }
    let allows_jumps = native || repeat_at.is_some();
    let mut points = Vec::with_capacity(pairs.len());
    for pair in pairs {
        let time = number(&list[pair[0].clone()]).ok_or_else(invalid)?;
        let value = number(&list[pair[1].clone()]).ok_or_else(invalid)?;
        if time < 0.0
            || points.last().is_some_and(|&(previous, _)| {
                time < previous || (!allows_jumps && time <= previous)
            })
        {
            return Err(invalid());
        }
        points.push((time, value));
    }
    if let Some(repeat_at) = repeat_at {
        let start = points.partition_point(|&(time, _)| time < repeat_at);
        let cycle = PeriodicLinear::repeating(&points[start..], repeat_at).ok_or_else(invalid)?;
        let baseline = cycle.baseline();
        if points
            .iter()
            .any(|&(_, level)| (level - baseline).abs() > 0.0)
        {
            if start == 0 {
                return Ok(Waveform::Periodic(cycle));
            }
            points.truncate(start + 1);
            return Ok(Waveform::RepeatingPwl {
                prefix: LinearPwl::new(points),
                cycle,
            });
        }
        points.truncate(1);
    }
    Ok(Waveform::Pwl(LinearPwl::new(points)))
}

fn read_pulse(source: &str, word: &str, fields: &[&str]) -> Result<Waveform, Error> {
    let invalid = || {
        Error::Unreadable(format!(
            "{source}: expected PULSE(low high delay rise fall width [period]) with nonnegative times and a period covering the pulse"
        ))
    };
    let (values, period) =
        if let Some([a, b, td, tr, tf, pw, per]) = read_source_values("PULSE", word, fields, 7) {
            ([a, b, td, tr, tf, pw], Some(per))
        } else {
            (
                read_source_values("PULSE", word, fields, 6).ok_or_else(invalid)?,
                None,
            )
        };
    let [low, high, delay, rise, fall, width] = values;
    if delay < 0.0 {
        return Err(invalid());
    }
    // Keep coincident knots for ideal edges. Work in offsets so that the
    // period stays exact even if the first edge follows a long delay.
    let mut points = vec![(0.0, low)];
    let mut elapsed = 0.0;
    for (duration, level) in [(rise, high), (width, high), (fall, low)] {
        let next = elapsed + duration;
        if duration < 0.0
            || !(delay + next).is_finite()
            || (duration > 0.0 && delay + next <= delay + elapsed)
        {
            return Err(invalid());
        }
        points.push((next, level));
        elapsed = next;
    }
    if let Some(period) = period {
        if period <= 0.0
            || !(period + delay).is_finite()
            || period + delay <= delay
            || elapsed - period > 4.0 * f64::EPSILON * elapsed
        {
            return Err(invalid());
        }
        if elapsed > period {
            for (time, _) in &mut points {
                *time = time.min(period);
            }
        }
        points.push((period, low));
        if elapsed > 0.0 && (low - high).abs() > 0.0 {
            return Ok(Waveform::RepeatingPwl {
                prefix: LinearPwl::new(vec![(0.0, low)]),
                cycle: PeriodicLinear::delayed_cycle(&points, delay).ok_or_else(invalid)?,
            });
        }
    }
    for (time, _) in &mut points {
        *time += delay;
    }
    Ok(Waveform::Pwl(LinearPwl::new(points)))
}

fn read_two_levels(
    source: &str,
    clause: &str,
    word: &str,
    fields: &[&str],
) -> Result<Waveform, Error> {
    let pulse = clause == NATIVE_PULSE_CLAUSE;
    let shape = if pulse {
        "pulse width"
    } else {
        "unit step time"
    };
    let invalid = || Error::Unreadable(format!("{source}: invalid {shape} and levels"));
    let [seconds, low, high] = read_source_values(clause, word, fields, 3).ok_or_else(invalid)?;
    if pulse && seconds < 0.0 {
        return Err(invalid());
    }
    Ok(Waveform::TwoLevels {
        start: if pulse { 0.0 } else { seconds },
        stop: pulse.then_some(seconds),
        low,
        high,
    })
}

fn read_trapezoid(source: &str, word: &str, fields: &[&str]) -> Result<Waveform, Error> {
    let invalid = || {
        Error::Unreadable(format!(
            "{source}: invalid general waveform amplitudes or times"
        ))
    };
    let [shift, dc, first, second, t1, t2, t3, t4, t5, t6] =
        read_source_values(NATIVE_TRAPEZOID_CLAUSE, word, fields, 9).ok_or_else(invalid)?;
    if shift < 0.0 {
        return Err(Error::Unreadable(format!(
            "{source}: invalid general waveform time shift"
        )));
    }
    let shape = PeriodicLinear::trapezoid(shift, dc, [first, second], [t1, t2, t3, t4, t5, t6])
        .map_err(|why| Error::Unreadable(format!("{source}: {why}")))?;
    Ok(shape.map_or_else(
        || Waveform::Pwl(LinearPwl::new(vec![(0.0, dc)])),
        Waveform::Periodic,
    ))
}

fn read_sinusoid(
    source: &str,
    clause: &str,
    word: &str,
    fields: &[&str],
) -> Result<Waveform, Error> {
    let invalid = |field: &str| Error::Unreadable(format!("{source}: invalid SIN {field}"));
    let [offset, amplitude, frequency, delay, damping, phase] =
        read_source_values(clause, word, fields, 3).ok_or_else(|| invalid("parameters"))?;
    if frequency <= 0.0 {
        return Err(invalid("frequency"));
    }
    if delay < 0.0 {
        return Err(invalid("delay"));
    }
    if damping < 0.0 {
        return Err(invalid("damping"));
    }
    if !(offset.abs() + amplitude.abs()).is_finite() {
        return Err(invalid("amplitude and offset"));
    }
    Ok(Waveform::Sinusoidal(Sinusoid {
        offset,
        amplitude,
        frequency,
        delay,
        damping,
        phase: (phase % 360.0).to_radians(),
    }))
}

fn read_source_values<const COUNT: usize>(
    clause: &str,
    word: &str,
    fields: &[&str],
    minimum: usize,
) -> Option<[f64; COUNT]> {
    let group = match (word.get(clause.len()..), fields) {
        (Some(""), [group]) => *group,
        (Some(group), []) if !group.is_empty() => group,
        _ => return None,
    };
    let list = group.strip_prefix('(')?.strip_suffix(')')?;
    if list.split(',').any(|argument| argument.trim().is_empty()) {
        return None;
    }
    let (fields, end) = source_fields(list);
    if end != list.len() || !(minimum..=COUNT).contains(&fields.len()) {
        return None;
    }
    let mut numbers = [0.0; COUNT];
    for (number_slot, range) in numbers.iter_mut().zip(fields) {
        *number_slot = number(&list[range])?;
    }
    Some(numbers)
}

fn source_clause(word: &str) -> &str {
    word.split('(').next().unwrap_or(word)
}

pub fn starts_source_clause(word: &str) -> bool {
    let name = source_clause(word).to_ascii_uppercase();
    time_waveform(&name)
        || matches!(
            name.as_str(),
            "AC" | "DC" | "PORT" | "PORTNUM" | "Z0" | "PWR" | "FREQ" | "PHASE"
        )
}

pub fn has_time_waveform(words: &[&str]) -> bool {
    words
        .iter()
        .any(|word| time_waveform(&source_clause(word).to_ascii_uppercase()))
}

fn time_waveform(name: &str) -> bool {
    matches!(
        name,
        NATIVE_UNIT_STEP_CLAUSE
            | crate::spice_netlist::NATIVE_SIGNAL_CLAUSE
            | NATIVE_PULSE_CLAUSE
            | NATIVE_PWL_CLAUSE
            | NATIVE_TRAPEZOID_CLAUSE
            | "AM"
            | "SFAM"
            | "EXP"
            | "PAT"
            | "PULSE"
            | "PWL"
            | "SFFM"
            | "SIN"
            | "SINE"
            | "TRNOISE"
            | "TRRANDOM"
            | "DISTOF1"
            | "DISTOF2"
    )
}

pub fn source_fields(line: &str) -> (Vec<Range<usize>>, usize) {
    let mut fields = Vec::new();
    let mut start = None;
    let mut quote = None;
    let mut escaped = false;
    let mut depth = 0_usize;
    let mut code_end = line.len();
    let mut chars = line.char_indices().peekable();
    while let Some((at, ch)) = chars.next() {
        if let Some(mark) = quote {
            if !escaped && ch == mark {
                quote = None;
            }
            escaped = !escaped && ch == '\\';
            continue;
        }
        match ch {
            '\'' | '"' => quote = Some(ch),
            '(' | '{' => depth += 1,
            ')' | '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        if depth == 0
            && (ch == ';'
                || (start.is_none() && comment_starts(ch, chars.peek().map(|(_, next)| *next))))
        {
            code_end = at;
            break;
        }
        if depth == 0 && (ch.is_whitespace() || matches!(ch, ',' | '=')) {
            if let Some(begin) = start.take() {
                fields.push(begin..at);
            }
            if ch == '=' {
                fields.push(at..at + 1);
            }
        } else {
            start.get_or_insert(at);
        }
    }
    if let Some(begin) = start {
        fields.push(begin..code_end);
    }
    (fields, code_end)
}

fn comment_starts(ch: char, next: Option<char>) -> bool {
    (ch == '/' && next == Some('/')) || (ch == '$' && next.is_none_or(char::is_whitespace))
}
