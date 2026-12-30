//! Parallel loading must keep device order, including for shared matrix slots.
use std::collections::HashSet;
use std::sync::{Condvar, Mutex};
use std::thread::{self, ThreadId};
use std::time::Duration;
use tiara_spice::{
    Behavior, Circuit, Complex64 as C, CustomDevice, Definition, DiodeModel, Element::*, Error,
    MatrixExecution, NoiseKind,
};

// Neither callback can finish its first evaluation until both have started.
// A scheduling regression fails with a bounded wait instead of a deadlock.
#[derive(Debug, Default)]
struct Probe {
    seen: Mutex<HashSet<ThreadId>>,
    ready: Condvar,
}

impl Behavior for Probe {
    fn bias(&self, volts: f64) -> Result<(f64, f64), Error> {
        let failed = || Error::InvalidValue("worker overlap".into());
        let lock = || self.seen.lock().map_err(|_| failed());
        lock()?.insert(thread::current().id());
        self.ready.notify_all();
        let count = self
            .ready
            .wait_timeout_while(lock()?, Duration::from_secs(5), |set| set.len() < 2)
            .map_err(|_| failed())?
            .0
            .len();
        if count != 2 {
            return Err(failed());
        }
        Ok((volts / 2., 0.5))
    }

    fn noise_density(&self, _: f64, _: f64) -> Result<Option<(NoiseKind, f64)>, Error> {
        Ok(Some((NoiseKind::Thermal, 1e-9)))
    }
}

#[test]
fn two_workers_contribute_to_the_same_conductance_and_noise_gain() -> Result<(), Error> {
    let probe = Probe::default();
    let load = Custom(CustomDevice::new(&probe));
    let circuit = Circuit::new([
        ("I", "0", "out", Current(2.)),
        ("A", "out", "0", load),
        ("ground", "0", "0", Resistor(1.)),
        ("B", "out", "0", load),
    ])?
    .with_parallel_group("pair", ["B", "A"], 2)?;
    let op = circuit.op()?;
    assert!((op.voltage("out")? - 2.).abs() < 1e-12);
    assert!((op.current("A")? - 1.).abs() < 1e-12);
    let noise = circuit.noise("I", "out", "0")?.at(100.)?;
    assert!((noise.gain - C::ONE).norm() < 1e-12);
    assert!(2_f64.sqrt().mul_add(-1e-9, noise.output_density).abs() < 1e-20);
    Ok(())
}

#[derive(Debug)]
struct Invalid;

impl Behavior for Invalid {
    fn bias(&self, _: f64) -> Result<(f64, f64), Error> {
        Err(Error::NonFinite)
    }
}

#[test]
fn failures_follow_circuit_order_across_groups_and_ungrouped_devices() -> Result<(), Error> {
    let load = Custom(CustomDevice::new(&Invalid));
    let parts = [
        ("Z", "a", "0", load),
        ("B", "a", "0", load),
        ("A", "a", "0", load),
        ("C", "a", "0", load),
        ("D", "a", "0", load),
    ];
    let expected = Circuit::new(parts)?.op();
    assert!(matches!(&expected, Err(Error::InvalidValue(s)) if s.starts_with('Z')));
    for group_first in [true, false] {
        let mut circuit = Circuit::new(parts)?.with_parallel_group("first", ["D", "A"], 2)?;
        if group_first {
            circuit = circuit.with_parallel_group("second", ["C", "Z"], 2)?;
        }
        assert_eq!(circuit.op(), expected);
    }
    Ok(())
}

#[test]
fn membership_is_validated_and_nested_scopes_keep_their_device_order() -> Result<(), Error> {
    let mut cell = Definition::new(["a"]);
    cell.add("R", "a", "0", Resistor(2.));
    let mut stage = Definition::new(["a"]);
    stage.add("C", "a", "0", Capacitor(1.));
    stage.instance("cell", &cell, ["a"], []);
    let mut root = Definition::new([]);
    root.add("V", "rail", "0", Voltage(1.));
    root.instance("X", &stage, ["rail"], []);
    root.instance("Y", &stage, ["rail"], []);
    let flat = root.expand()?;
    assert_eq!(flat.components(&["X"])?, ["X/C", "X/cell/R"]);
    assert_eq!(flat.components(&["Y", "cell"])?, ["Y/cell/R"]);
    assert!(flat.components(&["X", "unknown"]).is_err());
    let bind = || {
        flat.circuit()?
            .with_parallel_group("X1", flat.components(&["X"])?, 2)
    };
    for (name, members, workers) in [
        (" ", vec!["V"], 1),
        ("V", vec!["Y/C"], 1),
        ("X1", vec!["V"], 1),
        ("bad", vec![], 2),
        ("bad", vec!["V"], 0),
        ("bad", vec!["V"], 65),
        ("bad", vec!["miss"], 1),
        ("bad", vec!["V", "V"], 2),
        ("bad", vec!["V", "X/cell/R"], 2),
    ] {
        assert!(bind()?.with_parallel_group(name, members, workers).is_err());
    }
    let grouped = bind()?.with_parallel_group("Y1", flat.components(&["Y"])?, 1)?;
    assert_eq!(grouped.op()?, flat.circuit()?.op()?);
    Ok(())
}

#[test]
fn shared_rhs_replays_in_device_order_across_batch_boundaries() -> Result<(), Error> {
    let names: Vec<_> = (0..4098).map(|i| format!("I{i}")).collect();
    let build = || {
        let mut parts = vec![("R", "out", "0", Resistor(1.))];
        for (i, name) in names.iter().enumerate() {
            let amps = [1e16, -1e16, 1.][i % 3];
            parts.push((name.as_str(), "0", "out", Current(amps)));
        }
        Circuit::new(parts)
    };
    // Sequential addition loses the previous 1 A whenever 1e16 is added.
    let serial = build()?.op()?;
    assert!((serial.voltage("out")? - 1.).abs() < 1e-12);
    let group = |offset| {
        names
            .iter()
            .skip(offset)
            .step_by(2)
            .rev()
            .map(String::as_str)
    };
    let parallel = build()?
        .with_parallel_group("odd", group(1), 2)?
        .with_parallel_group("even", group(0), 4)?;
    assert_eq!(parallel.op()?, serial);
    Ok(())
}

#[test]
fn grouped_sparse_diode_bank_matches_serial_kcl_and_complex_drives() -> Result<(), Error> {
    let names: Vec<_> = (0..160)
        .map(|i| [format!("n{i}"), format!("R{i}"), format!("D{i}")])
        .collect();
    let model = DiodeModel {
        capacitance: 1e-9,
        ..DiodeModel::default()
    };
    let build = || {
        let mut parts = vec![("V", "rail", "0", Voltage(0.65))];
        for [node, r, d] in &names {
            parts.push((r.as_str(), "rail", node.as_str(), Resistor(1000.)));
            parts.push((d, node, "0", Diode(model)));
        }
        Circuit::new(parts)
    };
    let serial = build()?;
    let mode = MatrixExecution::new(true);
    let grouped = build()?
        .with_matrix_execution(mode.clone())
        .with_parallel_group("junctions", names.iter().map(|n| n[2].as_str()), 4)?;
    let point = grouped.op()?;
    assert_eq!(point, serial.op()?);
    for [node, r, d] in &names {
        let v = point.voltage(node)?;
        let current = (0.65 - v) / 1000.;
        assert!((current - model.junction(v)?.current).abs() < 1e-10);
        assert!((point.current(r)? - point.current(d)?).abs() < 1e-12);
    }
    for hz in [10., 1e6] {
        let excitation = [("V", C::new(1., -2.))];
        assert_eq!(grouped.ac(hz, &excitation)?, serial.ac(hz, &excitation)?);
        let a = grouped.noise("V", "n42", "0")?.at(hz)?;
        let b = serial.noise("V", "n42", "0")?.at(hz)?;
        assert_eq!(a.gain, b.gain);
        assert_eq!(a.output_density.to_bits(), b.output_density.to_bits());
    }
    assert!(mode.sparse_stats().reuses > 0);
    Ok(())
}
