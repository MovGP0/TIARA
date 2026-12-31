//! Continuous transfer sections in descending powers of s, in radians/second.

use super::{Design, TAU, Transform};

#[cfg(test)]
mod tests;

pub(in crate::filter_design) struct Transfer {
    pub gain: f64,
    pub sections: Vec<[f64; 6]>,
}

impl Design {
    /// Factor the prototype into real sections. DTB stores a separate
    /// multiplier for the DC dip of an even-order Chebyshev prototype.
    pub(in crate::filter_design) fn transfer_sections(&self) -> Result<Transfer, String> {
        let pairs = self.poles.len() / 2;
        let mut sections = Vec::new();
        // All-pole prototypes use angular order. Finite-zero prototypes
        // start with a real pole and then store adjacent conjugate pairs.
        if !self.poles.len().is_multiple_of(2) {
            let real = if self.zeros.is_empty() { pairs } else { 0 };
            sections.push(self.transform.real_section(self.poles[real].0));
        }
        let mut notches = self.notches().map(|hz| (TAU * hz).powi(2));
        for i in 0..pairs {
            let zero = self.zeros.get(i);
            let (decay, offset) = self.poles[if zero.is_some() { 2 * i + 1 } else { i }];
            let radius = decay.hypot(offset);
            match self.transform {
                Transform::Low(hz) => {
                    let omega = TAU * hz;
                    let pole_sq = (omega * radius).powi(2);
                    let lead = notches.next().map_or(0., |sq| pole_sq / sq);
                    sections.push([lead, 0., pole_sq, 1., 2. * omega * decay, pole_sq]);
                }
                Transform::High(hz) => {
                    let pole = TAU * hz / radius;
                    sections.push([
                        1.,
                        0.,
                        notches.next().unwrap_or_default(),
                        1.,
                        2. * pole * decay / radius,
                        pole * pole,
                    ]);
                }
                Transform::Band { low, high, reject } => {
                    let width = TAU * (high - low);
                    let center_sq = TAU * TAU * low * high;
                    let scale = if reject {
                        width / radius.powi(2)
                    } else {
                        width
                    };
                    for [linear, constant] in band_pair(scale * decay, scale * offset, center_sq) {
                        // A prototype zero gives two quadratic factors, one
                        // at each notch. Otherwise the bandpass has zeros
                        // at the origin and bandstop rejects the center.
                        let [b2, b1, b0] = if reject {
                            [1., 0., notches.next().unwrap_or(center_sq)]
                        } else if let Some(z) = zero {
                            let gain = radius / z;
                            [
                                gain,
                                0.,
                                gain * notches.next().ok_or("Missing bandpass zero.")?,
                            ]
                        } else {
                            [0., width * radius, 0.]
                        };
                        sections.push([b2, b1, b0, 1., linear, constant]);
                    }
                }
            }
        }
        let gain = 10_f64.powf(self.dc_db / 20.);
        if gain.is_finite() && sections.iter().flatten().all(|value| value.is_finite()) {
            Ok(Transfer { gain, sections })
        } else {
            Err("The filter coefficients exceed the numeric range.".into())
        }
    }
}

impl Transform {
    const fn real_section(self, decay: f64) -> [f64; 6] {
        match self {
            Self::Low(hz) => {
                let pole = TAU * hz * decay;
                [0., 0., pole, 0., 1., pole]
            }
            Self::High(hz) => [0., 1., 0., 0., 1., TAU * hz / decay],
            Self::Band { low, high, reject } => {
                let width = TAU * (high - low);
                let center_sq = TAU * TAU * low * high;
                if reject {
                    [1., 0., center_sq, 1., width / decay, center_sq]
                } else {
                    [0., width * decay, 0., 1., width * decay, center_sq]
                }
            }
        }
    }
}

// For each prototype pole p solve s² − q s + ω₀² = 0, with q = Bp
// for bandpass and B/p for bandstop. The conjugate supplies the other
// half of each real denominator. Choose the root with greater magnitude,
// then recover the smaller root from the product to avoid cancellation.
fn band_pair(decay: f64, offset: f64, center_sq: f64) -> [[f64; 2]; 2] {
    let a = decay / 2.;
    let b = offset / 2.;
    // Square root of (a + jb)² − ω₀². Compute the larger component first.
    let real = a.mul_add(a, -b.mul_add(b, center_sq));
    let product = a * b;
    let larger = real.hypot(2. * product).midpoint(real.abs()).sqrt();
    let smaller = product / larger;
    let (u, v) = if real >= 0. {
        (larger, smaller)
    } else {
        (smaller, larger)
    };
    let linear = 2. * (a + u);
    let constant = (a + u).hypot(b + v).powi(2);
    let ratio = center_sq / constant;
    [[linear * ratio, center_sq * ratio], [linear, constant]]
}
