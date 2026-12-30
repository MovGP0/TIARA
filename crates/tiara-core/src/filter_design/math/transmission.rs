//! Finite transmission zeros in a doubly terminated ladder.
use super::{
    Approximation, Branch, Design, Elements, Realisation, Spec, TAU, Transform, ladder, prototype,
};

pub(super) fn synthesize(spec: &Spec, transform: Transform, ratio: f64) -> Result<Design, String> {
    let elliptic = spec.approximation == Approximation::Elliptic;
    if !elliptic && spec.realisation == Realisation::Passive {
        return Err("Inverse Chebyshev requires Active Gm-C.".into());
    }
    let prototype::Prototype { poles, zeros } =
        prototype::prototype(elliptic, ratio, spec.pass_db, spec.stop_db)?;
    let n = u32::try_from(poles.len()).map_err(|_| "Invalid prototype order.")?;
    let mut branches = Vec::new();
    for (i, (g, resonance)) in ladder::ladder(&poles, &zeros)?.into_iter().enumerate() {
        let series = spec.series_first == i.is_multiple_of(2);
        if let Some(z) = resonance {
            for hz in transform.notches(z) {
                let w = TAU * hz;
                let coefficient = transform.residue(g, z, w);
                // The prototype supplies a series impedance. In the dual
                // ladder that same function is a shunt admittance.
                let elements = if series {
                    let l = coefficient * spec.resistance;
                    Elements::Parallel {
                        l,
                        c: 1. / (w * w * l),
                    }
                } else {
                    let c = coefficient / spec.resistance;
                    Elements::Series {
                        l: 1. / (w * w * c),
                        c,
                    }
                };
                branches.push(Branch { series, elements });
            }
        } else {
            branches.push(transform.branch(series, g, spec.resistance));
        }
    }
    Ok(Design {
        order: if matches!(transform, Transform::Band { .. }) {
            2 * n
        } else {
            n
        },
        ladder: branches,
        load: spec.resistance,
        drive: 2.,
        transform,
        poles,
        zeros,
        dc_db: 0.,
    })
}

impl Transform {
    /// Solve |x(f)| = z. The two band roots have product low * high.
    fn notches(self, z: f64) -> Vec<f64> {
        match self {
            Self::Low(pass) => vec![pass * z],
            Self::High(pass) => vec![pass / z],
            Self::Band { low, high, reject } => {
                let gap = (high - low) * if reject { z.recip() } else { z };
                let half = gap * 0.5;
                let upper = half + half.hypot((low * high).sqrt());
                vec![low * high / upper, upper]
            }
        }
    }

    /// Expand g*u/(1+(u/z)^2) as a sum of k*s/(1+(s/w)^2).
    /// With a band transformation the numerator is proportional to
    /// s*(s²+w1*w2). Partial fractions give k proportional to 1/w.
    fn residue(self, g: f64, z: f64, w: f64) -> f64 {
        match self {
            Self::Low(pass) => g / (TAU * pass),
            Self::High(pass) => g * z * z / (TAU * pass),
            Self::Band { low, high, reject } => {
                let width = TAU * (high - low);
                let scale = if reject { 1. } else { z * z };
                g * scale * width / w.mul_add(w, TAU * TAU * low * high)
            }
        }
    }
}

impl Design {
    pub(in crate::filter_design) fn notches(&self) -> impl Iterator<Item = f64> + '_ {
        self.zeros.iter().flat_map(|&z| self.transform.notches(z))
    }
}
