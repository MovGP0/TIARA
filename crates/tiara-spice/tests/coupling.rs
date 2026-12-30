//! Coupled windings from energy and Faraday's law (TIARA-klgf.30).
use tiara_spice::{Couplings, Error};

#[test]
fn validate_whole_magnetic_group() -> Result<(), Error> {
    let windings = [("a", 1e-12), ("b", 1e3), ("c", 1.)];
    let triple = |x, y, z| {
        Couplings::new(
            windings,
            [
                ("K1", "a", "b", x),
                ("K2", "b", "c", y),
                ("K3", "a", "c", z),
            ],
        )
    };
    // For normalized equal currents, twice the energy is 3 + 6k.
    assert!(matches!(triple(-0.6,-0.6,-0.6),Err(Error::NonPassiveCoupling(s)) if s.contains("K1")));
    triple(-0.5, -0.5, -0.5)?;
    triple(1., -1., -1.)?;
    assert!(triple(1., -1., -0.999).is_err());
    assert!(Couplings::new(windings, [("K1", "a", "b", 0.9), ("K2", "b", "c", 0.9)]).is_err());
    assert!(Couplings::new(windings, [("K1", "a", "b", 0.), ("K2", "b", "a", 0.5)]).is_err());
    for pair in [
        ("a", "a", 0.1),
        ("d", "c", 0.2),
        ("a", "b", -1.01),
        ("c", "b", f64::NAN),
    ] {
        assert!(Couplings::new(windings, [("K", pair.0, pair.1, pair.2)]).is_err());
    }
    let coils = Couplings::new([("a", 1e-3), ("b", 4e-3)], [("K", "a", "b", -0.5)])?;
    let flux = coils.fluxes(&[1., 2.])?;
    assert!((flux[0] + 0.001).abs() < 1e-16 && (flux[1] - 0.007).abs() < 1e-16);
    Ok(())
}

use tiara_spice::{
    Circuit, Complex64 as C,
    Element::{Current, Inductor, Resistor},
    Integration::{BackwardEuler, Trapezoidal},
};
const HZ: f64 = 1000. / std::f64::consts::TAU;
fn pair(k: f64, load: bool) -> Result<Circuit<'static>, Error> {
    let coils = Couplings::new([("Lp", 1e-3), ("Ls", 4e-3)], [("K", "Lp", "Ls", k)])?;
    let mut parts = vec![
        ("Ip", "0", "p", Current(0.)),
        ("Is", "0", "s", Current(0.)),
        ("Lp", "p", "0", Inductor(1e-3)),
        ("Ls", "s", "0", Inductor(4e-3)),
    ];
    if load {
        parts.push(("R", "s", "0", Resistor(4.)));
    }
    Circuit::new(parts)?.with_couplings(&coils)
}
#[test]
fn reciprocal_transfer_and_reflected_load() -> Result<(), Error> {
    for sign in [1., -1.] {
        let open = pair(sign * 0.5, false)?;
        let dc = open.op_with(&[("Ip", 1.)])?;
        assert!(dc.voltage("s")?.abs() < 1e-12 && (dc.current("Lp")? - 1.).abs() < 1e-12);
        for (drive, node) in [("Ip", "s"), ("Is", "p")] {
            let ac = open.ac(HZ, &[(drive, 1.0.into())])?;
            assert!((ac.voltage(node)? - C::new(0., sign)).norm() < 1e-12);
        }
        // Zin = jωLp + ω²M²/(R+jωLs); average power uses peak phasors.
        let loaded = pair(sign * 0.5, true)?;
        let ac = loaded.ac(HZ, &[("Ip", 1.0.into())])?;
        let z = ac.voltage("p")?;
        assert!((z - C::new(0.125, 0.875)).norm() < 1e-12);
        let v = ac.voltage("s")?;
        assert!((v - C::new(0.5, 0.5) * sign).norm() < 1e-12);
        assert!((z.re - v.norm_sqr() / 4.).abs() < 1e-12);
        let ideal = pair(sign, false)?.ac(HZ, &[("Ip", 1.0.into())])?;
        assert!((ideal.voltage("s")? - C::new(0., sign * 2.)).norm() < 1e-12);
    }
    Ok(())
}
#[test]
fn changing_current_links_flux_in_both_windings() -> Result<(), Error> {
    for sign in [1., -1.] {
        let c = pair(0.5 * sign, false)?;
        for method in [BackwardEuler, Trapezoidal] {
            let mut run = c.transient(method)?;
            for ms in [1., 2., 4.] {
                let p = run.step(ms * 0.001, &[("Ip", ms)])?;
                assert!((p.voltage("p")? - 1.).abs() < 1e-12);
                assert!((p.voltage("s")? - sign).abs() < 1e-12);
            }
            let mut resumed =
                c.resume_transient(method, 0.004, [("Lp", 4., 1.), ("Ls", 0., sign)])?;
            let next = resumed.step(0.005, &[("Ip", 5.)])?;
            assert!((next.voltage("s")? - sign).abs() < 1e-12);
        }
        // Only Lp has IC. Holding the same current cannot induce a voltage.
        let mut run = c.transient_with_ic(BackwardEuler, &[("Lp", 1.)])?;
        let p = run.step(0.001, &[("Ip", 1.)])?;
        assert!(p.voltage("s")?.abs() < 1e-12);
        // Interrupt an ideal primary. Secondary flux is continuous, then
        // decays by 1/(1+hR/Ls) per backward Euler step.
        let loaded = pair(sign, true)?;
        let mut discharge = loaded.transient_with_ic(BackwardEuler, &[("Lp", 1.)])?;
        for ms in 1..=4 {
            let p = discharge.step(f64::from(ms) * 0.001, &[])?;
            assert!((p.current("Ls")? - sign * 0.5 / 2f64.powi(ms)).abs() < 1e-12);
        }
    }
    Ok(())
}

#[test]
fn voltage_drive_needs_a_unique_ac_solution_but_no_linear_dc_bias() -> Result<(), Error> {
    use tiara_spice::Element::Voltage;
    let coils = Couplings::new([("Lp", 1e-3), ("Ls", 4e-3)], [("K", "Lp", "Ls", 1.)])?;
    let driven = Circuit::new([
        ("V", "p", "0", Voltage(0.)),
        ("Lp", "p", "0", Inductor(1e-3)),
        ("Ls", "s", "0", Inductor(4e-3)),
        ("R", "s", "0", Resistor(4.)),
    ])?
    .with_couplings(&coils)?;
    assert!(matches!(driven.op(), Err(Error::Singular(_))));
    assert!(matches!(
        driven.ac(0., &[("V", 1.0.into())]),
        Err(Error::Singular(_))
    ));
    let drifting = Circuit::new([
        ("V", "p", "0", Voltage(1.)),
        ("Lp", "p", "0", Inductor(1e-3)),
        ("Ls", "s", "0", Inductor(4e-3)),
    ])?
    .with_couplings(&coils)?;
    assert!(matches!(
        drifting.ac(HZ, &[("V", 1.0.into())]),
        Err(Error::Singular(_))
    ));
    let ac = driven.ac(HZ, &[("V", 1.0.into())])?;
    assert!((ac.voltage("s")? - 2.).norm() < 1e-12);
    assert!((ac.current("V")? - C::new(-1., 1.)).norm() < 1e-12);

    let coils = Couplings::new([("L1", 1e-3), ("L2", 1e-3)], [("K", "L1", "L2", -1.)])?;
    let opposing = Circuit::new([
        ("V", "p", "0", Voltage(0.)),
        ("L1", "p", "s", Inductor(1e-3)),
        ("L2", "s", "0", Inductor(1e-3)),
    ])?
    .with_couplings(&coils)?;
    assert!(matches!(
        opposing.ac(HZ, &[("V", 1.0.into())]),
        Err(Error::Singular(_))
    ));
    Ok(())
}
