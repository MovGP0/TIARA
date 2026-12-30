use crate::{Error, Mos1Model, thermal};

pub const EPSILON_SI: f64 = 11.7 * 8.854_187_818_8e-12;
pub const INTRINSIC_DENSITY: f64 = 1.45e10;

/// Inputs for nominal Level 2 and 3 substrate calculations. An explicit PHI or
/// GAMMA also changes the derived threshold. Explicit zeroes are meaningful.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MosProcess {
    /// Gate material TPG (−1, 0 or +1).
    pub gate_type: i8,
    /// Fixed surface state density in cm⁻².
    pub nss: f64,
    pub phi: Option<f64>,
    pub gamma: Option<f64>,
    pub vto: Option<f64>,
    pub cj: Option<f64>,
}

impl Default for MosProcess {
    fn default() -> Self {
        Self {
            gate_type: 1,
            nss: 0.,
            phi: None,
            gamma: None,
            vto: None,
            cj: None,
        }
    }
}

impl MosProcess {
    // Both levels use the same gate work function. The caller supplies
    // intrinsic density in cm⁻³ and chooses whether to derive CJ.
    pub(crate) fn apply(self, m: &mut Mos1Model, nsub: f64, ni: f64) -> Result<(), Error> {
        let Self {
            gate_type,
            nss,
            phi,
            gamma,
            vto,
            cj,
        } = self;
        if !(ni > 0. && nsub > ni && (-1..=1).contains(&gate_type) && nss.is_finite() && nss >= 0.)
        {
            return Err(Error::InvalidValue("MOSFET substrate process".into()));
        }
        let kelvin = m.kelvin;
        let cox = m.oxide();
        let charge = thermal::Q * nsub * 1e6;
        m.phi = phi.unwrap_or_else(|| (2. * thermal::voltage(kelvin) * (nsub / ni).ln()).max(0.1));
        m.gamma = gamma.unwrap_or_else(|| (2. * EPSILON_SI * charge).sqrt() / cox);
        m.capacitances.cj =
            cj.unwrap_or_else(|| (EPSILON_SI * charge / (2. * m.capacitances.pb)).sqrt());

        let half_gap = 0.5 * thermal::silicon_gap(kelvin);
        let gate = if gate_type == 0 {
            3.2
        } else {
            (-m.sign() * f64::from(gate_type)).mul_add(half_gap, 3.25 + half_gap)
        };
        let substrate = (0.5 * m.sign()).mul_add(m.phi, 3.25 + half_gap);
        let flat_band = (-thermal::Q * 1e4 / cox).mul_add(nss, gate - substrate);
        m.vto = vto.unwrap_or_else(|| {
            m.sign()
                .mul_add(m.gamma.mul_add(m.phi.sqrt(), m.phi), flat_band)
        });
        Ok(())
    }
}
