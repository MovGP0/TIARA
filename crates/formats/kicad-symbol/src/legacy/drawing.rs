use super::fields::{effects, mil, overbar};
use super::{Result, Symbol, mm, quote, words};
use std::fmt::Write;

impl Symbol {
    pub(super) fn draw(&mut self, line: &str) -> Result<()> {
        let tokens: Vec<_> = line.split_ascii_whitespace().collect();
        let (unit, style, record) = match tokens.as_slice() {
            ["X", _, _, _, _, _, _, _, _, unit, style, ..] => (*unit, *style, pin(&tokens)?),
            ["T", _, _, _, _, _, unit, style, text, ..] => {
                (*unit, *style, label(line, text.starts_with('"'))?)
            }
            ["S", x1, y1, x2, y2, unit, style, width, tail @ ..] => (
                *unit,
                *style,
                format!(
                    "(rectangle (start {} {}) (end {} {}) {})",
                    mm(x1)?,
                    mm(y1)?,
                    mm(x2)?,
                    mm(y2)?,
                    paint(width, tail)?
                ),
            ),
            ["C", x, y, radius, unit, style, width, tail @ ..] => (
                *unit,
                *style,
                format!(
                    "(circle (center {} {}) (radius {}) {})",
                    mm(x)?,
                    mm(y)?,
                    mm(radius)?,
                    paint(width, tail)?
                ),
            ),
            ["A", _, _, _, _, _, unit, style, ..] => (*unit, *style, arc(&tokens)?),
            ["P" | "B", _, unit, style, ..] => (*unit, *style, path(&tokens)?),
            _ => {
                return Err(format!(
                    "invalid or unsupported drawing record {}",
                    tokens[0]
                ));
            }
        };
        let unit = unit
            .parse::<u16>()
            .ok()
            .filter(|n| *n <= self.units)
            .ok_or("unit exceeds DEF count")?;
        let style = style
            .parse::<u16>()
            .ok()
            .filter(|n| *n <= 2)
            .ok_or("unknown body style")?;
        self.remaining = self
            .remaining
            .checked_sub(record.len())
            .ok_or("oversized symbol drawing")?;
        let body = self.drawings.entry((unit, style)).or_default();
        body.push(' ');
        body.push_str(&record);
        Ok(())
    }
}

fn paint(width: &str, tail: &[&str]) -> Result<String> {
    let fill = match tail {
        [] | ["N"] => "none",
        ["F"] => "outline",
        ["f"] => "background",
        _ => return Err("invalid symbol fill".into()),
    };
    Ok(format!(
        "(stroke (width {}) (type solid)) (fill (type {fill}))",
        mm(width)?
    ))
}

fn path(tokens: &[&str]) -> Result<String> {
    let [kind, n, _, _, width, points @ ..] = tokens else {
        return Err("incomplete path".into());
    };
    let count = n
        .parse::<usize>()
        .ok()
        .filter(|n| (2..=16384).contains(n))
        .ok_or("invalid path vertex count")?;
    let (vertices, tail) = points
        .split_at_checked(count * 2)
        .ok_or("missing path vertices")?;
    let tag = match *kind {
        "P" => "polyline",
        "B" if count == 4 => "bezier",
        _ => return Err("expected four cubic control points".into()),
    };
    let mut output = format!("({tag} (pts");
    for xy in vertices.as_chunks::<2>().0 {
        let _ = write!(output, " (xy {} {})", mm(xy[0])?, mm(xy[1])?);
    }
    let _ = write!(output, ") {})", paint(width, tail)?);
    Ok(output)
}

fn arc(tokens: &[&str]) -> Result<String> {
    let ["A", x, y, radius, a, b, _, _, width, tail @ ..] = tokens else {
        return Err("incomplete arc".into());
    };
    let radius = mil(radius)?;
    if radius <= 0 {
        return Err("invalid arc radius".into());
    }
    let (cx, cy) = (f64::from(mil(x)?), f64::from(mil(y)?));
    let angle = |v: &str| {
        v.parse::<i32>()
            .map(|n| n.rem_euclid(3600))
            .map_err(|_| "invalid arc angle")
    };
    let (a, b) = (angle(a)?, angle(b)?);
    // Legacy arcs subtend at most half a circle. Resolve wrap-around
    // before averaging the endpoint angles, retaining exact mil endpoints.
    let mut span = (b - a).rem_euclid(3600);
    // At exactly 180 degrees the legacy reader uses the clockwise arc.
    if span >= 1800 {
        span -= 3600;
    }
    if span == 0 {
        return Err("degenerate arc".into());
    }
    let point = |angle: f64| {
        let (sin, cos) = (angle / 10.).to_radians().sin_cos();
        let x = f64::from(radius).mul_add(cos, cx) * 0.0254;
        let y = f64::from(radius).mul_add(sin, cy) * 0.0254;
        format!("{x:.4} {y:.4}")
    };
    let mid = point(0.5f64.mul_add(f64::from(span), f64::from(a)));
    let (start, end, fill) = match tail {
        [_, x1, y1, x2, y2] => (
            format!("{} {}", mm(x1)?, mm(y1)?),
            format!("{} {}", mm(x2)?, mm(y2)?),
            &tail[..1],
        ),
        _ => (point(f64::from(a)), point(f64::from(b)), tail),
    };
    let (start, end) = if span > 0 { (end, start) } else { (start, end) };
    if start == end || start == mid || end == mid {
        return Err("unrepresentable arc endpoints".into());
    }
    Ok(format!(
        "(arc (start {start}) (mid {mid}) (end {end}) {})",
        paint(width, fill)?
    ))
}

fn label(line: &str, quoted: bool) -> Result<String> {
    let tokens = words(line)?;
    let fields: Vec<_> = tokens.iter().map(String::as_str).collect();
    let ["T", angle, x, y, size, visibility, _, _, value, tail @ ..] = fields.as_slice() else {
        return Err("incomplete drawing text".into());
    };
    let angle = angle.parse::<i32>().map_err(|_| "invalid text angle")?;
    let hidden = match *visibility {
        "0" => false,
        "1" => true,
        _ => return Err("invalid text visibility".into()),
    };
    let (italic, bold, h, v) = match tail {
        [] => (false, false, "C", "C"),
        [font, weight, justify @ ..] => {
            let italic = match *font {
                "Normal" => false,
                "Italic" => true,
                _ => return Err("unknown text font".into()),
            };
            let bold = weight.parse::<u16>().map_err(|_| "invalid font weight")? > 0;
            let (h, v) = match justify {
                [] => ("C", "C"),
                [h, v] => (*h, *v),
                _ => return Err("invalid text alignment".into()),
            };
            (italic, bold, h, v)
        }
        _ => return Err("incomplete text style".into()),
    };
    let text = if quoted {
        overbar(value)
    } else {
        value.replace('~', " ")
    }
    .replace("''", "\"");
    Ok(format!(
        "(text {} (at {} {} {angle}) {})",
        quote(&text),
        mm(x)?,
        mm(y)?,
        effects(size, h, v, bold, italic, hidden)?
    ))
}

fn pin(tokens: &[&str]) -> Result<String> {
    let [
        "X",
        name,
        number,
        x,
        y,
        len,
        orientation,
        num_size,
        name_size,
        _,
        _,
        kind,
        symbol @ ..,
    ] = tokens
    else {
        return Err("incomplete pin".into());
    };
    let electrical = match *kind {
        "I" => "input",
        "O" => "output",
        "B" => "bidirectional",
        "T" => "tri_state",
        "P" => "passive",
        "U" => "unspecified",
        "W" => "power_in",
        "w" => "power_out",
        "C" => "open_collector",
        "E" => "open_emitter",
        "N" => "no_connect",
        _ => return Err(format!("unknown electrical type {kind}")),
    };
    let angle = match *orientation {
        "R" => 0,
        "U" => 90,
        "L" => 180,
        "D" => 270,
        _ => return Err("invalid pin orientation".into()),
    };
    let flags = match symbol {
        [] => "",
        [s] => *s,
        _ => return Err("unexpected pin attributes".into()),
    };
    let hide = if flags.contains('N') {
        " (hide yes)"
    } else {
        ""
    };
    let shape = match flags.replace(['N', '~'], "").as_str() {
        "" => "line",
        "I" => "inverted",
        "C" => "clock",
        "IC" | "CI" => "inverted_clock",
        "L" => "input_low",
        "CL" | "LC" => "clock_low",
        "V" => "output_low",
        "F" => "edge_clock_high",
        "X" => "non_logic",
        _ => return Err(format!("unknown pin shape {flags}")),
    };
    if number.starts_with('[') || number.ends_with(']') {
        return Err("legacy pin number resembles modern stacked pins".into());
    }
    let nam = quote(&overbar(name));
    let num = quote(&overbar(number));
    let ns = mm(name_size)?;
    let ds = mm(num_size)?;
    Ok(format!(
        "(pin {electrical} {shape} (at {} {} {angle}) (length {}){hide} (name {nam} (effects (font (size {ns} {ns})))) (number {num} (effects (font (size {ds} {ds})))))",
        mm(x)?,
        mm(y)?,
        mm(len)?
    ))
}
