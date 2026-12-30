//! Display settings shared by Interpreter and Design Tool results.
use super::{format_display_value, format_scientific};

/// Numerical presentation codes used in IPR configurations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NumericalFormat {
    /// 0 = scaled engineering, 1 = fixed point, 2 = exponential.
    pub notation: u8,
    /// 0 = degrees, 1 = radians (polar display only).
    pub angle: u8,
    /// 0 = algebraic, 1 = polar.
    pub complex: u8,
    /// 0 = i, 1 = j (algebraic display only).
    pub imaginary: u8,
    /// Decimal places, limited to 0 through 12.
    pub precision: u8,
}

impl NumericalFormat {
    /// Format a real result. FIX and EXP retain all requested decimal places.
    #[must_use]
    pub fn real(self, value: f64) -> String {
        let precision = self.precision.min(12);
        let value = if value == 0.0 { 0.0 } else { value };
        match self.notation {
            1 => format!("{value:.prec$}", prec = usize::from(precision)),
            2 => format_scientific(value, precision, false),
            _ => format_display_value(value, precision),
        }
    }

    /// Format a result without converting purely real scalars to phasors.
    #[must_use]
    pub fn complex(self, re: f64, im: f64) -> String {
        if im == 0.0 {
            return self.real(re);
        }
        if self.complex == 1 {
            let magnitude = self.real(re.hypot(im));
            let phase = im.atan2(re);
            return if self.angle == 1 {
                format!("{magnitude} ∠ {} rad", self.real(phase))
            } else {
                format!("{magnitude} ∠ {}°", self.real(phase.to_degrees()))
            };
        }
        let sign = if im < 0.0 { '-' } else { '+' };
        let unit = if self.imaginary == 1 { 'j' } else { 'i' };
        format!("{}{sign}{}{unit}", self.real(re), self.real(im.abs()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIX: NumericalFormat = NumericalFormat {
        notation: 1,
        angle: 0,
        complex: 0,
        imaginary: 0,
        precision: 2,
    };

    #[test]
    fn engineering_uses_the_shared_prefixes_and_scientific_fallback() {
        let scaled = NumericalFormat { notation: 0, ..FIX };
        assert_eq!(scaled.real(12_340.0), "12.34k");
        assert_eq!(scaled.real(2.5e-6), "2.5u");
        assert_eq!(scaled.real(-1e-16), "-1E-16");
        assert_eq!(scaled.real(0.0), "0");
    }

    #[test]
    fn fixed_and_exponential_keep_decimal_places_and_bound_precision() {
        let exp = NumericalFormat { notation: 2, ..FIX };
        assert_eq!(FIX.real(1200.0), "1200.00");
        assert_eq!(exp.real(1200.0), "1.20E+03");
        assert_eq!(exp.real(-0.012), "-1.20E-02");
        assert_eq!(exp.real(-0.0), "0.00E+00");
        assert_eq!(exp.real(9.999), "1.00E+01");
        assert_eq!(exp.real(1e-108), "1.00E-108");
        assert_eq!(
            NumericalFormat {
                precision: 0,
                ..FIX
            }
            .real(10.2),
            "10"
        );
        assert_eq!(
            NumericalFormat {
                precision: 0,
                ..exp
            }
            .real(10.2),
            "1E+01"
        );
        assert_eq!(
            NumericalFormat {
                precision: 255,
                ..FIX
            }
            .real(1.0 / 3.0),
            "0.333333333333"
        );
    }

    #[test]
    fn algebraic_signs_and_polar_quadrants_are_preserved() {
        assert_eq!(FIX.complex(3.0, -4.0), "3.00-4.00i");
        let j = NumericalFormat {
            imaginary: 1,
            ..FIX
        };
        assert_eq!(j.complex(-3.0, 4.0), "-3.00+4.00j");
        let degrees = NumericalFormat { complex: 1, ..FIX };
        assert_eq!(degrees.complex(-3.0, 4.0), "5.00 ∠ 126.87°");
        let radians = NumericalFormat {
            angle: 1,
            ..degrees
        };
        assert_eq!(radians.complex(-3.0, -4.0), "5.00 ∠ -2.21 rad");
        assert_eq!(radians.complex(-2.0, -0.0), "-2.00");
    }
}
