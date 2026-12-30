use tiara_spice::{Circuit, Complex64 as C, Definition, Element::*, Error, Point, Sweep};

#[path = "reference/mos2.rs"]
mod mos2;
#[path = "reference/mos3.rs"]
mod mos3;

fn amplifier() -> Result<Circuit<'static>, Error> {
    Circuit::new([
        ("V1", "in", "0", Voltage(9.0)),
        ("R1", "in", "out", Resistor(1000.0)),
        ("R2", "out", "0", Resistor(2000.0)),
        ("E1", "amp", "0", Vcvs("out", "0", 1.5)),
        ("G1", "0", "drive", Vccs("amp", "out", 0.002)),
        ("F1", "0", "fan", Cccs("sense", 0.85)),
        ("load", "fan", "0", Resistor(1000.0)),
        ("H1", "monitor", "0", Ccvs("sense", 12.0)),
        ("sense", "drive", "0", Voltage(0.0)),
    ])
}

fn filter() -> Result<Circuit<'static>, Error> {
    Circuit::new([
        ("V1", "in", "0", Voltage(5.0)),
        ("R1", "in", "a", Resistor(220.0)),
        ("L1", "a", "out", Inductor(1e-3)),
        ("C1", "out", "0", Capacitor(1e-7)),
    ])
}

fn close(got: f64, want: f64) {
    assert!(
        (got - want).abs() <= 1e-10_f64.mul_add(want.abs(), 1e-13),
        "expected {want:e}, got {got:e}"
    );
}

fn bias_values(input: f64, p: &Point<'_, f64>) -> Result<[f64; 5], Error> {
    Ok([
        input,
        p.voltage("out")?,
        p.current("V1")?,
        p.voltage("fan")?,
        p.voltage("monitor")?,
    ])
}

#[test]
fn controlled_sources_follow_forward_references_and_branch_orientation() -> Result<(), Error> {
    let c = amplifier()?;
    for sample in c.dc("V1", Sweep::linear(-5.0, 5.0, 0.01)?)? {
        let (input, p) = sample?;
        let i = input / 3000.0;
        let tap = i * 2000.0;
        let sense = f64::mul_add(tap, 1.5, -tap) * 0.002;
        close(p.current("V1")?, -i);
        close(p.voltage("out")?, tap);
        close(p.current("G1")?, sense);
        close(p.current("sense")?, sense);
        close(p.voltage("fan")?, sense * 0.85 * 1000.0);
        close(p.voltage("monitor")?, sense * 12.0);
    }
    close(c.op()?.voltage("in")?, 9.0);
    let point = c.ac(200.0, &[("V1", C::I)])?;
    close(point.voltage("fan")?.im, 2.0 / 3.0 * 0.85);
    close(point.voltage("monitor")?.im, 2.0 / 3.0 * 0.001 * 12.0);
    Ok(())
}

#[test]
fn series_rlc_phasors_follow_kvl_and_kcl() -> Result<(), Error> {
    let c = filter()?;
    let drive = C::from_polar(2.0, 30_f64.to_radians());
    for sample in c.ac_sweep(Sweep::decade(1.0, 1e7, 10)?, &[("V1", drive)]) {
        let (f, point) = sample?;
        let s = C::new(0.0, std::f64::consts::TAU * f);
        let zc = C::ONE / (s * 1e-7);
        let current = drive / (220.0 + s * 1e-3 + zc);
        for name in ["C1", "L1", "R1"] {
            close((point.current(name)? - current).norm(), 0.0);
        }
        close((point.current("V1")? + current).norm(), 0.0);
        close((point.voltage("out")? - current * zc).norm(), 0.0);
    }
    Ok(())
}

// The reference comes from validation/Program.cs using the pinned upstream
// package. No captured output is stored as a substitute for running it.
#[test]
#[ignore = "Run validation/Compare.ps1 to generate results from SpiceSharp 3.2.3"]
fn compare_with_spicesharp() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::var("SPICESHARP_REFERENCE")?;
    let file = std::fs::read_to_string(path)?;
    let mut lines = file.lines();
    let mut checked = 0;
    let mut check =
        |values: [f64; 5], reverse: Option<f64>| -> Result<(), Box<dyn std::error::Error>> {
            let line = lines.next().ok_or("short reference file")?;
            let fields = line
                .split_whitespace()
                .map(str::parse::<f64>)
                .collect::<Result<Vec<_>, _>>()?;
            assert_eq!(fields.len(), values.len());
            for (i, (got, want)) in values.into_iter().zip(fields).enumerate() {
                if let Some(bound) = reverse
                    && i == 3
                {
                    // Upstream uses a reverse secant for base admittance. The
                    // physical derivative is checked against DC in bipolar_samples.
                    assert!(
                        (0.0..=bound).contains(&(want - got)),
                        "reverse base slope {got:e}, upstream {want:e}"
                    );
                    continue;
                }
                close(got, want);
            }
            checked += 1;
            Ok(())
        };
    let mut compare = |row| check(row, None);
    let dc = amplifier()?;
    compare(bias_values(9.0, &dc.op()?)?)?;
    for sample in dc.dc("V1", Sweep::linear(-5.0, 5.0, 0.01)?)? {
        let (input, p) = sample?;
        compare(bias_values(input, &p)?)?;
    }
    let ac = filter()?;
    let drive = C::from_polar(2.0, 30_f64.to_radians());
    for sample in ac.ac_sweep(Sweep::decade(1.0, 1e7, 10)?, &[("V1", drive)]) {
        let (hz, p) = sample?;
        let v = p.voltage("out")?;
        let i = p.current("V1")?;
        compare([hz, v.re, v.im, i.re, i.im])?;
    }
    let circuit = Circuit::new([
        ("V", "in", "0", Voltage(0.0)),
        ("R", "in", "mid", Resistor(100.0)),
        ("L", "mid", "out", Inductor(0.01)),
        ("C", "out", "0", Capacitor(1e-6)),
    ])?;
    for method in [
        tiara_spice::Integration::BackwardEuler,
        tiara_spice::Integration::Trapezoidal,
    ] {
        let mut sim = circuit.transient(method)?;
        for index in 1..=256 {
            let time = f64::from(index) / 65536.0;
            let sine = (std::f64::consts::TAU * 256.0 * time).sin();
            let p = sim.step(time, &[("V", sine)])?;
            compare([
                time,
                p.voltage("in")?,
                p.voltage("mid")?,
                p.voltage("out")?,
                p.current("V")?,
            ])?;
        }
    }
    for row in waveform_samples()? {
        compare(row)?;
    }
    for row in matched_diode_samples()? {
        compare(row)?;
    }
    for (row, reverse) in bipolar_samples()? {
        check(row, reverse)?;
    }
    // Keep the remaining groups in the order written by the reference runner.
    for samples in [
        dynamic_samples,
        restart_samples,
        substrate_samples,
        jfet_samples,
        mos1_samples,
        lifecycle_samples,
        ladder_samples,
        nested_samples,
        grouped_samples,
        local_samples,
        mos2::samples,
        mos3::samples,
    ] {
        for row in samples()? {
            check(row, None)?;
        }
    }
    assert_eq!(checked, 3218);
    assert_eq!(lines.next(), None);
    Ok(())
}

// Exercise the same large topology with changing right-hand sides and then
// changing complex coefficients. The analytical checks also run without .NET.
fn ladder_samples() -> Result<Vec<[f64; 5]>, Error> {
    const SECTIONS: u32 = 2048;
    let names: Vec<_> = (0..=SECTIONS)
        .map(|k| [format!("n{k}"), format!("R{k}"), format!("C{k}")])
        .collect();
    let load = f64::from(SECTIONS) * 16.;
    let mut parts = vec![("V", "n0", "0", Voltage(0.))];
    for pair in names.windows(2) {
        let [node, resistor, capacitor] = &pair[1];
        parts.push((resistor, &pair[0][0], node, Resistor(16.)));
        parts.push((capacitor, node, "0", Capacitor(1e-9)));
    }
    parts.push(("load", "n2048", "0", Resistor(load)));
    let ladder = Circuit::new(parts)?;
    let mut rows = vec![];
    for sample in ladder.dc("V", Sweep::linear(-2., 2., 1.)?)? {
        let (input, p) = sample?;
        let quarter = p.voltage("n512")?;
        let middle = p.voltage("n1024")?;
        let end = p.voltage("n2048")?;
        let current = p.current("V")?;
        close(quarter, input * 7. / 8.);
        close(middle, input * 3. / 4.);
        close(end, input / 2.);
        close(current, -input / (2. * load));
        rows.push([input, quarter, middle, end, current]);
    }
    for sample in ladder.ac_sweep(Sweep::linear(1., 4., 1.)?, &[("V", C::ONE)]) {
        let (hz, p) = sample?;
        let v = p.voltage("n2048")?;
        let i = p.current("V")?;
        // Start with 1 V across the load. Apply KCL and KVL from the last
        // shunt back to the input and normalize to a 1 V drive.
        let shunt = C::new(0., std::f64::consts::TAU * hz * 1e-9);
        let mut voltage = C::ONE;
        let mut current = C::from(load.recip());
        for _ in 0..SECTIONS {
            current += shunt * voltage;
            voltage += current * 16.;
        }
        let output = C::ONE / voltage;
        let source = -current / voltage;
        close(v.re, output.re);
        close(v.im, output.im);
        close(i.re, source.re);
        close(i.im, source.im);
        rows.push([hz, v.re, v.im, i.re, i.im]);
    }
    Ok(rows)
}

#[test]
fn large_ladder_matches_series_division_and_complex_port_recurrence() -> Result<(), Error> {
    assert_eq!(ladder_samples()?.len(), 9);
    Ok(())
}

fn nested_samples() -> Result<Vec<[f64; 5]>, Error> {
    let mut cell = Definition::new(["a", "b"]);
    cell.add("R1", "a", "tap", Resistor(1000.));
    cell.add("R2", "tap", "0", Resistor(2000.));
    cell.add("C", "tap", "0", Capacitor(1e-6));
    cell.add("sense", "tap", "b", Voltage(0.));
    let mut board = Definition::new(["out", "in"]);
    board.instance("X", &cell, ["in", "out"], []);
    board.add("R1", "out", "0", Resistor(4000.));
    let mut root = Definition::new([]);
    root.add("V", "rail", "0", Voltage(0.));
    root.instance("X1", &board, ["left", "rail"], []);
    root.instance("X2", &board, ["right", "rail"], []);
    root.add("load1", "left", "0", Resistor(4000.));
    root.add("load2", "right", "0", Resistor(1000.));
    let flat = root.expand()?;
    let circuit = flat.circuit()?;
    let taps = [
        flat.node(&["X1", "X", "tap"])?,
        flat.node(&["X2", "X", "tap"])?,
    ];
    let sensors = [
        flat.component(&["X1", "X", "sense"])?,
        flat.component(&["X2", "X", "sense"])?,
    ];
    assert_ne!(taps[0], taps[1]);
    assert_ne!(sensors[0], sensors[1]);

    // The sensor carries current through the board and external load only.
    // The cell's 2 kΩ resistor and capacitor return directly to global ground.
    let loads = [1. / 4000. + 1. / 4000., 1. / 4000. + 1. / 1000.];
    let mut rows = vec![];
    for sample in circuit.dc("V", Sweep::linear(-2., 2., 1.)?)? {
        let (input, p) = sample?;
        let v = [p.voltage(taps[0])?, p.voltage(taps[1])?];
        let i = [p.current(sensors[0])?, p.current(sensors[1])?];
        let mut total = 0.;
        for k in 0..2 {
            let feed = (input - v[k]) / 1000.;
            close(feed, v[k] / 2000. + i[k]);
            close(i[k], v[k] * loads[k]);
            total += feed;
        }
        close(p.current("V")?, -total);
        rows.push([input, v[0], i[0], v[1], i[1]]);
    }
    for sample in circuit.ac_sweep(Sweep::decade(10., 1000., 1)?, &[("V", C::ONE)]) {
        let (hz, p) = sample?;
        let mut total = C::ZERO;
        for k in 0..2 {
            let z = C::ONE / C::new(loads[k] + 1. / 2000., std::f64::consts::TAU * hz * 1e-6);
            let feed = C::ONE / (1000. + z);
            let v = p.voltage(taps[k])?;
            let i = p.current(sensors[k])?;
            close((v - feed * z).norm(), 0.);
            close((i - v * loads[k]).norm(), 0.);
            total += feed;
            rows.push([hz, v.re, v.im, i.re, i.im]);
        }
        close((p.current("V")? + total).norm(), 0.);
    }
    Ok(rows)
}

#[test]
fn nested_dividers_keep_distinct_taps_and_sensor_currents() -> Result<(), Error> {
    assert_eq!(nested_samples()?.len(), 11);
    Ok(())
}

// Both sources report current entering their positive terminal.
fn group_row(axis: f64, input: f64, tap: f64, point: &Point<'_, f64>) -> Result<[f64; 5], Error> {
    let v = point.voltage("in")?;
    let out = point.voltage("tap")?;
    let i1 = point.current("V1")?;
    let i2 = point.current("V2")?;
    close(v, input);
    close(out, tap);
    close(i1, (tap - input) / 1000.);
    close(i2, (tap - 1.) / 2000.);
    Ok([axis, v, out, i1, i2])
}

fn grouped_samples() -> Result<Vec<[f64; 5]>, Error> {
    const DT: f64 = 1. / 4096.;
    let circuit = Circuit::new([
        ("V1", "in", "0", Voltage(0.)),
        ("V2", "ref", "0", Voltage(1.)),
        ("R1", "in", "tap", Resistor(1000.)),
        ("R2", "ref", "tap", Resistor(2000.)),
        ("R3", "tap", "0", Resistor(2000.)),
        ("C1", "tap", "0", Capacitor(1e-6)),
        ("C2", "tap", "0", Capacitor(2e-6)),
    ])?
    .with_parallel_group("PC1", ["R1", "R2", "R3", "C1", "C2"], 2)?;
    let mut rows = vec![];
    // KCL at the tap gives 2 mS * Vtap = Vin / 1 kΩ + 1 V / 2 kΩ.
    for sample in circuit.dc("V1", Sweep::linear(-2., 2., 1.)?)? {
        let (input, p) = sample?;
        rows.push(group_row(input, input, input.mul_add(0.5, 0.25), &p)?);
    }
    for hz in [10., 100., 1000.] {
        let point = circuit.ac(hz, &[("V1", C::ONE)])?;
        let v = point.voltage("tap")?;
        let i = point.current("V1")?;
        let tap = C::ONE / C::new(2., std::f64::consts::TAU * hz * 0.003);
        close((v - tap).norm(), 0.);
        close((i - (tap - C::ONE) / 1000.).norm(), 0.);
        rows.push([hz, v.re, v.im, i.re, i.im]);
    }
    // The two capacitors share a voltage and inject separate history currents.
    let mut run = circuit.transient(tiara_spice::Integration::BackwardEuler)?;
    let mut previous = 0.25;
    let g = 3e-6 / DT;
    for k in 1..=16 {
        let t = f64::from(k) * DT;
        let input = (std::f64::consts::TAU * 256. * t).sin();
        let p = run.step(t, &[("V1", input)])?;
        let tap = g.mul_add(previous, input / 1000. + 1. / 2000.) / (g + 0.002);
        rows.push(group_row(t, input, tap, &p)?);
        close(p.current("C1")?, 1e-6 * (tap - previous) / DT);
        close(p.current("C2")?, 2e-6 * (tap - previous) / DT);
        previous = tap;
    }
    Ok(rows)
}

#[test]
fn parallel_group_combines_tap_admittances_and_history_currents() -> Result<(), Error> {
    assert_eq!(grouped_samples()?.len(), 24);
    Ok(())
}

fn local_samples() -> Result<Vec<[f64; 5]>, Error> {
    const DT: f64 = 1. / 4096.;
    let mut cell = Definition::new(["a", "b"]);
    cell.add("sense", "a", "meter", Voltage(0.));
    cell.add("feed", "meter", "tap", Resistor(670.));
    cell.add("C", "tap", "0", Capacitor(1e-6));
    cell.add("tail", "tap", "b", Resistor(1000.));
    let mut board = Definition::new(["out", "in"]);
    board.add("feed", "in", "link", Resistor(330.));
    board.instance("B", &cell, ["link", "out"], []);
    let mut root = Definition::new([]);
    root.add("V", "rail", "0", Voltage(0.));
    root.instance("A", &board, ["load", "rail"], []);
    root.add("R", "load", "0", Resistor(2000.));
    let flat = root.expand()?;
    let circuit = flat.circuit_with_local_solvers(&[&["A"], &["A", "B"]])?;
    let link = flat.node(&["A", "link"])?;
    let tap = flat.node(&["A", "B", "tap"])?;
    let sensor = flat.component(&["A", "B", "sense"])?;
    assert_eq!(flat.node(&["A", "B", "a"])?, link);
    assert_eq!(flat.node(&["A", "B", "b"])?, "load");

    // Both feed resistors carry the sensor current. Only the current
    // through the 3 kΩ tail and load reaches the external resistor.
    let real_row = |axis, input: f64, expected: f64, p: &Point<'_, f64>| -> Result<_, Error> {
        let parent = p.voltage(link)?;
        let v = p.voltage(tap)?;
        let i = p.current(sensor)?;
        let load = p.voltage("load")?;
        close(v, expected);
        close(i, (input - expected) / 1000.);
        close(parent, i.mul_add(-330., input));
        close(load, 2. * expected / 3.);
        close(p.current("V")?, -i);
        Ok([axis, parent, v, i, load])
    };
    let mut rows = vec![];
    for sample in circuit.dc("V", Sweep::linear(-2., 2., 1.)?)? {
        let (input, p) = sample?;
        rows.push(real_row(input, input, input * 0.75, &p)?);
    }
    for hz in [10., 100., 1000.] {
        let p = circuit.ac(hz, &[("V", C::ONE)])?;
        let v = p.voltage(tap)?;
        let i = p.current(sensor)?;
        let expected = C::ONE / C::new(1. + 1000. / 3000., std::f64::consts::TAU * hz * 0.001);
        close((v - expected).norm(), 0.);
        close((i - (C::ONE - expected) / 1000.).norm(), 0.);
        rows.push([hz, v.re, v.im, i.re, i.im]);
    }
    let mut run = circuit.transient(tiara_spice::Integration::BackwardEuler)?;
    let mut previous = 0.;
    let g = 1e-6 / DT;
    for k in 1..=16 {
        let t = f64::from(k) * DT;
        let input = (std::f64::consts::TAU * 256. * t).sin();
        let p = run.step(t, &[("V", input)])?;
        let expected = g.mul_add(previous, input / 1000.) / (g + 1. / 1000. + 1. / 3000.);
        rows.push(real_row(t, input, expected, &p)?);
        close(
            p.current(sensor)? - expected / 3000.,
            g * (expected - previous),
        );
        previous = expected;
    }
    Ok(rows)
}

#[test]
fn nested_local_solvers_recover_internal_voltages_and_sensor_current() -> Result<(), Error> {
    assert_eq!(local_samples()?.len(), 24);
    Ok(())
}

fn lifecycle_samples() -> Result<Vec<[f64; 5]>, Error> {
    use tiara_spice::{
        Action, Analysis, Control, Event, EventKind, Integration, Sampler, Simulation, TimeSweep,
        Waveform, mask,
    };

    let circuit = Circuit::new([
        ("V", "in", "0", Voltage(2.)),
        ("R", "in", "0", Resistor(1e3)),
    ])?;
    let mut rows = vec![];
    let mut op = Simulation::new(&circuit, Analysis::OperatingPoint);
    let flags = Action::BeforeExecute as u32 | Action::AfterExecute as u32 | mask::EXPORTS;
    for scenario in [1, 2] {
        let observe = |event: Event<'_, '_>| {
            let voltage = if let EventKind::OperatingPoint(point) = event.kind {
                point.voltage("in")?
            } else {
                0.
            };
            rows.push([
                f64::from(scenario),
                f64::from(event.kind.flag().unwrap_or_default()),
                f64::from(event.pass),
                0.,
                voltage,
            ]);
            Ok(
                if scenario == 1
                    && event.pass == 0
                    && matches!(event.kind, EventKind::Action(Action::AfterExecute))
                {
                    Control::Repeat
                } else {
                    Control::Continue
                },
            )
        };
        if scenario == 1 {
            op.run(flags, observe)?;
        } else {
            op.rerun(flags, observe)?;
        }
    }
    let dt = 1. / 16.;
    let wave = Waveform::sine(0., 1., 1., 0., 0., 0.)?;
    let times = [0., dt, 2. * dt, 4. * dt];
    let config = TimeSweep {
        start: 2. * dt,
        sources: &[("V", &wave)],
        samplers: &[Sampler::new(&times)],
        ..TimeSweep::new(Integration::BackwardEuler, 4. * dt, dt)
    };
    for (scenario, flags) in [(3., mask::EXPORTS), (4., 0)] {
        Simulation::new(&circuit, Analysis::Transient(config)).run(flags, |event| {
            let (time, point) = match event.kind {
                EventKind::OperatingPoint(point) => (0., point),
                EventKind::Transient { time, point } | EventKind::Sample { time, point, .. } => {
                    (time, point)
                }
                _ => return Err(Error::InvalidValue("unexpected transient event".into())),
            };
            rows.push([
                scenario,
                f64::from(event.kind.flag().unwrap_or_default()),
                f64::from(event.pass),
                time,
                point.voltage("in")?,
            ]);
            Ok(Control::Continue)
        })?;
    }
    Ok(rows)
}

fn waveform_samples() -> Result<Vec<[f64; 5]>, Error> {
    use tiara_spice::Waveform;
    let sine = Waveform::sine(2.0, 1.0, 4.0, 0.125, 3.0, 30.0)?;
    let pulse = Waveform::pulse(-1.0, 2.0, 0.125, 0.0625, 0.03125, 0.125, 0.25)?;
    let line = Waveform::pwl([(-1.0, 1.0), (0.25, 3.0), (0.75, -2.0)])?;
    let am = Waveform::am(3.0, -1.0, 2.0, 7.0, 0.125, 10.0, 25.0)?;
    let fm = Waveform::sffm(1.0, 2.0, 7.0, 0.5, 2.0, 10.0, 25.0)?;
    (1..=128)
        .map(|k| {
            let t = f64::from(k) / 128.0;
            Ok([sine.at(t)?, pulse.at(t)?, line.at(t)?, am.at(t)?, fm.at(t)?])
        })
        .collect()
}

// Normalize only the difference in breakdown conventions for this fixture.
// Check the Rust solution independently before comparing the shifted values.
// SpiceSharp 3.2.3 matches a current containing a linear leakage term,
// but omits that term in its actual avalanche branch. Its first knee
// estimate thus shifts the current at -BV by IS * (1 - knee / VT).
fn matched_diode_samples() -> Result<Vec<[f64; 5]>, Error> {
    let mut samples = diode_samples()?;
    let initial_knee = DIODE_VT.mul_add(-(1e-3_f64 / 2e-12).ln_1p(), 5.);
    let effective = 2e-12_f64.mul_add(1. - initial_knee / DIODE_VT, 1e-3);
    for ((measured, specified), upstream) in samples
        .iter_mut()
        .zip(breakdown_solution(1e-3))
        .zip(breakdown_solution(effective))
    {
        for ((value, target), reference) in measured.iter_mut().zip(specified).zip(upstream) {
            close(*value, target);
            *value += reference - target;
        }
    }
    Ok(samples)
}

const DIODE_VT: f64 = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;

// Invert the avalanche current law for a -7 V supply, 1 kΩ load
// and 8 Ω series resistance. Reconstruct the small-signal impedance
// directly, without calling the diode solver or its derivatives.
fn breakdown_solution(ibv: f64) -> [[f64; 5]; 4] {
    let mut junction = -5_f64;
    for _ in 0..12 {
        let load = (7. + junction) / 1008.;
        let avalanche = junction.mul_add(1e-12, load);
        junction = (-DIODE_VT).mul_add((avalanche / ibv).ln(), -5.);
    }
    let current = (7. + junction) / 1008.;
    let slope = junction.mul_add(1e-12, current) / DIODE_VT + 1e-12;
    let cap = 2e-9_f64.mul_add(slope, 30e-12 / (1. - junction / 0.8).powf(0.4));
    let ac = |hz: f64| {
        let admittance = C::new(slope, std::f64::consts::TAU * hz * cap);
        let impedance = 8. + C::ONE / admittance;
        let drive = -C::ONE / (1000. + impedance);
        let out = -drive * impedance;
        [hz, out.re, out.im, drive.re, drive.im]
    };
    [
        [-7., current.mul_add(1000., -7.), current, 0., 0.],
        ac(1.),
        ac(1e5),
        ac(1e8),
    ]
}

#[test]
fn avalanche_bias_and_ac_follow_the_declared_breakdown_current() -> Result<(), Error> {
    for (sample, expected) in diode_samples()?.iter().zip(breakdown_solution(1e-3)) {
        for (&value, target) in sample.iter().zip(expected) {
            close(value, target);
        }
    }
    Ok(())
}

fn diode_samples() -> Result<Vec<[f64; 5]>, Error> {
    let model = tiara_spice::DiodeModel {
        saturation_current: 2e-12,
        emission: 1.,
        resistance: 8.,
        transit_time: 2e-9,
        capacitance: 30e-12,
        potential: 0.8,
        grading: 0.4,
        breakdown: Some(5.),
        breakdown_current: 1e-3,
        ..tiara_spice::DiodeModel::default()
    };
    let mut samples = Vec::new();
    for rail in [-7., -1., 0.3, 5.] {
        let circuit = Circuit::new([
            ("Vin", "rail", "0", Voltage(rail)),
            ("R", "rail", "out", Resistor(1000.)),
            ("D1", "out", "0", Diode(model)),
        ])?;
        let point = circuit.op()?;
        samples.push([rail, point.voltage("out")?, point.current("Vin")?, 0., 0.]);
        for hz in [1., 1e5, 1e8] {
            let point = circuit.ac(hz, &[("Vin", C::ONE)])?;
            let voltage = point.voltage("out")?;
            let current = point.current("Vin")?;
            samples.push([hz, voltage.re, voltage.im, current.re, current.im]);
        }
    }
    Ok(samples)
}

// Match the Gmin=0 experiment in Program.cs. The default 1 pS
// terminal conductance is independently tested in junction_shunts.rs.
fn unshunted() -> tiara_spice::BipolarModel {
    tiara_spice::BipolarModel {
        junction_shunt: 0.,
        ..Default::default()
    }
}

type BipolarSample = ([f64; 5], Option<f64>);
fn bipolar_samples() -> Result<Vec<BipolarSample>, Error> {
    use tiara_spice::{BipolarModel, Polarity};
    let mut rows = Vec::new();
    for (polarity, sign) in [(Polarity::Npn, 1.), (Polarity::Pnp, -1.)] {
        for variant in 0..4 {
            let mut model = BipolarModel {
                polarity,
                saturation_current: 2e-15,
                forward_beta: 125.,
                reverse_beta: 3.,
                forward_emission: 1.02,
                reverse_emission: 1.05,
                forward_early: Some(80.),
                reverse_early: Some(30.),
                forward_knee: Some(0.003),
                reverse_knee: Some(0.001),
                emitter_leakage: 2e-13,
                collector_leakage: 5e-14,
                emitter_leak_emission: 1.55,
                collector_leak_emission: 1.8,
                ..unshunted()
            };
            if variant > 0 {
                model.collector_resistance = 12.;
                model.emitter_resistance = 1.5;
                model.base_resistance = 100.;
            }
            if variant > 1 {
                model.minimum_base_resistance = Some(10.);
            }
            if variant > 2 {
                model.half_resistance_current = 20e-6;
            }
            for (be, bc) in [
                (-1., -3.),
                (0.65, -2.),
                (-1., 0.64),
                (0.71, 0.64),
                (0.78, -4.),
            ] {
                let emitter = 1.25;
                let base = f64::mul_add(sign, be, emitter);
                let collector = (-sign).mul_add(bc, base);
                let build = |model| {
                    Circuit::new([
                        ("VC", "c", "0", Voltage(collector)),
                        ("VB", "b", "0", Voltage(base)),
                        ("VE", "e", "0", Voltage(emitter)),
                        ("Q", "c", "e", Bipolar("b", model)),
                    ])
                };
                let circuit = build(model)?;
                let [ic, ib, ie] = circuit.op()?.bipolar_currents("Q")?;
                rows.push(([base, collector, ic, ib, ie], None));
                let response = circuit
                    .ac(1000., &[("VB", C::ONE)])?
                    .bipolar_currents("Q")?;
                let [ic, ib, _] = if variant > 1 {
                    // The pinned comparison freezes RB in AC. Reconstruct that
                    // specific experiment with a constant resistor at operating
                    // bias, independently of the physical derivative checked below.
                    let intrinsic = build(model)?
                        .with_bipolar_dynamics("Q", tiara_spice::BipolarDynamics::default())?
                        .bipolar_bias(&[])?
                        .bipolar["Q"]
                        .voltages()[0];
                    let drop = ie.mul_add(model.emitter_resistance, base - emitter) - intrinsic;
                    let fixed = BipolarModel {
                        base_resistance: drop / ib,
                        minimum_base_resistance: None,
                        ..model
                    };
                    build(fixed)?
                        .ac(1000., &[("VB", C::ONE)])?
                        .bipolar_currents("Q")?
                } else {
                    response
                };
                let reverse = if be < 0. {
                    check_base_slope(&circuit, base, response[1].re)?;
                    // Upper bound from the two reverse leakage secants at
                    // the imposed voltages. Series drops reduce their effect.
                    let emitter_tail = (model.emitter_leakage
                        + model.saturation_current / model.forward_beta)
                        / be.abs();
                    let collector_tail = if bc < 0. {
                        (model.collector_leakage + model.saturation_current / model.reverse_beta)
                            / bc.abs()
                    } else {
                        0.
                    };
                    Some((emitter_tail + collector_tail) * 1.001)
                } else {
                    None
                };
                rows.push(([1000., ic.re, ic.im, ib.re, ib.im], reverse));
            }
        }
    }
    Ok(rows)
}

fn dynamic_samples() -> Result<Vec<[f64; 5]>, Error> {
    use tiara_spice::{BipolarDynamics, BipolarModel, Integration, Polarity};
    let mut rows = Vec::new();
    for (polarity, sign) in [(Polarity::Npn, 1.), (Polarity::Pnp, -1.)] {
        let model = BipolarModel {
            polarity,
            forward_early: Some(75.),
            forward_knee: Some(0.003),
            base_resistance: 90.,
            collector_resistance: 4.,
            emitter_resistance: 0.8,
            ..unshunted()
        };
        let params = BipolarDynamics {
            tf: 4e-9,
            tr: 20e-9,
            ptf: 35.,
            xtf: 1.2,
            vtf: 1.5,
            itf: 100e-6,
            cje: 12e-12,
            cjc: 8e-12,
            xcjc: 0.6,
            fc: 0.45,
            mje: 0.4,
            mjc: 0.35,
            vje: 0.8,
            vjc: 0.72,
        };
        let network = |vc, vb| {
            Circuit::new([
                ("VC", "c", "0", Voltage(sign * vc)),
                ("VB", "b", "0", Voltage(sign * vb)),
                ("Q", "c", "0", Bipolar("b", model)),
            ])?
            .with_bipolar_dynamics("Q", params)
        };
        for vc in [2., 0.12] {
            let circuit = network(vc, 0.76)?;
            for hz in [1e4, 1e6, 1e8, 1e9] {
                let [ic, ib, _] = circuit.ac(hz, &[("VB", C::ONE)])?.bipolar_currents("Q")?;
                rows.push([hz, ic.re, ic.im, ib.re, ib.im]);
            }
        }
        let circuit = network(0., 0.)?;
        for method in [Integration::BackwardEuler, Integration::Trapezoidal] {
            let mut run = circuit.transient(method)?;
            for n in 1..=32 {
                let time = f64::from(n) / 1_073_741_824.;
                let vb = sign * 0.74 * (std::f64::consts::TAU * 33_554_432. * time).sin();
                let [ic, ib, ie] = run.step(time, &[("VB", vb)])?.bipolar_currents("Q")?;
                rows.push([time, vb, ic, ib, ie]);
            }
        }
    }
    Ok(rows)
}

fn restart_samples() -> Result<Vec<[f64; 5]>, Error> {
    use tiara_spice::{BipolarDynamics, Integration};
    let params = BipolarDynamics {
        cje: 10e-12,
        cjc: 3e-12,
        ..BipolarDynamics::default()
    };
    let circuit = Circuit::new([
        ("VC", "c", "0", Voltage(1.)),
        ("VB", "b", "0", Voltage(0.)),
        ("Q", "c", "0", Bipolar("b", unshunted())),
    ])?
    .with_bipolar_dynamics("Q", params)?;
    let mut run = circuit.transient_with_ic(Integration::Trapezoidal, &[])?;
    let mut previous = 0.3;
    run.set_bipolar_ic("Q", previous, 1.)?;
    let mut rows = Vec::new();
    for (i, vb) in (1..).zip([0.45, 0.6, 0.38, 0.2]) {
        run.restart();
        let [ic, ib, ie] = run
            .step(f64::from(i) / 1_073_741_824., &[("VB", vb)])?
            .bipolar_currents("Q")?;
        rows.push([previous, vb, ic, ib, ie]);
        previous = vb;
    }
    Ok(rows)
}

fn substrate_samples() -> Result<Vec<[f64; 5]>, Error> {
    use tiara_spice::{BipolarDynamics, BipolarModel, BipolarSubstrate, Integration, Polarity};
    let mut rows = Vec::new();
    for (polarity, sign) in [(Polarity::Npn, 1.), (Polarity::Pnp, -1.)] {
        let model = BipolarModel {
            polarity,
            base_resistance: 60.,
            collector_resistance: 15.,
            emitter_resistance: 0.6,
            ..unshunted()
        };
        let junctions = BipolarDynamics {
            cje: 10e-12,
            cjc: 6e-12,
            xcjc: 0.7,
            ..BipolarDynamics::default()
        };
        let substrate = BipolarSubstrate {
            cjs: 9e-12,
            vjs: 0.8,
            mjs: 0.45,
        };
        let network = |bias| {
            Circuit::new([
                ("VC", "c", "0", Voltage(sign)),
                ("VB", "b", "0", Voltage(sign * 0.7)),
                ("VE", "e", "0", Voltage(0.)),
                ("VS", "s", "0", Voltage(sign * bias)),
                ("Q", "c", "e", Bipolar("b", model)),
            ])?
            .with_bipolar_dynamics("Q", junctions)?
            .with_bipolar_substrate("Q", "s", substrate)
        };

        for bias in [0., 1.2] {
            let circuit = network(bias)?;
            for hz in [1e4, 1e6, 1e8, 1e9] {
                let [ic, ib, ie, is] = circuit
                    .ac(hz, &[("VS", C::ONE)])?
                    .bipolar_terminal_currents("Q")?;
                rows.push([hz, ic.re, ib.re, ie.re, is.re]);
                rows.push([hz, ic.im, ib.im, ie.im, is.im]);
            }
        }
        let circuit = network(0.9)?;
        for method in [Integration::BackwardEuler, Integration::Trapezoidal] {
            let mut run = circuit.transient(method)?;
            for n in 1..=32 {
                let time = f64::from(n) / 1_073_741_824.;
                let phase = std::f64::consts::TAU * 33_554_432. * time;
                let voltage = sign * 0.5_f64.mul_add(phase.sin(), 0.9);
                let [ic, ib, ie, is] = run
                    .step(time, &[("VS", voltage)])?
                    .bipolar_terminal_currents("Q")?;
                rows.push([time, ic, ib, ie, is]);
            }
        }
    }
    Ok(rows)
}

fn jfet_samples() -> Result<Vec<[f64; 5]>, Error> {
    use tiara_spice::{Channel, Integration, JfetModel};
    let mut rows = Vec::new();
    for (channel, sign) in [(Channel::N, 1.), (Channel::P, -1.)] {
        for (b, rd, rs) in [(1., 0., 0.), (0.65, 70., 45.)] {
            let model = JfetModel {
                channel,
                b,
                rd,
                rs,
                lambda: 0.02,
                cgs: 2e-12,
                cgd: 1e-12,
                ..JfetModel::default()
            };
            let network = |drain, gate| {
                Circuit::new([
                    ("VD", "d", "0", Voltage(drain)),
                    ("VG", "g", "0", Voltage(gate)),
                    ("VS", "s", "0", Voltage(0.)),
                    ("J", "d", "s", Jfet("g", model)),
                ])
            };
            for (d, g) in [
                (2., -3.),
                (0.3, -1.),
                (3., -1.),
                (-0.3, -1.),
                (-3., -4.),
                (1., 0.55),
            ] {
                let vd = sign * d;
                let vg = sign * g;
                let circuit = network(vd, vg)?;
                let [id, ig, is] = circuit.op()?.jfet_currents("J")?;
                rows.push([vd, vg, id, ig, is]);
                for hz in [1e3, 1e6, 1e8] {
                    let [id, ig, is] = circuit.ac(hz, &[("VG", C::ONE)])?.jfet_currents("J")?;
                    rows.push([hz, vd, id.re, ig.re, is.re]);
                    rows.push([hz, vg, id.im, ig.im, is.im]);
                }
            }
            let circuit = network(0., 0.)?;
            for method in [Integration::BackwardEuler, Integration::Trapezoidal] {
                let mut run = circuit.transient(method)?;
                for n in 1..=32 {
                    let time = f64::from(n) / 1_073_741_824.;
                    let phase = std::f64::consts::TAU * 16_777_216. * time;
                    let vd = sign * 0.25 * (2. * phase).sin();
                    let vg = -sign * 0.3 * phase.sin();
                    let [id, ig, is] = run
                        .step(time, &[("VD", vd), ("VG", vg)])?
                        .jfet_currents("J")?;
                    rows.push([time, vg, id, ig, is]);
                }
            }
        }
    }
    Ok(rows)
}

fn mos1_samples() -> Result<Vec<[f64; 5]>, Error> {
    use tiara_spice::{Channel, Integration, Mos1Capacitances, Mos1Geometry, Mos1Model};
    let mut rows = Vec::new();
    for (channel, sign) in [(Channel::N, 1.), (Channel::P, -1.)] {
        let base = Mos1Model {
            channel,
            vto: sign,
            kp: Some(5e-5),
            lambda: 0.02,
            gamma: 0.35,
            phi: 0.6,
            capacitances: Mos1Capacitances {
                cgso: 1e-8,
                cgdo: 2e-8,
                ..Default::default()
            },
            ..Default::default()
        };
        let network = |model: &Mos1Model, dc: [f64; 4]| {
            let [drain, gate, source, body] = dc.map(|v| sign * v);
            Circuit::new([
                ("VD", "d", "0", Voltage(drain)),
                ("VG", "g", "0", Voltage(gate)),
                ("VS", "s", "0", Voltage(source)),
                ("VB", "b", "0", Voltage(body)),
                ("M", "d", "s", Mos1("g", "b", *model)),
            ])
        };
        for r in [0., 20.] {
            let model = Mos1Model {
                rd: Some(r),
                rs: Some(2. * r),
                tox: 1e-7,
                ld: 1e-6,
                geometry: Mos1Geometry {
                    width: 20e-6,
                    length: 7e-6,
                    multiplier: 2.,
                    ..Default::default()
                },
                capacitances: Mos1Capacitances {
                    cgbo: 3e-9,
                    cbd: Some(1e-12),
                    cbs: Some(2e-12),
                    ..base.capacitances
                },
                ..base
            };
            for (drain, gate, source) in [
                (2., -0.5, 0.),
                (0.25, 2., 0.),
                (3., 2., 0.),
                (0., 2., 0.25),
                (0., 2., 3.),
                (1., 0.8, 0.),
            ] {
                let net = network(&model, [drain, gate, source, -0.25])?;
                let [id, ig, is, ib] = net.op()?.mos1_currents("M")?;
                rows.push([sign * gate, id, ig, is, ib]);
                for hz in [1e3, 1e6, 1e8] {
                    let [id, ig, is, ib] = net.ac(hz, &[("VG", C::ONE)])?.mos1_currents("M")?;
                    rows.push([hz, id.re, ig.re, is.re, ib.re]);
                    rows.push([hz, id.im, ig.im, is.im, ib.im]);
                }
            }
        }
        let net = network(&base, [2., 0., 0., 0.])?;
        for method in [Integration::BackwardEuler, Integration::Trapezoidal] {
            let mut run = net.transient(method)?;
            for n in 1..=32 {
                let t = f64::from(n) / 1_073_741_824.;
                let gate = sign * 2. * (std::f64::consts::TAU * 16_777_216. * t).sin();
                let [id, ig, is, ib] = run.step(t, &[("VG", gate)])?.mos1_currents("M")?;
                rows.push([t, id, ig, is, ib]);
            }
        }
    }
    Ok(rows)
}

fn check_base_slope(circuit: &Circuit<'_>, base: f64, actual: f64) -> Result<(), Error> {
    // Four series-resistance variants for both polarities at
    // two reverse BE operating points. Check the derivative directly.
    let h = 2e-6;
    let current = |v| {
        circuit
            .op_with(&[("VB", v)])?
            .bipolar_currents("Q")
            .map(|i| i[1])
    };
    let slope = (current(base + h)? - current(base - h)?) / (2. * h);
    assert!((actual - slope).abs() <= 2e-8_f64.mul_add(slope.abs(), 1e-19));
    Ok(())
}
