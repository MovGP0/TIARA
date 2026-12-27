use super::*;

use tiara_circuit::schematic_document::virtual_connections::ConnectionEnd;

mod counter;
mod coupling;
mod modulation;
mod sync_output;
mod timing;

// Both outputs are physically loaded. Route them via the placed symbol's
// labels so a swapped polarity, pin or channel cannot pass by construction.
fn placed() -> Result<(Client, Value, Value), String> {
    let mut workspace = Workspace::default();
    workspace.new_document(false);
    let editor = workspace.active_mut();
    let pairs = place_generator(editor, 0)?;
    let owner = editor.interactive_owner();
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let status = client.start(&owner, &json!({"type":"waveform"}))?;
    Ok((client, status, pairs))
}

fn place_generator(editor: &mut crate::editor::Editor, shift: i32) -> Result<Value, String> {
    let placed = editor.edit(crate::editor::Edit::Place {
        kind: "FunctionGenerator".into(),
        at: Point::new(30 + shift, 30),
    })?;
    let part = placed.parts.last().ok_or("Missing generator")?;
    let mut pairs = Vec::new();
    for (number, x, resistance) in [(1, 10 + shift, "50"), (2, 45 + shift, "100")] {
        editor
            .sheet
            .place_pinned_with_value("R", Point::new(x, 10), definition("R").0, resistance);
        editor
            .sheet
            .place_pinned_with_value("GND", Point::new(x + 8, 10), definition("GND").0, "");
        let mut leads = Vec::new();
        for (dir, sign) in [(-1, "+"), (1, "-")] {
            let id = editor
                .sheet
                .draw_wire(
                    Point::new(x + dir * 3, 10),
                    Point::new(x + dir * 8, 10),
                    WireKind::Wire,
                )
                .ok_or("Missing load wire")?;
            let name = format!("CH{number}{sign}");
            editor.sheet.set_virtual_label(
                ConnectionEnd { id, pin: None },
                &format!("{}:{name}", part.label),
            )?;
            leads.push(json!({"type":"pin","value":{"part":part.id,"name":name}}));
        }
        pairs.push(json!({"number":number,"port":{"type":"voltage","leads":leads}}));
    }
    Ok(json!(pairs))
}

fn program(client: &Client, status: &Value, value: &Value) -> Result<Value, String> {
    let id = &status["status"]["devices"][0]["instance"];
    control(
        client,
        status,
        id,
        &json!({"entry":{"channel":1,"value":value}}),
    )
}

fn measure(
    client: &Client,
    status: &Value,
    channels: &Value,
    ticks: &[u64],
) -> Result<Vec<[f64; 2]>, String> {
    let probe = client.send(&json!({"type":"add","target":target(status),"channels":channels}))?;
    let reply = client.send(&json!({"type":"read","target":target(&probe),"ticks":ticks}))?;
    samples(&reply, &probe["added"], ticks)
}

fn samples(reply: &Value, instance: &Value, ticks: &[u64]) -> Result<Vec<[f64; 2]>, String> {
    let frames = reply["frames"].as_array().ok_or("Missing frames")?;
    assert_eq!(frames.len(), ticks.len());
    frames
        .iter()
        .zip(ticks)
        .map(|(frame, tick)| {
            assert_eq!(frame["atPs"], *tick);
            let sample = |channel: u16| {
                frame["readings"]
                    .as_array()?
                    .iter()
                    .find(|r| &r["instance"] == instance && r["channel"] == channel)?["volts"]
                    .as_f64()
            };
            Ok([
                sample(1).ok_or("Missing CH1")?,
                sample(2).ok_or("Missing CH2")?,
            ])
        })
        .collect()
}

fn near(value: &Value, expected: f64) -> Result<(), String> {
    let actual = value.as_f64().ok_or("Expected numeric generator value")?;
    assert!((actual - expected).abs() < 1e-9, "{actual} vs {expected}");
    Ok(())
}

#[test]
fn ipc_generator_pulse_width_is_measured_between_half_height_crossings() -> Result<(), String> {
    let (client, start, channels) = placed()?;
    let mut settings = Settings::default();
    let ch = &mut settings.channels[0];
    ch.shape = Shape::Pulse;
    ch.load_ohms = Some(50.);
    ch.frequency_hz = 100_000.;
    ch.offset_volts = 0.5;
    ch.rise_seconds = 400e-9;
    ch.fall_seconds = 800e-9;
    let added = add(&client, &start, &channels, &settings)?;
    let id = &added["added"];
    let result = program(&client, &added, &json!({"widthSeconds":2e-6}))?;
    near(
        &generator(&result)["settings"]["channels"][0]["dutyPercent"],
        20.,
    )?;
    let mut invalid = generator(&result)["settings"].clone();
    invalid["channels"][0]["fallSeconds"] = json!(1.26e-6);
    assert!(control(&client, &result, id, &json!({"settings":invalid})).is_err());
    let live = control(&client, &result, id, &enable(1))?;
    let preview = &generator(&live)["preview"][0];
    let times = preview["timesSeconds"]
        .as_array()
        .ok_or("Missing pulse times")?;
    let ticks = [
        0_u32, 50_000, 250_000, 450_000, 500_000, 1_750_000, 1_850_000, 2_250_000, 2_650_000,
        2_750_000,
    ];
    let volts = measure(&client, &live, &channels, &ticks.map(u64::from))?;
    for ((tick, v), expected) in ticks
        .into_iter()
        .zip(volts)
        .zip([0., 0.1, 0.5, 0.9, 1., 1., 0.9, 0.5, 0.1, 0.])
    {
        let i = times
            .iter()
            .position(|t| {
                t.as_f64()
                    .is_some_and(|s| f64::from(tick).mul_add(-1e-12, s).abs() < 1e-15)
            })
            .ok_or("Missing preview threshold")?;
        near(&preview["volts"][i], expected)?;
        assert!((v[0] - expected).abs() < 1e-8, "{tick}: {v:?}");
        assert!(v[1].abs() < 1e-10);
    }
    Ok(())
}

#[test]
fn ipc_generator_linked_entries_preserve_a_matched_output() -> Result<(), String> {
    for (shape, rms) in [(Shape::Sine, 2_f64.sqrt()), (Shape::Square, 2.)] {
        let (client, start, channels) = placed()?;
        let mut settings = Settings::default();
        settings.channels[0].shape = shape;
        settings.channels[0].load_ohms = Some(50.);
        let added = add(&client, &start, &channels, &settings)?;
        let id = &added["added"];
        let mut result = program(&client, &added, &json!({"periodSeconds":0.0005}))?;
        for entry in [json!({"highVolts":2.5}), json!({"lowVolts":-1.5})] {
            result = program(&client, &result, &entry)?;
        }
        let dbm = 10. * (rms * rms / 50. * 1000.).log10();
        near(&generator(&result)["rmsVolts"][0], rms)?;
        near(&generator(&result)["dbm"][0], dbm)?;
        assert!(generator(&result)["dbm"][1].is_null());
        for channel in [0, 2, 3] {
            assert!(
                control(
                    &client,
                    &result,
                    id,
                    &json!({"entry":{"channel":channel,"value":{"dbm":0}}})
                )
                .is_err()
            );
        }
        assert!(program(&client, &result, &json!({"lowVolts":3.0})).is_err());
        for entry in [json!({"rmsVolts":rms}), json!({"dbm":dbm})] {
            result = program(&client, &result, &entry)?;
            let ch = &generator(&result)["settings"]["channels"];
            near(&ch[0]["amplitudeVpp"], 4.)?;
            near(&ch[0]["offsetVolts"], 0.5)?;
            near(&ch[0]["frequencyHz"], 2000.)?;
            assert_eq!(ch[1], generator(&added)["settings"]["channels"][1]);
        }
        let live = control(&client, &result, id, &enable(1))?;
        let v = measure(&client, &live, &channels, &[125_000_000, 375_000_000])?;
        assert!((v[0][0] - 2.5).abs() < 1e-8 && (v[1][0] + 1.5).abs() < 1e-8);
    }
    Ok(())
}

#[test]
fn ipc_generator_arbitrary_holds_points_and_repeats_on_its_sample_clock() -> Result<(), String> {
    let (client, start, channels) = placed()?;
    let mut settings = Settings::default();
    let ch = &mut settings.channels[0];
    ch.shape = Shape::Arbitrary;
    ch.sample_rate_hz = Some(2e6);
    ch.amplitude_vpp = 2.;
    ch.load_ohms = Some(50.);
    let table = [0.25, -0.5, 1., -1., 0.75, -0.25, 0.5, 0.];
    ch.samples = table.to_vec();
    let added = add(&client, &start, &channels, &settings)?;
    let id = &added["added"];
    assert!(program(&client, &added, &json!({"periodSeconds":0.001})).is_err());
    let live = control(&client, &added, id, &enable(1))?;
    near(&generator(&live)["preview"][0]["durationSeconds"], 8e-6)?;
    let ticks: Vec<_> = (0_u64..=8)
        .flat_map(|i| [i * 500_000, (i + 1) * 500_000 - 1])
        .collect();
    let frames = measure(&client, &live, &channels, &ticks)?;
    for (i, sample) in frames.iter().enumerate() {
        let expected = table[(i / 2) % table.len()];
        assert!(
            (sample[0] - expected).abs() < 1e-8,
            "{} ps: {sample:?} vs {expected}",
            ticks[i]
        );
    }
    Ok(())
}

#[test]
fn ipc_generator_table_capacity_depends_on_clock_mode() -> Result<(), String> {
    let (client, start, channels) = placed()?;
    let mut settings = Settings::default();
    settings.channels[0].shape = Shape::Arbitrary;
    settings.channels[0].samples = vec![0.; 8192];
    let added = add(&client, &start, &channels, &settings)?;
    let id = &added["added"];
    let send =
        |status: &Value, cfg: &Settings| control(&client, status, id, &json!({"settings":cfg}));
    settings.channels[0].samples.push(1.);
    assert!(send(&added, &settings).is_err());
    settings.channels[0].sample_rate_hz = Some(60e6);
    settings.channels[0].samples.resize(16384, -0.25);
    let full = send(&added, &settings)?;
    let samples = generator(&full)["settings"]["channels"][0]["samples"]
        .as_array()
        .ok_or("Missing samples")?;
    assert_eq!(samples.len(), 16384);
    assert_eq!(samples[8192], 1.);
    assert_eq!(samples[16383], -0.25);
    settings.channels[0].samples.push(1.);
    assert!(send(&full, &settings).is_err());
    settings.channels[0].samples.pop();
    settings.channels[0].sample_rate_hz = Some(60_000_001.);
    assert!(send(&full, &settings).is_err());
    Ok(())
}

#[test]
fn ipc_generator_meter_uses_playback_rate_instead_of_inactive_frequency() -> Result<(), String> {
    let (client, start, channels) = placed()?;
    let mut settings = Settings::default();
    let ch = &mut settings.channels[0];
    ch.shape = Shape::Arbitrary;
    ch.frequency_hz = 2000.;
    ch.sample_rate_hz = Some(8000.);
    ch.samples = vec![1., 1., 1., 1., -1., -1., -1., -1.];
    ch.amplitude_vpp = 2.;
    ch.load_ohms = Some(50.);
    let added = add(&client, &start, &channels, &settings)?;
    let live = control(&client, &added, &added["added"], &enable(1))?;
    let meter = client.send(&json!({"type":"addMeter","target":target(&live),"channels":[channels[0]],"settings":{"mode":"acVolts"}}))?;
    let reading = client
        .send(&json!({"type":"acquire","target":target(&meter),"instance":meter["added"]}))?;
    let load = (1.0_f64 / 50.0 + 1.0 / 1e6).recip();
    near(
        &reading["status"]["devices"][1]["meter"]["reading"]["value"],
        2. * load / (50. + load),
    )
}

#[test]
fn ipc_generator_harmonic_and_noise_independent_across_two_loaded_ports() -> Result<(), String> {
    use tiara_instrument_waveform_generator::Selection;
    let (client, start, channels) = placed()?;
    let mut settings = Settings::default();
    let [a, b] = &mut settings.channels;
    a.shape = Shape::Harmonic;
    a.frequency_hz = 1e6;
    a.harmonics.selection = Selection::Custom;
    a.harmonics.orders[0].enabled = true;
    a.harmonics.orders[0].amplitude_vpp = 0.4;
    a.harmonics.orders[0].phase_degrees = 90.;
    b.shape = Shape::Noise;
    b.noise_seed = 47;
    let added = add(&client, &start, &channels, &settings)?;
    let id = &added["added"];
    let first = control(&client, &added, id, &enable(1))?;
    settings.channels[0].frequency_hz = 4e6;
    settings.channels[0].harmonics.orders[6].enabled = true;
    assert!(control(&client, &first, id, &json!({"settings":settings})).is_err());
    let both = control(&client, &first, id, &enable(2))?;
    assert_eq!(
        generator(&both)["preview"][0],
        generator(&added)["preview"][0]
    );
    let noise = &generator(&both)["preview"][1]["volts"];
    assert!(generator(&both)["rmsVolts"][1].is_null());
    let ticks: Vec<_> = (0..100).map(|i| i * 20_000).collect();
    let readings = measure(&client, &both, &channels, &ticks)?;
    let mut peak = 0.0_f64;
    for (i, row) in (0_u32..).zip(&readings) {
        let phase = std::f64::consts::TAU * f64::from(i) / 50.;
        // The 50 Ω load halves both open-circuit peaks.
        let expected = 0.25_f64.mul_add(phase.sin(), 0.1 * (2. * phase).cos());
        assert!((row[0] - expected).abs() < 1e-9, "{i}: {row:?}");
        near(&noise[i as usize], row[1] * 1.5)?;
        peak = peak.max(row[1].abs());
    }
    assert!(peak > 0.2 && peak <= 1. / 3.);
    Ok(())
}

#[test]
fn ipc_generator_sparse_point_clock_keeps_capacitor_uncharged_until_the_step() -> Result<(), String>
{
    let (client, start, channels) = loads(true)?;
    let mut settings = Settings::default();
    let wave = &mut settings.channels[0];
    wave.shape = Shape::Arbitrary;
    wave.sample_rate_hz = Some(8000.);
    wave.samples = vec![0., 1., 0., 0., 0., 0., 0., 0.];
    wave.amplitude_vpp = 2.;
    let added = add(&client, &start, &json!([channels[0]]), &settings)?;
    let live = control(&client, &added, &added["added"], &enable(1))?;
    let probe =
        client.send(&json!({"type":"add","target":target(&live),"channels":[channels[1]]}))?;
    // Only request the instant the input goes high. Without an intermediate
    // hold the solver would start charging during the preceding 125 µs.
    let response =
        client.send(&json!({"type":"read","target":target(&probe),"ticks":[125_000_000]}))?;
    let frames = response["frames"].as_array().ok_or("Missing samples")?;
    assert_eq!(frames.len(), 1);
    let output = frames[0]["readings"]
        .as_array()
        .ok_or("Missing probes")?
        .iter()
        .find(|r| r["instance"] == probe["added"])
        .ok_or("Missing RC voltage")?;
    // At most one tick of current through 950 Ω + 50 Ω into 1 µF.
    let bound = 1e-12 / ((950. + 50.) * 1e-6);
    let volts = output["volts"].as_f64().ok_or("Missing RC voltage")?;
    assert!(volts.abs() <= bound * 1.01, "premature charge of {volts} V");
    Ok(())
}
