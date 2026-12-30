//! Terminal equations for caller-supplied behavior bindings.
use tiara_spice::{
    Behavior, Circuit, Complex64 as C, CustomDevice, Element::*, Error, Integration, NoiseKind,
    Sweep,
};

#[derive(Debug)]
struct PowerLaw(f64);

impl Behavior for PowerLaw {
    fn validate(&self) -> Result<(), Error> {
        if self.0 <= 0. {
            return Err(Error::InvalidValue("coefficient".into()));
        }
        Ok(())
    }

    fn bias(&self, v: f64) -> Result<(f64, f64), Error> {
        Ok((self.0 * v * v.abs(), 2. * self.0 * v.abs()))
    }

    fn limit(&self, previous: f64, proposed: f64) -> f64 {
        proposed.clamp(previous - 0.5, previous + 0.5)
    }
}

#[test]
fn shared_power_law_separates_instances_and_linearizes_at_dc() -> Result<(), Error> {
    let model = PowerLaw(0.25);
    let load = Custom(CustomDevice::new(&model));
    let circuit = Circuit::new([
        ("V", "in", "0", Voltage(3.)),
        ("R", "in", "tap", Resistor(1.)),
        ("A", "tap", "0", load),
        ("B", "0", "in", load),
    ])?;
    for sample in circuit.dc("V", Sweep::linear(-3., 3., 0.5)?)? {
        let (drive, point) = sample?;
        let tap = point.voltage("tap")?;
        // I(A) = (Vin - Vtap)/R = Vtap |Vtap| / 4.
        assert!((drive - tap - tap * tap.abs() / 4.).abs() < 1e-12);
        assert!((point.current("A")? - (drive - tap)).abs() < 1e-12);
        assert!((point.current("B")? + drive * drive.abs() / 4.).abs() < 1e-12);
        assert!((point.current("V")? + point.current("A")? - point.current("B")?).abs() < 1e-12);
    }
    // At 3 V, tap = 2 V and its incremental resistance is 1 Ω.
    let drive = C::new(1., -2.);
    let ac = circuit.ac(123., &[("V", drive)])?;
    assert!((ac.voltage("tap")? - drive / 2.).norm() < 1e-12);
    assert!((ac.current("A")? - drive / 2.).norm() < 1e-12);
    assert!((ac.current("B")? + drive * 1.5).norm() < 1e-12);
    assert!(
        matches!(circuit.noise("V", "tap", "0")?.at(1.), Err(Error::UnsupportedNoise(name, _)) if name == "A")
    );
    Ok(())
}

#[test]
fn time_step_includes_memoryless_load_and_capacitor_charge() -> Result<(), Error> {
    let circuit = Circuit::new([
        ("V", "in", "0", Voltage(0.)),
        ("R", "in", "out", Resistor(1.)),
        ("C", "out", "0", Capacitor(1.)),
        ("A", "out", "0", Custom(CustomDevice::new(&PowerLaw(0.25)))),
    ])?;
    let mut run = circuit.transient(Integration::BackwardEuler)?;
    let p = run.step(1., &[("V", 5.)])?;
    // 5 - v = v² / 4 + (v - 0) / 1 has positive root v = 2.
    assert!((p.voltage("out")? - 2.).abs() < 1e-12);
    assert!((p.current("C")? - 2.).abs() < 1e-12);
    assert!((p.current("A")? - 1.).abs() < 1e-12);
    Ok(())
}

#[derive(Debug)]
struct FrequencyLoad;

impl Behavior for FrequencyLoad {
    fn bias(&self, v: f64) -> Result<(f64, f64), Error> {
        Ok((v / 2., 0.5))
    }

    fn admittance(&self, v: f64, hz: f64) -> Result<C, Error> {
        Ok(C::new(0.5, hz * v / 8.))
    }

    fn noise_density(&self, v: f64, hz: f64) -> Result<Option<(NoiseKind, f64)>, Error> {
        Ok(Some((NoiseKind::Flicker, v.abs() * 1e-6 / hz.sqrt())))
    }
}

#[test]
fn noise_transfer_and_ac_share_the_same_biased_admittance() -> Result<(), Error> {
    let circuit = Circuit::new([
        ("I", "0", "out", Current(1.)),
        ("A", "out", "0", Custom(CustomDevice::new(&FrequencyLoad))),
    ])?;
    let sweep = circuit.noise("I", "out", "0")?;
    for hz in [2., 4.] {
        let ac = circuit.ac(hz, &[("I", C::ONE)])?;
        let noise = sweep.at(hz)?;
        let impedance = C::ONE / C::new(0.5, hz / 4.);
        assert!((ac.current("A")? - C::ONE).norm() < 1e-12);
        assert!((ac.voltage("out")? - impedance).norm() < 1e-12);
        assert!((noise.gain - impedance).norm() < 1e-12);
        assert_eq!(noise.contributions.len(), 1);
        assert_eq!(noise.contributions[0].kind, NoiseKind::Flicker);
        assert_eq!(noise.contributions[0].name, "A");
        assert!((noise.output_density - impedance.norm() * 2e-6 / hz.sqrt()).abs() < 1e-18);
    }
    Ok(())
}

#[test]
fn invalid_parameters_nonfinite_currents_and_limited_steps_name_the_instance() -> Result<(), Error>
{
    let bind = |coefficient| {
        Circuit::new([
            ("V", "pin", "0", Voltage(2.)),
            ("X.U", "pin", "0", Custom(CustomDevice::new(coefficient))),
        ])
    };
    assert!(
        matches!(bind(&PowerLaw(-1.)), Err(Error::InvalidValue(name)) if name.contains("X.U") && name.contains("coefficient"))
    );
    assert!(
        matches!(bind(&PowerLaw(f64::NAN))?.op(), Err(Error::InvalidValue(name)) if name.contains("X.U"))
    );
    let limited = bind(&PowerLaw(1.))?.with_iteration_limit(std::num::NonZeroU32::MIN);
    assert!(matches!(limited.op(), Err(Error::NoConvergence(name)) if name == "X.U"));
    Ok(())
}
