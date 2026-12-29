//! Resolve units and select operations at compile time. No sample values
//! are inspected to infer a unit or to decide whether a trace is complex.
use super::{Complex64 as C, Op, Signal};

#[derive(Clone, Copy)]
pub(super) struct Kind {
    pub unit: &'static str,
    pub complex: bool,
}

impl Kind {
    pub const fn real(unit: &'static str) -> Self {
        Self {
            unit,
            complex: false,
        }
    }

    pub const fn complex(unit: &'static str) -> Self {
        Self {
            unit,
            complex: true,
        }
    }

    pub fn signal(signal: &Signal) -> Result<Self, String> {
        let unit = [
            "",
            "V",
            "A",
            "Ω",
            "S",
            "Hz",
            "s",
            "VA",
            "V²",
            "A²",
            "deg",
            "rad",
            "dB",
            "dBV",
            "dBA",
            "dB re 1 Ω",
            "dB re 1 S",
        ]
        .into_iter()
        .find(|&unit| unit == signal.unit)
        .ok_or_else(|| format!("Unsupported AC unit '{}'.", signal.unit))?;
        Ok(Self {
            unit,
            complex: signal.complex,
        })
    }
}

fn product(a: &'static str, b: &'static str) -> Option<&'static str> {
    match (a, b) {
        ("", unit) | (unit, "") => Some(unit),
        ("V", "V") => Some("V²"),
        ("A", "A") => Some("A²"),
        ("V", "A") | ("A", "V") => Some("VA"),
        ("V", "S") | ("S", "V") => Some("A"),
        ("A", "Ω") | ("Ω", "A") => Some("V"),
        ("Ω", "S") | ("S", "Ω") | ("Hz", "s") | ("s", "Hz") => Some(""),
        _ => None,
    }
}

fn quotient(a: &'static str, b: &str) -> Option<&'static str> {
    match (a, b) {
        (unit, "") => Some(unit),
        ("V", "A") | ("", "S") => Some("Ω"),
        ("A", "V") | ("", "Ω") => Some("S"),
        ("V", "Ω") | ("VA", "V") | ("A²", "A") => Some("A"),
        ("A", "S") | ("VA", "A") | ("V²", "V") => Some("V"),
        ("", "Hz") => Some("s"),
        ("", "s") => Some("Hz"),
        _ if a == b && !a.starts_with("dB") => Some(""),
        _ => None,
    }
}

fn square_root(unit: &str) -> Option<&'static str> {
    match unit {
        "" => Some(""),
        "V²" => Some("V"),
        "A²" => Some("A"),
        _ => None,
    }
}

fn power_unit(unit: &'static str, exponent: &[Op]) -> Option<&'static str> {
    if unit.is_empty() {
        return Some("");
    }
    let [Op::Constant(n)] = exponent else {
        return None;
    };
    match (n.re, n.im) {
        (2.0, 0.0) => product(unit, unit),
        (0.5, 0.0) => square_root(unit),
        (1.0, 0.0) => Some(unit),
        (0.0, 0.0) => Some(""),
        _ => None,
    }
}

fn power(a: C, b: C) -> C {
    if b.im == 0.0 {
        if a == C::default() && b.re > 0.0 {
            return a;
        }
        if matches!(b.re, 2.0) {
            return a * a;
        }
        return a.powf(b.re);
    }
    a.powc(b)
}

pub(super) fn binary(
    token: char,
    left: Kind,
    right: Kind,
    exponent: &[Op],
) -> Result<(Kind, Op), String> {
    let (a, b) = (left.unit, right.unit);
    let complex = left.complex || right.complex;
    let incompatible = || format!("Unsupported AC units [{a}] {token} [{b}].");
    let (unit, op) = match token {
        '+' if a == b => (Some(a), Op::Binary(|x, y| x + y)),
        '-' if a == b => (
            Some(if a.starts_with("dB") { "dB" } else { a }),
            Op::Binary(|x, y| x - y),
        ),
        '*' => (product(a, b), Op::Binary(|x, y| x * y)),
        '/' => (quotient(a, b), Op::Binary(C::fdiv)),
        '^' if b.is_empty() => {
            let op = if complex {
                Op::Binary(power)
            } else {
                Op::Binary(|x, y| x.re.powf(y.re).into())
            };
            (power_unit(a, exponent), op)
        }
        _ => return Err(incompatible()),
    };
    let unit = unit.ok_or_else(incompatible)?;
    Ok((Kind { unit, complex }, op))
}

fn db_unit(unit: &str) -> Result<&'static str, String> {
    match unit {
        "" => Ok("dB"),
        "V" => Ok("dBV"),
        "A" => Ok("dBA"),
        "Ω" => Ok("dB re 1 Ω"),
        "S" => Ok("dB re 1 S"),
        _ => Err(format!("No dB reference for [{unit}].")),
    }
}

fn angle(value: C) -> f64 {
    if value == C::default() {
        f64::NAN
    } else {
        value.arg()
    }
}

pub(super) fn unary(name: &str, input: Kind) -> Result<(Kind, Op), String> {
    let unit = input.unit;
    let real = Kind::real;
    let analytic = |scalar: fn(f64) -> f64, phasor: fn(C) -> C| {
        if input.complex {
            Op::Unary(phasor)
        } else {
            Op::Scalar(scalar)
        }
    };
    Ok(match name {
        "abs" | "mag" => (real(unit), Op::Unary(|x| x.norm().into())),
        "phase" => (real("deg"), Op::Unary(|x| angle(x).to_degrees().into())),
        "arc" => (real("rad"), Op::Unary(|x| angle(x).into())),
        "real" => (real(unit), Op::Unary(|x| x.re.into())),
        "imag" => (real(unit), Op::Unary(|x| x.im.into())),
        "conj" => (input, Op::Unary(|x| x.conj())),
        "db" => (
            real(db_unit(unit)?),
            Op::Unary(|x| (20.0 * x.norm().log10()).into()),
        ),
        "sqrt" => {
            let unit =
                square_root(unit).ok_or_else(|| format!("Unsupported square root of [{unit}]."))?;
            (Kind { unit, ..input }, analytic(f64::sqrt, C::sqrt))
        }
        "radtodeg" if !input.complex && matches!(unit, "" | "rad") => {
            (real("deg"), Op::Scalar(f64::to_degrees))
        }
        "degtorad" if !input.complex && matches!(unit, "" | "deg") => {
            (real("rad"), Op::Scalar(f64::to_radians))
        }
        "sin" | "cos" | "tan" if matches!(unit, "" | "rad") => {
            let op = match name {
                "sin" => analytic(f64::sin, C::sin),
                "cos" => analytic(f64::cos, C::cos),
                _ => analytic(f64::tan, C::tan),
            };
            (Kind { unit: "", ..input }, op)
        }
        "atan" if unit.is_empty() => (
            Kind {
                unit: "rad",
                ..input
            },
            analytic(f64::atan, C::atan),
        ),
        "exp" if matches!(unit, "" | "rad") => {
            (Kind { unit: "", ..input }, analytic(f64::exp, C::exp))
        }
        "ln" if unit.is_empty() => (input, analytic(f64::ln, C::ln)),
        "log10" if unit.is_empty() => (input, analytic(f64::log10, C::log10)),
        _ => {
            return Err(format!(
                "Unsupported AC function '{name}' or incompatible unit [{unit}]."
            ));
        }
    })
}
