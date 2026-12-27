//! CSD carries sampled electrical quantities, independent of the page's
//! styling, visible limits, circuit bindings and post-processor definitions.

use super::{AnalysisRun, RunTable, Table, next_result_id};
use tiara_formats::csd::{self, Sweep};

#[cfg(any(feature = "desktop", test))]
pub use write::export;

pub fn import(bytes: &[u8]) -> Result<AnalysisRun, String> {
    let data = csd::decode(bytes).map_err(|why| why.to_string())?;
    let (domain, name) = match data.sweep {
        Sweep::Time => ("time", "time".to_owned()),
        Sweep::Voltage(name) | Sweep::Current(name) => ("sweep", name),
    };
    let columns = std::iter::once(name)
        .chain(data.traces.iter().map(|trace| trace.name.clone()))
        .collect();
    let rows = data
        .x
        .into_iter()
        .enumerate()
        .map(|(index, x)| {
            std::iter::once(x)
                .chain(data.traces.iter().map(|trace| trace.values[index]))
                .collect()
        })
        .collect();
    let table = Table { columns, rows };
    Ok(AnalysisRun {
        id: next_result_id(),
        title: data.title,
        engine: "Common Simulation Data",
        domain,
        summary: tiara_simulation::run_results::described(&table),
        table: RunTable {
            columns: table.columns,
            rows: table.rows,
        },
        curve_groups: Vec::new(),
        output_groups: Vec::new(),
        processing: crate::editor::post_processor::Page::default(),
        sample_revision: None,
        speaker_audio: None,
        fourier_series: None,
        phasor_diagram: None,
        noise: None,
        nodal: crate::editor::analysis::NodalSamples::default(),
        curve_width: 0,
        plots: None,
        archive: None,
    })
}

#[cfg(any(feature = "desktop", test))]
mod write {
    use std::collections::{BTreeMap, BTreeSet};

    use super::super::{
        AnalogSamples, ArchivedResult, ChartAxis, CurveView, ObjectKind, legacy_text, tdr, text,
    };
    use super::{AnalysisRun, Sweep, csd};
    use csd::{Data, Trace, Unit};

    const DOMAIN: &str =
        "CSD supports real transient and single-source DC voltage/current sweeps only.";

    fn selection(width: usize, selected: &[usize]) -> Result<Vec<usize>, String> {
        let count = if selected.is_empty() {
            width
        } else {
            selected.len()
        };
        if !(1..=csd::MAX_TRACES).contains(&count) {
            return Err(format!(
                "Select 1 to {} electrical curves for CSD.",
                csd::MAX_TRACES
            ));
        }
        if selected.is_empty() {
            return Ok((0..width).collect());
        }
        let mut used = BTreeSet::new();
        if selected.iter().any(|&i| i >= width || !used.insert(i)) {
            return Err("CSD curve selection includes missing or repeated curves.".into());
        }
        Ok(selected.to_vec())
    }

    fn check_rows(rows: usize, curves: usize) -> Result<(), String> {
        if rows == 0 || rows > csd::MAX_VALUES / (curves + 1) {
            return Err("The selected curves are empty or exceed the CSD sample limit.".into());
        }
        Ok(())
    }

    fn quantity(label: &str, known: Option<Unit>) -> Result<(String, Unit), String> {
        let name = label.strip_prefix("Excitation ").unwrap_or(label);
        if let Ok(unit) = csd::trace_unit(name) {
            if known.is_some_and(|expected| unit != expected) {
                return Err(format!("CSD unit conflicts with the source name {label}."));
            }
            return Ok((name.into(), unit));
        }
        if let Some(unit) = known {
            let code = match unit {
                Unit::Volt => 'V',
                Unit::Ampere => 'I',
            };
            let expression = format!("{code}({label})");
            if csd::trace_unit(&expression).is_ok() {
                return Ok((expression, unit));
            }
        }
        Err(format!(
            "Cannot establish a CSD voltage or current expression for {label}. Select V(node) or I(branch) curves."
        ))
    }

    fn source(name: &str) -> Result<Sweep, String> {
        if ["voltage", "value", "index", "input"]
            .iter()
            .any(|caption| name.eq_ignore_ascii_case(caption))
        {
            return Err("CSD needs the DC source designator for this axis.".into());
        }
        csd::dc_sweep(name).map_err(|why| why.to_string())
    }

    fn computed(run: &AnalysisRun, plot: usize, selected: &[usize]) -> Result<Data, String> {
        let table = &run.table;
        if plot != 0 || run.plots.is_some() || run.processing.trajectory {
            return Err(DOMAIN.into());
        }
        let x_name = table.columns.first().ok_or(DOMAIN)?;
        let sweep = match run.domain {
            "time" if x_name.eq_ignore_ascii_case("time") => Sweep::Time,
            "sweep" => source(x_name)?,
            _ => return Err(DOMAIN.into()),
        };
        if run.output_groups.iter().any(|group| group.len() > 1) {
            return Err("CSD cannot represent a family of stepped curves.".into());
        }
        let indexes = selection(table.columns.len() - 1, selected)?;
        check_rows(table.rows.len(), indexes.len())?;
        if table
            .rows
            .iter()
            .any(|row| row.len() != table.columns.len())
        {
            return Err("CSD requires a complete rectangular sample table.".into());
        }
        let mut traces = Vec::with_capacity(indexes.len());
        for index in indexes {
            let column = index + 1;
            if run.processing.source_columns != 0 && column >= run.processing.source_columns {
                return Err("Post-processor curves lack verified CSD electrical units.".into());
            }
            // DC output markers and the speaker's differential samples are
            // measured voltages even if their native names are bare labels.
            let voltage = (run.domain == "sweep"
                && run
                    .output_groups
                    .iter()
                    .any(|ids| ids.as_slice() == [index]))
                || run
                    .speaker_audio
                    .as_ref()
                    .is_some_and(|audio| audio.channel_at(column).is_some());
            let (name, unit) = quantity(&table.columns[column], voltage.then_some(Unit::Volt))?;
            traces.push(Trace {
                name,
                unit,
                values: table.rows.iter().map(|row| row[column]).collect(),
            });
        }
        Ok(Data {
            title: String::new(),
            sweep,
            x: table.rows.iter().map(|row| row[0]).collect(),
            traces,
        })
    }

    fn suffix(axis: &ChartAxis<'_>) -> String {
        legacy_text(axis.unit_suffix)
            .trim()
            .trim_end_matches([')', ']'])
            .trim()
            .to_owned()
    }

    fn dc_axis(axis: &ChartAxis<'_>) -> Result<Sweep, String> {
        let caption = text(&axis.caption);
        let name = caption.trim().trim_end_matches(['(', '[']).trim_end();
        let sweep = source(name)?;
        match (&sweep, suffix(axis).as_str()) {
            (_, "") | (Sweep::Voltage(_), "V") | (Sweep::Current(_), "A") => Ok(sweep),
            _ => Err("The saved DC axis has ambiguous or conflicting CSD units.".into()),
        }
    }

    fn archived_quantity(axis: &ChartAxis<'_>, name: &str) -> Result<(String, Unit), String> {
        let known = match suffix(axis).as_str() {
            "V" => Some(Unit::Volt),
            "A" => Some(Unit::Ampere),
            "" => None,
            _ => return Err("The saved vertical axis has unsupported CSD units.".into()),
        };
        quantity(name, known)
    }

    fn collect_archive(
        archive: &ArchivedResult,
        plot: usize,
        selected: &[usize],
    ) -> Result<Data, String> {
        let plot = archive
            .plots
            .get(plot)
            .ok_or("Missing saved CSD diagram.")?;
        if plot.digital.is_some() || plot.harmonic_stems {
            return Err(DOMAIN.into());
        }
        let indexes = selection(plot.curves.len(), selected)?;
        let count = indexes.len();
        let native = tdr::decode(&archive.draft).map_err(|why| why.to_string())?;
        let pages = native.chart_pages().map_err(|why| why.to_string())?;
        let group = pages
            .iter()
            .find(|page| page.id == archive.native_page)
            .and_then(|page| page.coordinates.iter().find(|g| g.id == plot.coordinate_id))
            .ok_or("The saved CSD diagram no longer exists.")?;
        let curves: BTreeMap<_, _> = group.curves.iter().map(|c| (c.id, c)).collect();
        let axes: BTreeMap<_, _> = group.axes.iter().map(|axis| (axis.id, axis)).collect();
        let providers: BTreeMap<_, _> = native
            .objects
            .iter()
            .filter_map(|obj| {
                if let ObjectKind::Provider { id, .. } = obj.kind {
                    Some((id, obj))
                } else {
                    None
                }
            })
            .collect();
        let mut data = Data {
            title: String::new(),
            sweep: Sweep::Time,
            x: Vec::new(),
            traces: Vec::with_capacity(count),
        };
        for index in indexes {
            let plotted = &plot.curves[index];
            check_rows(plotted.data.points.len(), count)?;
            let curve = curves
                .get(&plotted.native_curve)
                .ok_or("Missing source CSD curve.")?;
            let x = axes
                .get(&curve.x_axis)
                .ok_or("Missing CSD horizontal axis.")?;
            let y = axes
                .get(&curve.y_axis)
                .ok_or("Missing CSD vertical axis.")?;
            if curve.view != CurveView::Values || x.decibels || y.decibels {
                return Err(DOMAIN.into());
            }
            let trace = providers
                .get(&curve.source.provider_id)
                .ok_or("Missing CSD sample provider.")?
                .analog_trace(curve.source.channel)
                .map_err(|why| why.to_string())?;
            let (sweep, points) = match trace.samples {
                AnalogSamples::Transient(points) if matches!(suffix(x).as_str(), "" | "s") => {
                    (Sweep::Time, points)
                }
                AnalogSamples::DcSweep(points) => (dc_axis(x)?, points),
                _ => return Err(DOMAIN.into()),
            };
            if !points
                .iter()
                .copied()
                .map(Some)
                .eq(plotted.data.points.iter().copied())
            {
                return Err("CSD cannot represent gaps or changed archive samples.".into());
            }
            if data.traces.is_empty() {
                data.sweep = sweep;
                data.x = points.iter().map(|point| point[0]).collect();
            } else if sweep != data.sweep
                || !data
                    .x
                    .iter()
                    .copied()
                    .eq(points.iter().map(|point| point[0]))
            {
                return Err(
                    "CSD requires one shared sample grid and sweep. Select compatible curves."
                        .into(),
                );
            }
            let (name, unit) = archived_quantity(y, &text(&trace.name))?;
            data.traces.push(Trace {
                name,
                unit,
                values: points.iter().map(|p| p[1]).collect(),
            });
        }
        Ok(data)
    }

    pub fn export(
        run: &AnalysisRun,
        title: &str,
        plot: usize,
        selected: &[usize],
    ) -> Result<Vec<u8>, String> {
        let mut data = if let Some(archive) = &run.archive {
            collect_archive(archive, plot, selected)?
        } else {
            computed(run, plot, selected)?
        };
        data.title = title.into();
        csd::encode(&data).map_err(|why| why.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        AnalogSamples, CurveView, project_pages, result_archive_tests::diagrams, tdr,
    };
    use super::{AnalysisRun, Sweep, csd, export, import};
    use csd::{Data, Trace, Unit};

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn result(sweep: Sweep) -> Result<AnalysisRun, Box<dyn std::error::Error>> {
        let data = Data {
            title: "Test load".into(),
            sweep,
            x: vec![0.0, 0.125, 0.5],
            traces: vec![
                Trace {
                    name: "V(out)".into(),
                    unit: Unit::Volt,
                    values: vec![0.0, 2.0, 4.0],
                },
                Trace {
                    name: "I(V1)".into(),
                    unit: Unit::Ampere,
                    values: vec![0.0, -0.001, -0.002],
                },
            ],
        };
        Ok(import(&csd::encode(&data)?)?)
    }

    #[test]
    fn csd_import_is_detached_and_curve_order_uses_original_columns() -> TestResult {
        for (sweep, domain, name) in [
            (Sweep::Time, "time", "time"),
            (Sweep::Voltage("V1".into()), "sweep", "V1"),
            (Sweep::Current("I(bias)".into()), "sweep", "I(bias)"),
        ] {
            let run = result(sweep.clone())?;
            assert_eq!(run.domain, domain);
            assert_eq!(run.engine, "Common Simulation Data");
            assert_eq!(run.title, "Test load");
            assert_eq!(run.table.columns, [name, "V(out)", "I(V1)"]);
            assert_eq!(run.table.rows[1], [0.125, 2.0, -0.001]);
            assert!(run.archive.is_none() && run.speaker_audio.is_none());
            assert!(run.processing.absent() && run.nodal.dc_sources.is_empty());
            let data = csd::decode(&export(&run, "Selected", 0, &[1, 0])?)?;
            assert_eq!(data.sweep, sweep);
            assert_eq!(data.title, "Selected");
            assert_eq!(data.traces[0].name, "I(V1)");
            assert_eq!(data.traces[0].unit, Unit::Ampere);
            assert_eq!(data.traces[1].values, [0.0, 2.0, 4.0]);
            let second = import(&export(&run, "round trip", 0, &[])?)?;
            assert_eq!(second.table.rows, run.table.rows);
            assert_ne!(second.id, run.id);
        }
        Ok(())
    }

    #[test]
    fn csd_requires_proven_electrical_units_and_a_single_complete_table() -> TestResult {
        let mut run = result(Sweep::Time)?;
        run.engine = "Built-in solver";
        run.table.columns[1] = "Excitation V(V1)".into();
        let data = csd::decode(&export(&run, "Input", 0, &[0])?)?;
        assert_eq!(data.traces[0].name, "V(V1)");
        for indices in [&[0, 0][..], &[2]] {
            assert!(export(&run, "", 0, indices).is_err());
        }
        assert!(export(&run, "", 1, &[]).is_err());
        run.table.columns[1] = "Load".into();
        assert!(export(&run, "", 0, &[]).is_err());
        assert!(export(&run, "", 0, &[1]).is_ok());
        run.processing.source_columns = 2;
        assert!(export(&run, "", 0, &[1]).is_err());
        run.processing.source_columns = 0;
        run.domain = "sweep";
        run.table.columns[0] = "V1".into();
        run.output_groups = vec![vec![0], vec![1]];
        let data = csd::decode(&export(&run, "Marker", 0, &[0])?)?;
        assert_eq!(data.traces[0].name, "V(Load)");
        run.output_groups = vec![vec![0, 1]];
        assert!(export(&run, "", 0, &[1]).is_err());
        run.output_groups.clear();
        run.domain = "frequency";
        assert!(export(&run, "", 0, &[1]).is_err());
        run.domain = "sweep";
        run.table.rows[1][2] = f64::NAN;
        assert!(export(&run, "", 0, &[1]).is_err());
        run.table.rows[1].clear();
        assert!(export(&run, "", 0, &[1]).is_err());
        Ok(())
    }

    #[test]
    fn csd_archive_requires_real_samples_on_one_unbroken_time_grid() -> TestResult {
        let mut pages = project_pages(None, diagrams::transient()?)?;
        let run = &mut pages[0];
        let data = csd::decode(&export(run, "Original", 0, &[])?)?;
        assert_eq!(data.sweep, Sweep::Time);
        assert_eq!(data.traces[0].name, "V(Ramp)");
        assert_eq!(data.traces[0].unit, Unit::Volt);
        assert_eq!(data.x.len(), 2000);
        assert_eq!(data.x[500].to_bits(), 0.25_f64.to_bits());
        assert_eq!(data.traces[0].values[500].to_bits(), (-0.5_f64).to_bits());
        let plot = &mut run.archive.as_mut().ok_or("Archive")?.plots[0];
        plot.curves[0].data.points[42] = None;
        assert!(export(run, "", 0, &[]).is_err());
        for bytes in [
            diagrams::sweep(&[CurveView::Amplitude])?,
            diagrams::digital()?,
        ] {
            let pages = project_pages(None, bytes)?;
            assert!(export(&pages[0], "", 0, &[]).is_err());
        }
        let pages = project_pages(None, diagrams::annotated()?)?;
        assert!(export(&pages[0], "", 0, &[0, 1]).is_err());
        Ok(())
    }

    #[test]
    fn csd_dc_archive_requires_source_and_matching_units() -> TestResult {
        let input = diagrams::transient()?;
        let archive = tdr::decode(&input)?;
        let pages = archive.chart_pages()?;
        let original = &pages[0].coordinates[0];
        let samples = AnalogSamples::DcSweep(vec![[3.0, 0.003], [2.0, 0.002]]);
        let provider = tdr::new_analog_provider(
            1,
            &[tdr::NewAnalogChannel {
                name: "R1",
                signal_id: 7,
                samples: &samples,
            }],
        )?;
        for caption in ["V1 (", "I1 (", "Voltage ("] {
            let axis = tdr::NewChartAxis {
                caption,
                unit_suffix: b"V)",
                mode: tdr::AxisMode::Linear,
                orientation: 0,
                current_range: original.axes[0].current_range,
                saved_range: original.axes[0].saved_range,
                formatting: original.axes[0].formatting,
            };
            let page = tdr::NewChartPage {
                title: b"Sweep",
                coordinates: vec![tdr::NewChartCoordinates {
                    mode: tdr::CoordinateMode::Continuous,
                    axes: vec![
                        axis,
                        tdr::NewChartAxis {
                            caption: "Current (",
                            unit_suffix: b"A)",
                            orientation: 1,
                            ..axis
                        },
                    ],
                    curves: vec![tdr::NewChartCurve {
                        provider_id: 1,
                        signal_id: 7,
                        axes: [0, 1],
                        view: CurveView::Values,
                        pen: original.curves[0].pen,
                        member_selector: None,
                    }],
                    grids: vec![[0, 1]],
                }],
                adjust_x: false,
                adjust_y: false,
            };
            let bytes = tdr::encode_charts(&[provider.as_object()], &[page])?;
            let pages = project_pages(None, bytes)?;
            let output = export(&pages[0], "DC", 0, &[]);
            if caption == "V1 (" {
                let data = csd::decode(&output?)?;
                assert_eq!(data.sweep, Sweep::Voltage("V1".into()));
                assert_eq!(data.traces[0].unit, Unit::Ampere);
                assert_eq!(data.traces[0].name, "I(R1)");
                assert_eq!(data.x, [3.0, 2.0]);
            } else {
                assert!(output.is_err());
            }
        }
        Ok(())
    }
}
