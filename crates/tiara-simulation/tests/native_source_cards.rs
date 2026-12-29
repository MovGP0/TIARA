//! End-to-end native source checks.
//!
//! Installed examples are optional.
//! A configured examples directory must contain the referenced circuits.

use std::path::{Path, PathBuf};
use tiara_circuit::schematic_document::{Document, Part, Point, Sheet, WireKind};
use tiara_circuit::schematic_file::{self, TransientIntegration, TransientIntegrationMethod};
use tiara_circuit::spice_netlist::{
    Analysis, MeterBinding, Sweep, TransientInitialState, meter_at, native_ac,
    native_operating_point, native_transient, node_at, phasor_meters, voltage_outputs,
};
use tiara_circuit::symbol_library::SymbolLibrary;
use tiara_simulation::ac_solver::ac_sweep;
use tiara_simulation::dc_solver::{operating_point, transient, transient_with_integration};

fn example(relative: &str) -> Option<Document> {
    let home = std::env::var_os("TIARA_TINA_HOME").map(PathBuf::from);
    let root = std::env::var_os("TIARA_EXAMPLES")
        .map(PathBuf::from)
        .or_else(|| home.as_ref().map(|directory| directory.join("Examples")))?;
    assert!(root.is_dir(), "Missing examples folder {}", root.display());
    let path = root.join(relative);
    Some(
        schematic_file::read_with_symbols(&path, &mut SymbolLibrary::at(home))
            .unwrap_or_else(|why| panic!("{}: {why}", path.display())),
    )
}

fn part(document: &Document, tag: u16) -> &Part {
    document
        .parts()
        .iter()
        .find(|p| document.native_component_class(p.id) == Some(tag))
        .unwrap_or_else(|| panic!("Missing native class {tag:#06x}"))
}

fn pin(part: &Part, name: &str) -> Point {
    part.pin_places()
        .into_iter()
        .find(|(terminal, _)| *terminal == name)
        .unwrap_or_else(|| panic!("Missing terminal {name} on {}", part.kind))
        .1
}

#[test]
fn native_adder_terminals_in_the_cascade_and_stereo_examples() {
    for (path, count) in [
        ("Analog Control/IDADDER.TSC", 3),
        ("WAV file examples/Stereo Field Rotating Effect.TSC", 2),
    ] {
        let Some(doc) = example(path) else { return };
        let deck = tiara_circuit::spice_netlist::of(&doc, "Adder terminals");
        let adders: Vec<_> = doc
            .parts()
            .iter()
            .filter(|p| doc.native_component_class(p.id) == Some(0x044e))
            .collect();
        assert_eq!(adders.len(), count);
        for adder in adders {
            let id = adder.id.number();
            let node = |terminal| node_at(&doc, pin(adder, terminal)).unwrap();
            let [a, b, out] = ["1", "2", "3"].map(node);
            assert_ne!(a, b);
            assert_ne!(out, "0");
            let stage = format!("E_TIARA_ADD_{id} tiara_add_{id} 0 {a} 0 1e0");
            assert!(
                deck.lines.contains(&stage),
                "{path}: {stage} {:?}",
                deck.wanting
            );
            let output = format!(" {out} tiara_add_{id} {b} 0 1e0");
            assert!(
                deck.lines
                    .iter()
                    .any(|line| line.starts_with('E') && line.ends_with(&output))
            );
        }
    }
}

fn ac_request(frequency: f64) -> Analysis {
    Analysis::Ac {
        sweep: Sweep::Linear,
        points: 1,
        from: frequency.to_string(),
        to: frequency.to_string(),
    }
}

fn transient_request(step: f64, duration: f64) -> Analysis {
    Analysis::Transient {
        step: format!("{step:e}"),
        stop: format!("{duration:e}"),
        start: "0".into(),
    }
}

#[test]
fn original_signal_programs_drive_am_and_fm_at_solver_times() {
    for mode in ["AM", "FM"] {
        let Some(document) = example(&format!("User Excitations/{mode}.TSC")) else {
            return;
        };
        let step = 1.25e-7;
        let duration = 2.5e-6;
        let deck = native_transient(&document, mode, transient_request(step, duration)).unwrap();
        let name = deck
            .programs
            .as_ref()
            .unwrap()
            .sources
            .keys()
            .next()
            .unwrap();
        let card = deck
            .lines
            .iter()
            .find(|line| line.starts_with(&format!("{name} ")))
            .unwrap();
        let mut words = card.split_whitespace().skip(1);
        let from = words.next().unwrap();
        let to = words.next().unwrap();
        let table = transient(&deck, step, duration).unwrap();
        let terminal = |node: &str| {
            if node == "0" {
                vec![0.; table.rows.len()]
            } else {
                table.column(&format!("V({node})")).unwrap()
            }
        };
        let positive = terminal(from);
        let negative = terminal(to);
        assert!(table.rows.len() >= 20);
        for (i, row) in table.rows.iter().enumerate() {
            let phase = std::f64::consts::TAU * 1e5 * row[0];
            let carrier = 10. * phase;
            let expected = if mode == "AM" {
                carrier.sin() * 0.5_f64.mul_add(phase.sin(), 1.)
            } else {
                4_f64.mul_add(phase.sin(), carrier).sin()
            };
            let actual = positive[i] - negative[i];
            assert!(
                (actual - expected).abs() < 1e-10,
                "{mode} {row:?}: {actual} vs {expected}"
            );
        }
    }
}

// An example folder can be supplied without the installation's meter
// symbols. Bridge the missing series meter only in that case, in memory.
// Keep the original source, its pins, all loads and their values intact.
fn bridge_missing_meter(document: Document, kind: &str, from: Point, to: Point) -> Document {
    let meter = document
        .parts()
        .iter()
        .find(|p| p.kind == kind)
        .unwrap_or_else(|| panic!("Missing series meter {kind}"));
    if !meter.pins.is_empty() {
        return document;
    }
    let id = meter.id;
    let mut sheet = Sheet::holding(document);
    sheet.select(id, false);
    sheet.delete_selection();
    assert!(sheet.draw_wire(from, to, WireKind::Wire).is_some());
    sheet.project_document()
}

#[test]
fn original_020e_current_source_drives_a_positive_power_load_without_ac_excitation() {
    let Some(document) = example("POWER.TSC") else {
        return;
    };
    let load = part(&document, 0x020a);
    let ground = part(&document, 0x0203).at;
    let return_pin = pin(load, "2");
    let document = bridge_missing_meter(document, "PowerMeter", return_pin, ground);
    let source = part(&document, 0x020e);
    assert_eq!(node_at(&document, pin(source, "1")).as_deref(), Some("0"));
    let node = node_at(&document, pin(source, "2")).unwrap();
    let voltage = format!("V({node})");
    let deck = native_operating_point(&document, "DC load").unwrap();
    let dc = operating_point(&deck).unwrap();
    let expected = 2.0 * 2000.0;
    assert!((dc.column(&voltage).unwrap()[0] - expected).abs() < 1e-8);
    let deck = native_ac(&document, "AC load", ac_request(1000.0)).unwrap();
    let ac = ac_sweep(&deck, Sweep::Linear, 1, 1000.0, 1000.0).unwrap();
    assert!(ac.column(&voltage).unwrap()[0].abs() < 1e-12);
}

#[test]
fn original_020f_voltage_source_preserves_divider_polarity_and_has_no_ac_drive() {
    let Some(document) = example("VDIVIDE.TSC") else {
        return;
    };
    let source = part(&document, 0x020f);
    assert_eq!(node_at(&document, pin(source, "-")).as_deref(), Some("0"));
    let drive = node_at(&document, pin(source, "+")).unwrap();
    let meter = part(&document, 0x0206);
    let output = node_at(&document, pin(meter, "+")).unwrap();
    let dc = operating_point(&native_operating_point(&document, "Divider").unwrap()).unwrap();
    let expected = 100.0 * 30.0 / (20.0 + 30.0);
    assert!((dc.column(&format!("V({drive})")).unwrap()[0] - 100.0).abs() < 1e-10);
    assert!((dc.column(&format!("V({output})")).unwrap()[0] - expected).abs() < 1e-10);
    let ac = native_ac(&document, "Divider", ac_request(1000.0)).unwrap();
    let result = ac_sweep(&ac, Sweep::Linear, 1, 1000.0, 1000.0).unwrap();
    assert!(result.column(&format!("V({output})")).unwrap()[0].abs() < 1e-12);
}

fn current_divider() -> Option<(Document, [Point; 2])> {
    let document = example("IDIVIDE.TSC")?;
    let load = |name| {
        document
            .parts()
            .iter()
            .find(|p| p.label == name)
            .unwrap_or_else(|| panic!("Missing current divider branch {name}"))
    };
    let (a, b) = (pin(load("R1"), "1"), pin(load("R2"), "1"));
    Some((bridge_missing_meter(document, "Ammeter", a, b), [a, b]))
}

#[test]
fn original_0210_current_generator_drives_both_branches_with_saved_bias() {
    let Some((document, terminals)) = current_divider() else {
        return;
    };
    let source = part(&document, 0x0210);
    assert_eq!(node_at(&document, pin(source, "+")).as_deref(), Some("0"));
    let injected = node_at(&document, pin(source, "-")).unwrap();
    let expected = 0.03 / (1.0 / 10_000.0 + 1.0 / 20_000.0);
    let dc =
        operating_point(&native_operating_point(&document, "Current divider").unwrap()).unwrap();
    assert!((dc.column(&format!("V({injected})")).unwrap()[0] - expected).abs() < 1e-8);
    let step = 1e-6;
    let deck = native_transient(
        &document,
        "Zero-height step",
        transient_request(step, 2.0 * step),
    )
    .unwrap();
    let result = transient(&deck, step, 2.0 * step).unwrap();
    for terminal in terminals {
        let node = node_at(&document, terminal).unwrap();
        let volts = result.column(&format!("V({node})")).unwrap();
        assert_eq!(volts.len(), 3);
        assert!(volts.iter().all(|v| (v - expected).abs() < 1e-8));
    }
    let error = native_ac(&document, "Nonharmonic source", ac_request(1000.0)).unwrap_err();
    assert!(
        error.contains("Ig:") && error.contains("unsupported for AC"),
        "{error}"
    );
}

#[test]
fn original_0210_with_an_edited_cosine_keeps_bias_out_of_the_phasor() {
    use tiara_circuit::schematic_file::{GeneratorSignal, GeneratorSignalKind};

    let Some((document, _)) = current_divider() else {
        return;
    };
    let source = part(&document, 0x0210);
    let node = node_at(&document, pin(source, "-")).unwrap();
    let (id, label, bias) = (source.id, source.label.clone(), source.value.clone());
    // The distributed generator has no alternating component. Exercise
    // an independent drive on the same load by changing only its signal.
    let mut sheet = Sheet::holding(document);
    let signal = GeneratorSignal {
        kind: GeneratorSignalKind::Cosine,
        values: vec!["0.006".into(), "1000".into(), "0".into()],
    };
    assert!(
        sheet
            .set_properties_with_signal(id, label, bias, Some(&signal))
            .unwrap()
    );
    let volts = format!("V({node})");
    let resistance = 1.0 / (1.0 / 10_000.0 + 1.0 / 20_000.0);
    let deck = native_ac(sheet.document(), "Current phasor", ac_request(1000.0)).unwrap();
    let ac = ac_sweep(&deck, Sweep::Linear, 1, 1000.0, 1000.0).unwrap();
    let rms = 0.006 * resistance / 2.0_f64.sqrt();
    assert!((ac.column(&volts).unwrap()[0] - rms).abs() < 1e-8);
    assert!(ac.column(&format!("P({node})")).unwrap()[0].abs() < 1e-8);
    let deck = native_transient(
        sheet.document(),
        "Current waveform",
        transient_request(0.00025, 0.001),
    )
    .unwrap();
    let result = transient(&deck, 0.00025, 0.001).unwrap();
    let samples = result.column(&volts).unwrap();
    assert_eq!(samples.len(), 5);
    for (sample, amps) in samples.iter().zip([0.036, 0.03, 0.024, 0.03, 0.036]) {
        assert!((sample - amps * resistance).abs() < 1e-8);
    }
}

#[test]
fn original_0211_cosine_drives_rc_with_rms_amplitude_and_correct_phase() {
    let Some(document) = example("PHASOR.TSC") else {
        return;
    };
    let source = part(&document, 0x0211);
    assert_eq!(node_at(&document, pin(source, "-")).as_deref(), Some("0"));
    let input = node_at(&document, pin(source, "+")).unwrap();
    let capacitor = part(&document, 0x020b);
    let output = node_at(&document, pin(capacitor, "1")).unwrap();
    let dc = operating_point(&native_operating_point(&document, "DC bias").unwrap()).unwrap();
    assert!(dc.column(&format!("V({input})")).unwrap()[0].abs() < 1e-12);
    let frequency = 200.0;
    let deck = native_ac(&document, "RC filter", ac_request(frequency)).unwrap();
    let ac = ac_sweep(&deck, Sweep::Linear, 1, frequency, frequency).unwrap();
    let rms = 5.0 / 2.0_f64.sqrt();
    let omega_rc = std::f64::consts::TAU * frequency * 1000.0 * 1e-6;
    let expected = rms / 1.0_f64.hypot(omega_rc);
    assert!((ac.column(&format!("V({input})")).unwrap()[0] - rms).abs() < 1e-10);
    assert!((ac.column(&format!("V({output})")).unwrap()[0] - expected).abs() < 1e-8);
    assert!(
        (ac.column(&format!("P({output})")).unwrap()[0] + omega_rc.atan().to_degrees()).abs()
            < 1e-7
    );
}

#[test]
fn original_0211_unit_step_gives_the_analytic_rl_response() {
    let Some(document) = example("Interpreter/EULER.TSC") else {
        return;
    };
    let source = part(&document, 0x0211);
    let input = node_at(&document, pin(source, "+")).unwrap();
    let resistor = part(&document, 0x020a);
    let output = node_at(&document, pin(resistor, "1")).unwrap();
    let initial_state = TransientInitialState::OperatingPoint;
    let integration = Some(TransientIntegration {
        method: TransientIntegrationMethod::Gear,
        order: 2,
    });
    let request = Analysis::TransientConfigured {
        step: "5n".into(),
        stop: "5u".into(),
        start: "0".into(),
        max_step: None,
        initial_state,
        integration,
    };
    let deck = native_transient(&document, "RL step", request).unwrap();
    let result = transient_with_integration(&deck, 5e-9, 5e-6, initial_state, integration).unwrap();
    let time = result.column("time").unwrap();
    let drive = result.column(&format!("V({input})")).unwrap();
    let load = result.column(&format!("V({output})")).unwrap();
    assert!(time.len() > 2 && drive[0].abs() < 1e-10 && load[0].abs() < 1e-10);
    // For a unit step, the voltage across R is 1 - exp(-t R / L).
    let tau = 1e-3 / 1000.0;
    for ((&t, &v), &u) in time.iter().zip(&load).zip(&drive).skip(1) {
        assert!((u - 1.0).abs() < 1e-10);
        assert!((v - (1.0 - (-t / tau).exp())).abs() < 3e-5);
    }
}

fn check_open_tap(document: &Document, signal: Point) -> Result<String, String> {
    let tap = part(document, 0x0222);
    let node = node_at(document, signal).ok_or("The load is not connected")?;
    assert_ne!(node, "0");
    assert_eq!(node_at(document, pin(tap, "+")).as_ref(), Some(&node));
    assert_eq!(node_at(document, pin(tap, "-")).as_deref(), Some("0"));
    let outputs = voltage_outputs(document)?;
    assert_eq!(outputs.len(), 1);
    let output = &outputs[0];
    assert_eq!(output.name, "Out");
    assert_eq!(output.node, node);
    assert_eq!(output.reference, "0");
    let binding = MeterBinding::Voltage(output.clone());
    assert_eq!(
        meter_at(document, tap.id).ok_or("No meter for Out")??,
        binding
    );
    assert_eq!(phasor_meters(document)?, [binding]);
    Ok(output.expression())
}

#[test]
fn native_0222_fallback_measures_an_open_tap_without_an_extra_branch() {
    let path = Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/tap.tsc");
    let document = schematic_file::read_with_symbols(&path, &mut SymbolLibrary::at(None)).unwrap();
    let load = part(&document, 0x020a);
    let output = check_open_tap(&document, pin(load, "1")).unwrap();
    let mut deck = native_operating_point(&document, "Open tap").unwrap();
    assert_eq!(deck.lines.len(), 1);
    let node = node_at(&document, pin(load, "1")).unwrap();
    // Excite the fixture's 1 kΩ load independently of the probe.
    deck.lines.push(format!("Itest 0 {node} 2m"));
    let dc = operating_point(&deck).unwrap();
    let expected = 0.002 * 1000.0;
    assert!((dc.column(&output).unwrap()[0] - expected).abs() < 1e-10);
}

#[test]
fn original_action_links_0222_reads_feedback_and_keeps_the_0256_refusal() {
    let Some(document) = example("Action Links.TSC") else {
        return;
    };
    let feedback = document.parts().iter().find(|p| p.label == "R2").unwrap();
    check_open_tap(&document, pin(feedback, "1")).unwrap();
    let _amplifier = part(&document, 0x0256);
    for analysis in [
        native_ac(&document, "Open tap", ac_request(1000.0)),
        native_transient(&document, "Open tap", transient_request(1e-6, 1e-3)),
    ] {
        let error = analysis.unwrap_err();
        assert!(
            error.contains("0x0256") && !error.contains("0x0222"),
            "{error}"
        );
    }
}

#[test]
fn missing_polarity_names_each_source_class_in_the_owned_cards() {
    let base = Path::new(env!("TIARA_TEST_FIXTURES")).join("analog");
    for (file, tag, name) in [
        ("current.tsc", 0x020e, "I1"),
        ("divider.tsc", 0x020f, "VS1"),
        ("current.tsc", 0x0210, "Ig"),
        ("step.tsc", 0x0211, "V_U"),
    ] {
        let doc = schematic_file::read(&base.join(file)).unwrap();
        let _source = part(&doc, tag);
        let deck = tiara_circuit::spice_netlist::of(&doc, "Missing symbols");
        let prefix = format!("{name}:");
        assert!(
            deck.wanting
                .iter()
                .any(|why| why.starts_with(&prefix) && why.contains("polarity")),
            "{name}: {:?}",
            deck.wanting
        );
        assert!(
            !deck
                .lines
                .iter()
                .any(|line| line.starts_with(&format!("{name} ")))
        );
    }
}
