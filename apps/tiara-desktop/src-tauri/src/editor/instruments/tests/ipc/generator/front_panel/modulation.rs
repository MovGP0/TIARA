//! Exercise the public JSON command and actual loaded schematics, including
//! voltage samples on both sides of an external clock boundary.
use super::*;

fn carrier(hz: f64, ohms: f64) -> Value {
    let mut c = json!(Settings::default().channels[0]);
    c["loadOhms"] = json!(ohms);
    c["amplitudeVpp"] = json!(2.);
    c["frequencyHz"] = json!(hz);
    c
}

fn external(hz: f64, ohms: f64, kind: &str, rate: f64) -> Value {
    let mut c = carrier(hz, ohms);
    c["mode"] = json!("modulation");
    let m = &mut c["modulation"];
    m["kind"] = json!(kind);
    m["source"] = json!("external");
    m["externalRateHz"] = json!(rate);
    c
}

fn start_pair(
    client: &Client,
    status: &Value,
    channels: &Value,
    a: &Value,
    b: &Value,
) -> Result<Value, String> {
    let added = client.send(&json!({"type":"addGenerator","target":target(status),"settings":{"channels":[a,b]},"channels":channels}))?;
    let id = &added["added"];
    let live = control(client, &added, id, &enable(1))?;
    control(client, &live, id, &enable(2))
}

fn set_first(client: &Client, status: &Value, wave: &Value) -> Result<Value, String> {
    let mut settings = generator(status)["settings"].clone();
    settings["channels"][0] = wave.clone();
    control(
        client,
        status,
        &status["status"]["devices"][0]["instance"],
        &json!({"settings":settings}),
    )
}

fn check(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-7,
        "{actual} V vs {expected} V"
    );
}

#[test]
fn ipc_generator_external_am_and_pm_sample_signed_volts_on_the_same_clock() -> Result<(), String> {
    let (client, start, channels) = placed()?;
    let mut am = external(4000., 50., "am", 4000.);
    am["phaseDegrees"] = json!(90.);
    am["modulation"]["depthPercent"] = json!(80.);
    let mut pm = external(4000., 100., "pm", 4000.);
    pm["modulation"]["deviationDegrees"] = json!(90.);
    for wave in [&mut am, &mut pm] {
        wave["modulation"]["externalVolts"] = json!([-5., 0., 5., 2.5]);
    }
    let live = start_pair(&client, &start, &channels, &am, &pm)?;
    assert_eq!(generator(&live)["enabled"], json!([true, true]));
    let mut invalid = am.clone();
    invalid["modulation"]["externalVolts"] = json!([-5.01, 0.]);
    assert!(set_first(&client, &live, &invalid).is_err());
    let readings = measure(
        &client,
        &live,
        &channels,
        &[0, 250_000_000, 500_000_000, 750_000_000, 1_000_000_000],
    )?;
    for (row, signal) in readings.iter().zip([-1.0_f64, 0., 1., 0.5, -1.]) {
        check(row[0], signal.mul_add(0.4, 0.5));
        check(row[1], (signal * std::f64::consts::FRAC_PI_2).sin());
    }
    Ok(())
}

#[test]
fn ipc_generator_fm_integrates_history_instead_of_multiplying_instantaneous_frequency()
-> Result<(), String> {
    let (client, start, channels) = placed()?;
    let mut fm = external(2000., 50., "fm", 4000.);
    fm["modulation"]["deviationHz"] = json!(1000.);
    fm["modulation"]["externalVolts"] = json!([5., -5.]);
    let mut keyed = external(1000., 100., "fsk", 4000.);
    keyed["modulation"]["hopHz"] = json!(3000.);
    keyed["modulation"]["bits"] = json!([false, true]);
    keyed["modulation"]["inverted"] = json!(true);
    let live = start_pair(&client, &start, &channels, &fm, &keyed)?;
    let mut invalid = fm.clone();
    invalid["modulation"]["deviationHz"] = json!(2001.);
    assert!(set_first(&client, &live, &invalid).is_err());
    let samples = measure(
        &client,
        &live,
        &channels,
        &[
            0,
            125_000_000,
            250_000_000,
            375_000_000,
            500_000_000,
            750_000_000,
        ],
    )?;
    // 3 kHz for 250 µs advances 3/4 cycle, then 1 kHz for the next quarter.
    for (row, cycles) in samples.iter().zip([0., 0.375, 0.75, 0.875, 1., 1.75]) {
        let v = (std::f64::consts::TAU * cycles).sin();
        check(row[0], v);
        check(row[1], v);
    }
    Ok(())
}

#[test]
fn ipc_generator_key_transitions_are_exact_and_polarity_is_per_channel() -> Result<(), String> {
    let (client, start, channels) = placed()?;
    let mut ask = external(1000., 50., "ask", 4000.);
    ask["modulation"]["source"] = json!("internal");
    ask["modulation"]["rateHz"] = json!(2000.);
    ask["modulation"]["alternateVpp"] = json!(0.5);
    let mut psk = external(1000., 100., "psk", 4000.);
    psk["modulation"]["bits"] = json!([true, false, false, true]);
    psk["modulation"]["inverted"] = json!(true);
    psk["modulation"]["alternateDegrees"] = json!(180.);
    let live = start_pair(&client, &start, &channels, &ask, &psk)?;
    let mut invalid = ask.clone();
    invalid["shape"] = json!("pulse");
    assert!(set_first(&client, &live, &invalid).is_err());
    let result = measure(
        &client,
        &live,
        &channels,
        &[249_999_999, 250_000_000, 749_999_999, 750_000_000],
    )?;
    for (row, expected) in result
        .iter()
        .zip([[0.25, 1.], [1., -1.], [-0.25, 1.], [-1., -1.]])
    {
        check(row[0], expected[0]);
        check(row[1], expected[1]);
    }
    Ok(())
}

#[test]
fn ipc_generator_pwm_latches_width_per_period_and_keeps_half_height_timing() -> Result<(), String> {
    let (client, start, channels) = placed()?;
    let mut wave = external(1000., 50., "pwm", 1000.);
    wave["shape"] = json!("pulse");
    wave["riseSeconds"] = json!(80e-9);
    wave["fallSeconds"] = json!(80e-9);
    wave["modulation"]["externalVolts"] = json!([5., -5.]);
    wave["modulation"]["widthDeviationSeconds"] = json!(100e-6);
    let live = start_pair(&client, &start, &channels, &wave, &carrier(1000., 100.))?;
    for (key, value) in [("shape", json!("square")), ("dutyPercent", json!(5.))] {
        let mut invalid = wave.clone();
        invalid[key] = value;
        assert!(set_first(&client, &live, &invalid).is_err());
    }
    // Both rising crossings are 50 ns into the cycle. The two widths
    // are 600 µs and 400 µs, while CH2 remains an independent 1 kHz sine.
    let ticks = [50_u32, 500_050, 600_050, 1_000_050, 1_400_050, 1_500_050];
    let times = generator(&live)["preview"][0]["timesSeconds"]
        .as_array()
        .ok_or("Missing PWM timeline")?;
    let result = measure(
        &client,
        &live,
        &channels,
        &ticks.map(|t| u64::from(t) * 1000),
    )?;
    for ((tick, row), expected) in ticks.into_iter().zip(result).zip([0., 1., 0., 0., 0., -1.]) {
        check(row[0], expected);
        let t = f64::from(tick) * 1e-9;
        let time = times
            .iter()
            .position(|v| v.as_f64().is_some_and(|s| (s - t).abs() < 1e-14));
        if expected == 0. {
            near(
                &generator(&live)["preview"][0]["volts"][time.ok_or("Missing 50% crossing")?],
                expected,
            )?;
        }
        check(row[1], (std::f64::consts::TAU * 1000. * t).sin());
    }
    Ok(())
}

#[test]
fn ipc_generator_sum_combines_two_tones_before_loading_and_clipping() -> Result<(), String> {
    let (client, start, channels) = placed()?;
    let mut a = carrier(2000., 50.);
    a["sum"] = json!({"enabled":true, "source":"sine", "frequencyHz":3000., "ratioPercent":50.});
    let mut b = a.clone();
    b["sum"]["enabled"] = json!(false);
    b["loadOhms"] = json!(100.);
    let live = start_pair(&client, &start, &channels, &a, &b)?;
    let mut invalid = a.clone();
    invalid["shape"] = json!("noise");
    assert!(set_first(&client, &live, &invalid).is_err());
    invalid = a.clone();
    invalid["sum"]["ratioPercent"] = json!(100.01);
    assert!(set_first(&client, &live, &invalid).is_err());
    let mut over = a.clone();
    over["amplitudeVpp"] = json!(9.);
    let clipped = set_first(&client, &live, &over)?;
    assert_eq!(generator(&clipped)["preview"][0]["clipped"], true);
    let restored = set_first(&client, &clipped, &a)?;
    let off = set_first(&client, &restored, &b)?;
    assert_eq!(generator(&off)["preview"][0], generator(&off)["preview"][1]);
    let both = set_first(&client, &off, &a)?;
    let ticks: Vec<_> = (0_u32..64).map(|i| u64::from(i) * 15_625_000).collect();
    let result = measure(&client, &both, &channels, &ticks)?;
    for (i, row) in (0_u32..).zip(result) {
        let phase = std::f64::consts::TAU * f64::from(i) / 64.;
        let fundamental = (2. * phase).sin();
        check(row[0], 0.5_f64.mul_add((3. * phase).sin(), fundamental));
        check(row[1], fundamental);
    }
    Ok(())
}

#[test]
fn ipc_generator_meter_covers_coherent_tone_and_envelope_periods() -> Result<(), String> {
    // At 2 kHz + 3 kHz a single carrier cycle is only half the joint period.
    // The second case is 100% AM of a 4 kHz sine by a 1 kHz sine.
    for summed in [true, false] {
        let (client, start, channels) = placed()?;
        let mut wave = carrier(if summed { 2000. } else { 4000. }, 50.);
        let peaks: &[f64] = if summed {
            wave["sum"] =
                json!({"enabled":true, "source":"sine", "frequencyHz":3000., "ratioPercent":50.});
            &[1., 0.5]
        } else {
            wave["mode"] = json!("modulation");
            wave["modulation"]["rateHz"] = json!(1000.);
            // Peak amplitudes are 1/2 for the carrier and 1/4 per sideband.
            &[0.5, 0.25, 0.25]
        };
        let variance = peaks.iter().map(|peak| peak.powi(2) / 2.).sum::<f64>();
        let added = client.send(&json!({"type":"addGenerator","target":target(&start),
            "settings":{"channels":[wave,carrier(1000.,100.)]},"channels":channels}))?;
        let live = control(&client, &added, &added["added"], &enable(1))?;
        let meter = client.send(&json!({"type":"addMeter","target":target(&live),"channels":[channels[0]],"settings":{"mode":"acVolts"}}))?;
        let result = client
            .send(&json!({"type":"acquire","target":target(&meter),"instance":meter["added"]}))?;
        let load = (1.0_f64 / 50.0 + 1.0 / 1e6).recip();
        let reading = result["status"]["devices"][1]["meter"]["reading"]["value"]
            .as_f64()
            .ok_or("Missing AC reading")?;
        check(reading, variance.sqrt() * 2. * load / (50. + load));
    }
    Ok(())
}

#[test]
fn ipc_generator_does_not_ramp_a_delayed_external_key_into_an_rc_load() -> Result<(), String> {
    let (client, start, channels) = loads(true)?;
    let mut wave = external(1000., 50., "ask", 8000.);
    wave["shape"] = json!("square");
    wave["modulation"]["bits"] = json!([false, true]);
    wave["modulation"]["alternateVpp"] = json!(0.);
    let added = client.send(&json!({"type":"addGenerator","target":target(&start),
        "settings":{"channels":[wave,carrier(1000.,100.)]},"channels":[channels[0]]}))?;
    let live = control(&client, &added, &added["added"], &enable(1))?;
    let probe =
        client.send(&json!({"type":"add","target":target(&live),"channels":[channels[1]]}))?;
    let reply =
        client.send(&json!({"type":"read","target":target(&probe),"ticks":[125_000_000]}))?;
    let output = reply["frames"][0]["readings"]
        .as_array()
        .ok_or("Missing probes")?
        .iter()
        .find(|r| r["instance"] == probe["added"])
        .ok_or("Missing RC voltage")?;
    // One picosecond or less at 2 V, through 1 kΩ into 1 µF.
    let volts = output["volts"].as_f64().ok_or("Missing RC voltage")?;
    assert!(
        volts.abs() <= 2.01e-9,
        "unexpected charge before key edge: {volts}"
    );
    Ok(())
}
