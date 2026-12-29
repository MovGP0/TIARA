//! Real expressions keep their existing domains. Use a complex argument to
//! operate on a phasor, then project its components for a scalar chart.
use super::{Complex64, Result, Token, binary, builtin};

pub(super) fn checked(at: Token<'_>, value: Complex64) -> Result<Complex64> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(at.error("Non-finite complex arithmetic result."))
    }
}

pub(super) fn real(at: Token<'_>, value: Complex64) -> Result<f64> {
    if value.im == 0.0 {
        Ok(value.re)
    } else {
        Err(at.error("This operation needs a real value."))
    }
}

pub(super) fn display(value: Complex64) -> String {
    if value.im == 0.0 {
        value.re.to_string()
    } else {
        format!("{}{:+}j", value.re, value.im)
    }
}

// Normalize before squaring either component of a large or tiny denominator.
fn divide(at: Token<'_>, lhs: Complex64, rhs: Complex64) -> Result<Complex64> {
    let scale = rhs.re.abs().max(rhs.im.abs());
    if scale == 0.0 {
        return Err(at.error("Division by zero."));
    }
    checked(at, (lhs / scale) / (rhs / scale))
}

pub(super) fn complex_binary(at: Token<'_>, lhs: Complex64, rhs: Complex64) -> Result<Complex64> {
    if lhs.im == 0.0 && rhs.im == 0.0 {
        return binary(at, lhs.re, rhs.re).map(Complex64::from);
    }
    let result = match at.text {
        "+" => lhs + rhs,
        "-" => lhs - rhs,
        "*" => lhs * rhs,
        "/" => return divide(at, lhs, rhs),
        "^" if rhs.im == 0.0 && rhs.re.fract() == 0.0 => {
            // Squaring j must give exactly -1, without a residual imaginary part.
            let power = super::loop_bound(at, rhs.re)
                .map_err(|_| at.error("Complex integer exponent exceeds the 32-bit range."))?;
            if power < 0 {
                divide(at, Complex64::ONE, lhs)?.powu(power.unsigned_abs())
            } else {
                lhs.powu(power.unsigned_abs())
            }
        }
        "^" => lhs.powc(rhs),
        "=" | "<>" => Complex64::from(f64::from((lhs == rhs) == (at.text == "="))),
        _ => return Err(at.error("This operator needs real operands.")),
    };
    checked(at, result)
}

pub(super) fn complex_builtin(
    at: Token<'_>,
    name: &str,
    values: &[Complex64],
) -> Result<Complex64> {
    if values.iter().all(|v| v.im == 0.0) {
        let args = values.iter().map(|v| v.re).collect::<Vec<_>>();
        return builtin(at, name, &args).map(Complex64::from);
    }
    let value = match (name, values) {
        ("re", [x]) => x.re.into(),
        ("im", [x]) => x.im.into(),
        ("abs", [x]) => x.norm().into(),
        ("arc", [x]) => x.arg().into(),
        ("db", [x]) => (20.0 * x.norm().log10()).into(),
        ("exp", [x]) => x.exp(),
        ("ln", [x]) => x.ln(),
        ("sqr", [x]) => x * x,
        ("sqrt", [x]) => x.sqrt(),
        ("sin", [x]) => x.sin(),
        ("cos", [x]) => x.cos(),
        ("tan", [x]) => x.tan(),
        ("replus", [x, y]) => {
            let (small, large) = if x.norm() < y.norm() {
                (*x, *y)
            } else {
                (*y, *x)
            };
            divide(at, small, Complex64::ONE + divide(at, small, large)?)?
        }
        _ => return Err(at.error(format!("Unsupported complex arguments to {}.", at.text))),
    };
    checked(at, value)
}

#[cfg(test)]
mod tests {
    use crate::interpreter::{Diagnostic, run};
    use std::sync::atomic::AtomicBool;

    fn program(text: &str) -> Result<String, Diagnostic> {
        run(text, false, &AtomicBool::new(false))
    }

    #[test]
    fn rc_at_cutoff_and_rotated_peak_match_the_phasor() -> Result<(), String> {
        let source = "
        R:=1k; C:=1u; f:=1/(2*pi*R*C)
        s:=j*2*pi*f
        gain:=1/(1+s*R*C)
        V:=10*exp(j*pi/4)*gain
        Abs(gain); Arc(gain); Db(gain); Re(V); Im(V)";
        let values = program(source).map_err(|err| err.message)?;
        let expected = [
            0.5_f64.sqrt(),
            -std::f64::consts::FRAC_PI_4,
            -10.0 * 2.0_f64.log10(),
            5.0 * 2.0_f64.sqrt(),
            0.0,
        ];
        assert_eq!(values.lines().count(), expected.len());
        for (text, target) in values.lines().zip(expected) {
            let number = text.parse::<f64>().map_err(|err| err.to_string())?;
            assert!((number - target).abs() < 1e-12, "{number} vs {target}");
        }
        Ok(())
    }

    #[test]
    fn parallel_impedances_imaginary_symbols_and_invalid_operations() {
        assert_eq!(
            program("Replus(2,2*j); j^2; Im(i); I:=7; I="),
            Ok("1+1j\n-1\n1\nI = [7]".into())
        );
        assert_eq!(program("Im((2e200*j)/1e200)"), Ok("2".into()));
        for invalid in ["Replus(j,-j)", "j/0", "exp(1e6+j)", "if j then x:=1", "j>1"] {
            assert!(program(invalid).is_err(), "{invalid}");
        }
    }
}
