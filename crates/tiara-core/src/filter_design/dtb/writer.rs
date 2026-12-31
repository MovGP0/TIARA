use super::{FAMILIES, Filter, HEADER, Realisation, SHAPES, Selectivity, Spec, lines, math, read};

// The Delphi text writer uses a sign column and a four-digit exponent.
fn real(value: f64) -> Result<Vec<u8>, String> {
    let text = format!("{:.14E}", value.abs());
    let (mantissa, power) = text.split_once('E').ok_or("Non-finite DTB value.")?;
    let exponent = power.parse::<i32>().map_err(|why| why.to_string())?;
    let sign = if value.is_sign_negative() { '-' } else { ' ' };
    Ok(format!("{sign}{mantissa}E{exponent:+05}").into_bytes())
}

fn key<T: PartialEq + Copy>(table: &[(u8, T)], value: T) -> Result<u8, String> {
    table
        .iter()
        .find(|row| row.1 == value)
        .map(|row| row.0)
        .ok_or_else(|| "Unsupported DTB filter type.".into())
}

fn header(spec: &Spec) -> Result<Vec<u8>, String> {
    let mut tag = b"ADFDcA".to_vec();
    tag.push(key(&FAMILIES, spec.approximation)?);
    tag.push(key(&SHAPES, spec.selectivity)?);
    Ok(tag)
}

const fn description(shape: Selectivity) -> &'static str {
    match shape {
        Selectivity::Lowpass => "Lowpass Filter",
        Selectivity::Highpass => "Highpass Filter",
        Selectivity::Bandpass => "Bandpass Filter",
        Selectivity::Bandstop => "Bandstop Filter",
    }
}

fn limits(spec: &Spec) -> Result<[f64; 8], String> {
    let (p2, s2, edges) = match (spec.selectivity, spec.edges.as_slice()) {
        (Selectivity::Lowpass, &[p, s]) | (Selectivity::Highpass, &[s, p]) => {
            (0., 0., [p, 0., s, 0.])
        }
        (Selectivity::Bandpass, &[a, b, c, d]) => {
            (0., -spec.stop_db2.unwrap_or(spec.stop_db), [b, c, a, d])
        }
        (Selectivity::Bandstop, &[a, b, c, d]) => (
            -spec.pass_db2.unwrap_or(spec.pass_db),
            -spec.stop_db2.unwrap_or(spec.stop_db),
            [a, d, b, c],
        ),
        _ => return Err("Invalid DTB edge count.".into()),
    };
    Ok([
        -spec.pass_db,
        p2,
        -spec.stop_db,
        s2,
        edges[0],
        edges[1],
        edges[2],
        edges[3],
    ])
}

// A decimal can move by a few ULPs passing through JS and JSON. Do not
// throw away the original coefficients because of this transport noise.
fn same(a: f64, b: f64) -> bool {
    (a - b).abs() <= 4. * f64::EPSILON * a.abs().max(b.abs())
}

fn same_transfer(spec: &Spec, old: &Filter, values: &[f64; 8]) -> Result<bool, String> {
    Ok(spec.selectivity == old.spec.selectivity
        && spec.approximation == old.spec.approximation
        && limits(&old.spec)?
            .into_iter()
            .zip(values)
            .all(|(a, &b)| same(a, b)))
}

fn new_rows(spec: &Spec) -> Result<Vec<Vec<u8>>, String> {
    let floor = real(-(spec.stop_db2.unwrap_or(spec.stop_db).max(spec.stop_db) + 10.))?;
    let mut rows = vec![Vec::new(); HEADER];
    rows[1] = description(spec.selectivity).as_bytes().to_vec();
    rows[4] = real(spec.start_hz)?;
    rows[5] = real(spec.stop_hz)?;
    rows[6].clone_from(&floor);
    rows[9] = floor;
    rows[10] = real(0.)?;
    Ok(rows)
}

/// Preserve an imported filter's original transfer when only the sweep or
/// implementation changed. Generate a fresh cascade after a specification edit.
///
/// # Errors
/// Invalid input, an unsupported original or an unrepresentable filter fails
/// before returning any bytes to the caller.
pub fn write(spec: &Spec, original: Option<&[u8]>) -> Result<Vec<u8>, String> {
    math::validate(spec)?;
    let values = limits(spec)?;
    let (mut rows, regenerate) = if let Some(bytes) = original {
        let old = read(bytes)?;
        let unchanged = same_transfer(spec, &old, &values)?;
        if unchanged
            && old.spec.realisation == spec.realisation
            && same(spec.start_hz, old.spec.start_hz)
            && same(spec.stop_hz, old.spec.stop_hz)
        {
            return Ok(bytes.to_vec());
        }
        let mut rows: Vec<_> = lines(bytes).map(<[u8]>::to_vec).collect();
        if old.spec.selectivity != spec.selectivity
            && old.description == description(old.spec.selectivity)
        {
            rows[1] = description(spec.selectivity).as_bytes().to_vec();
        }
        (rows, !unchanged)
    } else {
        (new_rows(spec)?, true)
    };
    rows[0] = header(spec)?;
    rows[2] = vec![if spec.realisation == Realisation::Active {
        b'1'
    } else {
        b'0'
    }];
    rows[7] = real(spec.start_hz)?;
    rows[8] = real(spec.stop_hz)?;
    if regenerate {
        let design = math::calculate(spec)?;
        let transfer = design.transfer_sections()?;
        rows.truncate(HEADER);
        rows[3] = design.order.to_string().into_bytes();
        for (row, value) in rows[11..19].iter_mut().zip(values) {
            *row = real(value)?;
        }
        rows[19] = real(transfer.gain)?;
        for value in transfer.sections.into_iter().flatten() {
            rows.push(real(value)?);
        }
    }
    let bytes = rows
        .into_iter()
        .flat_map(|row| row.into_iter().chain(*b"\r\n"))
        .collect::<Vec<_>>();
    // Reject a transition collapsed by native decimal rounding.
    read(&bytes)?;
    Ok(bytes)
}
