//! Top-level filters on the result of a scalar expression. The signal parser
//! still owns the expression itself, including its units and dependencies.

use std::cmp::Ordering;
use std::collections::{BTreeSet, VecDeque};

#[derive(Debug)]
pub(super) struct Filter {
    time: bool,
    method: Method,
}

#[derive(Debug)]
enum Method {
    Mean(usize),
    Median(usize),
    LowPass(f64),
    HighPass(f64),
}

// A signal can itself be called Smooth(t), or contain commas in a
// differential node pair or an array subscript. Only a second argument
// of the outermost call selects a filter.
fn separator(arguments: &str) -> Option<usize> {
    let mut depth = 0_usize;
    for (offset, byte) in arguments.bytes().enumerate() {
        match byte {
            b'(' | b'[' => depth += 1,
            b')' | b']' => depth = depth.checked_sub(1)?,
            b',' if depth == 0 => return Some(offset),
            _ => {}
        }
    }
    None
}

pub(super) fn parse(text: &str, time: bool) -> Result<(&str, Option<Filter>), String> {
    let Some((name, args)) = text.trim().split_once('(') else {
        return Ok((text, None));
    };
    let name = name.trim_end();
    if !["smooth", "median", "lowpass", "highpass"]
        .iter()
        .any(|method| name.eq_ignore_ascii_case(method))
    {
        return Ok((text, None));
    }
    let Some(split) = separator(args) else {
        return Ok((text, None));
    };
    if text.len() > 4096 {
        return Err("Enter a line expression of up to 4096 bytes.".into());
    }
    let expression = args[..split].trim();
    if expression.is_empty() {
        return Err(format!("{name} needs a signal expression."));
    }
    let parameter = args[split + 1..]
        .strip_suffix(')')
        .ok_or_else(|| {
            format!("{name} must be the outermost expression with exactly two arguments.")
        })?
        .trim();
    let method = match name.to_ascii_lowercase().as_str() {
        "smooth" | "median" => {
            let width = parameter
                .parse::<usize>()
                .ok()
                .filter(|n| (3..=1001).contains(n) && n % 2 == 1)
                .ok_or_else(|| format!("{name} requires an odd window of 3 to 1001 samples."))?;
            if name.eq_ignore_ascii_case("smooth") {
                Method::Mean(width)
            } else {
                Method::Median(width)
            }
        }
        _ => {
            if !time {
                return Err(format!(
                    "{name} requires transient samples with time in seconds."
                ));
            }
            let hz = parameter
                .parse::<f64>()
                .ok()
                .filter(|hz| hz.is_finite() && *hz > 0.0)
                .ok_or_else(|| {
                    format!("{name} requires a positive finite cutoff in Hz, entered as a number.")
                })?;
            if name.eq_ignore_ascii_case("lowpass") {
                Method::LowPass(hz)
            } else {
                Method::HighPass(hz)
            }
        }
    };
    Ok((expression, Some(Filter { time, method })))
}

impl Filter {
    pub(super) fn apply(self, points: &mut [[f64; 2]]) -> Result<(), String> {
        if points.is_empty() || points.iter().flatten().any(|v| !v.is_finite()) {
            return Err("Filtering requires finite recorded samples.".into());
        }
        if self.time && points.windows(2).any(|pair| pair[0][0] >= pair[1][0]) {
            return Err("Filtering requires strictly increasing timestamps.".into());
        }
        match self.method {
            Method::Mean(width) => centered(points, width, Window::Mean(Sum::default())),
            Method::Median(width) => centered(points, width, Window::Median(Median::default())),
            Method::LowPass(hz) => rc(points, hz, false),
            Method::HighPass(hz) => rc(points, hz, true),
        }
    }
}

fn rc(points: &mut [[f64; 2]], hz: f64, high: bool) -> Result<(), String> {
    let [mut previous, mut low] = points[0];
    if high {
        points[0][1] = 0.0;
    }
    for [time, value] in &mut points[1..] {
        let dt = *time - previous;
        if !dt.is_finite() {
            return Err("RC filter interval exceeds the finite time range.".into());
        }
        previous = *time;
        // exp_m1 retains tiny increments even when exp(-dt / RC) rounds to 1.
        let alpha = -(-(hz * dt) * std::f64::consts::TAU).exp_m1();
        let delta = *value - low;
        low = if alpha >= 1.0 {
            *value
        } else if delta.is_finite() {
            alpha.mul_add(delta, low)
        } else {
            // Opposite-sign finite inputs can overflow their difference.
            alpha.mul_add(*value, (1.0 - alpha) * low)
        };
        let filtered = if high { *value - low } else { low };
        if !filtered.is_finite() {
            return Err("RC filter output exceeds the finite sample range.".into());
        }
        *value = filtered;
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct Sample {
    index: usize,
    value: f64,
}

// Distinct indices let identical values leave the median window individually.
impl Ord for Sample {
    fn cmp(&self, other: &Self) -> Ordering {
        self.value
            .total_cmp(&other.value)
            .then_with(|| self.index.cmp(&other.index))
    }
}
impl PartialOrd for Sample {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl PartialEq for Sample {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}
impl Eq for Sample {}

#[derive(Default)]
struct Median {
    lower: BTreeSet<Sample>,
    upper: BTreeSet<Sample>,
}

impl Median {
    fn update(&mut self, sample: Sample, add: bool) {
        if add {
            if self.lower.last().is_none_or(|last| sample <= *last) {
                self.lower.insert(sample);
            } else {
                self.upper.insert(sample);
            }
        } else if !self.lower.remove(&sample) {
            self.upper.remove(&sample);
        }
        // The lower half owns the extra element in odd windows.
        if self.lower.len() > self.upper.len() + 1 {
            self.upper.extend(self.lower.pop_last());
        } else if self.upper.len() > self.lower.len() {
            self.lower.extend(self.upper.pop_first());
        }
    }

    fn value(&self) -> Option<f64> {
        let low = self.lower.last()?.value;
        if self.lower.len() == self.upper.len() {
            Some(low.midpoint(self.upper.first()?.value))
        } else {
            Some(low)
        }
    }
}

#[derive(Default)]
struct Sum {
    total: f64,
    correction: f64,
}

impl Sum {
    // Neumaier compensation retains small signals as large neighbours leave.
    fn add(&mut self, value: f64) {
        let next = self.total + value;
        self.correction += if self.total.abs() >= value.abs() {
            (self.total - next) + value
        } else {
            (value - next) + self.total
        };
        self.total = next;
    }
}

enum Window {
    Mean(Sum),
    Median(Median),
}

impl Window {
    fn update(&mut self, sample: Sample, add: bool) {
        match self {
            Self::Median(median) => median.update(sample, add),
            Self::Mean(sum) => sum.add(if add { sample.value } else { -sample.value }),
        }
    }
}

// Read each original value once, ahead of the write cursor. The queue retains
// only the current clipped window. Updates cost O(1) for means and O(log w)
// for medians, with O(w) auxiliary storage in both cases.
fn centered(points: &mut [[f64; 2]], width: usize, mut window: Window) -> Result<(), String> {
    let radius = width / 2;
    let mut queue = VecDeque::<Sample>::with_capacity(width.min(points.len()));
    let mut next = 0;
    // Leave room for 1001 terms even for values near f64::MAX.
    let scale = if matches!(window, Window::Mean(_))
        && points.iter().any(|p| p[1].abs() > f64::MAX / 1024.0)
    {
        1024.0
    } else {
        1.0
    };
    for center in 0..points.len() {
        if center > radius
            && let Some(expired) = queue.pop_front()
        {
            window.update(expired, false);
        }
        let end = (center + radius + 1).min(points.len());
        while next < end {
            let sample = Sample {
                index: next,
                value: points[next][1] / scale,
            };
            queue.push_back(sample);
            window.update(sample, true);
            next += 1;
        }
        let value = match &mut window {
            Window::Mean(sum) => {
                // Rebase periodically to bound accumulated roundoff.
                if center > 0 && center.is_multiple_of(width) {
                    *sum = Sum::default();
                    for entry in &queue {
                        sum.add(entry.value);
                    }
                }
                let count = u16::try_from(queue.len()).map_err(|why| why.to_string())?;
                ((sum.total + sum.correction) / f64::from(count)) * scale
            }
            Window::Median(median) => median.value().ok_or("Empty median window.")?,
        };
        if !value.is_finite() {
            return Err("Smoothing exceeds the finite sample range.".into());
        }
        points[center][1] = value;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Filter, parse};
    use std::f64::consts::{LN_2, TAU};

    fn filter(spec: &str, time: bool) -> Result<Filter, String> {
        parse(spec, time)?
            .1
            .ok_or_else(|| format!("No filter for {spec}"))
    }

    #[test]
    fn signal_names_and_inner_commas_are_left_to_the_formula_parser() -> Result<(), String> {
        for ordinary in [
            "Smooth(t)",
            "Median(t) + V(a,b)(t)",
            "lowpass(t)",
            "Highpass(t)",
            "V_L[3,1](t)",
            "smoothness(x,5)",
            "sqrt(V(a,b)(t))",
        ] {
            let (expression, method) = parse(ordinary, false)?;
            assert_eq!(ordinary, expression);
            assert!(method.is_none());
        }
        let (expression, method) = parse(" SmOoTh( abs(V_L[3,1](t)) + V(a,b)(t), 5 ) ", false)?;
        assert_eq!("abs(V_L[3,1](t)) + V(a,b)(t)", expression);
        assert!(method.is_some());
        assert_eq!(parse("median(V_L[3,1](t),5)", true)?.0, "V_L[3,1](t)");
        Ok(())
    }

    #[test]
    fn rejects_bad_windows_cutoffs_domains_and_malformed_calls() {
        for bad in [
            "smooth(,3)",
            "smooth(v,3",
            "median(v,)",
            "median(v,3,5)",
            "smooth(v,5)+1",
            "median(v,1)",
            "smooth(v,2)",
            "median(v,4)",
            "median(v,1003)",
            "smooth(v,5.0)",
            "lowpass(v,0)",
            "highpass(v,-2)",
            "highpass(v,NaN)",
            "lowpass(v,1e309)",
            "lowpass(v,1k)",
            "highpass(v,100 Hz)",
            "lowpass(v,1+2)",
        ] {
            assert!(parse(bad, true).is_err(), "{bad}");
        }
        for spec in ["lowpass(v,1e3)", "highpass(v,5)"] {
            assert!(parse(spec, false).is_err());
        }
    }

    #[test]
    fn rolling_windows_match_independent_clipped_sorts_and_sums() -> Result<(), String> {
        // Duplicates exercise removal of individual observations. Independent
        // sweep coordinates may decrease and repeat.
        let input: Vec<_> = (0_i32..81)
            .map(|i| [f64::from(-i / 3), f64::from((i * 137) % 13 - 6)])
            .collect();
        for width in [3_usize, 5, 11, 101, 1001] {
            let mut means = input.clone();
            let mut medians = input.clone();
            filter(&format!("smooth(v,{width})"), false)?.apply(&mut means)?;
            filter(&format!("median(v,{width})"), false)?.apply(&mut medians)?;
            for (i, point) in input.iter().enumerate() {
                let start = i.saturating_sub(width / 2);
                let end = (i + width / 2 + 1).min(input.len());
                let mut values: Vec<_> = input[start..end].iter().map(|p| p[1]).collect();
                values.sort_by(f64::total_cmp);
                let count = values.len();
                let average = values.iter().sum::<f64>()
                    / f64::from(u16::try_from(count).map_err(|why| why.to_string())?);
                let median = values[(count - 1) / 2].midpoint(values[count / 2]);
                assert_eq!(point[0].to_bits(), means[i][0].to_bits());
                assert_eq!(point[0].to_bits(), medians[i][0].to_bits());
                assert!((means[i][1] - average).abs() < 1e-14);
                assert!((medians[i][1] - median).abs() < 1e-14);
            }
        }
        Ok(())
    }

    #[test]
    fn mean_retains_small_signal_and_both_windows_handle_large_values() -> Result<(), String> {
        let mut points = [[0.0, 1e16], [1.0, 1.0], [2.0, -1e16]];
        filter("smooth(v,3)", true)?.apply(&mut points)?;
        assert!((points[1][1] - 1.0 / 3.0).abs() < f64::EPSILON);
        for spec in ["smooth(v,3)", "median(v,3)"] {
            let mut pair = [[0.0, f64::MAX], [1.0, f64::MAX]];
            filter(spec, true)?.apply(&mut pair)?;
            assert_eq!(pair[0][1].to_bits(), f64::MAX.to_bits());
            let mut single = [[1.0, -2.0]];
            filter(spec, true)?.apply(&mut single)?;
            assert_eq!(single[0][1].to_bits(), (-2.0f64).to_bits());
        }
        Ok(())
    }

    #[test]
    fn rc_uses_elapsed_time_and_complementary_initial_conditions() -> Result<(), String> {
        let half = LN_2 / (TAU * 100.0);
        let original = [
            [0.0, 2.0],
            [half, 10.0],
            [3.0 * half, 10.0],
            [4.0 * half, -1.0],
        ];
        let mut low = original;
        let mut high = original;
        filter("lowpass(v,1e2)", true)?.apply(&mut low)?;
        filter("highpass(v,100.0)", true)?.apply(&mut high)?;
        // The error halves once, twice, then once again.
        for (i, target) in [2.0, 6.0, 9.0, 4.0].into_iter().enumerate() {
            assert_eq!(low[i][0].to_bits(), original[i][0].to_bits());
            assert_eq!(high[i][0].to_bits(), original[i][0].to_bits());
            assert!((low[i][1] - target).abs() < 1e-13);
            assert!((high[i][1] - (original[i][1] - target)).abs() < 1e-13);
        }
        let mut tiny = [[0.0, 0.0], [1e-20, 1.0]];
        filter("lowpass(v,1)", true)?.apply(&mut tiny)?;
        assert!(TAU.mul_add(-1e-20, tiny[1][1]).abs() < 1e-34);
        Ok(())
    }

    #[test]
    fn rejects_nonfinite_values_and_nonincreasing_time() -> Result<(), String> {
        let mut overflow = [[-f64::MAX, 1.0], [f64::MAX, 2.0]];
        assert!(
            filter("lowpass(v,1e-310)", true)?
                .apply(&mut overflow)
                .is_err()
        );
        let mut beyond_range = [[0.0, f64::MAX], [1e-6, -f64::MAX]];
        assert!(
            filter("highpass(v,1)", true)?
                .apply(&mut beyond_range)
                .is_err()
        );
        for spec in [
            "smooth(v,5)",
            "median(v,3)",
            "lowpass(v,1)",
            "highpass(v,2)",
        ] {
            assert!(filter(spec, true)?.apply(&mut []).is_err());
            for invalid in [
                [0.0, 2.0],
                [-1.0, 2.0],
                [f64::INFINITY, 1.0],
                [1.0, f64::NAN],
            ] {
                let mut points = [[0.0, 1.0], invalid];
                assert!(filter(spec, true)?.apply(&mut points).is_err());
                assert_eq!(points[0][1].to_bits(), 1.0_f64.to_bits());
            }
        }
        Ok(())
    }
}
