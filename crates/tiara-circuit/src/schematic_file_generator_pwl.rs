//! Native mode-9 PWL text and time normalization.
//!
//! `FUN_016be470` reads the scales, points and repeat blocks. `FUN_016a60b0`
//! distinguishes the first point of an iteration from later points, and
//! `FUN_016c9440` applies relative timing and the repeat's local origin.

use std::borrow::Cow;
use std::path::{Component, Path};

use super::{GeneratorSignal, GeneratorSignalKind, native_wave_path};
use std::io::{self, Write};
use tiara_format_ports::{Export, ExportMapper, Import, ImportMapper};
use tiara_format_pwl::{Document, Entry as Record, decode_rows};
pub use tiara_format_pwl::{decode_pwl_text, encode_line, encode_pwl_text};

/// Convert standalone PWL documents to editable mode-9 generator fields.
/// FILE references stay unresolved until a circuit requests a program.
#[derive(Debug, Clone, Copy)]
pub struct Pwl;

/// Signal Editor options from the current source, before file resolution.
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PwlOptions {
    pub text: String,
    pub scales: [String; 2],
    pub explicit_repeat: bool,
}

impl Pwl {
    /// Read or update the mode-9 scale directives without touching the circuit.
    /// The separate legacy periodic flag stays with the generator draft.
    ///
    /// # Errors
    /// Reports an ambiguous header or invalid requested scale.
    pub fn options(text: String, scales: Option<[String; 2]>) -> Result<PwlOptions, String> {
        let options = tiara_format_pwl::ScaleOptions::read(&text)?;
        let explicit_repeat = options.has_forever;
        let (text, scales) = if let Some([time, value]) = scales {
            let values = [time.trim(), value.trim()];
            (options.rewrite(values)?, values.map(str::to_owned))
        } else {
            let values = options.values().map(str::to_owned);
            (text, values)
        };
        Ok(PwlOptions {
            text,
            scales,
            explicit_repeat,
        })
    }
}

impl ImportMapper<Document, GeneratorSignal> for Pwl {
    type Error = io::Error;
    fn to_model(&self, record: &Document) -> io::Result<GeneratorSignal> {
        Ok(GeneratorSignal {
            kind: GeneratorSignalKind::PiecewiseLinear,
            values: vec![record.text().to_owned(), "0".into()],
        })
    }
}
impl ExportMapper<GeneratorSignal, Document> for Pwl {
    type Error = io::Error;
    fn to_record(&self, model: &GeneratorSignal) -> io::Result<Document> {
        let [text, repeat] = model.values.as_slice() else {
            return Err(io::Error::other("expected PWL text and repeat setting"));
        };
        if model.kind != GeneratorSignalKind::PiecewiseLinear {
            return Err(io::Error::other("expected a piecewise-linear generator"));
        }
        let repeat = repeat.parse::<i32>().map_err(io::Error::other)?;
        Document::from_table(text, repeat > 0).map_err(io::Error::other)
    }
}
impl Import<GeneratorSignal> for Pwl {
    type Error = io::Error;
    fn import(&self, bytes: &[u8]) -> io::Result<GeneratorSignal> {
        self.to_model(&Document::decode(bytes).map_err(io::Error::other)?)
    }
}
impl Export<GeneratorSignal> for Pwl {
    type Error = io::Error;
    fn export(&self, model: &GeneratorSignal, output: &mut dyn Write) -> io::Result<()> {
        output.write_all(&self.to_record(model)?.encode().map_err(io::Error::other)?)
    }
}

const PREVIEW_KNOT_LIMIT: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedPwl {
    pub(super) legacy_repeat: i32,
    pub(super) text: String,
}

#[derive(Debug, Clone)]
pub struct PwlProgram {
    points: Vec<Entry>,
    time_scale: f64,
    value_scale: f64,
}

#[derive(Debug)]
pub struct PwlKnots {
    pub points: Vec<(f64, f64)>,
    pub repeat_at: Option<f64>,
}

#[derive(Debug, Clone)]
enum Entry {
    Point {
        time: f64,
        relative: bool,
        value: f64,
    },
    Repeat {
        iterations: Option<u32>,
        points: Vec<Self>,
    },
}

impl SavedPwl {
    pub(crate) fn program(&self, directory: Option<&Path>) -> Result<PwlProgram, String> {
        PwlProgram::parse(&self.text, self.legacy_repeat, directory)
            .map_err(|why| format!("piecewise-linear signal: {why}"))
    }
}

impl PwlProgram {
    fn parse(text: &str, legacy_repeat: i32, directory: Option<&Path>) -> Result<Self, String> {
        let document = Document::parse(text)?;
        let time_scale = document.time_scale();
        let value_scale = document.value_scale();
        let mut points = resolve(document.entries(), directory)?;
        // FUN_01cf5c20 wraps an older table only without an explicit FOREVER.
        if legacy_repeat > 0 && !document.has_forever() {
            points = vec![Entry::Repeat {
                iterations: None,
                points,
            }];
        }
        Ok(Self {
            points,
            time_scale,
            value_scale,
        })
    }

    /// Retains a stored list whole. During repeat expansion it keeps the next
    /// knot past the transient horizon for interpolation.
    pub(crate) fn knots(&self, stop: f64) -> Result<PwlKnots, String> {
        let repeats = self
            .points
            .iter()
            .any(|entry| matches!(entry, Entry::Repeat { .. }));
        if repeats {
            // Validate the entire schedule before clipping it to the run.
            self.validate_schedule()?;
        }
        self.trace(
            if repeats { stop } else { f64::INFINITY },
            false,
            usize::MAX,
        )
    }

    pub(crate) fn validate_schedule(&self) -> Result<(), String> {
        self.trace(f64::INFINITY, true, usize::MAX).map(|_| ())
    }

    pub(crate) fn preview_knots(&self) -> Result<PwlKnots, String> {
        self.validate_schedule()?;
        self.trace(f64::INFINITY, false, PREVIEW_KNOT_LIMIT)
    }

    fn trace(&self, stop: f64, validate_only: bool, limit: usize) -> Result<PwlKnots, String> {
        let mut trace = Trace {
            points: Vec::new(),
            repeat: None,
            previous: 0.0,
            origin: 0.0,
            stop,
            validate_only,
            limit,
        };
        trace.append(self, &self.points, false)?;
        if trace.points.is_empty() {
            return Err("piecewise-linear signal has no time/value points".into());
        }
        Ok(PwlKnots {
            points: trace.points,
            repeat_at: trace.repeat,
        })
    }
}

fn resolve(records: &[Record], directory: Option<&Path>) -> Result<Vec<Entry>, String> {
    let mut points = Vec::with_capacity(records.len());
    for record in records {
        match record {
            Record::Point {
                time,
                relative,
                value,
            } => points.push(Entry::Point {
                time: *time,
                relative: *relative,
                value: *value,
            }),
            Record::Repeat {
                iterations,
                points: children,
            } => points.push(Entry::Repeat {
                iterations: *iterations,
                points: resolve(children, directory)?,
            }),
            Record::File(reference) => read_file(reference, directory, &mut points)?,
        }
    }
    Ok(points)
}

fn read_file(
    reference: &str,
    directory: Option<&Path>,
    points: &mut Vec<Entry>,
) -> Result<(), String> {
    let saved = native_wave_path(reference);
    let path = if saved.is_absolute() {
        saved
    } else {
        if matches!(saved.components().next(), Some(Component::Prefix(_))) {
            return Err(format!(
                "FILE path {reference:?} needs an absolute drive path"
            ));
        }
        let directory = directory.ok_or_else(|| {
            format!("relative FILE path {reference:?} needs the circuit directory")
        })?;
        Cow::Owned(directory.join(saved))
    };
    let bytes = std::fs::read(&path)
        .map_err(|why| format!("cannot read FILE {}: {why}", path.display()))?;
    let rows = decode_rows(&bytes).map_err(|why| format!("FILE {}, {why}", path.display()))?;
    points.extend(resolve(&rows, directory)?);
    Ok(())
}

struct Trace {
    points: Vec<(f64, f64)>,
    repeat: Option<f64>,
    previous: f64,
    origin: f64,
    stop: f64,
    validate_only: bool,
    limit: usize,
}

impl Trace {
    fn at_end(&self) -> bool {
        self.repeat.is_some() || self.previous > self.stop || self.points.len() >= self.limit
    }

    fn append(
        &mut self,
        program: &PwlProgram,
        entries: &[Entry],
        repeated: bool,
    ) -> Result<(), String> {
        let first = self.points.len();
        for entry in entries {
            match entry {
                Entry::Point {
                    time,
                    relative,
                    value,
                } => {
                    let is_start = repeated && self.points.len() == first;
                    let base = if is_start || *relative {
                        self.previous
                    } else if repeated {
                        self.origin
                    } else {
                        0.0
                    };
                    let time = base + time * program.time_scale;
                    let value = value * program.value_scale;
                    if time < self.previous || !time.is_finite() || !value.is_finite() {
                        return Err(
                            "piecewise-linear signal times or levels are invalid after scaling"
                                .into(),
                        );
                    }
                    self.points.push((time, value));
                    self.previous = time;
                    if is_start {
                        self.origin = time;
                    }
                }
                Entry::Repeat { iterations, points } => {
                    self.append_repeat(program, *iterations, points)?;
                }
            }
            if self.at_end() {
                break;
            }
        }
        Ok(())
    }

    fn append_repeat(
        &mut self,
        program: &PwlProgram,
        iterations: Option<u32>,
        points: &[Entry],
    ) -> Result<(), String> {
        let count = iterations.unwrap_or(1);
        for _ in 0..if self.validate_only {
            count.min(1)
        } else {
            count
        } {
            let first = self.points.len();
            let before = self.previous;
            self.append(program, points, true)?;
            if self.at_end() {
                break;
            }
            if iterations.is_none() {
                let (start, _) = self.points.get(first).ok_or("empty REPEAT FOREVER block")?;
                if self.previous <= *start {
                    return Err("REPEAT FOREVER needs a positive period".into());
                }
                self.repeat = Some(*start);
            } else if self.validate_only {
                // Each iteration translates its local time origin by the
                // elapsed duration of the preceding iteration.
                let offset = f64::from(count - 1) * (self.previous - before);
                self.previous += offset;
                self.origin += offset;
                if !self.previous.is_finite() || !self.origin.is_finite() {
                    return Err("piecewise-linear repeat duration overflows".into());
                }
            } else if self.previous <= before {
                // Further iterations at this same instant duplicate the limits.
                break;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pwl_options_rescale_exact_preview_knots_before_applying_the_periodic_flag()
    -> Result<(), String> {
        let text = "* pulse\n0 0\n+2 3\n+2 0\n";
        let read = Pwl::options(text.into(), None)?;
        assert_eq!(read.scales, ["1", "1"]);
        assert!(!read.explicit_repeat);
        let changed = Pwl::options(read.text, Some(["0.5".into(), "-2".into()]))?;
        assert_eq!(changed.scales, ["0.5", "-2"]);
        assert!(changed.text.ends_with(text));
        for (repeat, expected) in [(0, None), (1, Some(0.0))] {
            let program = PwlProgram::parse(&changed.text, repeat, None)?;
            let preview = program.preview_knots()?;
            assert_eq!(preview.points, [(0., 0.), (1., -6.), (2., 0.)]);
            assert_eq!(preview.repeat_at, expected);
        }
        Ok(())
    }

    #[test]
    fn generator_port_round_trips_the_examples_and_makes_repeat_explicit() -> io::Result<()> {
        for name in ["Triangle.pwl", "TriangleRel.pwl"] {
            let bytes = std::fs::read(
                Path::new(env!("TIARA_TEST_FIXTURES"))
                    .join("User Excitations")
                    .join(name),
            )?;
            let mut model = Pwl.import(&bytes)?;
            assert_eq!(model.values[0], decode_pwl_text(&bytes));
            let mut saved = Vec::new();
            Pwl.export(&model, &mut saved)?;
            assert_eq!(Pwl.import(&saved)?, model);
            model.values[1] = "1".into();
            assert!(Pwl.to_record(&model)?.has_forever());
            model.kind = GeneratorSignalKind::Triangle;
            assert!(Pwl.to_record(&model).is_err());
        }
        Ok(())
    }

    #[test]
    fn absolute_and_relative_example_rows_have_the_same_knots() {
        let absolute = include_str!(concat!(
            env!("TIARA_TEST_FIXTURES"),
            "/User Excitations/Triangle.pwl"
        ));
        let relative = include_str!(concat!(
            env!("TIARA_TEST_FIXTURES"),
            "/User Excitations/TriangleRel.pwl"
        ));
        let expected = PwlProgram::parse(absolute, 0, None)
            .unwrap()
            .knots(0.004)
            .unwrap();
        let actual = PwlProgram::parse(relative, 0, None)
            .unwrap()
            .knots(0.004)
            .unwrap();
        assert_eq!(actual.points.len(), 10);
        for ((time, level), (expected_time, expected_level)) in
            actual.points.into_iter().zip(expected.points)
        {
            assert!((time - expected_time).abs() < 1e-15);
            assert_eq!(level.to_bits(), expected_level.to_bits());
        }
    }

    #[test]
    fn file_reads_the_original_absolute_and_relative_row_formats() {
        let directory = Path::new(env!("TIARA_TEST_FIXTURES")).join("User Excitations");
        let absolute = PwlProgram::parse("FILE Triangle.pwl", 0, Some(&directory))
            .unwrap()
            .knots(0.004)
            .unwrap();
        let relative = PwlProgram::parse("FILE = \"TriangleRel.pwl\"", 0, Some(&directory))
            .unwrap()
            .knots(0.004)
            .unwrap();
        assert_eq!(absolute.points.len(), 10);
        assert_eq!(relative.points.len(), absolute.points.len());
        assert_eq!(absolute.points[1], (0.00025, 0.001));
        assert_eq!(absolute.points[9], (0.003, 0.0));
        for ((time, level), (expected_time, expected_level)) in
            relative.points.into_iter().zip(absolute.points)
        {
            assert!((time - expected_time).abs() < 1e-15);
            assert_eq!(level.to_bits(), expected_level.to_bits());
        }
        let err = PwlProgram::parse("FILE Triangle.pwl", 0, None).unwrap_err();
        assert!(
            err.contains("Triangle.pwl") && err.contains("circuit directory"),
            "{err}"
        );
    }

    #[test]
    fn finite_repeat_uses_the_first_point_as_its_local_time_origin() {
        let program = PwlProgram::parse(
            "TIME_SCALE_FACTOR=0.5\nVALUE_SCALE_FACTOR=0.25\n0 0\nREPEAT FOR 2 (2,4) (+2,8) (6,0) ENDREPEAT\n20 12",
            0,
            None,
        ).unwrap();
        let PwlKnots { points, repeat_at } = program.knots(6.0).unwrap();
        assert_eq!(
            points,
            [
                (0., 0.),
                (1., 1.),
                (2., 2.),
                (4., 0.),
                (5., 1.),
                (6., 2.),
                (8., 0.)
            ]
        );
        assert_eq!(repeat_at, None);
        // The clipped deck includes the next point, so approaching the stop
        // in the middle of a ramp produces the same result as a longer run.
        assert_eq!(program.knots(4.5).unwrap().points.last(), Some(&(5.0, 1.0)));
        assert_eq!(
            program.knots(20.0).unwrap().points.last(),
            Some(&(10.0, 3.0))
        );
    }

    #[test]
    fn nested_and_legacy_repeats_compile_with_their_native_boundaries() {
        let nested = PwlProgram::parse(
            "REPEAT FOR 2 (0,0) REPEAT FOR 2 (1,1) (+1,0) ENDREPEAT ENDREPEAT",
            0,
            None,
        )
        .unwrap();
        let PwlKnots { points, repeat_at } = nested.knots(10.0).unwrap();
        assert_eq!(repeat_at, None);
        assert_eq!(
            points,
            [
                (0., 0.),
                (1., 1.),
                (2., 0.),
                (3., 1.),
                (4., 0.),
                (4., 0.),
                (5., 1.),
                (6., 0.),
                (7., 1.),
                (8., 0.)
            ]
        );
        let PwlKnots { points, repeat_at } = PwlProgram::parse("0 1\n2 4", 1, None)
            .unwrap()
            .knots(10.0)
            .unwrap();
        assert_eq!(points, [(0., 1.), (2., 4.)]);
        assert_eq!(repeat_at, Some(0.0));
        let PwlKnots { points, repeat_at } =
            PwlProgram::parse("0 1 REPEAT FOREVER (2,4) (+2,5) ENDREPEAT", 0, None)
                .unwrap()
                .knots(10.0)
                .unwrap();
        assert_eq!(points, [(0., 1.), (2., 4.), (4., 5.)]);
        assert_eq!(repeat_at, Some(2.0));
    }

    #[test]
    fn long_finite_repeat_is_only_expanded_through_the_requested_horizon() {
        let program =
            PwlProgram::parse("REPEAT FOR 2147483647 (0,1) (+1,0) ENDREPEAT", 0, None).unwrap();
        let PwlKnots { points, repeat_at } = program.knots(2.5).unwrap();
        assert_eq!(points.len(), 6);
        assert_eq!(points.last(), Some(&(3.0, 0.0)));
        assert_eq!(repeat_at, None);
        assert_eq!(
            program.preview_knots().unwrap().points.len(),
            PREVIEW_KNOT_LIMIT
        );
    }

    #[test]
    fn standalone_pwl_export_keeps_scale_and_the_full_table_repeat() {
        let text = "* €\nTIME_SCALE_FACTOR=0.5 VALUE_SCALE_FACTOR=2 0 0\r\n2 1\r";
        let bytes = encode_pwl_text(text, true).unwrap();
        assert!(bytes.contains(&0x80));
        let native = PwlProgram::parse(&decode_pwl_text(&bytes), 0, None)
            .unwrap()
            .preview_knots()
            .unwrap();
        assert_eq!(native.points, [(0., 0.), (1., 2.)]);
        assert_eq!(native.repeat_at, Some(0.0));
    }

    #[test]
    fn the_whole_repeat_schedule_is_checked_before_clipping() {
        for text in [
            "REPEAT FOREVER (0,0) (1,1) (0.5,2) ENDREPEAT",
            "REPEAT FOR 100 (0,0) (1,1) ENDREPEAT (50,0)",
        ] {
            let program = PwlProgram::parse(text, 0, None).unwrap();
            assert!(
                program
                    .knots(0.25)
                    .unwrap_err()
                    .contains("invalid after scaling"),
                "{text}"
            );
        }
    }
}
