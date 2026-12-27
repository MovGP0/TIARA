use super::*;
use crate::schematic_document::{NoteKind, Pin, Point, Sheet, WireKind};

fn settings() -> NoiseSettings {
    NoiseSettings {
        start_frequency: "20".into(),
        end_frequency: "2k".into(),
        points: "4".into(),
        ..NoiseSettings::default()
    }
}

fn divider(lines: &[&str]) -> Netlist {
    Netlist {
        title: "Test noise divider".into(),
        lines: ["V1 in 0 DC 3 AC 1", "R1 in out 1k", "R2 out 0 1k"]
            .into_iter()
            .chain(lines.iter().copied())
            .map(str::to_owned)
            .collect(),
        ..Netlist::default()
    }
}

fn output(node: &str) -> VoltageOutput {
    VoltageOutput {
        name: node.into(),
        node: node.into(),
        reference: spice_netlist::GROUND.into(),
    }
}

fn close(actual: f64, expected: f64) {
    assert!(
        (actual / expected - 1.0).abs() < 5e-5,
        "{actual:e} vs {expected:e}"
    );
}

fn divider_asd() -> f64 {
    (4.0_f64 * 1.380_649e-23 * 300.15 * 500.0).sqrt()
}

#[test]
fn all_noise_views_follow_the_native_order_and_integrate_output_power() -> Result<(), String> {
    let spectra = NoiseSpectra {
        input: NoiseInput {
            name: "I1".into(),
            kind: NoiseInputKind::Current,
        },
        frequencies: vec![20.0, 80.0, 200.0],
        channels: vec![NoiseChannel {
            output_kind: NoiseQuantity::Voltage,
            name: "Out".into(),
            output_density: vec![1.0, 3.0, 5.0],
            input_density: vec![Some(2.0), Some(6.0), Some(10.0)],
        }],
    };
    let selected = [
        NoiseDiagram::SignalToNoise,
        NoiseDiagram::Input,
        NoiseDiagram::Total,
        NoiseDiagram::Output,
    ];
    let results = spectra.summarize(20.0)?.views(&selected);
    assert_eq!(
        results
            .iter()
            .map(|view| view.plot.title)
            .collect::<Vec<_>>(),
        [
            "Output Noise",
            "Input Noise",
            "Total Noise",
            "Signal to Noise"
        ]
    );
    for (view, units) in results.iter().zip(["V/√Hz", "A/√Hz", "V", "dB"]) {
        assert!(view.plot.logarithmic);
        assert!(view.plot.y_label.contains(units));
        assert_eq!(view.table.columns[1], format!("Out [{units}]"));
    }
    let cumulative = [0.0, 300.0_f64.sqrt(), 2340.0_f64.sqrt()];
    assert_eq!(
        results[0]
            .table
            .rows
            .iter()
            .map(|row| row[1])
            .collect::<Vec<_>>(),
        [1.0, 3.0, 5.0]
    );
    assert_eq!(
        results[1]
            .table
            .rows
            .iter()
            .map(|row| row[1])
            .collect::<Vec<_>>(),
        [2.0, 6.0, 10.0]
    );
    assert_eq!(
        results[2]
            .table
            .rows
            .iter()
            .map(|row| row[1])
            .collect::<Vec<_>>(),
        cumulative
    );
    // The source provider reads total output RMS. Integrating the input
    // densities here would make each nonzero point 6 dB lower.
    assert_eq!(
        results[3].table.rows[0][1].to_bits(),
        f64::INFINITY.to_bits()
    );
    assert!(results[3].plot.curves[0].points[0].is_none());
    for (row, rms) in results[3].table.rows[1..].iter().zip(&cumulative[1..]) {
        let expected = 20.0 * (20.0 / rms).log10();
        assert!((row[1] - expected).abs() < 1e-12);
    }
    let zero = spectra
        .summarize(0.0)?
        .views(&[NoiseDiagram::SignalToNoise]);
    assert!(zero[0].table.rows[0][1].is_nan());
    assert_eq!(
        zero[0].table.rows[1][1].to_bits(),
        f64::NEG_INFINITY.to_bits()
    );
    assert_eq!(zero[0].plot.curves[0].points, [None; 3]);
    let inverted = spectra
        .summarize(-20.0)?
        .views(&[NoiseDiagram::SignalToNoise]);
    assert_eq!(inverted[0].table.rows, results[3].table.rows);
    Ok(())
}

#[test]
fn rc_divider_noise_matches_thevenin_resistance_and_unit_input_gain() -> Result<(), String> {
    let prepared = PreparedNoise::from_netlist(
        divider(&["C1 out 0 1u"]),
        None,
        vec![output("out"), output("in")],
        &settings(),
    )?;
    let (engine, spectra) = prepared.run()?;
    assert_eq!(engine, NoiseEngine::BuiltIn);
    assert_eq!(spectra.input.kind, NoiseInputKind::Voltage);
    assert_eq!(spectra.frequencies.len(), 5);
    for (index, frequency) in spectra.frequencies.iter().copied().enumerate() {
        let expected = 20.0
            * 100.0_f64
                .powf(f64::from(u32::try_from(index).map_err(|error| error.to_string())?) / 4.0);
        close(frequency, expected);
        let omega_rc = std::f64::consts::TAU * frequency * 500.0 * 1e-6;
        close(
            spectra.channels[0].output_density[index],
            divider_asd() / 1.0_f64.hypot(omega_rc),
        );
        close(
            spectra.channels[0].input_density[index].ok_or("missing input")?,
            divider_asd() / 0.5,
        );
    }
    assert!(
        spectra.channels[1]
            .output_density
            .iter()
            .all(|value| *value == 0.0)
    );
    assert!(
        spectra.channels[1]
            .input_density
            .iter()
            .all(|value| *value == Some(0.0))
    );
    Ok(())
}

#[test]
fn current_input_noise_uses_unit_current_gain() -> Result<(), String> {
    let deck = Netlist {
        title: "Current input".into(),
        lines: ["I1 out 0 AC 1", "R1 out 0 2k"].map(str::to_owned).to_vec(),
        ..Netlist::default()
    };
    let prepared = PreparedNoise::from_netlist(deck, None, vec![output("out")], &settings())?;
    let (_, spectra) = prepared.run()?;
    assert_eq!(spectra.input.kind, NoiseInputKind::Current);
    let asd = (4.0_f64 * 1.380_649e-23 * 300.15 * 2000.0).sqrt();
    close(spectra.channels[0].output_density[0], asd);
    close(
        spectra.channels[0].input_density[0].ok_or("missing input")?,
        asd / 2000.0,
    );
    Ok(())
}

#[test]
fn schematic_voltage_pin_selects_the_same_node_without_loading_it() -> Result<(), String> {
    let mut sheet = Sheet::default();
    for y in [0, 8, 16] {
        sheet.draw_wire(Point::new(0, y), Point::new(4, y), WireKind::Wire);
    }
    let pin = |x, y| Pin::new("1", Point::new(x, y));
    let pair = || vec![pin(0, 0), Pin::new("2", Point::new(0, 8))];
    sheet.place_pinned_with_value("R", Point::new(0, 0), pair(), "1k");
    sheet.place_pinned_with_value("R", Point::new(0, 8), pair(), "1k");
    sheet.place_pinned_with_value(
        "V",
        Point::new(4, 0),
        vec![pin(0, 0), Pin::new("2", Point::new(0, 16))],
        "3",
    );
    sheet.place_pinned("GND", Point::new(0, 16), vec![pin(0, 0)]);
    let missing = PreparedNoise::from_schematic(sheet.document(), &settings()).unwrap_err();
    assert!(missing.contains("connected output marker, voltage pin, or voltmeter"));
    sheet.place_pinned("Output", Point::new(4, 8), vec![pin(0, 0)]);
    let prepared = PreparedNoise::from_schematic(sheet.document(), &settings())?;
    assert!(prepared.deck.wanting.is_empty());
    assert_eq!(prepared.deck.lines.len(), 3);
    assert_eq!(prepared.outputs[0].node, "2");
    let (_, spectra) = prepared.run()?;
    close(spectra.channels[0].output_density[0], divider_asd());
    Ok(())
}

#[test]
fn ambiguous_inputs_and_bad_spectra_are_refused() -> Result<(), String> {
    let embedded = PreparedNoise::from_netlist(
        divider(&[".NOISE V(out) V1 LIN 1 20 20"]),
        None,
        vec![output("out")],
        &settings(),
    )
    .unwrap_err();
    assert!(embedded.contains("embedded .NOISE"));
    let duplicate = PreparedNoise::from_netlist(
        divider(&["v1 aux 0 5"]),
        None,
        vec![output("out")],
        &settings(),
    )
    .unwrap_err();
    assert!(duplicate.contains("unique independent input source"));
    let deck = divider(&["V2 aux 0 5"]);
    let prepared = PreparedNoise::from_netlist(deck, None, vec![output("out")], &settings())?;
    assert_eq!(prepared.input.name, "V1");
    let mut deck = divider(&["V2 aux 0 AC 1"]);
    let ambiguous =
        PreparedNoise::from_netlist(deck.clone(), None, vec![output("out")], &settings())
            .unwrap_err();
    assert!(ambiguous.contains("unique independent input source"));
    assert!(ambiguous.contains("V1, V2"));
    let selected =
        PreparedNoise::from_netlist(deck.clone(), Some("v2"), vec![output("out")], &settings())?;
    assert_eq!(selected.input.name, "V2");
    deck.lines.retain(|line| !line.starts_with('V'));
    let missing =
        PreparedNoise::from_netlist(deck, None, vec![output("out")], &settings()).unwrap_err();
    assert!(missing.contains("needs an independent"));

    let columns = ["inoise_spectrum", "frequency", "onoise_spectrum"]
        .map(str::to_owned)
        .to_vec();
    let table = Table {
        columns,
        rows: vec![vec![2e-9, 20.0, 1e-9], vec![4e-9, 2000.0, 2e-9]],
    };
    let output = output("out");
    let channel = read_noise_channel(&output, &[20.0, 2000.0], &table)?;
    assert_eq!(channel.input_density, [Some(2e-9), Some(4e-9)]);
    assert_eq!(channel.output_density, [1e-9, 2e-9]);
    for bad in [
        vec![4e-9, 2000.0],
        vec![4e-9, 20.0, 2e-9],
        vec![f64::NAN, 2000.0, 2e-9],
        vec![4e-9, 2000.0, -2e-9],
    ] {
        let mut malformed = table.clone();
        malformed.rows[1] = bad;
        assert!(read_noise_channel(&output, &[20.0, 2000.0], &malformed).is_err());
    }
    let mut duplicate = table;
    duplicate.columns.push("FREQUENCY".into());
    assert!(
        read_noise_channel(&output, &[20.0, 2000.0], &duplicate)
            .unwrap_err()
            .contains("one frequency column")
    );
    Ok(())
}

fn differential_noise() -> Result<PreparedNoise, String> {
    let deck = Netlist {
        title: "Unequal divider taps with a shared return".into(),
        lines: [
            "V1 in 0 DC 3 AC 1",
            "R1 in p 1k",
            "R2 p tail 1k",
            "R3 in n 3k",
            "R4 n tail 1k",
            "R5 tail 0 2k",
        ]
        .map(str::to_owned)
        .to_vec(),
        ..Netlist::default()
    };
    let outputs = [("p", "n"), ("n", "p"), ("p", "0")].map(|(node, reference)| VoltageOutput {
        name: format!("{node} relative to {reference}"),
        node: node.into(),
        reference: reference.into(),
    });
    PreparedNoise::from_netlist(deck, None, outputs.to_vec(), &settings())
}

fn check_differential_noise(spectra: &NoiseSpectra) {
    // At 1 V input the common return is 0.6 V and the taps are 0.8 V and 0.7 V.
    // With input shorted, +1 A at p and -1 A at n give 400 V and -900 V.
    // The single-ended probe gives 700 V at p with 1 A injected there.
    let thermal = 4.0_f64 * 1.380_649e-23 * 300.15;
    assert_eq!(spectra.channels.len(), 3);
    for (channel, (resistance, gain)) in
        spectra
            .channels
            .iter()
            .zip([(1300.0, 0.1), (1300.0, 0.1), (700.0, 0.8)])
    {
        let expected = (thermal * resistance).sqrt();
        assert_eq!(channel.output_density.len(), 5);
        assert_eq!(channel.input_density.len(), 5);
        for (&output, &input) in channel.output_density.iter().zip(&channel.input_density) {
            close(output, expected);
            close(input.unwrap_or(f64::NAN), expected / gain);
        }
    }
}

fn schematic_with_noise_markers() -> Sheet {
    let mut sheet = Sheet::default();
    for y in [0, 8, 16, 24, 32] {
        sheet.draw_wire(Point::new(0, y), Point::new(4, y), WireKind::Wire);
    }
    let pins = |delta| {
        vec![
            Pin::new("+", Point::new(0, 0)),
            Pin::new("-", Point::new(0, delta)),
        ]
    };
    sheet.place_pinned_with_value("V", Point::new(0, 0), pins(32), "3");
    for (from, to, value) in [
        (0, 8, "1k"),
        (8, 24, "1k"),
        (0, 16, "3k"),
        (16, 24, "1k"),
        (24, 32, "2k"),
    ] {
        sheet.place_pinned_with_value("R", Point::new(0, from), pins(to - from), value);
    }
    sheet.place_pinned(
        "GND",
        Point::new(0, 32),
        vec![Pin::new("1", Point::new(0, 0))],
    );
    let p = Point::new(2, 8);
    let n = Point::new(2, 16);
    sheet.place_analysis_marker(NoteKind::Output, p, n);
    sheet.place_analysis_marker(NoteKind::Output, n, p);
    sheet.place_pinned(
        "Output",
        Point::new(4, 8),
        vec![Pin::new("1", Point::new(0, 0))],
    );
    sheet
}

#[test]
fn schematic_noise_markers_measure_both_directions_before_the_voltage_pin() -> Result<(), String> {
    let sheet = schematic_with_noise_markers();
    let prepared = PreparedNoise::from_schematic(sheet.document(), &settings())?;
    assert_eq!(
        prepared
            .outputs
            .iter()
            .map(VoltageOutput::expression)
            .collect::<Vec<_>>(),
        ["V(2,3)", "V(3,2)", "V(2)"]
    );
    let (engine, spectra) = prepared.run()?;
    assert_eq!(engine, NoiseEngine::BuiltIn);
    assert_eq!(spectra.channels[0].name, "Out1");
    assert_eq!(spectra.channels[1].name, "Out2");
    check_differential_noise(&spectra);
    Ok(())
}

#[test]
fn input_marker_uses_the_differential_phasor_for_both_engines() -> Result<(), String> {
    let mut sheet = schematic_with_noise_markers();
    sheet.place_analysis_marker(NoteKind::Input, Point::new(2, 8), Point::new(2, 16));
    let prepared = PreparedNoise::from_schematic(sheet.document(), &settings())?;
    let check = |spectra: NoiseSpectra| {
        // The two divider taps are 0.8 V and 0.7 V under unit excitation.
        // When those same two nodes are the input and output, gain is one.
        let expected = (4.0_f64 * 1.380_649e-23 * 300.15 * 1300.0).sqrt();
        let differential = &spectra.channels[0];
        close(differential.output_density[0], expected);
        close(differential.input_density[0].unwrap(), expected);
        let tap = &spectra.channels[2];
        close(tap.input_density[0].unwrap(), tap.output_density[0] / 8.0);
    };
    check(prepared.run()?.1);
    if std::env::var_os("TIARA_SPICE").is_some() {
        check(prepared.run_external(&Simulator::found().unwrap())?);
    }
    sheet.place_analysis_marker(NoteKind::Input, Point::new(2, 0), Point::new(2, 32));
    assert!(
        PreparedNoise::from_schematic(sheet.document(), &settings())
            .unwrap_err()
            .contains("single Input marker")
    );
    Ok(())
}

mod meter_fixture {
    include!(concat!(env!("TIARA_TEST_FIXTURES"), "/meters/symbols.rs"));
}

fn native_noise_document(relative: &str) -> Document {
    let path = std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join(relative);
    tiara_circuit::schematic_file::read_with_symbols(&path, &mut meter_fixture::symbols()).unwrap()
}

// Edit only the temperature fields of the owned revision 0x44 RC fixture.
// The untouched capacitor is 220 nF and the nominal resistor is 2200 ohms.
fn heated_rc(absolute: bool, values: [f64; 4]) -> Sheet {
    let mut bytes =
        include_bytes!(concat!(env!("TIARA_TEST_FIXTURES"), "/meters/phasors.tsc")).to_vec();
    let header = [0x0a, 2, 0x44, 0, 187, 0, 0, 0];
    let start = bytes
        .windows(header.len())
        .position(|v| v == header)
        .unwrap();
    let end = start + header.len() + 187;
    // Five scalar fields (temperature, TC1, TC2, TCE and rating), then fault.
    let offset = end - 2 - 5 * 13;
    bytes[offset - 1] = u8::from(absolute);
    let mut replacement = Vec::new();
    for (field, value) in values.into_iter().enumerate() {
        let at = offset + field * 13;
        assert_eq!(
            &bytes[at..at + 13],
            &[0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, b'0', 0]
        );
        let text = value.to_string();
        replacement.push(0);
        replacement.extend(value.to_le_bytes());
        replacement.extend(u16::try_from(text.len() + 1).unwrap().to_le_bytes());
        replacement.extend(text.bytes());
        replacement.push(0);
    }
    let size = u32::try_from(187 - 4 * 13 + replacement.len()).unwrap();
    bytes[start + 4..start + 8].copy_from_slice(&size.to_le_bytes());
    bytes.splice(offset..offset + 4 * 13, replacement);
    let document = tiara_circuit::schematic_file::read_bytes_with_symbols(
        &bytes,
        &mut meter_fixture::symbols(),
    )
    .unwrap();
    Sheet::holding(document)
}

#[test]
fn native_passive_temperature_sets_ac_gain_and_johnson_noise() -> Result<(), String> {
    use tiara_circuit::schematic_file::{
        NativeAnalysisParameterRecord, analysis_parameters, set_analysis_parameters,
    };
    for absolute in [false, true] {
        for tce in [0., 0.25] {
            let mut sheet = heated_rc(absolute, [12., 0.002, 0.00001, tce]);
            let defaults = NativeAnalysisParameterRecord::default();
            let mut params = analysis_parameters(sheet.document(), &defaults)?;
            for ambient in [-15_f64, 77., -15.] {
                params.configuration[..8].copy_from_slice(&ambient.to_le_bytes());
                set_analysis_parameters(&mut sheet, params.clone(), &defaults)?;
                let celsius = if absolute { 12. } else { ambient + 12. };
                let delta = celsius - 27.;
                let factor = if tce == 0. {
                    1. + delta / 500. + delta * delta / 100_000.
                } else {
                    (1.01_f64.ln() * delta / 4.).exp()
                };
                let resistance = 2200. * factor;
                let voltage_noise = (4.0 * 1.380_649e-23 * (celsius + 273.15) * resistance).sqrt();
                let prepared = PreparedNoise::from_schematic(sheet.document(), &settings())?;
                let (engine, spectra) = prepared.run()?;
                assert_eq!(engine, NoiseEngine::BuiltIn);
                let vc = spectra.channels.iter().find(|c| c.name == "VC").unwrap();
                let cap = prepared
                    .deck
                    .lines
                    .iter()
                    .find(|line| line.starts_with("C1 "))
                    .unwrap();
                let output = cap
                    .split_whitespace()
                    .skip(1)
                    .take(2)
                    .find(|node| *node != "0")
                    .unwrap();
                let ac = crate::ac_solver::ac_sweep_at(&prepared.deck, &spectra.frequencies)
                    .map_err(|why| why.to_string())?;
                let amplitudes = ac.column(&format!("V({output})")).unwrap();
                for (i, &hz) in spectra.frequencies.iter().enumerate() {
                    let gain = 1.0 / (std::f64::consts::TAU * hz * resistance * 220e-9).hypot(1.);
                    assert!((amplitudes[i] / gain - 1.).abs() < 1e-10);
                    assert!((vc.output_density[i] / (voltage_noise * gain) - 1.).abs() < 1e-10);
                    assert!((vc.input_density[i].unwrap() / voltage_noise - 1.).abs() < 1e-10);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn native_passive_temperatures_contribute_independent_noise_in_one_divider() -> Result<(), String> {
    let mut deck = divider(&[]);
    deck.lines[1].push_str(" TEMP=-55");
    deck.lines[2] = "R2 out 0 3k TEMP=127".into();
    let prepared = PreparedNoise::from_netlist(deck, None, vec![output("out")], &settings())?;
    let (engine, spectra) = prepared.run()?;
    assert_eq!(engine, NoiseEngine::BuiltIn);
    // Independent series voltage noise sources reach the tap with weights
    // 3/4 and 1/4. Sum their powers, then convert to amplitude density.
    let cold = 218.15_f64 * 1000. * 0.75_f64.powi(2);
    let hot = 400.15_f64 * 3000. * 0.25_f64.powi(2);
    let expected = (4. * 1.380_649e-23 * (cold + hot)).sqrt();
    let channel = &spectra.channels[0];
    assert!((channel.output_density[0] / expected - 1.).abs() < 1e-10);
    assert!((channel.input_density[0].unwrap() * 0.75 / expected - 1.).abs() < 1e-10);
    Ok(())
}

#[test]
fn native_passive_temperature_errors_name_the_part() {
    for (values, message) in [
        ([-273.15, 0., 0., 0.], "absolute zero"),
        ([25., 0.5, 0., 0.], "finite and positive"),
        ([150., 0., 0., 1000.], "finite and positive"),
    ] {
        let sheet = heated_rc(true, values);
        let error = PreparedNoise::from_schematic(sheet.document(), &settings()).unwrap_err();
        assert!(error.contains("R1") && error.contains(message), "{error}");
    }
}

#[test]
fn native_noise_uses_saved_generator_selection_and_balanced_outputs() -> Result<(), String> {
    let document = native_noise_document("meters/phasors.tsc");
    let prepared = PreparedNoise::from_schematic(&document, &settings())?;
    let check = |spectra: NoiseSpectra| {
        assert_eq!(spectra.input.name, "Vin");
        let gain = 1.0 / (std::f64::consts::TAU * 20.0 * 2200.0 * 220e-9).hypot(1.0);
        let thermal = (4.0_f64 * 1.380_649e-23 * 300.15 * 2200.0).sqrt();
        let channel = |name: &str| spectra.channels.iter().find(|c| c.name == name).unwrap();
        close(channel("VC").output_density[0], thermal * gain);
        close(channel("VC").input_density[0].unwrap(), thermal);
        close(channel("VR").output_density[0], thermal * gain);
    };
    check(prepared.run()?.1);
    if std::env::var_os("TIARA_SPICE").is_some() {
        check(prepared.run_external(&Simulator::found().unwrap())?);
    }
    let duplicate = native_noise_document("analog/dual-noise.tsc");
    let error = PreparedNoise::from_schematic(&duplicate, &settings()).unwrap_err();
    assert!(error.contains("I1") && error.contains("I2"), "{error}");
    Ok(())
}

#[test]
fn draft_noise_excludes_the_ammeter_from_independent_drivers() -> Result<(), String> {
    let mut sheet = Sheet::default();
    for y in [0, 8, 16] {
        sheet.draw_wire(Point::new(0, y), Point::new(4, y), WireKind::Wire);
    }
    let pins = |y| {
        vec![
            Pin::new("1", Point::new(0, 0)),
            Pin::new("2", Point::new(0, y)),
        ]
    };
    sheet.place_pinned_with_value("V", Point::new(4, 0), pins(16), "1");
    sheet.place_pinned_with_value("R", Point::new(0, 0), pins(8), "1k");
    sheet.place_pinned("Ammeter", Point::new(0, 8), pins(8));
    sheet.place_pinned(
        "GND",
        Point::new(4, 16),
        vec![Pin::new("1", Point::new(0, 0))],
    );
    let prepared = PreparedNoise::from_schematic(sheet.document(), &settings())?;
    let (_, spectra) = prepared.run()?;
    assert_eq!(spectra.input.name, "V1");
    let expected = (4.0_f64 * 1.380_649e-23 * 300.15 / 1000.0).sqrt();
    close(spectra.channels[0].output_density[0], expected);
    close(
        spectra.channels[0].input_density[0].unwrap(),
        expected * 1000.0,
    );
    Ok(())
}

#[test]
fn native_noise_ammeter_reads_series_current_and_reports_unsupported_power() -> Result<(), String> {
    let document = native_noise_document("meters/divider.tsc");
    let prepared = PreparedNoise::from_schematic(&document, &settings())?;
    let check = |spectra: NoiseSpectra| -> Result<(), String> {
        // With the driving current source open, the resistor noise drives a
        // loop through 10k + 20k. A unit signal divides 1/3 into the 20k leg.
        let expected = (4.0_f64 * 1.380_649e-23 * 300.15 / 30_000.0).sqrt();
        let channel = &spectra.channels[0];
        assert_eq!(channel.name, "I2");
        assert_eq!(channel.output_kind, NoiseQuantity::Current);
        assert_eq!(spectra.input.kind, NoiseQuantity::Current);
        for (&output, &input) in channel.output_density.iter().zip(&channel.input_density) {
            close(output, expected);
            close(input.unwrap(), 3.0 * expected);
        }
        let views = spectra.summarize(1.0)?.views(&[
            NoiseDiagram::Output,
            NoiseDiagram::Input,
            NoiseDiagram::Total,
        ]);
        assert_eq!(views[0].table.columns[1], "I2 [A/√Hz]");
        assert_eq!(views[1].plot.y_label, "Input noise [A/√Hz]");
        assert_eq!(views[2].plot.y_label, "Total noise [A]");
        Ok(())
    };
    let (engine, spectra) = prepared.run()?;
    assert_eq!(engine, NoiseEngine::BuiltIn);
    check(spectra)?;
    if std::env::var_os("TIARA_SPICE").is_some() {
        check(prepared.run_external(&Simulator::found().unwrap())?)?;
    }
    let power = native_noise_document("meters/dc-power.tsc");
    let error = PreparedNoise::from_schematic(&power, &settings()).unwrap_err();
    assert!(error.contains("Power meter P"), "{error}");
    Ok(())
}

#[test]
fn unbound_noise_marker_reports_which_terminal_needs_a_connection() {
    let mut sheet = schematic_with_noise_markers();
    sheet.place_analysis_marker(NoteKind::Output, Point::new(2, 8), Point::new(2, 19));
    let error = PreparedNoise::from_schematic(sheet.document(), &settings()).unwrap_err();
    assert_eq!(
        error,
        "Output marker Out3 reference terminal at (2, 19) is not connected to a wire."
    );
}

#[test]
fn live_external_noise_markers_measure_the_same_schematic_nodes() -> Result<(), String> {
    if std::env::var_os("TIARA_SPICE").is_none() {
        return Ok(());
    }
    let simulator = Simulator::found().ok_or("TIARA_SPICE does not identify a simulator.")?;
    let sheet = schematic_with_noise_markers();
    let prepared = PreparedNoise::from_schematic(sheet.document(), &settings())?;
    let spectra = prepared.run_external(&simulator)?;
    assert_eq!(spectra.channels[0].name, "Out1");
    assert_eq!(spectra.channels[1].name, "Out2");
    check_differential_noise(&spectra);
    Ok(())
}

#[test]
fn external_noise_excitation_preserves_bias_waveform_and_comment_fields() {
    for (card, input, expected) in [
        ("V1 in 0 3", "v1", "V1 in 0 3 AC 1"),
        ("I1 aux 0 DC=2m AC=2m - 45", "V1", "I1 aux 0 DC=2m AC 0"),
        (
            "V1 in 0 AC PULSE(0 1 1u 0 0)",
            "v1",
            "V1 in 0 AC 1 PULSE(0 1 1u 0 0)",
        ),
        (
            "V1 in 0 DC 3 SIN(0 {gain(ac)} 1k) AC={A * 2} 90 ; test signal",
            "v1",
            "V1 in 0 DC 3 SIN(0 {gain(ac)} 1k) AC 1 ; test signal",
        ),
        (
            "V$1 in 0 PWL FILE=\"sample; AC=7.dat\" $ AC comment",
            "v$1",
            "V$1 in 0 PWL FILE=\"sample; AC=7.dat\" AC 1 $ AC comment",
        ),
    ] {
        assert_eq!(
            source::with_noise_excitation(card, input).as_deref(),
            Some(expected)
        );
    }
    assert!(source::with_noise_excitation("R1 in out 10k", "V1").is_none());
    assert!(source::with_noise_excitation("I1 aux 0 2m", "V1").is_none());
}

#[test]
fn live_external_noise_uses_unit_gain_from_only_the_selected_source() -> Result<(), String> {
    if std::env::var_os("TIARA_SPICE").is_none() {
        return Ok(());
    }
    let simulator = Simulator::found().ok_or("TIARA_SPICE does not identify a simulator.")?;
    let deck = Netlist {
        title: "Three resistor noise sum".into(),
        lines: [
            "V1 in 0 DC 3 AC 5 35",
            "V2 aux 0 DC 6 AC 10 180",
            "I1 out 0 DC 1m AC 2m 90",
            "R1 in out 1k",
            "R2 aux out 1k",
            "R3 out 0 1k",
        ]
        .map(str::to_owned)
        .to_vec(),
        ..Netlist::default()
    };
    let expected = (4.0_f64 * 1.380_649e-23 * 300.15 * (1000.0 / 3.0)).sqrt();
    for (name, gain) in [("V1", 1.0 / 3.0), ("I1", 1000.0 / 3.0)] {
        let prepared = PreparedNoise::from_netlist(
            deck.clone(),
            Some(name),
            vec![output("out")],
            &settings(),
        )?;
        let spectra = prepared.run_external(&simulator)?;
        assert_eq!(prepared.deck, deck);
        for (&output, &input) in spectra.channels[0]
            .output_density
            .iter()
            .zip(&spectra.channels[0].input_density)
        {
            close(output, expected);
            close(input.unwrap_or(f64::NAN), expected / gain);
        }
    }
    Ok(())
}

#[test]
fn live_external_noise_keeps_output_density_when_every_frequency_is_a_transfer_null()
-> Result<(), String> {
    if std::env::var_os("TIARA_SPICE").is_none() {
        return Ok(());
    }
    let simulator = Simulator::found().ok_or("TIARA_SPICE does not identify a simulator.")?;
    let deck = Netlist {
        title: "Disconnected differential noise output".into(),
        lines: [
            "VTIARA_NOISE_1_DRIVE in 0 DC 3 AC 1",
            "R1 in 0 1k",
            "R2 p 0 1k",
            "R3 n 0 2k",
        ]
        .map(str::to_owned)
        .to_vec(),
        ..Netlist::default()
    };
    let probe = VoltageOutput {
        name: "Isolated differential output".into(),
        node: "p".into(),
        reference: "n".into(),
    };
    let prepared = PreparedNoise::from_netlist(deck.clone(), None, vec![probe], &settings())?;
    let (engine, builtin) = prepared.run()?;
    assert_eq!(engine, NoiseEngine::BuiltIn);
    let external = prepared.run_external(&simulator)?;
    assert_eq!(prepared.deck, deck);
    assert_eq!(external.frequencies, builtin.frequencies);
    let expected = (4.0_f64 * 1.380_649e-23 * 300.15 * 3000.0).sqrt();
    for channel in [&builtin.channels[0], &external.channels[0]] {
        assert_eq!(channel.name, "Isolated differential output");
        assert_eq!(channel.output_density.len(), 5);
        for &density in &channel.output_density {
            close(density, expected);
        }
        assert_eq!(channel.input_density, [None; 5]);
    }
    Ok(())
}

#[test]
fn live_external_noise_keeps_a_small_nonzero_transfer() -> Result<(), String> {
    if std::env::var_os("TIARA_SPICE").is_none() {
        return Ok(());
    }
    let simulator = Simulator::found().ok_or("TIARA_SPICE does not identify a simulator.")?;
    let mut deck = divider(&[]);
    deck.lines[1] = "R1 in out 1e12".into();
    deck.lines[2] = "R2 out 0 1".into();
    let prepared = PreparedNoise::from_netlist(deck, None, vec![output("out")], &settings())?;
    let spectra = prepared.run_external(&simulator)?;
    let channel = &spectra.channels[0];
    for (&out, &input) in channel.output_density.iter().zip(&channel.input_density) {
        close(input.unwrap_or(f64::NAN), out * (1e12 + 1.0));
    }
    Ok(())
}

#[test]
fn live_external_noise_recovers_only_the_exact_null_in_a_bridge_sweep() -> Result<(), String> {
    if std::env::var_os("TIARA_SPICE").is_none() {
        return Ok(());
    }
    let simulator = Simulator::found().ok_or("TIARA_SPICE does not identify a simulator.")?;
    let deck = Netlist {
        title: "Parallel LC differential bridge".into(),
        lines: [
            "V1 in 0 DC 3 AC 1",
            "R1 in p 1",
            "R2 p 0 1",
            "R3 in n 1",
            "R4 n 0 1",
            "L1 n 0 1",
            "C1 n 0 1",
        ]
        .map(str::to_owned)
        .to_vec(),
        ..Netlist::default()
    };
    let probe = VoltageOutput {
        name: "Bridge".into(),
        node: "p".into(),
        reference: "n".into(),
    };
    let mut prepared = PreparedNoise::from_netlist(deck, None, vec![probe], &settings())?;
    // At exactly 1 rad/s the 1 H and 1 F shunt branches cancel and both taps
    // see half the input. Preserve that exact frequency in the test fixture.
    let center = 1.0 / std::f64::consts::TAU;
    let frequencies = [center / 2.0, center, center * 2.0];
    prepared.frequencies = frequencies.to_vec();
    let spectra = prepared.run_external(&simulator)?;
    assert_eq!(spectra.frequencies, frequencies);
    let channel = &spectra.channels[0];
    let thermal = 4.0 * 1.380_649e-23 * 300.15;
    // With the input shorted, p sees 1/2 ohm and n sees the parallel
    // conductance 2 + j(omega - 1/omega). Their noise is uncorrelated.
    let off_center = (thermal * (0.5_f64 + 2.0 / 1.5_f64.mul_add(1.5, 4.0))).sqrt();
    close(channel.output_density[1], thermal.sqrt());
    assert_eq!(channel.input_density[1], None);
    for index in [0, 2] {
        close(channel.output_density[index], off_center);
        close(
            channel.input_density[index].ok_or("missing input")?,
            off_center / 0.3,
        );
    }
    Ok(())
}

#[test]
fn live_external_noise_still_names_an_unavailable_output() -> Result<(), String> {
    if std::env::var_os("TIARA_SPICE").is_none() {
        return Ok(());
    }
    let simulator = Simulator::found().ok_or("TIARA_SPICE does not identify a simulator.")?;
    let probe = VoltageOutput {
        name: "Missing measurement".into(),
        node: "nonexistent".into(),
        reference: "0".into(),
    };
    let prepared = PreparedNoise::from_netlist(divider(&[]), None, vec![probe], &settings())?;
    let error = prepared.run_external(&simulator).unwrap_err();
    assert!(
        error.starts_with("Noise Analysis for Missing measurement:"),
        "{error}"
    );
    assert!(
        error.to_ascii_lowercase().contains("nonexistent"),
        "{error}"
    );
    Ok(())
}

#[test]
fn differential_noise_uses_both_nodes_and_rejects_common_mode() -> Result<(), String> {
    let prepared = differential_noise()?;
    let (engine, spectra) = prepared.run()?;
    assert_eq!(engine, NoiseEngine::BuiltIn);
    check_differential_noise(&spectra);
    Ok(())
}

#[test]
fn live_external_differential_noise_preserves_the_reference_node() -> Result<(), String> {
    if std::env::var_os("TIARA_SPICE").is_none() {
        return Ok(());
    }
    let simulator = Simulator::found().ok_or("TIARA_SPICE does not identify a simulator.")?;
    let spectra = differential_noise()?.run_external(&simulator)?;
    check_differential_noise(&spectra);
    Ok(())
}

#[test]
fn the_external_cli_returns_the_same_grid_and_density_when_configured() -> Result<(), String> {
    if std::env::var_os("TIARA_SPICE").is_none() {
        return Ok(());
    }
    let simulator = Simulator::found().ok_or("TIARA_SPICE does not identify a simulator.")?;
    let prepared =
        PreparedNoise::from_netlist(divider(&[]), None, vec![output("out")], &settings())?;
    let spectra = prepared.run_external(&simulator)?;
    assert_eq!(spectra.frequencies.len(), 5);
    assert_eq!(spectra.frequencies[0].to_bits(), 20.0_f64.to_bits());
    assert_eq!(spectra.frequencies[4].to_bits(), 2000.0_f64.to_bits());
    for (&output, &input) in spectra.channels[0]
        .output_density
        .iter()
        .zip(&spectra.channels[0].input_density)
    {
        close(output, divider_asd());
        close(input.unwrap_or(f64::NAN), divider_asd() / 0.5);
    }
    Ok(())
}

#[test]
fn disconnected_probe_never_has_a_defined_input_noise() -> Result<(), String> {
    let deck = divider(&["R3 isolated 0 1k", "V2 short 0 DC 2"]);
    let prepared = PreparedNoise::from_netlist(
        deck,
        Some("V1"),
        vec![output("isolated"), output("short")],
        &settings(),
    )?;
    let (engine, spectra) = prepared.run()?;
    assert_eq!(engine, NoiseEngine::BuiltIn);
    for channel in &spectra.channels {
        assert_eq!(channel.input_density, [None; 5]);
    }
    close(
        spectra.channels[0].output_density[0],
        (4.0_f64 * 1.380_649e-23 * 300.15 * 1000.).sqrt(),
    );
    assert_eq!(
        spectra.channels[1].output_density[0].to_bits(),
        0_f64.to_bits()
    );
    let result = spectra.summarize(1.)?;
    let views = result.views(&[
        NoiseDiagram::Input,
        NoiseDiagram::Output,
        NoiseDiagram::Total,
    ]);
    assert_eq!(views.len(), 2);
    assert_eq!(views[0].diagram, NoiseDiagram::Output);
    assert_eq!(views[1].diagram, NoiseDiagram::Total);
    Ok(())
}
