//! Native mode-9 PWL text and time normalization.
//!
//! `FUN_016be470` reads the scales, points and repeat blocks. `FUN_016a60b0`
//! distinguishes the first point of an iteration from later points, and
//! `FUN_016c9440` applies relative timing and the repeat's local origin.

use std::borrow::Cow;
use std::path::{Component, Path};

use super::{native_wave_path, numeric_value};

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

#[derive(Clone, Copy)]
enum Token<'a> {
    Word(&'a str),
    File {
        keyword: &'a str,
        reference: &'a str,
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
        let mut lexed = Vec::new();
        for line in text.lines() {
            tokenize_line(line, &mut lexed)?;
        }
        let mut tokens = lexed.as_slice();
        let mut time_scale = 1.0;
        let mut value_scale = 1.0;
        let mut read_time = false;
        let mut read_value = false;
        while let Some((Token::Word(head), tail)) = tokens.split_first() {
            let (scale, seen) = if head.eq_ignore_ascii_case("TIME_SCALE_FACTOR") {
                (&mut time_scale, &mut read_time)
            } else if head.eq_ignore_ascii_case("VALUE_SCALE_FACTOR") {
                (&mut value_scale, &mut read_value)
            } else {
                break;
            };
            if *seen {
                return Err(format!("duplicate {head}"));
            }
            *seen = true;
            tokens = tail;
            *scale = take_number(&mut tokens, head)?;
        }
        if time_scale <= 0.0 {
            return Err("TIME_SCALE_FACTOR must be positive".into());
        }
        // FUN_01cf5c20 wraps an older table when its repeat field is positive
        // and the saved text does not already contain a FOREVER directive.
        let legacy_forever = legacy_repeat > 0 && !has_forever(tokens);
        let mut points = read_entries(&mut tokens, 0, directory)?;
        if legacy_forever {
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

/// Decodes a standalone PWL text file and normalizes its line endings for editing.
#[must_use]
pub fn decode_pwl_text(bytes: &[u8]) -> Cow<'_, str> {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let text = std::str::from_utf8(bytes).map_or_else(
        |_| {
            Cow::Owned(
                bytes
                    .iter()
                    .copied()
                    .map(super::super::texts::ansi_char)
                    .collect(),
            )
        },
        Cow::Borrowed,
    );
    if text.contains('\r') {
        Cow::Owned(text.replace("\r\n", "\n").replace('\r', "\n"))
    } else {
        text
    }
}

/// Encodes a standalone PWL text file in the native Windows code page.
///
/// # Errors
/// Rejects text that cannot be represented in native PWL files.
pub fn encode_pwl_text(text: &str, repeat_entire: bool) -> Result<Vec<u8>, String> {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let text = if repeat_entire {
        explicit_repeat(&text)?
    } else {
        Cow::Borrowed(text.as_str())
    };
    encode_line(&text.replace('\n', "\r\n")).map_err(str::to_owned)
}

fn has_forever(tokens: &[Token<'_>]) -> bool {
    tokens
        .iter()
        .any(|token| matches!(token, Token::Word(word) if word.eq_ignore_ascii_case("FOREVER")))
}

fn explicit_repeat(text: &str) -> Result<Cow<'_, str>, String> {
    let mut tokens = Vec::new();
    for line in text.lines() {
        tokenize_line(line, &mut tokens)?;
    }
    if has_forever(&tokens) {
        return Ok(Cow::Borrowed(text));
    }
    let mut body = tokens.as_slice();
    while let [Token::Word(scale), Token::Word(_), rest @ ..] = body {
        if !(scale.eq_ignore_ascii_case("TIME_SCALE_FACTOR")
            || scale.eq_ignore_ascii_case("VALUE_SCALE_FACTOR"))
        {
            break;
        }
        body = rest;
    }
    let Some(token) = body.first() else {
        return Ok(Cow::Borrowed(text));
    };
    let first = match *token {
        Token::Word(word) | Token::File { keyword: word, .. } => word,
    };
    // Both addresses refer to the same input. The first body token gives
    // the insertion point after any scale declarations.
    let offset = first.as_ptr().addr() - text.as_ptr().addr();
    let (header, body) = text.split_at(offset);
    Ok(Cow::Owned(format!(
        "{header}\nREPEAT FOREVER\n{}\nENDREPEAT\n",
        body.trim_end_matches('\n')
    )))
}

pub(super) fn encode_line(text: &str) -> Result<Vec<u8>, &'static str> {
    if text.contains('\0') {
        return Err("PWL text cannot contain a NUL character.");
    }
    text.chars()
        .map(super::super::texts::ansi_byte)
        .collect::<Option<_>>()
        .ok_or("The text cannot be stored in the native PWL encoding.")
}

const fn separator(c: char) -> bool {
    c.is_whitespace() || matches!(c, '(' | ')' | ',' | '=')
}

fn tokenize_line<'a>(line: &'a str, tokens: &mut Vec<Token<'a>>) -> Result<(), String> {
    let mut rest = line.trim_start();
    if rest.starts_with('*') {
        return Ok(());
    }
    loop {
        rest = rest.trim_start_matches(separator);
        if rest.is_empty() || rest.starts_with(';') {
            return Ok(());
        }
        let end = rest
            .find(|c| separator(c) || c == ';')
            .unwrap_or(rest.len());
        let (word, tail) = rest.split_at(end);
        rest = tail;
        if word.eq_ignore_ascii_case("FILE") {
            let (path, tail) = file_token(rest)?;
            tokens.push(Token::File {
                keyword: word,
                reference: path,
            });
            rest = tail;
        } else {
            tokens.push(Token::Word(word));
        }
    }
}

fn file_token(text: &str) -> Result<(&str, &str), String> {
    let text = text.trim_start_matches(|c: char| c.is_whitespace() || c == '=');
    let (path, rest) = if let Some(quote @ ('"' | '\'')) = text.chars().next() {
        text[1..]
            .split_once(quote)
            .ok_or("unterminated quoted FILE path")?
    } else {
        let end = text
            .find(|c: char| c.is_whitespace() || c == ';')
            .unwrap_or(text.len());
        text.split_at(end)
    };
    if path.is_empty() {
        return Err("missing FILE path".into());
    }
    Ok((path, rest))
}

fn read_entries(
    tokens: &mut &[Token<'_>],
    depth: usize,
    directory: Option<&Path>,
) -> Result<Vec<Entry>, String> {
    let mut entries = Vec::new();
    while let Some((token, tail)) = tokens.split_first() {
        let token = match *token {
            Token::Word(word) => word,
            Token::File { reference, .. } => {
                read_file(reference, directory, &mut entries)?;
                *tokens = tail;
                continue;
            }
        };
        if token.eq_ignore_ascii_case("ENDREPEAT") {
            if depth == 0 {
                return Err("ENDREPEAT has no matching REPEAT".into());
            }
            *tokens = tail;
            return Ok(entries);
        }
        if token.eq_ignore_ascii_case("REPEAT") {
            if depth == 10 {
                return Err("more than ten nested REPEAT blocks".into());
            }
            *tokens = tail;
            let mode = take_word(tokens, "REPEAT mode")?;
            let iterations = if mode.eq_ignore_ascii_case("FOREVER") {
                None
            } else if mode.eq_ignore_ascii_case("FOR") {
                let number = take_word(tokens, "REPEAT FOR count")?;
                let count = number
                    .parse::<i32>()
                    .map_err(|_| format!("invalid repeat count {number:?}"))?;
                match count {
                    -1 => None,
                    0.. => Some(u32::try_from(count).map_err(|_| "invalid repeat count")?),
                    _ => return Err(format!("invalid repeat count {count}")),
                }
            } else {
                return Err(format!("unknown REPEAT mode {mode:?}"));
            };
            entries.push(Entry::Repeat {
                iterations,
                points: read_entries(tokens, depth + 1, directory)?,
            });
        } else {
            entries.push(read_point(tokens)?);
        }
    }
    if depth > 0 {
        return Err("REPEAT has no matching ENDREPEAT".into());
    }
    Ok(entries)
}

fn read_point(tokens: &mut &[Token<'_>]) -> Result<Entry, String> {
    let first = take_word(tokens, "time")?;
    let relative = first.starts_with('+');
    let time = if first == "+" {
        take_number(tokens, "relative time")?
    } else {
        number(first, "time")?
    };
    let value = take_number(tokens, "level")?;
    Ok(Entry::Point {
        time,
        relative,
        value,
    })
}

fn take_word<'a>(tokens: &mut &[Token<'a>], field: &str) -> Result<&'a str, String> {
    let (token, tail) = tokens
        .split_first()
        .ok_or_else(|| format!("missing {field}"))?;
    let Token::Word(word) = *token else {
        return Err(format!("expected {field} before FILE"));
    };
    *tokens = tail;
    Ok(word)
}

fn take_number(tokens: &mut &[Token<'_>], field: &str) -> Result<f64, String> {
    number(take_word(tokens, field)?, field)
}

fn number(token: &str, field: &str) -> Result<f64, String> {
    numeric_value(token).ok_or_else(|| format!("invalid {field} {token:?}"))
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
    let text = decode_pwl_text(&bytes);
    // FUN_016be470 reads one pair per FILE row and resumes the saved
    // program at the directive, so its scales and repeat context still apply.
    let mut lexed = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.split(';').next().unwrap_or("").trim();
        if line.is_empty() || line.starts_with('*') {
            continue;
        }
        lexed.clear();
        // Only the two values and an optional standalone '+' are consumed.
        lexed.extend(
            line.split(separator)
                .filter(|word| !word.is_empty())
                .take(3)
                .map(Token::Word),
        );
        let point = read_point(&mut lexed.as_slice())
            .map_err(|why| format!("FILE {}, line {}: {why}", path.display(), index + 1))?;
        points.push(point);
    }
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
    fn absolute_and_relative_example_rows_have_the_same_knots() {
        let absolute = include_str!(concat!(
            env!("TIARA_EXAMPLES"),
            "/User Excitations/Triangle.pwl"
        ));
        let relative = include_str!(concat!(
            env!("TIARA_EXAMPLES"),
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
        let directory = Path::new(env!("TIARA_EXAMPLES")).join("User Excitations");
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
