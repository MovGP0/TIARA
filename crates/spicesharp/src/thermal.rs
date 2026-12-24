// Exact SI defining constants at the solver's nominal 27 °C.
// Use the same energy and charge for transport, its derivatives and noise.
pub const BOLTZMANN: f64 = 1.380_649e-23;
pub const KT: f64 = BOLTZMANN * 300.15;
pub const Q: f64 = 1.602_176_634e-19;
pub const VT: f64 = KT / Q;

pub const fn voltage(kelvin: f64) -> f64 {
    BOLTZMANN * kelvin / Q
}

// Refer the nominal silicon junction back to 27 °C before applying
// the new temperature. The empirical depletion gap is distinct from EG.
pub fn depletion(
    tnom: f64,
    kelvin: f64,
    potential: &mut f64,
    capacitance: &mut f64,
    grading: f64,
) -> Result<(), crate::Error> {
    const REF: f64 = 300.15;
    if *capacitance == 0. || tnom.to_bits() == kelvin.to_bits() {
        return Ok(());
    }
    let offset = |t: f64| {
        let ratio = t / REF;
        let gap = 1.16 - 7.02e-4 * t.powi(2) / (t + 1108.);
        (-3. * voltage(t)).mul_add(ratio.ln(), (-1.115_087_7_f64).mul_add(ratio, gap))
    };
    let base = (*potential - offset(tnom)) / (tnom / REF);
    let factor =
        |t: f64, v: f64| grading.mul_add(400e-6_f64.mul_add(t - REF, -((v - base) / base)), 1.);
    let adjusted = base.mul_add(kelvin / REF, offset(kelvin));
    let before = factor(tnom, *potential);
    let after = factor(kelvin, adjusted);
    *potential = adjusted;
    *capacitance *= after / before;
    if [base, adjusted, before, after, *capacitance]
        .into_iter()
        .all(|v| v > 0. && v.is_finite())
    {
        Ok(())
    } else {
        Err(crate::Error::InvalidValue(
            "junction depletion at device temperature".into(),
        ))
    }
}
