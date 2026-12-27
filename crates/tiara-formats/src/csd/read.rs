use std::collections::BTreeMap;
use std::io;

use super::{
    Data, REAL_FORMAT, Sweep, Trace, check_count, check_size, dc_sweep, invalid, trace_unit,
};

const MAX_LINE: usize = 64 * 1024;

fn real(text: &str) -> io::Result<f64> {
    let bad = || invalid("CSD requires a finite real number.");
    let x = text.parse::<f64>().map_err(|_| bad())?;
    if !x.is_finite()
        || (x == 0.0
            && text
                .bytes()
                .take_while(|&b| b != b'e' && b != b'E')
                .any(|b| matches!(b, b'1'..=b'9')))
    {
        return Err(bad());
    }
    Ok(x)
}

fn quoted(text: &str) -> io::Result<(&str, &str)> {
    text.strip_prefix('\'')
        .and_then(|value| value.split_once('\''))
        .filter(|(_, suffix)| suffix.is_empty() || suffix.starts_with([' ', '\t']))
        .ok_or_else(|| invalid("Expected a single-quoted CSD field."))
}

type Fields<'a> = BTreeMap<String, &'a str>;

fn header<'a>(lines: &mut impl Iterator<Item = &'a str>) -> io::Result<Fields<'a>> {
    if lines.next() != Some("#H") {
        return Err(invalid(
            "Expected an ASCII Probe CSD file starting with #H.",
        ));
    }
    let mut fields = BTreeMap::new();
    for mut line in lines {
        if line == "#N" {
            return Ok(fields);
        }
        while !line.is_empty() {
            let (field, rest) = line
                .split_once('=')
                .ok_or_else(|| invalid("Invalid CSD header."))?;
            let key = field.trim_end().to_ascii_uppercase();
            if key.is_empty() || key.len() > 32 || !key.bytes().all(|b| b.is_ascii_alphanumeric()) {
                return Err(invalid("Invalid CSD field name."));
            }
            if key.starts_with("SWEEP") && !matches!(key.as_str(), "SWEEPVAR" | "SWEEPMODE") {
                return Err(invalid("Nested CSD sweeps are unsupported."));
            }
            let (value, rest) = quoted(rest.trim_start())?;
            if fields.len() >= 64 || fields.insert(key, value).is_some() {
                return Err(invalid("Duplicate or excessive CSD header fields."));
            }
            line = rest.trim_start();
        }
    }
    Err(invalid("Missing CSD #N variable list."))
}

fn field<'a>(fields: &Fields<'a>, key: &str) -> io::Result<&'a str> {
    fields
        .get(key)
        .copied()
        .ok_or_else(|| invalid(format!("Missing CSD field {key}.")))
}

fn sweep(fields: &Fields<'_>) -> io::Result<Sweep> {
    if !field(fields, "COMPLEXVALUES")?.eq_ignore_ascii_case("NO") {
        return Err(invalid("Complex CSD values are unsupported."));
    }
    if !field(fields, "DGTLDATA")?.eq_ignore_ascii_case("NO")
        || fields
            .get("DIGITAL")
            .is_some_and(|flag| !flag.eq_ignore_ascii_case("NO"))
    {
        return Err(invalid("Digital CSD traces are unsupported."));
    }
    if !matches!(
        field(fields, "ALLVALUES")?.to_ascii_uppercase().as_str(),
        "YES" | "NO"
    ) {
        return Err(invalid("Invalid CSD ALLVALUES flag."));
    }
    if !field(fields, "FORMAT")?
        .trim()
        .eq_ignore_ascii_case(REAL_FORMAT)
    {
        return Err(invalid(
            "Unsupported CSD value format. Expected indexed real voltages or currents.",
        ));
    }
    let analysis = field(fields, "ANALYSIS")?;
    let variable = field(fields, "SWEEPVAR")?;
    let mode = field(fields, "SWEEPMODE")?;
    real(field(fields, "XBEGIN")?)?;
    real(field(fields, "XEND")?)?;
    if analysis.eq_ignore_ascii_case("Transient Analysis")
        && variable.eq_ignore_ascii_case("Time")
        && mode.eq_ignore_ascii_case("VAR_STEP")
    {
        Ok(Sweep::Time)
    } else if analysis.eq_ignore_ascii_case("DC Sweep")
        && (mode.eq_ignore_ascii_case("VAR_STEP") || mode.eq_ignore_ascii_case("LIST"))
    {
        dc_sweep(variable)
    } else {
        Err(invalid(
            "CSD supports a single real transient or DC voltage/current sweep.",
        ))
    }
}

fn traces<'a>(lines: &mut impl Iterator<Item = &'a str>, count: usize) -> io::Result<Vec<Trace>> {
    let mut traces = Vec::with_capacity(count);
    while traces.len() < count {
        let mut line = lines
            .next()
            .ok_or_else(|| invalid("Truncated CSD variable list."))?;
        while !line.is_empty() {
            if traces.len() == count {
                return Err(invalid("CSD variable list exceeds NODES."));
            }
            let (name, rest) = quoted(line)?;
            traces.push(Trace {
                unit: trace_unit(name)?,
                name: name.to_owned(),
                values: Vec::new(),
            });
            line = rest.trim_start();
        }
    }
    Ok(traces)
}

fn coordinate(line: &str, count: usize) -> io::Result<f64> {
    let mut fields = line.split_ascii_whitespace();
    if fields.next() != Some("#C") {
        return Err(invalid("Expected a CSD #C sample record."));
    }
    let x = real(
        fields
            .next()
            .ok_or_else(|| invalid("Missing CSD coordinate."))?,
    )?;
    if fields.next().and_then(|n| n.parse::<usize>().ok()) != Some(count) || fields.next().is_some()
    {
        return Err(invalid(
            "Sparse or malformed CSD sample. Every trace must be present.",
        ));
    }
    Ok(x)
}

fn samples<'a>(
    lines: &mut impl Iterator<Item = &'a str>,
    traces: &mut [Trace],
    row: usize,
) -> io::Result<()> {
    let mut remaining = traces.len();
    while remaining > 0 {
        let line = lines
            .next()
            .ok_or_else(|| invalid("Truncated CSD sample."))?;
        for entry in line.split_ascii_whitespace() {
            let (value, index) = entry
                .split_once(':')
                .ok_or_else(|| invalid("Expected a CSD value:index pair."))?;
            let trace = index
                .parse::<usize>()
                .ok()
                .and_then(|i| i.checked_sub(1))
                .and_then(|i| traces.get_mut(i))
                .ok_or_else(|| invalid("Invalid CSD variable index."))?;
            if trace.values.len() != row {
                return Err(invalid("Duplicate variable in CSD sample."));
            }
            trace.values.push(real(value)?);
            remaining -= 1;
        }
    }
    Ok(())
}

/// Read a single real, densely sampled Probe analysis. The header's XBEGIN
/// and XEND specify requested sweep bounds. Actual coordinates come from #C.
///
/// # Errors
/// Rejects foreign or truncated input, malformed fields, unsupported quantities,
/// digital or complex samples, missing values and multiple runs.
pub fn decode(bytes: &[u8]) -> io::Result<Data> {
    if bytes.len() > super::MAX_BYTES || !bytes.is_ascii() {
        return Err(invalid("Expected an ASCII CSD file of at most 160 MiB."));
    }
    let text = std::str::from_utf8(bytes).map_err(|_| invalid("Invalid CSD text."))?;
    if text.lines().any(|line| {
        line.len() > MAX_LINE || line.bytes().any(|b| b.is_ascii_control() && b != b'\t')
    }) {
        return Err(invalid(
            "CSD contains control characters or an oversized line.",
        ));
    }
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    let fields = header(&mut lines)?;
    let sweep = sweep(&fields)?;
    let count = field(&fields, "NODES")?
        .parse::<usize>()
        .map_err(|_| invalid("Invalid CSD NODES count."))?;
    check_count(count)?;
    let mut data = Data {
        title: field(&fields, "TITLE")?.to_owned(),
        sweep,
        x: Vec::new(),
        traces: traces(&mut lines, count)?,
    };
    loop {
        let line = lines
            .next()
            .ok_or_else(|| invalid("Missing CSD #; terminator."))?;
        if line == "#;" {
            break;
        }
        check_size(count, data.x.len() + 1)?;
        let x = coordinate(line, count)?;
        samples(&mut lines, &mut data.traces, data.x.len())?;
        data.x.push(x);
    }
    if lines.next().is_some() {
        return Err(invalid(
            "Multiple CSD runs or trailing records are unsupported.",
        ));
    }
    data.validate()?;
    Ok(data)
}
