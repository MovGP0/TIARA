//! Typed run settings shared by desktop adapters. Solvers stay independent of UI.

use crate::dc_sweep::{LogarithmicRange, NestedSweep, Request};
use crate::spice_netlist::{Analysis, DcSweepRange, TransientInitialState};
use serde::{Deserialize, Serialize};

/// Independent retained settings for the analysis dialogs.
/// Keeping one group must not replace another group.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub struct AnalysisSettings {
    pub dc_transfer: DcTransferSettings,
    pub transient: TransientSettings,
    pub ac_transfer: AcTransferSettings,
    pub temperature: TemperatureSettings,
    pub noise: crate::noise::NoiseSettings,
}

/// The three Celsius sweep fields in the reference Temperature Analysis dialog.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TemperatureSettings {
    pub start: String,
    pub end: String,
    pub points: String,
}

impl Default for TemperatureSettings {
    fn default() -> Self {
        Self {
            start: "27".into(),
            end: "100".into(),
            points: "10".into(),
        }
    }
}

impl TemperatureSettings {
    /// Produces the reference `.DC TEMP` directive, with both endpoints included.
    /// # Errors
    /// Rejects invalid fields instead of emitting the reference's invalid-input fallback.
    pub fn request(&self) -> Result<Analysis, String> {
        let (from, to, step) = self.range(|_| {})?;
        Ok(Analysis::DcSweep {
            source: crate::temperature::SWEPT.into(),
            from: from.to_string(),
            to: to.to_string(),
            step: step.to_string(),
        })
    }

    fn range(&self, mut sample: impl FnMut(f64)) -> Result<(f64, f64, f64), String> {
        let from = number("Start temperature", &self.start)?;
        let to = number("End temperature", &self.end)?;
        if from <= -273.15 {
            return Err("Start temperature must be above absolute zero.".into());
        }
        if to <= from {
            return Err("End temperature must be greater than Start temperature".into());
        }
        let intervals = self
            .points
            .trim()
            .parse::<u32>()
            .ok()
            .filter(|count| (2..=100_000).contains(count))
            .ok_or("Number of points must be an integer between 2 and 100000")?
            - 1;
        let step = (to - from) / f64::from(intervals);
        if !step.is_finite() || step <= 0.0 || from + step <= from {
            return Err("Temperature increment cannot be represented".into());
        }
        // Preserve the exact count even when the step is rounded. Precision
        // can change across the interval, so check more than the first step.
        sample(from);
        let mut prev = from;
        for i in 1..=intervals {
            let t = if i == intervals {
                to
            } else {
                step.mul_add(f64::from(i), from)
            };
            if !t.is_finite() || t <= prev || t > to {
                return Err("Temperature increment cannot be represented".into());
            }
            sample(t);
            prev = t;
        }
        Ok((from, to, step))
    }

    pub(crate) fn samples(&self) -> Result<Vec<f64>, String> {
        let mut values = Vec::new();
        self.range(|t| values.push(t))?;
        Ok(values)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Spacing {
    #[default]
    Linear,
    Logarithmic,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SweepSettings {
    pub start: String,
    pub end: String,
    pub points: String,
    pub input: String,
    pub sweep_type: Spacing,
}

impl Default for SweepSettings {
    fn default() -> Self {
        Self {
            start: "0".into(),
            end: "5".into(),
            points: "100".into(),
            input: String::new(),
            sweep_type: Spacing::Linear,
        }
    }
}

fn number(field: &str, text: &str) -> Result<f64, String> {
    schematic_value(field, text, false)
}

/// Read a schematic field using the owning editor's numeric syntax.
/// Native analysis uses SI prefixes. Drafts and SPICE use case-insensitive scales.
///
/// # Errors
/// Rejects invalid expressions, nonfinite results and oversized input.
pub fn schematic_value(field: &str, text: &str, native: bool) -> Result<f64, String> {
    if text.len() > 256 {
        return Err(format!("{field} is too long"));
    }
    let result = if native {
        crate::expression::evaluate_native(text)
    } else {
        crate::expression::evaluate(text)
    };
    result
        .ok()
        .filter(|value| value.is_finite())
        .ok_or_else(|| format!("{field} must be a finite number"))
}

/// Parse a single AC nodal frequency in hertz using SPICE scales.
///
/// # Errors
/// Requires a finite, positive frequency.
pub fn ac_nodal_frequency(text: &str) -> Result<f64, String> {
    schematic_frequency(text, false)
}

/// Parse the test frequency for a native or draft schematic.
///
/// # Errors
/// Requires a finite, positive frequency.
pub fn schematic_frequency(text: &str, native: bool) -> Result<f64, String> {
    let frequency = schematic_value("Frequency", text, native)?;
    if frequency <= 0.0 {
        return Err("Frequency must be greater than zero".into());
    }
    Ok(frequency)
}

/// Builds the single test frequency request used by AC nodal analysis.
///
/// # Errors
/// Requires a finite, positive frequency.
pub fn ac_nodal_request(text: &str) -> Result<Analysis, String> {
    let frequency = ac_nodal_frequency(text)?.to_string();
    Ok(Analysis::Ac {
        sweep: crate::spice_netlist::Sweep::Linear,
        points: 1,
        from: frequency.clone(),
        to: frequency,
    })
}

impl SweepSettings {
    fn fields(
        &self,
        nested: bool,
        sources: &[String],
        native: bool,
    ) -> Result<(String, f64, f64, usize), String> {
        let name = if nested { "Nested sweep" } else { "Main sweep" };
        let matching: Vec<_> = sources
            .iter()
            .filter(|source| source.eq_ignore_ascii_case(self.input.trim()))
            .collect();
        if matching.len() != 1 {
            return Err(format!("{name} input must name one available sweep target"));
        }
        let from = schematic_value(&format!("{name} Start value"), &self.start, native)?;
        let to = schematic_value(&format!("{name} End value"), &self.end, native)?;
        crate::dc_sweep::validate_resistive_bounds(matching[0], from, to, nested)?;
        if from.partial_cmp(&to) == Some(std::cmp::Ordering::Equal) {
            return Err(format!(
                "{name} Start value and End value must be different"
            ));
        }
        let count = self
            .points
            .trim()
            .parse::<usize>()
            .ok()
            .filter(|count| (2..=crate::dc_sweep::MAX_CASES).contains(count))
            .ok_or_else(|| {
                format!(
                    "{name} Number of points must be an integer between 2 and {}",
                    crate::dc_sweep::MAX_CASES
                )
            })?;
        Ok((matching[0].clone(), from, to, count))
    }

    fn linear(
        &self,
        nested: bool,
        sources: &[String],
        native: bool,
    ) -> Result<(DcSweepRange, usize), String> {
        let name = if nested { "Nested sweep" } else { "Main sweep" };
        if self.sweep_type != Spacing::Linear {
            return Err(format!(
                "{name}: logarithmic DC spacing is not supported yet"
            ));
        }
        let (source, from, to, count) = self.fields(nested, sources, native)?;
        let intervals =
            u32::try_from(count - 1).map_err(|_| format!("{name} has too many points"))?;
        let step = (to - from) / f64::from(intervals);
        if !step.is_finite() || step.abs() <= 0.0 {
            return Err(format!("{name} increment cannot be represented"));
        }
        Ok((
            DcSweepRange {
                source,
                from: from.to_string(),
                to: to.to_string(),
                step: step.to_string(),
            },
            count,
        ))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DcTransferSettings {
    pub main: SweepSettings,
    pub nested: SweepSettings,
    pub hysteresis: bool,
    pub fine_dc: bool,
}

impl DcTransferSettings {
    /// A complete logical DC request, including nested logarithmic spacing.
    /// # Errors
    /// Names invalid fields, source choices, unsupported options and excessive runs.
    pub fn request(&self, sources: &[String]) -> Result<Request, String> {
        self.schematic_request(sources, false)
    }

    /// Validate both sweep ranges in the owning schematic's dialect.
    /// # Errors
    /// Names invalid fields, source choices, unsupported options and excessive runs.
    pub fn schematic_request(&self, sources: &[String], native: bool) -> Result<Request, String> {
        let (main, main_count) = self.main.linear(false, sources, native)?;
        if self.hysteresis {
            return Err("Hysteresis DC runs are not supported yet".into());
        }
        if self.fine_dc {
            return Err("Fine DC is not supported yet".into());
        }
        let nested = if self.nested.input.is_empty() {
            None
        } else {
            let (nested, count) = if self.nested.sweep_type == Spacing::Linear {
                let (range, count) = self.nested.linear(true, sources, native)?;
                (NestedSweep::Linear(range), count)
            } else {
                let (source, from, to, count) = self.nested.fields(true, sources, native)?;
                (
                    NestedSweep::Logarithmic(LogarithmicRange {
                        source,
                        from: from.to_string(),
                        to: to.to_string(),
                        points: count,
                    }),
                    count,
                )
            };
            if main_count
                .checked_mul(count)
                .is_none_or(|cases| cases > crate::dc_sweep::MAX_CASES)
            {
                return Err(format!(
                    "The combined sweep must not exceed {} cases",
                    crate::dc_sweep::MAX_CASES
                ));
            }
            Some(nested)
        };
        let request = Request { main, nested };
        request.validate()?;
        Ok(request)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum StartingPoint {
    #[default]
    CalculateOperatingPoint,
    UseInitialConditions,
    ZeroInitialValues,
}

impl StartingPoint {
    /// Maps the dialog selection to the transient solver's startup state.
    #[must_use]
    pub const fn transient_initial_state(self) -> TransientInitialState {
        match self {
            Self::CalculateOperatingPoint => TransientInitialState::OperatingPoint,
            Self::UseInitialConditions => TransientInitialState::Saved,
            Self::ZeroInitialValues => TransientInitialState::Zero,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TransientSettings {
    pub start_display: String,
    pub end_display: String,
    /// Optional per-run integration ceiling in seconds. Omission defers to the circuit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_step: Option<String>,
    pub starting_point: StartingPoint,
    pub draw_excitation: bool,
    pub use_switch_model: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub integration: Option<tiara_circuit::schematic_file::TransientIntegration>,
}

impl Default for TransientSettings {
    fn default() -> Self {
        Self {
            start_display: "0".into(),
            end_display: "1u".into(),
            max_step: None,
            starting_point: StartingPoint::default(),
            draw_excitation: true,
            use_switch_model: false,
            integration: None,
        }
    }
}

impl TransientSettings {
    /// Return the display interval and optional integration ceiling in seconds.
    /// # Errors
    /// Refuses invalid display times, ceilings and excessive step counts.
    pub fn timing(&self) -> Result<(f64, Option<f64>), String> {
        self.schematic_timing(false)
    }

    /// Validate the time window and step ceiling in the owning schematic's dialect.
    /// # Errors
    /// Refuses invalid display times, ceilings and excessive step counts.
    pub fn schematic_timing(&self, native: bool) -> Result<(f64, Option<f64>), String> {
        let start = schematic_value("Start display", &self.start_display, native)?;
        let stop = schematic_value("End display", &self.end_display, native)?;
        self.checked_timing(start, stop, native)
    }

    fn checked_timing(
        &self,
        start: f64,
        stop: f64,
        native: bool,
    ) -> Result<(f64, Option<f64>), String> {
        if start < 0.0 {
            return Err("Start display must be a finite, non-negative time".into());
        }
        if stop < 0.0 {
            return Err("End display must be a finite, non-negative time".into());
        }
        if stop <= start {
            return Err("End display must be greater than Start display".into());
        }
        let interval = (stop - start) / 1000.0;
        if interval <= 0. || start + interval <= start || stop - interval >= stop {
            return Err("The transient display intervals are too small to distinguish.".into());
        }
        let max_step = self
            .max_step
            .as_deref()
            .filter(|text| !text.trim().is_empty())
            .map(|text| {
                let ceiling = schematic_value("Maximum time step", text, native)?;
                if ceiling <= 0. {
                    return Err("Maximum time step must be positive.".to_owned());
                }
                crate::transient_timing::validate_display_steps(start, interval, ceiling)?;
                Ok(ceiling)
            })
            .transpose()?;
        Ok((interval, max_step))
    }

    /// A transient with the reference's thousand intervals across the display window.
    /// # Errors
    /// Names invalid times, integration settings, and unsupported switch options.
    pub fn request(&self) -> Result<Analysis, String> {
        self.schematic_request(false)
    }

    /// Capture a timed simulation with native controls translated to seconds.
    /// # Errors
    /// Names invalid times, integration settings and unsupported switch options.
    pub fn schematic_request(&self, native: bool) -> Result<Analysis, String> {
        let start = schematic_value("Start display", &self.start_display, native)?;
        let stop = schematic_value("End display", &self.end_display, native)?;
        let (interval, max_step) = self.checked_timing(start, stop, native)?;
        if self.use_switch_model {
            return Err("Use switch model is not supported by the simulation adapter".into());
        }
        if let Some(integration) = self.integration {
            integration.validate()?;
        }
        Ok(Analysis::TransientConfigured {
            max_step: max_step.map(|value| value.to_string()),
            integration: self.integration,
            step: interval.to_string(),
            stop: if native {
                stop.to_string()
            } else {
                self.end_display.clone()
            },
            start: if native {
                start.to_string()
            } else {
                self.start_display.clone()
            },
            initial_state: self.starting_point.transient_initial_state(),
        })
    }
}

/// Builds the transient request for a parsed SPICE command.
///
/// A zero print step or a rounded count at most two selects accepted-step
/// output in TINA. The configured step is zero in that mode.
///
/// # Errors
/// Refuses a grid or integration range that exceeds the transient step budget.
pub fn spice_transient_request(
    arguments: tiara_circuit::spice_commands::transient::Arguments,
) -> Result<Analysis, String> {
    use crate::transient_timing::MAX_TRANSIENT_STEPS;

    let duration = arguments.final_time - arguments.no_print_until;
    // FUN_014e45d0 stores the rounded count. FUN_01342880 uses the full
    // display duration divided by that count when it is larger than two.
    let intervals = if arguments.print_step > 0.0 {
        (duration / arguments.print_step).round_ties_even()
    } else {
        0.0
    };
    // The .TRAN handler restores the built-in ceiling when no TMAX was supplied.
    let ceiling = arguments.step_ceiling.unwrap_or(1e10);
    let (interval, integration_step) = if intervals > 2.0 {
        let normalized = duration / intervals;
        // An integral number of requested steps can round differently when
        // reconstructed from the stop time (9 ns / 18 is just below 0.5 ns).
        // Keep the authored cadence in that case, so reports land on the
        // right side of source edges. Never move an actual discontinuity.
        let interval = if normalized
            .to_bits()
            .abs_diff(arguments.print_step.to_bits())
            <= 1
        {
            arguments.print_step
        } else {
            normalized
        };
        (interval, interval.min(ceiling))
    } else {
        (0.0, ceiling)
    };
    if intervals > f64::from(MAX_TRANSIENT_STEPS)
        || arguments.final_time / integration_step > f64::from(MAX_TRANSIENT_STEPS)
    {
        return Err(
            "The .tran request exceeds one million integration steps or output intervals.".into(),
        );
    }
    Ok(Analysis::TransientConfigured {
        step: interval.to_string(),
        start: arguments.no_print_until.to_string(),
        stop: arguments.final_time.to_string(),
        max_step: Some(ceiling.to_string()),
        initial_state: if arguments.startup_requested {
            TransientInitialState::Saved
        } else {
            TransientInitialState::OperatingPoint
        },
        integration: None,
    })
}

pub use tiara_circuit::schematic_file::AcDiagram;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AcTransferSettings {
    pub start_frequency: String,
    pub end_frequency: String,
    pub points: String,
    pub sweep_type: Spacing,
    pub diagrams: Vec<AcDiagram>,
    pub loop_gain_only: bool,
}

/// A checked native sweep request and the corresponding circuit settings.
pub struct NativeAcTransferRequest {
    pub setup: tiara_circuit::schematic_file::AcTransferSetup,
    pub analysis: Analysis,
    pub logarithmic_grid: Option<Vec<f64>>,
}

impl Default for AcTransferSettings {
    fn default() -> Self {
        Self {
            start_frequency: "10".into(),
            end_frequency: "1meg".into(),
            points: "100".into(),
            sweep_type: Spacing::Logarithmic,
            diagrams: vec![AcDiagram::Bode],
            loop_gain_only: false,
        }
    }
}

/// Build the TINA directive grid. Both LIN and DEC specify intervals over
/// the entire range, distinct from the total samples in the settings dialog.
///
/// # Errors
/// Reject invalid intervals or frequencies that round to the same value.
pub fn spice_ac_grid(arguments: crate::spice_commands::ac::Arguments) -> Result<Vec<f64>, String> {
    use crate::spice_netlist::Sweep;
    if arguments.points == 0
        || !arguments.start_hz.is_finite()
        || arguments.start_hz <= 0.0
        || !matches!(arguments.sweep, Sweep::Linear | Sweep::Decade)
    {
        return Err("Invalid SPICE AC range or sweep type.".into());
    }
    // The parser stores a Word. Reject counts outside that range before
    // execution so a wrapped zero cannot make the frequency loop stall.
    let intervals = u16::try_from(arguments.points)
        .map_err(|_| "The SPICE AC interval count must be at most 65535.")?;
    let start = arguments.start_hz;
    let end = arguments.end_hz;
    let first_log = start.ln();
    let log_span = end.ln() - first_log;
    let grid = std::iter::once(start)
        .chain((1..intervals).map(|index| {
            let fraction = f64::from(index) / f64::from(intervals);
            if arguments.sweep == Sweep::Linear {
                (end - start).mul_add(fraction, start)
            } else {
                log_span.mul_add(fraction, first_log).exp()
            }
        }))
        .chain(std::iter::once(end))
        .collect::<Vec<_>>();
    if grid
        .windows(2)
        .any(|pair| pair[0] >= pair[1] || !pair[1].is_finite())
    {
        return Err("The requested SPICE AC frequencies cannot be distinguished.".into());
    }
    Ok(grid)
}

impl AcTransferSettings {
    /// A SPICE AC directive, bounded before the solver allocates frequencies.
    /// Invalid integer text uses 100, as the reference's integer editor does.
    /// # Errors
    /// Names invalid frequencies, excessive runs and unavailable loop-gain mapping.
    pub fn request(&self) -> Result<Analysis, String> {
        use crate::spice_netlist::Sweep;

        let (points, from, to) = self.validated_sweep(false)?;
        let sweep = match self.sweep_type {
            Spacing::Linear => Sweep::Linear,
            Spacing::Logarithmic => Sweep::Decade,
        };
        if matches!(sweep, Sweep::Decade) {
            let samples = ((to / from).log10() * f64::from(points)).round().max(1.0) + 1.0;
            if !samples.is_finite() || samples > 100_000.0 {
                return Err("The AC sweep must not exceed 100000 frequency samples".into());
            }
        }
        Ok(self.sweep_request(sweep, points))
    }

    /// Resolve a draft's total sample count without the native file's 16-bit
    /// storage limit or the points-per-decade interpretation of SPICE DEC.
    ///
    /// # Errors
    /// Rejects invalid settings or frequencies that round to the same value.
    pub fn draft_logarithmic_grid(&self) -> Result<Vec<f64>, String> {
        let (points, from, to) = self.validated_sweep(false)?;
        logarithmic_grid(points, from, to)
    }

    /// Validates a native sweep and returns its exact logarithmic grid when requested.
    /// Both endpoints count toward TINA's sample count.
    /// # Errors
    /// Names unsupported settings and a grid with indistinguishable frequencies.
    pub fn native_request(&self) -> Result<NativeAcTransferRequest, String> {
        self.sample_grid(true)
    }

    /// Use the same total sample count as the native dialog for draft
    /// instruments and editable netlists, retaining their SPICE scales.
    ///
    /// # Errors
    /// Rejects invalid or indistinguishable sweep values.
    pub fn spice_grid_request(&self) -> Result<NativeAcTransferRequest, String> {
        self.sample_grid(false)
    }

    fn sample_grid(&self, native: bool) -> Result<NativeAcTransferRequest, String> {
        use crate::spice_netlist::Sweep;

        let (points, from, to) = self.validated_sweep(native)?;
        let setup = tiara_circuit::schematic_file::AcTransferSetup {
            start: from,
            stop: to,
            points: u16::try_from(points)
                .map_err(|_| "Native AC Transfer Number of points must be at most 65535.")?,
            logarithmic: self.sweep_type == Spacing::Logarithmic,
        };
        setup.validate()?;
        let frequencies = (self.sweep_type == Spacing::Logarithmic)
            .then(|| logarithmic_grid(points, from, to))
            .transpose()?;
        Ok(NativeAcTransferRequest {
            setup,
            // A native expression such as 2*1M must never be reparsed as
            // SPICE at solver dispatch or when writing an external deck.
            analysis: Analysis::Ac {
                sweep: Sweep::Linear,
                points,
                from: from.to_string(),
                to: to.to_string(),
            },
            logarithmic_grid: frequencies,
        })
    }

    fn validated_sweep(&self, native: bool) -> Result<(u32, f64, f64), String> {
        let from = schematic_value("Start frequency", &self.start_frequency, native)?;
        let to = schematic_value("End frequency", &self.end_frequency, native)?;
        if from <= 0.0 {
            return Err("Start frequency must be greater than zero".into());
        }
        if to <= from {
            return Err("End frequency must be greater than Start frequency".into());
        }
        if self.points.len() > 256 {
            return Err("Number of points is too long".into());
        }
        let points = self.points.trim().parse::<u32>().unwrap_or(100);
        if points == 0 || points > 100_000 {
            return Err("Number of points must be between 1 and 100000".into());
        }
        if self.loop_gain_only {
            return Err("Show Loop Gain output only needs a loop-gain probe mapping, which is not supported yet".into());
        }
        Ok((points, from, to))
    }

    fn sweep_request(&self, sweep: crate::spice_netlist::Sweep, points: u32) -> Analysis {
        Analysis::Ac {
            sweep,
            points,
            from: self.start_frequency.clone(),
            to: self.end_frequency.clone(),
        }
    }
}

fn logarithmic_grid(points: u32, from: f64, to: f64) -> Result<Vec<f64>, String> {
    if points == 1 {
        return Ok(vec![from]);
    }
    let start = from.ln();
    let intervals = points - 1;
    let step = (to.ln() - start) / f64::from(intervals);
    let grid: Vec<_> = std::iter::once(from)
        .chain((1..intervals).map(|index| f64::from(index).mul_add(step, start).exp()))
        .chain(std::iter::once(to))
        .collect();
    if grid
        .windows(2)
        .any(|pair| pair[0] >= pair[1] || !pair[1].is_finite())
    {
        return Err("The requested AC frequencies cannot be distinguished.".into());
    }
    Ok(grid)
}

#[cfg(test)]
#[path = "analysis_request_tests.rs"]
mod analysis_request_tests;
