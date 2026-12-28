use std::borrow::Cow;
use std::collections::BTreeMap;

use tiara_circuit::model_library::{BoundParameter, ModelParameters, apply_parameter_values};
use tiara_circuit::schematic_document::Document;
use tiara_circuit::spice_commands::dc::{Arguments, Sampling, Sweep, Target, list_reversal};

use super::{
    MAX_CASES, MAX_RESULT_CELLS, NestedSetting, linear_values, request::logarithmic_grid,
    resistance::ResistiveTarget, run_nested_grid, source_line, validate_family,
};
use crate::simulator::Table;
use crate::spice_netlist::{Analysis, DcSweepRange, Netlist, for_spice_command_case};
use crate::temperature;

/// The sweep grids captured for one SPICE editor DC command.
#[derive(Debug)]
pub struct CommandRequest {
    main: CommandSweep,
    nested: Option<CommandSweep>,
    document: Option<Box<Document>>,
}

#[derive(Debug)]
struct CommandSweep {
    label: String,
    target: SweepTarget,
    values: Vec<f64>,
    linear: Option<DcSweepRange>,
}

#[derive(Debug)]
enum SweepTarget {
    Source,
    /// Sweep the saved nominal setting. The fault keeps the actual
    /// terminal constraint fixed, even when the axis is nested.
    Faulted(String),
    Temperature,
    Parameter(String),
    Resistive(ResistiveTarget),
    Model {
        kind: String,
        model: String,
        parameter: String,
        binding: Option<Box<BoundParameter>>,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Position {
    Main,
    Nested,
}

impl CommandRequest {
    /// Capture the dialog's point-count grid without applying the SPICE
    /// command language's distinct interval limits and rounding rules.
    ///
    /// # Errors
    /// Rejects invalid grids or parameters absent from this circuit.
    pub fn from_schematic(request: super::Request, document: &Document) -> Result<Self, String> {
        let grid = request.source_grid()?;
        let axis = |axis: super::SourceAxis, linear: Option<DcSweepRange>| -> Result<_, String> {
            let (target, linear) = if let Some(name) = axis.name.strip_prefix("PARAM ") {
                if !document.global_parameters().contains(name) {
                    return Err(format!("{name} is not a declared global parameter."));
                }
                (SweepTarget::Parameter(name.into()), None)
            } else if let Some(target) =
                ResistiveTarget::capture(&axis, document, linear.is_none())?
            {
                (SweepTarget::Resistive(target), None)
            } else {
                (SweepTarget::Source, linear)
            };
            let mut sweep = CommandSweep {
                label: axis.name,
                values: axis.values,
                target,
                linear,
            };
            sweep.bind_fault(document)?;
            Ok(sweep)
        };
        let mut captured = Self {
            main: axis(grid.main, Some(request.main))?,
            nested: grid.nested.map(|outer| axis(outer, None)).transpose()?,
            document: None,
        };
        if captured.sweeps_parameters() {
            captured.document = Some(Box::new(document.clone()));
        }
        Ok(captured)
    }

    /// Number of complete sets of output columns in a successful solve.
    #[must_use]
    pub fn family_count(&self) -> usize {
        self.nested.as_ref().map_or(1, |outer| outer.values.len())
    }

    /// Captures the native command grid for each target.
    ///
    /// # Errors
    /// Refuses unsupported targets, invalid grids and excessive case counts.
    pub fn from_spice(arguments: Arguments) -> Result<Self, String> {
        if matches!(&arguments.main.sampling, Sampling::List(_)) && arguments.nested.is_some() {
            return Err("A main LIST must be the final sweep in the DC command.".into());
        }
        let main = CommandSweep::new(arguments.main, Position::Main)?;
        let nested = arguments
            .nested
            .map(|sweep| CommandSweep::new(sweep, Position::Nested))
            .transpose()?;
        if let Some(outer) = &nested {
            if main.label.eq_ignore_ascii_case(&outer.label) {
                return Err("Main sweep and Nested sweep must use different targets".into());
            }
            if main.values.len().saturating_mul(outer.values.len()) > MAX_CASES {
                return Err(format!("The combined sweep exceeds {MAX_CASES} cases"));
            }
        }
        Ok(Self {
            main,
            nested,
            document: None,
        })
    }

    pub(crate) fn into_source_grid(self) -> Result<super::SourceGrid, String> {
        let axis = |s: CommandSweep| {
            if matches!(s.target, SweepTarget::Parameter(_)) {
                return Err("Global parameter sweeps require a captured schematic.".to_owned());
            }
            Ok(super::SourceAxis {
                name: s.label,
                values: s.values,
            })
        };
        Ok(super::SourceGrid {
            main: axis(self.main)?,
            nested: self.nested.map(axis).transpose()?,
        })
    }

    /// Captures the circuit and model definitions for temporary parameter cases.
    ///
    /// # Errors
    /// Refuses an unresolved source, undeclared parameter or incompatible model.
    pub fn bind_document(mut self, document: &Document, netlist: &Netlist) -> Result<Self, String> {
        let models = self
            .sweeps_models()
            .then(|| ModelParameters::from_netlist(netlist))
            .transpose()?;
        for sweep in std::iter::once(&mut self.main).chain(self.nested.as_mut()) {
            sweep.bind_fault(document)?;
            // Detect unresolved sources before the editor stops an interactive
            // run. Parameter cases can repair an incomplete baseline deck, so
            // keep the per-case check in run_family as well.
            if matches!(sweep.target, SweepTarget::Source) && netlist.wanting.is_empty() {
                source_line(netlist, &sweep.label)?;
            }
            if let Some(name) = sweep.parameter()
                && !document.global_parameters().contains(name)
            {
                return Err(format!(
                    "{} is not a declared global parameter.",
                    sweep.label
                ));
            }
            if let SweepTarget::Model {
                kind,
                model,
                parameter,
                binding,
            } = &mut sweep.target
            {
                let models = models
                    .as_ref()
                    .ok_or("The command has no captured SPICE models.")?;
                *binding = Some(Box::new(models.bind(kind, model, parameter)?));
            }
        }
        if let Some(first) = self.main.model_binding()?
            && let Some(nested) = &self.nested
            && nested.model_binding()? == Some(first)
        {
            return Err("Main sweep and Nested sweep must use different targets".into());
        }
        if self.sweeps_parameters() {
            self.document = Some(Box::new(document.clone()));
        }
        Ok(self)
    }

    /// Whether the command recompiles the deck with temporary bindings.
    #[must_use]
    pub fn sweeps_parameters(&self) -> bool {
        self.main.parameter().is_some()
            || self
                .nested
                .as_ref()
                .and_then(CommandSweep::parameter)
                .is_some()
    }

    /// A temperature sweep needs a solver that can apply its Celsius samples.
    #[must_use]
    pub fn sweeps_temperature(&self) -> bool {
        self.main.is_temperature()
            || self
                .nested
                .as_ref()
                .is_some_and(CommandSweep::is_temperature)
    }

    /// Model cases override definitions through the external simulator.
    #[must_use]
    pub fn sweeps_models(&self) -> bool {
        std::iter::once(&self.main)
            .chain(self.nested.as_ref())
            .any(|sweep| matches!(sweep.target, SweepTarget::Model { .. }))
    }

    /// Runs every authored sample through the normal DC solver.
    ///
    /// # Errors
    /// Refuses invalid sources, mismatched data and failed solves without returning partial results.
    pub fn run(
        &self,
        netlist: &Netlist,
        solve: impl FnMut(&Netlist) -> Result<Table, String>,
    ) -> Result<Table, String> {
        self.run_measured(netlist, solve, |_| Ok(()))
    }

    /// Measure each complete family after inserting its horizontal axis but
    /// before qualifying output columns with the nested sweep value.
    ///
    /// # Errors
    /// Propagates solve, measurement and table alignment failures.
    pub fn run_measured(
        &self,
        netlist: &Netlist,
        mut solve: impl FnMut(&Netlist) -> Result<Table, String>,
        mut measure: impl FnMut(&mut Table) -> Result<(), String>,
    ) -> Result<Table, String> {
        let mut family = |outer| {
            let mut table = self.run_family(netlist, outer, &mut solve)?;
            measure(&mut table)?;
            Ok::<_, String>(table)
        };
        if let Some(outer) = &self.nested {
            run_nested_grid(
                &self.main.label,
                &self.main.values,
                &outer.label,
                &outer.values,
                |value| family(Some((outer, value))),
            )
        } else {
            let table = family(None)?;
            if let Some(range) = &self.main.linear {
                validate_family(&table, &self.main.values, &range.source, None)?;
                if table.rows.len().saturating_mul(table.columns.len()) > MAX_RESULT_CELLS {
                    return Err("DC result exceeds the table size limit.".into());
                }
            }
            Ok(table)
        }
    }

    fn run_family(
        &self,
        base: &Netlist,
        outer: Option<(&CommandSweep, f64)>,
        solve: &mut impl FnMut(&Netlist) -> Result<Table, String>,
    ) -> Result<Table, String> {
        let deck_for = |main| -> Result<_, String> {
            let mut deck = self.case_deck(base, [main, outer])?;
            if let Some((axis, value)) = outer
                && !axis.changes_deck()
            {
                let setting = if axis.is_temperature() {
                    NestedSetting::temperature(&deck)
                } else {
                    NestedSetting::source(&deck, &axis.label)?
                };
                setting.apply(deck.to_mut(), value);
            }
            Ok(deck)
        };
        if self.main.changes_deck() {
            let label = &self.main.label;
            return collect_exact(label, &self.main.values, |value| {
                let mut deck = deck_for(Some((&self.main, value)))?.into_owned();
                deck.asking = Some(Analysis::OperatingPoint);
                let mut table = solve(&deck)?;
                table.columns.insert(0, label.clone());
                for row in &mut table.rows {
                    row.insert(0, value);
                }
                Ok(table)
            });
        }
        let deck = deck_for(None)?;
        if !self.main.is_temperature() {
            source_line(&deck, &self.main.label)?;
        }
        self.main.run(&deck, solve)
    }

    fn case_deck<'a>(
        &self,
        base: &'a Netlist,
        points: [Option<(&CommandSweep, f64)>; 2],
    ) -> Result<Cow<'a, Netlist>, String> {
        let mut globals = BTreeMap::new();
        let mut models = Vec::new();
        for (axis, value) in points.into_iter().flatten() {
            if let Some(name) = axis.parameter() {
                globals.insert(name.to_ascii_lowercase(), value);
            }
            if let Some(binding) = axis.model_binding()? {
                models.push((binding, value));
            }
        }
        let mut deck = if globals.is_empty() {
            Cow::Borrowed(base)
        } else {
            let document = self.document.as_deref().ok_or_else(|| {
                "A DC global parameter sweep requires its captured circuit.".to_owned()
            })?;
            Cow::Owned(for_spice_command_case(document, &base.title, globals))
        };
        if !deck.wanting.is_empty() {
            return Err(deck.wanting.join("\n"));
        }
        if !models.is_empty() {
            apply_parameter_values(deck.to_mut(), models)?;
        }
        // A PARAM case may have changed the total resistance. Bind the
        // requested wiper position or resistor to that case's actual cards.
        for (axis, value) in points.into_iter().flatten() {
            match &axis.target {
                SweepTarget::Resistive(target) => target.apply(deck.to_mut(), value)?,
                SweepTarget::Faulted(branch)
                    if !deck.lines.iter().any(|line| {
                        line.split_whitespace()
                            .next()
                            .is_some_and(|card| card.eq_ignore_ascii_case(branch))
                    }) =>
                {
                    return Err(format!("{}: the fault branch is missing.", axis.label));
                }
                _ => {}
            }
        }
        Ok(deck)
    }
}

impl CommandSweep {
    fn bind_fault(&mut self, document: &Document) -> Result<(), String> {
        use crate::spice_netlist::{element_references, fault_model};
        if !document.faults_enabled()
            || !matches!(self.target, SweepTarget::Source | SweepTarget::Resistive(_))
        {
            return Ok(());
        }
        let references = element_references(document);
        for part in document.parts() {
            let (Some(model), Some(name)) = (fault_model(document, part), references.get(&part.id))
            else {
                continue;
            };
            let branch = model.branch(name);
            if self.label.eq_ignore_ascii_case(name) {
                self.target = SweepTarget::Faulted(branch);
                self.linear = None;
                break;
            }
            if self.label.eq_ignore_ascii_case(&branch) {
                return Err(format!(
                    "{name}: select the original component to sweep its nominal value."
                ));
            }
        }
        Ok(())
    }

    fn new(sweep: Sweep, position: Position) -> Result<Self, String> {
        let (label, target) = match sweep.target {
            Target::Named(name) => (name, SweepTarget::Source),
            Target::Temperature => (temperature::SWEPT.into(), SweepTarget::Temperature),
            Target::GlobalParameter(parameter) => (
                format!("PARAM {parameter}"),
                SweepTarget::Parameter(parameter),
            ),
            Target::ModelParameter {
                model_type,
                model,
                parameter,
            } => (
                format!("{model_type} {model}({parameter})"),
                SweepTarget::Model {
                    kind: model_type,
                    model,
                    parameter,
                    binding: None,
                },
            ),
        };
        let (values, linear) = match sweep.sampling {
            Sampling::Linear {
                start,
                end,
                increment,
            } => {
                let (values, step) = linear_grid(start, end, increment, position)?;
                let linear = step
                    .filter(|_| matches!(target, SweepTarget::Source | SweepTarget::Temperature))
                    .map(|step| DcSweepRange {
                        source: label.clone(),
                        from: start.to_string(),
                        to: end.to_string(),
                        step: step.to_string(),
                    });
                (values, linear)
            }
            Sampling::Decade { start, end, points } => {
                (decade_grid(start, end, points, position)?, None)
            }
            Sampling::List(values) => {
                if values.is_empty() || values.iter().any(|value| !value.is_finite()) {
                    return Err("A DC list needs at least one finite value.".into());
                }
                if values.len() > usize::from(u16::MAX) {
                    return Err("A DC list must not exceed 65535 values.".into());
                }
                if position == Position::Main
                    && let Some(value) = list_reversal(&values)
                {
                    return Err(format!(
                        "DC main sweep list changes direction at value {value}."
                    ));
                }
                (values, None)
            }
        };
        Ok(Self {
            label,
            target,
            values,
            linear,
        })
    }

    const fn is_temperature(&self) -> bool {
        matches!(self.target, SweepTarget::Temperature)
    }

    const fn changes_deck(&self) -> bool {
        matches!(
            self.target,
            SweepTarget::Parameter(_)
                | SweepTarget::Model { .. }
                | SweepTarget::Resistive(_)
                | SweepTarget::Faulted(_)
        )
    }

    fn model_binding(&self) -> Result<Option<&BoundParameter>, String> {
        if let SweepTarget::Model { binding, .. } = &self.target {
            return binding
                .as_deref()
                .map(Some)
                .ok_or_else(|| format!("{} requires its captured SPICE model.", self.label));
        }
        Ok(None)
    }

    fn parameter(&self) -> Option<&str> {
        if let SweepTarget::Parameter(name) = &self.target {
            Some(name)
        } else {
            None
        }
    }

    fn run(
        &self,
        netlist: &Netlist,
        solve: &mut impl FnMut(&Netlist) -> Result<Table, String>,
    ) -> Result<Table, String> {
        if let Some(range) = &self.linear {
            let mut table = solve(&netlist.clone().asking_for(range.analysis()))?;
            // Some external solvers omit the last sample after rounding the
            // range/step ratio. Complete the endpoint only after checking the prefix.
            if let Some((end, prefix)) = self.values.split_last()
                && table.rows.len() == prefix.len()
            {
                validate_family(&table, prefix, &self.label, None)?;
                let expected = std::slice::from_ref(end);
                let endpoint = run_exact(netlist, &self.label, expected, solve)?;
                validate_family(&endpoint, expected, &self.label, Some(&table.columns))?;
                table.rows.extend(endpoint.rows);
            }
            Ok(table)
        } else {
            run_exact(netlist, &self.label, &self.values, solve)
        }
    }
}

fn linear_grid(
    start: f64,
    end: f64,
    increment: f64,
    position: Position,
) -> Result<(Vec<f64>, Option<f64>), String> {
    const LIMIT: f64 = 32_767.0;
    let span = end - start;
    if !start.is_finite() || !end.is_finite() || span == 0.0 || !span.is_finite() {
        return Err("DC LIN needs finite, distinct bounds with a representable range.".into());
    }
    if !increment.is_finite() || increment == 0.0 {
        return Err("DC LIN needs a finite, nonzero increment.".into());
    }
    // Subtracting separately rounded bounds can put an exact decimal
    // step count just below an integer (e.g. .8 to .9 by .1). Bound
    // roundoff in axis units and never absorb a meaningful part of a step.
    let step = increment.abs();
    let ratio = span.abs() / step;
    let nearest = ratio.round();
    let tolerance = (4. * f64::EPSILON * start.abs().max(end.abs())).min(1e-9 * step);
    let intervals = if step.mul_add(nearest, -span.abs()).abs() <= tolerance {
        nearest
    } else {
        ratio.trunc()
    };
    let intervals = match position {
        // FUN_014e4200 caps the main interval count. FUN_01323140
        // redistributes the mode-0 steps evenly over the complete range.
        Position::Main if intervals >= 1.0 => intervals.min(LIMIT),
        Position::Main => return Err("DC main LIN increment exceeds its range.".into()),
        // FUN_014e46f0 saves intervals + 1 in a signed word.
        Position::Nested if intervals >= LIMIT => {
            return Err(format!("DC nested LIN must not exceed {LIMIT} points."));
        }
        Position::Nested if intervals == 0.0 => return Ok((vec![start], None)),
        Position::Nested => intervals,
    };
    let step = span / intervals;
    Ok((linear_values(start, end, step)?, Some(step)))
}

fn decade_grid(start: f64, end: f64, count: u32, position: Position) -> Result<Vec<f64>, String> {
    const LIMIT: u32 = 32_767;
    if !start.is_finite() || !end.is_finite() || start <= 0.0 || end <= start || count == 0 {
        return Err("DC DEC needs finite, positive increasing bounds and a positive count.".into());
    }
    if position == Position::Main {
        // The SPICE editor invokes FUN_013236d0 in mode 0. Its
        // FUN_01323140 setup divides the main range by the stored count.
        if count > LIMIT {
            return Err(format!("DC main DEC must not exceed {LIMIT} intervals."));
        }
        let increment = (end - start) / f64::from(count);
        let mut values = Vec::new();
        for index in 0..=count {
            let value = if index == count {
                end
            } else {
                increment.mul_add(f64::from(index), start)
            };
            if values.last().is_some_and(|&previous| value <= previous) {
                return Err("DC main DEC samples cannot be represented distinctly.".into());
            }
            values.push(value);
            // FUN_013233e0 tests the remainder after accepting the sample.
            if end - value <= 1e-12 {
                break;
            }
        }
        return Ok(values);
    }

    // FUN_014e46f0 converts points per decade into a total point count.
    // FUN_017c58f0 then distributes those points over the full ratio.
    let ratio = end / start;
    let decades = if ratio.is_finite() {
        ratio.log10()
    } else {
        end.log10() - start.log10()
    };
    let intervals = (decades * f64::from(count)).trunc();
    if !(0.0..f64::from(LIMIT)).contains(&intervals) {
        return Err(format!("DC nested DEC must not exceed {LIMIT} points."));
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "The interval count is a bounded nonnegative integer."
    )]
    let points = intervals as usize + 1;
    logarithmic_grid(start, end, points)
}

fn run_exact(
    netlist: &Netlist,
    source: &str,
    values: &[f64],
    mut solve: impl FnMut(&Netlist) -> Result<Table, String>,
) -> Result<Table, String> {
    let mut request = netlist.clone();
    collect_exact(source, values, |value| {
        request.asking = Some(Analysis::DcSweep {
            source: source.into(),
            from: value.to_string(),
            to: value.to_string(),
            step: "1".into(),
        });
        solve(&request)
    })
}

fn collect_exact(
    source: &str,
    values: &[f64],
    mut solve: impl FnMut(f64) -> Result<Table, String>,
) -> Result<Table, String> {
    let mut result = Table::default();
    for (index, &value) in values.iter().enumerate() {
        let position = index + 1;
        let where_failed = |why| format!("DC sample {position}, {source}={value}: {why}");
        let table = solve(value).map_err(where_failed)?;
        let columns = (!result.columns.is_empty()).then_some(result.columns.as_slice());
        validate_family(&table, &[value], source, columns).map_err(where_failed)?;
        if columns.is_none() {
            if values.len().saturating_mul(table.columns.len()) > MAX_RESULT_CELLS {
                return Err("DC result exceeds the table size limit.".into());
            }
            result.columns = table.columns;
        }
        for mut row in table.rows {
            row[0] = value;
            result.rows.push(row);
        }
    }
    Ok(result)
}
