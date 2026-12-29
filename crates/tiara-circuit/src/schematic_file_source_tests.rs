use crate::global_parameters::Bindings;
use crate::schematic_document::{Part, Point, Rotation};
use crate::schematic_file::properties::NominalValue;
use crate::schematic_file::{
    ComponentFault, GeneratorSignal, GeneratorSignalKind, GeneratorWaveform, NativeLinearModel,
    checked, component_label, encode_container, sources,
};

use super::{Error, Path, Sheet, decode, decode_container};

const DIVIDER: &str = "analog/divider.tsc";
const POWER: &str = "analog/current.tsc";

fn example(relative: &str) -> Vec<u8> {
    std::fs::read(
        Path::new(env!("TIARA_TEST_FIXTURES"))
            .to_path_buf()
            .join(relative),
    )
    .unwrap()
}

#[test]
fn v16_noise_fixture_keeps_original_rms_bandwidth_and_smoothing_on_save() {
    let bytes = example("analog/noise.tsc");
    let document = decode(&bytes).unwrap();
    let signals: Vec<_> = document
        .parts()
        .iter()
        .filter_map(Part::native_generator_signal)
        .filter(|signal| signal.kind == GeneratorSignalKind::Noise)
        .collect();
    assert_eq!(signals.len(), 1);
    assert_eq!(signals[0].values, ["0", "1", "10", "5000"]);
    assert_eq!(checked::encode(&document).unwrap().0, bytes);
}

#[test]
fn v16_oscillator_noise_envelopes_remain_aligned_before_the_extended_setting() {
    let bytes = example("analog/dual-noise.tsc");
    let container = decode_container(&bytes).unwrap();
    let mut generators = 0;
    for record in container
        .records
        .iter()
        .filter(|record| record.tag == 0x0210)
    {
        generators += 1;
        let (_, after_label) = component_label(record.version, &record.data).unwrap();
        let body = &record.data[after_label..];
        let range = sources::editable_signal_range(record.tag, record.version, body).unwrap();
        let expected = [11, 0, 1]
            .into_iter()
            .chain(8.628e-7_f64.to_le_bytes())
            .chain(1e9_f64.to_le_bytes())
            .collect::<Vec<_>>();
        assert_eq!(&body[range], expected);
    }
    assert_eq!(generators, 2);
    assert_eq!(checked::encode(&decode(&bytes).unwrap()).unwrap().0, bytes);
}

#[test]
fn native_generator_cards_decode_dc_fields_without_evaluating_the_signal() {
    for (name, label, expected, direction) in [
        ("analog/step.tsc", "U", 0.0, Rotation::Quarter),
        ("analog/current.tsc", "Ig, ", 0.03, Rotation::Quarter),
        ("analog/current.tsc", "IB", 100e-6, Rotation::ThreeQuarters),
        ("analog/legacy.tsc", "U", 0.0, Rotation::None),
    ] {
        let bytes = example(name);
        let document = decode(&bytes).unwrap();
        let part = document
            .parts()
            .iter()
            .find(|part| part.label == label)
            .unwrap();
        let NativeLinearModel::Generator(model) =
            part.native_linear_model.as_ref().unwrap().as_ref().unwrap()
        else {
            panic!("expected a generator model for {name}");
        };
        assert_eq!(part.rotation, direction, "{name}");
        assert!((model.value(&part.value).unwrap() - expected).abs() < 1e-14);
        assert_eq!(model.resistance(), None);
        assert_eq!(checked::encode(&document).unwrap().0, bytes);
    }
}

#[test]
fn euler_reads_a_native_unit_step_and_keeps_bad_signal_values_separate_from_dc() {
    let bytes = example("analog/step.tsc");
    let container = decode_container(&bytes).unwrap();
    let record = container
        .records
        .iter()
        .find(|record| record.tag == 0x0211)
        .unwrap();
    let (_, after_label) = component_label(record.version, &record.data).unwrap();
    let body = &record.data[after_label..];
    let at = body.len() - generator_tail(&bytes).len() + 2;
    let model = sources::read_model(record.tag, record.version, body).unwrap();
    let GeneratorWaveform::UnitStep { amplitude, shift } =
        model.waveform(&Bindings::default()).unwrap()
    else {
        panic!("expected EULER's unit step");
    };
    assert!((amplitude - 1.0).abs() < f64::EPSILON);
    assert!(shift.abs() < f64::EPSILON);
    for (field, name) in [(0, "amplitude"), (1, "time shift")] {
        let mut changed = body.to_vec();
        let start = at + field * 8;
        changed[start..start + 8].copy_from_slice(&f64::NAN.to_le_bytes());
        let model = sources::read_model(record.tag, record.version, &changed).unwrap();
        assert!(
            model
                .waveform(&Bindings::default())
                .unwrap_err()
                .contains(name)
        );
        assert!(model.value("0").unwrap().abs() < f64::EPSILON);
    }
}

#[test]
fn original_native_pulse_records_decode_voltage_and_current_parameters() {
    for (name, label, amplitude, width) in [
        ("analog/pulse.tsc", "", 1.0, 1e-9),
        ("analog/pulse-width.tsc", "Source:1", 1.0, 10e-6),
        ("analog/pulses.tsc", "Vin", 0.0, 0.0),
        ("analog/pulses.tsc", "Is", 0.01, 1e-8),
        ("analog/pulses.tsc", "Vsw2", -4.0, 10e-6),
    ] {
        let bytes = example(name);
        let document = decode(&bytes).unwrap();
        let part = document
            .parts()
            .iter()
            .find(|part| part.label == label && matches!(part.kind.as_str(), "VG" | "IG"))
            .unwrap();
        let NativeLinearModel::Generator(model) =
            part.native_linear_model.as_ref().unwrap().as_ref().unwrap()
        else {
            panic!("expected a generator in {name}");
        };
        let GeneratorWaveform::Pulse {
            amplitude: actual,
            width: seconds,
        } = model.waveform(&Bindings::default()).unwrap()
        else {
            panic!("expected a pulse in {name}");
        };
        assert!((actual - amplitude).abs() < 1e-14, "{name}");
        assert!((seconds - width).abs() < 1e-15, "{name}");
        assert_eq!(checked::encode(&document).unwrap().0, bytes);
    }
}

#[test]
fn pulse_reports_invalid_saved_parameters_and_keeps_dc_readable() {
    let bytes = example("analog/pulse-width.tsc");
    let container = decode_container(&bytes).unwrap();
    let record = container
        .records
        .iter()
        .find(|record| record.tag == 0x0211)
        .unwrap();
    let (_, after_label) = component_label(record.version, &record.data).unwrap();
    let body = &record.data[after_label..];
    let values = body.len() - generator_tail(&bytes).len() + 2;
    for (offset, field) in [(0, "pulse amplitude"), (8, "pulse width")] {
        let mut bad = body.to_vec();
        bad[values + offset..values + offset + 8].copy_from_slice(&f64::NAN.to_le_bytes());
        let model = sources::read_model(record.tag, record.version, &bad).unwrap();
        assert!(
            model
                .waveform(&Bindings::default())
                .unwrap_err()
                .contains(field)
        );
        assert!(model.value("0").unwrap().abs() < f64::EPSILON);
    }
    let mut negative = body.to_vec();
    negative[values + 8..values + 16].copy_from_slice(&(-2e-6_f64).to_le_bytes());
    let model = sources::read_model(record.tag, record.version, &negative).unwrap();
    let GeneratorWaveform::Pulse { width, .. } = model.waveform(&Bindings::default()).unwrap()
    else {
        panic!("expected pulse");
    };
    assert!((width - 2e-6).abs() < 1e-15);

    let mut symbolic = body.to_vec();
    let first_expression = values + 16;
    let width_expression = first_expression
        + 2
        + usize::from(u16::from_le_bytes(
            body[first_expression..first_expression + 2]
                .try_into()
                .unwrap(),
        ));
    assert_ne!(&body[width_expression..width_expression + 2], &[0, 0]);
    symbolic[width_expression + 2] = b'x';
    let model = sources::read_model(record.tag, record.version, &symbolic).unwrap();
    assert!(
        model
            .waveform(&Bindings::default())
            .unwrap_err()
            .contains("pulse width")
    );
}

#[test]
fn smps_tutorial_general_waveforms_keep_their_saved_values_and_dc_bias() {
    let folder = "analog";
    for (name, label, dc, a1, intervals, shift) in [
        (
            "input-step.tsc",
            "VG1",
            1.2,
            -0.4,
            [10e-9, 1e-3, 10e-9, 10e-9, 2e-3, 10e-9],
            0.5e-3,
        ),
        (
            "load-step.tsc",
            "ILoad",
            5e-3,
            45e-3,
            [1e-6, 1e-3, 1e-6, 1e-6, 5e-3, 1e-6],
            1e-3,
        ),
    ] {
        let bytes = example(&format!("{folder}/{name}"));
        let document = decode(&bytes).unwrap();
        let part = document
            .parts()
            .iter()
            .find(|part| part.label == label)
            .unwrap();
        let NativeLinearModel::Generator(model) =
            part.native_linear_model.as_ref().unwrap().as_ref().unwrap()
        else {
            panic!("expected a generator in {name}");
        };
        let GeneratorWaveform::Trapezoidal {
            amplitudes,
            intervals: durations,
            shift: delay,
        } = model.waveform(&Bindings::default()).unwrap()
        else {
            panic!("expected the General waveform in {name}");
        };
        assert!(
            (model.value(&part.value).unwrap() - dc).abs() < 1e-15,
            "{name}"
        );
        for (actual, expected) in amplitudes.into_iter().zip([a1, 0.0]) {
            assert!((actual - expected).abs() < 1e-15, "{name}");
        }
        for (actual, expected) in durations.into_iter().zip(intervals) {
            assert!((actual - expected).abs() < 1e-15, "{name}");
        }
        assert!((delay - shift).abs() < 1e-15, "{name}");
        assert_eq!(checked::encode(&document).unwrap().0, bytes);
    }
}

#[test]
fn general_waveform_reports_the_exact_saved_field_and_preserves_dc() {
    let bytes = example("analog/general.tsc");
    let container = decode_container(&bytes).unwrap();
    let record = container
        .records
        .iter()
        .find(|record| record.tag == 0x0211)
        .unwrap();
    let (_, after_label) = component_label(record.version, &record.data).unwrap();
    let body = &record.data[after_label..];
    let values = body.len() - generator_tail(&bytes).len() + 2;
    for (parameter, field) in [
        (1, "amplitude #2"),
        (6, "time interval #5"),
        (8, "time shift"),
    ] {
        let mut bad = body.to_vec();
        let at = values + parameter * 8;
        bad[at..at + 8].copy_from_slice(&f64::NAN.to_le_bytes());
        let model = sources::read_model(record.tag, record.version, &bad).unwrap();
        assert!(
            model
                .waveform(&Bindings::default())
                .unwrap_err()
                .contains(field)
        );
        assert!(model.value("0").unwrap().abs() < f64::EPSILON);
    }
}

#[test]
fn native_passive_body_pose_controls_pins_and_preserves_caption_direction() {
    let bytes = example("analog/filter.tsc");
    let imported = decode(&bytes).unwrap();
    let capacitor = imported
        .parts()
        .iter()
        .find(|part| part.label == "C1")
        .unwrap();
    assert_eq!(capacitor.rotation, Rotation::ThreeQuarters);
    assert!(!capacitor.mirrored);
    assert_eq!(checked::encode(&imported).unwrap().0, bytes);

    if let Some(home) = std::env::var_os("TIARA_TINA_HOME") {
        let mut symbols = crate::symbol_library::SymbolLibrary::at(Some(home.into()));
        let document =
            crate::schematic_file::decode_with_symbols(&bytes, Some(&mut symbols)).unwrap();
        let capacitor = document
            .parts()
            .iter()
            .find(|part| part.label == "C1")
            .unwrap();
        assert_eq!(
            capacitor.pin_places(),
            vec![("1", Point::new(21, 34)), ("2", Point::new(21, 29))]
        );
    }

    let id = capacitor.id;
    let mut sheet = Sheet::holding(imported);
    sheet.select(id, false);
    sheet.rotate_selection(true);
    sheet.mirror_selection();
    let saved = checked::encode(sheet.document()).unwrap().0;
    let container = decode_container(&saved).unwrap();
    let record = container
        .records
        .iter()
        .find(|record| record.tag == 0x020b)
        .unwrap();
    let (_, after_label) = component_label(record.version, &record.data).unwrap();
    assert_eq!(record.data[8], 0, "caption orientation");
    assert_eq!(&record.data[after_label..after_label + 2], &[0, 1]);
    let reopened = decode(&saved).unwrap();
    let capacitor = reopened
        .parts()
        .iter()
        .find(|part| part.label == "C1")
        .unwrap();
    assert_eq!(capacitor.rotation, Rotation::None);
    assert!(capacitor.mirrored);
}

#[test]
fn tiara_created_passive_keeps_the_legacy_outer_pose() {
    let mut sheet = Sheet::default();
    let capacitor = sheet.place("C", Point::new(10, 10));
    sheet.select(capacitor, false);
    sheet.rotate_selection(true);
    sheet.mirror_selection();
    let saved = checked::encode(sheet.document()).unwrap().0;
    let reopened = decode(&saved).unwrap();
    assert_eq!(reopened.parts()[0].rotation, Rotation::Quarter);
    assert!(reopened.parts()[0].mirrored);
}

#[test]
fn native_sinusoid_reads_legacy_and_expression_records_and_names_bad_values() {
    for (name, label, expected, cosine_basis) in [
        ("analog/sine.tsc", "U1(IN)", [0.5_f64, 1000.0, -90.0], false),
        ("analog/filter.tsc", "Vin", [1.0, 200.0, -90.0], false),
        ("analog/legacy.tsc", "U", [5.0, 1000.0, 0.0], true),
        ("analog/rc.tsc", "VG1", [1.0, 50.0, 0.0], true),
    ] {
        let bytes = example(name);
        let document = decode(&bytes).unwrap();
        let part = document
            .parts()
            .iter()
            .find(|part| part.label == label)
            .unwrap();
        let NativeLinearModel::Generator(model) =
            part.native_linear_model.as_ref().unwrap().as_ref().unwrap()
        else {
            panic!("expected a generator in {name}");
        };
        let GeneratorWaveform::Sinusoidal {
            amplitude,
            frequency,
            phase,
            cosine,
        } = model.waveform(&Bindings::default()).unwrap()
        else {
            panic!("expected a sinusoid in {name}");
        };
        assert_eq!(
            [amplitude, frequency, phase].map(f64::to_bits),
            expected.map(f64::to_bits)
        );
        assert_eq!(cosine, cosine_basis, "{name}");
        assert_eq!(checked::encode(&document).unwrap().0, bytes);

        let container = decode_container(&bytes).unwrap();
        let record = container
            .records
            .iter()
            .find(|record| record.tag == 0x0211)
            .unwrap();
        let (_, after_label) = component_label(record.version, &record.data).unwrap();
        let body = &record.data[after_label..];
        let values =
            body.len() - generator_tail(&bytes).len() + 1 + usize::from(record.version >= 0x35);
        for (index, field) in ["amplitude", "frequency", "phase"].into_iter().enumerate() {
            let mut bad = body.to_vec();
            let at = values + 8 * index;
            bad[at..at + 8].copy_from_slice(&f64::NAN.to_le_bytes());
            let model = sources::read_model(record.tag, record.version, &bad).unwrap();
            assert!(
                model
                    .waveform(&Bindings::default())
                    .unwrap_err()
                    .contains(field),
                "{name}"
            );
            assert_eq!(model.value("0").unwrap().to_bits(), 0.0_f64.to_bits());
        }

        for (saved, wanted) in [(0.0_f64, 1.0_f64), (-60.0, 60.0)] {
            let mut changed = body.to_vec();
            changed[values + 8..values + 16].copy_from_slice(&saved.to_le_bytes());
            let changed = sources::read_model(record.tag, record.version, &changed).unwrap();
            let GeneratorWaveform::Sinusoidal { frequency, .. } =
                changed.waveform(&Bindings::default()).unwrap()
            else {
                panic!("expected a normalized frequency in {name}");
            };
            assert_eq!(frequency.to_bits(), wanted.to_bits());
        }
    }
}

#[test]
fn native_triangle_reads_amplitude_and_frequency_independently_of_dc_bias() {
    let bytes = example("analog/triangle.tsc");
    let document = decode(&bytes).unwrap();
    let generator = document
        .parts()
        .iter()
        .find(|part| part.label == "IN")
        .unwrap();
    let NativeLinearModel::Generator(model) = generator
        .native_linear_model
        .as_ref()
        .unwrap()
        .as_ref()
        .unwrap()
    else {
        panic!("expected a generator");
    };
    let GeneratorWaveform::Triangle {
        amplitude,
        frequency,
    } = model.waveform(&Bindings::default()).unwrap()
    else {
        panic!("expected a triangle waveform");
    };
    let bias = model.value(&generator.value).unwrap();
    assert_eq!(
        [bias, amplitude, frequency].map(f64::to_bits),
        [2.0_f64, 2.0, 50.0].map(f64::to_bits)
    );
    assert_eq!(checked::encode(&document).unwrap().0, bytes);

    let container = decode_container(&bytes).unwrap();
    let record = container
        .records
        .iter()
        .find(|record| record.tag == 0x0211)
        .unwrap();
    let (_, after_label) = component_label(record.version, &record.data).unwrap();
    let body = &record.data[after_label..];
    let values = body.len() - generator_tail(&bytes).len() + 2;
    for (index, field) in ["amplitude", "frequency"].into_iter().enumerate() {
        let mut bad = body.to_vec();
        let at = values + 8 * index;
        bad[at..at + 8].copy_from_slice(&f64::NAN.to_le_bytes());
        let model = sources::read_model(record.tag, record.version, &bad).unwrap();
        assert!(
            model
                .waveform(&Bindings::default())
                .unwrap_err()
                .contains(field)
        );
        assert_eq!(
            model.value(&generator.value).unwrap().to_bits(),
            bias.to_bits()
        );
    }
}

#[test]
fn native_square_wave_reads_bipolar_amplitude_frequency_and_edge() {
    for (name, label, expected) in [
        ("analog/square.tsc", "", [0.0_f64, 1.0, 1000.0, 0.0]),
        ("analog/square-edge.tsc", "VG", [2.5, 2.5, 10.0, 0.001]),
    ] {
        let bytes = example(name);
        let document = decode(&bytes).unwrap();
        let part = document
            .parts()
            .iter()
            .find(|part| part.kind == "VG" && part.label == label)
            .unwrap();
        let NativeLinearModel::Generator(model) =
            part.native_linear_model.as_ref().unwrap().as_ref().unwrap()
        else {
            panic!("expected a generator in {name}");
        };
        let GeneratorWaveform::Square {
            amplitude,
            frequency,
            edge,
        } = model.waveform(&Bindings::default()).unwrap()
        else {
            panic!("expected a square wave in {name}");
        };
        let dc = model.value(&part.value).unwrap();
        assert_eq!(
            [dc, amplitude, frequency, edge].map(f64::to_bits),
            expected.map(f64::to_bits)
        );
        assert_eq!(checked::encode(&document).unwrap().0, bytes);

        let container = decode_container(&bytes).unwrap();
        let record = container
            .records
            .iter()
            .find(|record| record.tag == 0x0211)
            .unwrap();
        let (_, after_label) = component_label(record.version, &record.data).unwrap();
        let body = &record.data[after_label..];
        let values = body.len() - generator_tail(&bytes).len() + 2;
        for (index, field) in ["amplitude", "frequency", "rise/fall time"]
            .into_iter()
            .enumerate()
        {
            let mut bad = body.to_vec();
            let at = values + 8 * index;
            bad[at..at + 8].copy_from_slice(&f64::NAN.to_le_bytes());
            let model = sources::read_model(record.tag, record.version, &bad).unwrap();
            assert!(
                model
                    .waveform(&Bindings::default())
                    .unwrap_err()
                    .contains(field),
                "{name}"
            );
            assert_eq!(model.value(&part.value).unwrap().to_bits(), dc.to_bits());
        }
        let mut changed = body.to_vec();
        changed[values + 8..values + 16].copy_from_slice(&0.0_f64.to_le_bytes());
        changed[values + 16..values + 24].copy_from_slice(&(-0.25_f64).to_le_bytes());
        let model = sources::read_model(record.tag, record.version, &changed).unwrap();
        let GeneratorWaveform::Square {
            frequency, edge, ..
        } = model.waveform(&Bindings::default()).unwrap()
        else {
            panic!("expected a normalized square wave in {name}");
        };
        assert_eq!(
            [frequency, edge].map(f64::to_bits),
            [1.0_f64, 0.25].map(f64::to_bits)
        );
    }
}

#[test]
fn native_generator_signal_envelopes_keep_following_dc_fields_aligned() {
    for (name, label, expected) in [
        ("analog/pulse.tsc", "", None),
        ("analog/envelopes.tsc", "Trigger", None),
        ("analog/sine.tsc", "U1(IN)", None),
        ("analog/resistive.tsc", "VG1", Some(100.0)),
        ("analog/envelopes.tsc", "Triangle", None),
        ("analog/envelopes.tsc", "1V,1kHz", None),
        ("analog/envelopes.tsc", "Vg", None),
        ("analog/ramp.tsc", "VG1", None),
        ("analog/envelopes.tsc", "Vin", None),
        ("analog/noise.tsc", "VG2", None),
    ] {
        let document = decode(&example(name)).unwrap();
        let part = document
            .parts()
            .iter()
            .find(|part| part.kind == "VG" && part.label == label)
            .unwrap();
        let native_model = part
            .native_linear_model
            .as_ref()
            .unwrap()
            .as_ref()
            .unwrap_or_else(|error| panic!("{name} / {label}: {error}"));
        let NativeLinearModel::Generator(model) = native_model else {
            panic!("expected a generator model for {name}");
        };
        assert_eq!(model.resistance(), expected, "{name}");
    }
}

#[test]
fn native_pwl_generator_reads_scaled_table_without_changing_the_container() {
    let bytes = example("analog/scaled.tsc");
    let document = decode(&bytes).unwrap();
    let part = document
        .parts()
        .iter()
        .find(|part| part.label == "VG1:1")
        .unwrap();
    let Some(Ok(NativeLinearModel::Generator(model))) = &part.native_linear_model else {
        panic!("missing PWL generator");
    };
    let GeneratorWaveform::PiecewiseLinear(pwl) = model.waveform(&Bindings::default()).unwrap()
    else {
        panic!("expected embedded PWL");
    };
    let knots = pwl.program(None).unwrap().knots(0.01).unwrap();
    assert_eq!(knots.repeat_at, None);
    let points = knots.points;
    assert_eq!(points.len(), 3990);
    for (point, expected) in points
        .iter()
        .zip([(0.0, 0.0), (500e-9, 0.001), (1e-6, 0.002)])
    {
        assert!((point.0 - expected.0).abs() < 1e-15);
        assert!((point.1 - expected.1).abs() < 1e-12);
    }
    assert!(
        points
            .windows(2)
            .any(|pair| pair[0].0.to_bits() == pair[1].0.to_bits())
    );
    assert_eq!(checked::encode(&document).unwrap().0, bytes);
}

#[test]
fn native_generator_invalid_signal_and_fault_are_reported_separately() {
    let container = decode_container(&example("analog/step.tsc")).unwrap();
    let record = container
        .records
        .iter()
        .find(|record| record.tag == 0x0211)
        .unwrap();
    let (_, after_label) = component_label(record.version, &record.data).unwrap();
    let body = &record.data[after_label..];
    let signal_at = body.len() - generator_tail(&example("analog/step.tsc")).len() + 1;

    for (at, value, reason) in [
        (signal_at, 0xff, "waveform code is unsupported"),
        (body.len() - 4, 2, "Display signal state is unsupported"),
        (body.len() - 3, 2, "Display signal value is unsupported"),
        (body.len() - 2, 2, "fault parameter state is unsupported"),
        (body.len() - 1, 3, "component fault state is unsupported"),
        (body.len() - 1, 0x10, "component fault state is unsupported"),
    ] {
        let mut changed = body.to_vec();
        changed[at] = value;
        let error = sources::read_model(record.tag, record.version, &changed).unwrap_err();
        assert!(error.contains(reason), "{error}");
    }
    let error = sources::read_model(record.tag, record.version, &body[..=signal_at]).unwrap_err();
    assert!(error.contains("signal payload is incomplete"), "{error}");
}

#[test]
fn legacy_dc_source_defaults_preserve_io_and_fault_boundaries() {
    // Revision 0x21 has a 3-byte pose/package header, counted module,
    // five common bytes and eleven fixed two-byte indices.
    let mut body = vec![0, 0, 0, 1, 0];
    body.extend([0; 27]);
    body.extend((-2.25_f64).to_le_bytes());
    for tag in [0x020e, 0x020f] {
        for (io, fault, expected) in [(0, 1, ComponentFault::Open), (1, 2, ComponentFault::Short)] {
            let mut fields = body.clone();
            fields.extend([io, fault]);
            let model = sources::read_model(tag, 0x21, &fields).unwrap();
            assert_eq!(model.resistance(), None);
            assert_eq!(model.fault(), expected);
            assert_eq!(model.analysis_input(), io == 0);
            assert!(sources::read_model(tag, 0x22, &fields).is_err());
            assert!(sources::read_model(tag, 0x19, &fields).is_err());
            fields.push(0);
            assert!(sources::read_model(tag, 0x21, &fields).is_err());
        }
    }
}

#[test]
fn legacy_dc_edit_retains_the_retired_current_resistance_and_flags() {
    let mut container = decode_container(&example(POWER)).unwrap();
    let original = container
        .records
        .iter_mut()
        .find(|r| r.tag == 0x020e)
        .unwrap();
    let (_, start) = component_label(original.version, &original.data).unwrap();
    original.version = 0x22;
    original.data.truncate(start);
    original.data.extend([0, 0, 0, 1, 0]);
    original.data.extend([0; 27]);
    let nominal = original.data.len();
    original.data.extend(0.001_f64.to_le_bytes());
    original.data.extend((-987.5_f64).to_le_bytes());
    original.data.extend([1, 2]);
    let mut expected = original.data.clone();
    expected[nominal..nominal + 8].copy_from_slice(&(-0.002_f64).to_le_bytes());
    let bytes = encode_container(&container).unwrap();
    let mut sheet = Sheet::holding(decode(&bytes).unwrap());
    let source = sheet
        .document()
        .parts()
        .iter()
        .find(|p| p.kind == "IS")
        .unwrap();
    assert_eq!(source.component_fault(), Some(ComponentFault::Short));
    sheet.set_value(source.id, "-0.002");
    let (bytes, _) = checked::encode(sheet.document()).unwrap();
    let saved = decode_container(&bytes).unwrap();
    let record = saved.records.iter().find(|r| r.tag == 0x020e).unwrap();
    assert_eq!(record.version, 0x22);
    assert_eq!(record.data, expected);
}

#[test]
fn source_fault_modes_are_independent_of_input_selection_and_revision() {
    for (name, tag, version) in [
        (POWER, 0x020e, 0x42),
        (DIVIDER, 0x020f, 0x44),
        ("analog/legacy.tsc", 0x0211, 0x32),
        (POWER, 0x0210, 0x42),
        ("analog/filter.tsc", 0x0211, 0x44),
        ("analog/dual-noise.tsc", 0x0210, 0x47),
        ("analog/step.tsc", 0x0211, 0x47),
    ] {
        let container = decode_container(&example(name)).unwrap();
        let record = container.records.iter().find(|r| r.tag == tag).unwrap();
        assert_eq!(record.version, version);
        let (_, start) = component_label(version, &record.data).unwrap();
        let mut body = record.data[start..].to_vec();
        let mode = body.len() - 1;
        let io = mode
            - 1
            - usize::from(version >= 0x35)
            - if sources::is_generator(tag) && version >= 0x45 {
                2
            } else {
                0
            };
        for (byte, expected) in [
            (0, ComponentFault::Normal),
            (1, ComponentFault::Open),
            (2, ComponentFault::Short),
        ] {
            body[mode] = byte;
            for input in [true, false] {
                body[io] = u8::from(!input);
                let model = sources::read_model(tag, version, &body).unwrap();
                assert_eq!(model.fault(), expected);
                assert_eq!(model.analysis_input(), input);
            }
        }
        assert!(sources::read_model(tag, version, &body[..mode]).is_err());
        body.push(0);
        assert!(sources::read_model(tag, version, &body).is_err());
    }
}

#[test]
fn display_signal_follows_the_generated_source_reference_without_changing_the_deck() {
    use crate::spice_netlist::{Analysis, native_transient};
    use crate::symbol_library::SymbolLibrary;
    let compile = |hidden| {
        let mut container = decode_container(&example("analog/step.tsc")).unwrap();
        let record = container
            .records
            .iter_mut()
            .find(|r| r.tag == 0x0211)
            .unwrap();
        let index = record.data.len() - 3;
        record.data[index] = u8::from(hidden);
        let bytes = encode_container(&container).unwrap();
        let doc =
            crate::schematic_file::read_bytes_with_symbols(&bytes, &mut SymbolLibrary::default())
                .unwrap();
        assert_eq!(checked::encode(&doc).unwrap().0, bytes);
        native_transient(
            &doc,
            "step",
            Analysis::Transient {
                step: "1u".into(),
                stop: "20u".into(),
                start: "0".into(),
            },
        )
        .unwrap()
    };
    let shown = compile(false);
    let hidden = compile(true);
    assert!(shown.hidden_excitations.is_empty());
    assert_eq!(hidden.hidden_excitations.len(), 1);
    let name = hidden.hidden_excitations.first().unwrap();
    assert!(name.starts_with('V'));
    assert!(
        hidden
            .lines
            .iter()
            .any(|line| line.starts_with(&format!("{name} ")))
    );
    assert_eq!(shown.lines, hidden.lines);
    assert_eq!(shown.to_text(), hidden.to_text());
}

#[test]
fn display_signal_in_original_noise_and_laplace_examples_round_trips() {
    let Some(root) = std::env::var_os("TIARA_EXAMPLES") else {
        return;
    };
    for (name, label, expected) in [
        (
            "Noise analysis/Relaxation Oscillator Noise.TSC",
            "In1",
            false,
        ),
        (
            "Noise analysis/Relaxation Oscillator Noise.TSC",
            "In2",
            false,
        ),
        ("Laplace/Laplace RLC.TSC", "VG1", true),
    ] {
        let bytes = std::fs::read(Path::new(&root).join(name)).unwrap();
        let doc = decode(&bytes).unwrap();
        let part = doc.parts().iter().find(|p| p.label == label).unwrap();
        let Some(Ok(NativeLinearModel::Generator(model))) = &part.native_linear_model else {
            panic!(
                "Missing generator model for {label}: {:?}",
                part.native_linear_model
            );
        };
        assert_eq!(model.display_signal, expected);
        if label == "VG1" {
            let GeneratorWaveform::UnitStep { amplitude, shift } =
                model.waveform(&Bindings::default()).unwrap()
            else {
                panic!("Expected Laplace step");
            };
            assert!((amplitude - 1.0).abs() < f64::EPSILON && shift.abs() < f64::EPSILON);
        }
        assert_eq!(checked::encode(&doc).unwrap().0, bytes);
    }
}

#[test]
fn revision_45_generator_signal_and_bias_edits_preserve_the_final_fault() {
    let mut container = decode_container(&example("analog/filter.tsc")).unwrap();
    let (index, record) = container
        .records
        .iter_mut()
        .enumerate()
        .find(|(_, r)| r.tag == 0x0211)
        .unwrap();
    assert_eq!(record.version, 0x44);
    // Revision 0x45 inserts an extra state and value just before the fault.
    record.version = 0x45;
    let at = record.data.len() - 2;
    record.data.splice(at.., [0, 1, 1, 2]);
    let original = encode_container(&container).unwrap();
    let mut sheet = Sheet::holding(decode(&original).unwrap());
    assert_eq!(checked::encode(sheet.document()).unwrap().0, original);
    let id = sheet
        .document()
        .parts()
        .iter()
        .find(|p| p.label == "Vin")
        .unwrap()
        .id;
    let signal = GeneratorSignal {
        kind: GeneratorSignalKind::UnitStep,
        values: vec!["4".into(), "0.001".into()],
    };
    assert!(
        sheet
            .set_properties_with_signal(id, "Vin".into(), "12".into(), Some(&signal))
            .unwrap()
    );
    let edited = checked::encode(sheet.document()).unwrap().0;
    let saved = decode_container(&edited).unwrap();
    let before = &container.records[index];
    let after = &saved.records[index];
    assert_eq!(
        &after.data[generator_record_signal_range(after).end..],
        &before.data[generator_record_signal_range(before).end..]
    );
    let document = decode(&edited).unwrap();
    let part = document.parts().iter().find(|p| p.label == "Vin").unwrap();
    assert_eq!(part.value, "12");
    assert_eq!(part.native_generator_signal(), Some(signal));
    let Some(Ok(NativeLinearModel::Generator(model))) = &part.native_linear_model else {
        panic!("expected voltage generator model");
    };
    assert_eq!(model.fault(), ComponentFault::Short);
    assert!(!model.display_signal);
}

#[test]
fn editing_native_generator_bias_preserves_the_signal_and_resistance_bytes() {
    let bytes = example("analog/step.tsc");
    let mut sheet = Sheet::holding(decode(&bytes).unwrap());
    let id = sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.kind == "VG")
        .unwrap()
        .id;
    sheet.set_value(id, "-2.5e-1");
    let (saved, _) = checked::encode(sheet.document()).unwrap();
    let original_tail = generator_tail(&bytes);
    let changed_tail = generator_tail(&saved);
    assert_eq!(changed_tail, original_tail);
    let reopened = decode(&saved).unwrap();
    let part = reopened
        .parts()
        .iter()
        .find(|part| part.kind == "VG")
        .unwrap();
    assert_eq!(part.value, "-2.5e-1");
}

fn generator_tail(bytes: &[u8]) -> Vec<u8> {
    let container = decode_container(bytes).unwrap();
    let record = container
        .records
        .iter()
        .find(|record| record.tag == 0x0211)
        .unwrap();
    let (_, after_label) = component_label(record.version, &record.data).unwrap();
    let body = &record.data[after_label..];
    let bias_at = sources::nominal_offset(record.tag, record.version, body).unwrap();
    let (_, _, tail) = NominalValue::read_scalar(record.version, &body[bias_at..], false).unwrap();
    tail.to_vec()
}

#[test]
fn native_generator_signal_writes_all_modes_in_legacy_and_modern_cards() {
    use GeneratorSignalKind::{Cosine, Pulse, Sine, Square, Trapezoidal, Triangle, UnitStep};

    let amplitude = "1.2345678901234567";
    let cases: [(GeneratorSignalKind, &[&str]); 7] = [
        (Pulse, &[amplitude, "0.001"]),
        (UnitStep, &[amplitude, "-0.001"]),
        (
            Trapezoidal,
            &[
                amplitude, "2", "0.1", "0.2", "0.3", "0.4", "0.5", "0.6", "0.7",
            ],
        ),
        (Sine, &[amplitude, "500", "-45"]),
        (Square, &[amplitude, "50", "0.001"]),
        (Triangle, &[amplitude, "50"]),
        (Cosine, &[amplitude, "55", "45"]),
    ];
    for (name, tag, label, modern) in [
        ("analog/current.tsc", 0x0210, "Ig, ", Some(false)),
        ("analog/filter.tsc", 0x0211, "Vin", Some(true)),
        ("analog/resistive.tsc", 0x0211, "VG1", None),
    ] {
        let bytes = example(name);
        let document = decode(&bytes).unwrap();
        let part = document
            .parts()
            .iter()
            .find(|part| part.label == label)
            .unwrap();
        let id = part.id;
        let bias = part.value.clone();
        let initial = part.native_generator_signal().unwrap();
        let original_records = decode_container(&bytes).unwrap().records;
        let (index, record) = original_records
            .iter()
            .enumerate()
            .find(|(_, record)| {
                record.tag == tag
                    && component_label(record.version, &record.data).unwrap().0 == label
            })
            .unwrap();
        if let Some(modern) = modern {
            assert_eq!(record.version >= 0x43, modern, "{name}");
        }
        let mut sheet = Sheet::holding(document);
        assert!(
            sheet
                .set_properties_with_signal(id, label.into(), bias.clone(), Some(&initial))
                .unwrap()
        );
        assert!(!sheet.can_undo());
        assert_eq!(checked::encode(sheet.document()).unwrap().0, bytes);

        for (kind, fields) in cases {
            let signal = GeneratorSignal {
                kind,
                values: fields.iter().copied().map(str::to_owned).collect(),
            };
            assert!(
                sheet
                    .set_properties_with_signal(id, label.into(), bias.clone(), Some(&signal))
                    .unwrap()
            );
            let (encoded, _) = checked::encode(sheet.document()).unwrap();
            let reopened = decode(&encoded).unwrap();
            let part = reopened
                .parts()
                .iter()
                .find(|part| part.label == label)
                .unwrap();
            assert_eq!(part.native_generator_signal(), Some(signal), "{name}");
            assert_eq!(part.value, bias, "{name}");
            let records = decode_container(&encoded).unwrap().records;
            assert_signal_record_edit(record, &records[index], amplitude.parse().unwrap());
            if name == "analog/resistive.tsc" {
                let Some(Ok(NativeLinearModel::Generator(model))) = &part.native_linear_model
                else {
                    panic!("expected voltage generator model");
                };
                assert_eq!(
                    model.resistance().map(f64::to_bits),
                    Some(100.0_f64.to_bits()),
                );
            }
            sheet.undo();
            assert_eq!(checked::encode(sheet.document()).unwrap().0, bytes);
            sheet.redo();
            assert_eq!(checked::encode(sheet.document()).unwrap().0, encoded);
            sheet.undo();
        }
    }
}

fn assert_signal_record_edit(
    original: &super::NativeRecord,
    changed: &super::NativeRecord,
    amplitude: f64,
) {
    let before = generator_record_signal_range(original);
    let after = generator_record_signal_range(changed);
    assert_eq!(after.start, before.start);
    assert_eq!(&changed.data[..after.start], &original.data[..before.start]);
    assert_eq!(&changed.data[after.end..], &original.data[before.end..]);
    assert_eq!(
        &changed.data[after.start + 1..after.start + 9],
        &amplitude.to_le_bytes()
    );
}

fn generator_record_signal_range(record: &super::NativeRecord) -> std::ops::Range<usize> {
    let (_, after_label) = component_label(record.version, &record.data).unwrap();
    let range =
        sources::editable_signal_range(record.tag, record.version, &record.data[after_label..])
            .unwrap();
    after_label + range.start..after_label + range.end
}

#[test]
fn empty_native_signal_program_allows_dc_but_reports_the_source_for_transient() {
    use crate::spice_netlist::{Analysis, native_operating_point, native_transient};
    use crate::symbol_library::SymbolLibrary;

    let mut container = decode_container(&example("analog/pulse-load.tsc")).unwrap();
    let record = container
        .records
        .iter_mut()
        .find(|r| r.tag == 0x0211)
        .unwrap();
    let range = generator_record_signal_range(record);
    // Code 8 has a counted line table and 16 bytes of preview parameters.
    let mut signal = [0; 21];
    signal[0] = 8;
    record.data.splice(range, signal);
    let bytes = encode_container(&container).unwrap();
    let doc =
        crate::schematic_file::decode_with_symbols(&bytes, Some(&mut SymbolLibrary::at(None)))
            .unwrap();
    let dc = native_operating_point(&doc, "Bias only").unwrap();
    assert!(dc.lines.iter().any(|line| line.starts_with("V_Source ")));
    let analysis = Analysis::Transient {
        step: "1u".into(),
        stop: "20u".into(),
        start: "0".into(),
    };
    let error = native_transient(&doc, "Missing program", analysis).unwrap_err();
    assert!(
        error.contains("V_Source:") && error.contains("Signal(t)"),
        "{error}"
    );
    assert_eq!(checked::encode(&doc).unwrap().0, bytes);
}

#[test]
fn synthetic_dc_sources_read_their_binary_value_and_body_direction() {
    for (name, kind, value, rotation) in [
        ("analog/current.tsc", "VS", "5", Rotation::Half),
        (DIVIDER, "VS", "10", Rotation::Quarter),
        (POWER, "IS", "2", Rotation::ThreeQuarters),
    ] {
        let document = decode(&example(name)).unwrap();
        let part = document
            .parts()
            .iter()
            .find(|part| part.kind == kind)
            .unwrap();
        assert_eq!(part.rotation, rotation, "{name}");
        assert_eq!(part.value, value, "{name}");
        let NativeLinearModel::DcSource(model) =
            part.native_linear_model.as_ref().unwrap().as_ref().unwrap()
        else {
            panic!("expected a DC model for {name}");
        };
        assert_eq!(
            model.value(value).unwrap().to_bits(),
            value.parse::<f64>().unwrap().to_bits()
        );
        assert_eq!(model.value("0").unwrap().to_bits(), 0.0_f64.to_bits());
        assert!(model.value("Gain").is_err());
        assert!(model.resistance().is_none());
    }
}

#[test]
fn native_dc_source_without_installed_pins_reports_missing_polarity() {
    let document = decode(&example(DIVIDER)).unwrap();
    let deck = crate::spice_netlist::of(&document, "DC source without pins");
    assert!(
        deck.wanting
            .iter()
            .any(|reason| reason.starts_with("VS1:") && reason.contains("polarity"))
    );
    assert!(deck.lines.iter().all(|line| !line.starts_with("VS1 ")));
}

#[test]
fn native_disabled_sources_and_passives_are_refused_by_component_name() {
    let bytes = example("analog/active.tsc");
    let active = decode(&bytes).unwrap();
    assert!(
        active
            .parts()
            .iter()
            .filter_map(|part| part.native_linear_model.as_ref())
            .all(Result::is_ok)
    );

    let mut container = decode_container(&bytes).unwrap();
    for (tag, activation_at) in [(0x020f, 100), (0x020a, 104)] {
        let record = container
            .records
            .iter_mut()
            .find(|record| record.tag == tag)
            .unwrap();
        assert_eq!(record.version, 0x47);
        let (_, label_end) = component_label(record.version, &record.data).unwrap();
        let at = label_end + activation_at;
        // The activation flag precedes the empty UTF-16 metadata field.
        assert_eq!(&record.data[at..at + 6], &[0, 0, 0, 0, 0, 1]);
        record.data[at] = 1;
    }

    let inactive = decode(&encode_container(&container).unwrap()).unwrap();
    let deck = crate::spice_netlist::of(&inactive, "Deactivated components");
    for name in ["Vs", "R2"] {
        assert!(deck.wanting.contains(&format!(
            "{name}: its saved component activation is disabled"
        )));
    }
}

#[test]
fn native_dc_value_and_pose_save_in_their_own_fields() {
    let bytes = example(DIVIDER);
    let original = decode_container(&bytes).unwrap();
    let before = original
        .records
        .iter()
        .find(|record| record.tag == 0x020f)
        .unwrap();
    let mut sheet = Sheet::holding(decode(&bytes).unwrap());
    let source = sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.kind == "VS")
        .unwrap()
        .id;
    sheet.select(source, false);
    sheet.move_selection(2, -3);
    sheet.rotate_selection(true);
    sheet.mirror_selection();
    sheet.set_value(source, "-2.25");
    let (encoded, _) = checked::encode(sheet.document()).unwrap();
    let saved = decode_container(&encoded).unwrap();
    let after = saved
        .records
        .iter()
        .find(|record| record.tag == 0x020f)
        .unwrap();
    let (_, label_end) = component_label(before.version, &before.data).unwrap();
    assert_eq!(before.data[8], 3);
    assert_eq!(after.data[8], before.data[8]);
    assert_eq!(&before.data[label_end..label_end + 2], &[3, 0]);
    assert_eq!(&after.data[label_end..label_end + 2], &[2, 1]);
    let value_at = label_end + 97;
    assert_eq!(
        &before.data[value_at..value_at + 8],
        &10.0_f64.to_le_bytes()
    );
    assert_eq!(
        &after.data[value_at..value_at + 8],
        &(-2.25_f64).to_le_bytes()
    );
    assert_eq!(&after.data[value_at + 8..value_at + 16], b"\x06\0-2.25\0");
    assert_eq!(&before.data[value_at + 13..], &after.data[value_at + 16..]);

    let reopened = decode(&encoded).unwrap();
    let part = reopened
        .parts()
        .iter()
        .find(|part| part.kind == "VS")
        .unwrap();
    assert_eq!(part.at, Point::new(12, 12));
    assert_eq!(part.rotation, Rotation::Half);
    assert!(part.mirrored);
    assert_eq!(part.value, "-2.25");

    sheet.set_value(source, "MyDcGain");
    assert!(
        matches!(crate::schematic_file::validate_write(&sheet), Err(Error::NativeValueExpression(reason)) if reason.contains("MyDcGain"))
    );
}

#[test]
fn native_internal_resistance_and_fault_are_recognized_from_separate_fields() {
    let voltage = decode_container(&example(DIVIDER)).unwrap();
    let voltage = voltage
        .records
        .iter()
        .find(|record| record.tag == 0x020f)
        .unwrap();
    let (_, after_label) = component_label(voltage.version, &voltage.data).unwrap();
    let data = &voltage.data[after_label..];
    let mut changed = data.to_vec();
    let resistance_at = 97 + 8 + 5 + 1;
    changed[resistance_at..resistance_at + 8].copy_from_slice(&1.0_f64.to_le_bytes());
    changed[resistance_at + 10] = b'1';
    let model = sources::read_model(voltage.tag, voltage.version, &changed).unwrap();
    assert_eq!(model.resistance(), Some(1.0));
    *changed.last_mut().unwrap() = 1;
    let open = sources::read_model(voltage.tag, voltage.version, &changed).unwrap();
    assert_eq!(open.fault(), ComponentFault::Open);
    assert_eq!(open.resistance(), Some(1.0));
    *changed.last_mut().unwrap() = 0xff;
    assert!(
        sources::read_model(voltage.tag, voltage.version, &changed)
            .unwrap_err()
            .contains("fault state")
    );

    let current = decode_container(&example(POWER)).unwrap();
    let current = current
        .records
        .iter()
        .find(|record| record.tag == 0x020e)
        .unwrap();
    let (_, after_label) = component_label(current.version, &current.data).unwrap();
    let mut changed = current.data[after_label..].to_vec();
    let resistance_at = 98 + 8 + 1;
    changed[resistance_at..resistance_at + 8].copy_from_slice(&20.0_f64.to_le_bytes());
    changed[resistance_at + 8] = 0;
    let model = sources::read_model(current.tag, current.version, &changed).unwrap();
    assert_eq!(model.resistance(), Some(20.0));
}

#[test]
fn native_probe_and_ic_body_rotation_is_independent_of_the_caption() {
    for (name, tag, label, rotation, mirror) in [
        ("current-1", 0x0223, "Id1", Rotation::Quarter, false),
        ("opamp-pads", 0x0222, "Vout", Rotation::ThreeQuarters, false),
        ("ripple", 0x05eb, "", Rotation::ThreeQuarters, false),
        ("synchronous", 0x05eb, "", Rotation::Quarter, false),
        ("synchronous", 0x05f7, "F1", Rotation::None, false),
        ("flip-flops", 0x05f0, "", Rotation::None, false),
        ("shift-macro", 0x05f8, "D1", Rotation::None, false),
        ("shift-macro", 0x2b03, "U1", Rotation::ThreeQuarters, false),
        ("gates", 0x2b01, "A", Rotation::None, false),
        ("indicators", 0x0662, "L1", Rotation::None, false),
        ("mirrored-opamp", 0x0256, "", Rotation::Half, true),
    ] {
        let bytes = example(&format!("digital/{name}.tsc"));
        let document = decode(&bytes).unwrap();
        let id = document
            .parts()
            .iter()
            .find(|p| {
                p.label == label
                    && document.native_component_class(p.id) == Some(tag)
                    && (tag != 0x05eb
                        || matches!(p.at, Point { x: 24, y: 37 } | Point { x: 26, y: 21 }))
            })
            .unwrap()
            .id;
        let pose = |doc: &crate::schematic_document::Document| {
            let part = doc.parts().iter().find(|p| p.id == id).unwrap();
            (part.rotation, part.mirrored)
        };
        assert_eq!(pose(&document), (rotation, mirror), "{name}");
        assert_eq!(checked::encode(&document).unwrap().0, bytes, "{name}");
        let mut sheet = Sheet::holding(document);
        sheet.select(id, false);
        sheet.rotate_selection(true);
        sheet.mirror_selection();
        let edited = pose(sheet.document());
        assert_ne!(edited.0, rotation);
        assert_ne!(edited.1, mirror);
        let saved = checked::encode(sheet.document()).unwrap().0;
        assert_eq!(pose(&decode(&saved).unwrap()), edited);
        assert_eq!(
            caption_directions(&bytes, tag),
            caption_directions(&saved, tag),
            "{name}"
        );
    }
}

fn caption_directions(data: &[u8], tag: u16) -> Vec<u8> {
    decode_container(data)
        .unwrap()
        .records
        .iter()
        .filter(|r| r.tag == tag)
        .map(|r| r.data[8])
        .collect()
}
