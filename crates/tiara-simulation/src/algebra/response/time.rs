use super::{Error, Expression, FREQUENCY, Ratio, Values};

/// One summand A t^k exp(rt) cos(wt) or A t^k exp(rt) sin(wt).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimeTerm {
    pub coefficient: f64,
    pub power: u8,
    pub rate: f64,
    pub frequency: f64,
    pub sine: bool,
}

impl TimeTerm {
    #[must_use]
    pub fn at(self, seconds: f64) -> f64 {
        let angle = self.frequency * seconds;
        self.coefficient
            * seconds.powi(i32::from(self.power))
            * (self.rate * seconds).exp()
            * if self.sine { angle.sin() } else { angle.cos() }
    }
    #[must_use]
    pub fn written(self) -> String {
        let mut factors = vec![self.coefficient.to_string()];
        if self.power > 0 {
            factors.push(if self.power == 1 {
                "t".into()
            } else {
                format!("t^{}", self.power)
            });
        }
        if self.rate != 0.0 {
            factors.push(format!("exp({} * t)", self.rate));
        }
        if self.frequency != 0.0 {
            let trig = if self.sine { "sin" } else { "cos" };
            factors.push(format!("{trig}({} * t)", self.frequency));
        }
        factors.join(" * ")
    }
}

fn coefficients(expression: Expression, values: &Values) -> Result<[f64; 3], Error> {
    let mut result = [0.0; 3];
    for mut term in expression.0 {
        let power = term.powers.remove(FREQUENCY).unwrap_or_default();
        let coefficient = result
            .get_mut(power as usize)
            .ok_or_else(|| Error::Beyond("a symbolic transient above second order".into()))?;
        *coefficient += term.at(values);
    }
    if result.iter().any(|c| !c.is_finite()) {
        return Err(Error::DoesNotSettle);
    }
    Ok(result)
}

const fn exponential(coefficient: f64, rate: f64) -> TimeTerm {
    TimeTerm {
        coefficient,
        rate,
        power: 0,
        frequency: 0.0,
        sine: false,
    }
}
const fn constant(coefficient: f64) -> TimeTerm {
    exponential(coefficient, 0.0)
}
const fn ramp(coefficient: f64) -> TimeTerm {
    TimeTerm {
        power: 1,
        ..constant(coefficient)
    }
}

// Invert (b0+b1*s+b2*s²)/(s*(a0+a1*s+a2*s²)). The extra s is the
// source step. Determine the homogeneous constants from y(0+) and y'(0+).
pub(super) fn invert(result: Ratio, values: &Values) -> Result<Vec<TimeTerm>, Error> {
    let [a0, a1, a2] = coefficients(result.below, values)?;
    let [b0, b1, b2] = coefficients(result.above, values)?;
    let mut terms = if a2 == 0.0 {
        if b2 != 0.0 || (a1 == 0.0 && b1 != 0.0) {
            return Err(Error::Beyond("an impulse in a symbolic transient".into()));
        }
        if a1 == 0.0 {
            vec![constant(b0 / a0)]
        } else if a0 == 0.0 {
            vec![constant(b1 / a1), ramp(b0 / a1)]
        } else {
            let final_value = b0 / a0;
            vec![
                constant(final_value),
                exponential(b1 / a1 - final_value, -a0 / a1),
            ]
        }
    } else {
        let y = b2 / a2;
        let slope = (-a1).mul_add(y, b1) / a2;
        if a0 == 0.0 && a1 == 0.0 {
            vec![
                constant(y),
                ramp(slope),
                TimeTerm {
                    power: 2,
                    ..constant(b0 / (2.0 * a2))
                },
            ]
        } else if a0 == 0.0 {
            let rate = -a1 / a2;
            let coefficient = (slope - b0 / a1) / rate;
            vec![
                constant(y - coefficient),
                ramp(b0 / a1),
                exponential(coefficient, rate),
            ]
        } else {
            second_order(y, slope, b0 / a0, -a1 / (2.0 * a2), a0 / a2)
        }
    };
    if terms.iter().any(|term| {
        !term.coefficient.is_finite() || !term.rate.is_finite() || !term.frequency.is_finite()
    }) {
        return Err(Error::DoesNotSettle);
    }
    terms.retain(|term| term.coefficient != 0.0);
    if terms.is_empty() {
        terms.push(constant(0.0));
    }
    Ok(terms)
}

fn second_order(y: f64, slope: f64, steady: f64, rate: f64, product: f64) -> Vec<TimeTerm> {
    let offset = y - steady;
    let discriminant = rate.mul_add(rate, -product);
    let initial = (-rate).mul_add(offset, slope);
    let mut response = vec![constant(steady)];
    if discriminant.abs() <= 8.0 * f64::EPSILON * product.abs() {
        response.push(exponential(offset, rate));
        response.push(TimeTerm {
            power: 1,
            ..exponential(initial, rate)
        });
    } else if discriminant < 0.0 {
        let frequency = (-discriminant).sqrt();
        response.push(TimeTerm {
            frequency,
            ..exponential(offset, rate)
        });
        response.push(TimeTerm {
            frequency,
            sine: true,
            ..exponential(initial / frequency, rate)
        });
    } else {
        let fast = rate + discriminant.sqrt().copysign(rate);
        let slow = product / fast;
        let coefficient = (-slow).mul_add(offset, slope) / (fast - slow);
        response.push(exponential(coefficient, fast));
        response.push(exponential(offset - coefficient, slow));
    }
    response
}
