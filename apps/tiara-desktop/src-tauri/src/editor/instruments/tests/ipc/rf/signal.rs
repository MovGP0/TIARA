use super::*;
use tiara_instrument_signal_analyzer::{Criterion, Mask, Trigger, Window};

fn receiver() -> Result<(Client, Value, Value, Signal), String> {
    let (client, start, input, _) = fixture(false)?;
    let generator = rf(&client, &start, &input, Settings::default())?;
    let on = switch(
        &client,
        &generator,
        &generator["added"],
        &json!({"output":true}),
    )?;
    let settings = Signal {
        sample_rate_hz: 16e6,
        samples: 256,
        fft_size: 64,
        center_hz: Some(1e6),
        span_hz: Some(1e6),
        window: Window::Hann,
        rbw: Some(3),
        ..Signal::default()
    };
    let added = client.send(
        &json!({"type":"addSignal","target":target(&on),"settings":settings,"channels":[input]}),
    )?;
    let id = added["added"].clone();
    Ok((client, added, id, settings))
}

fn panel(reply: &Value) -> &Value {
    &reply["status"]["devices"][1]["signal"]
}

#[test]
fn ipc_signal_power_follows_the_selected_rf_window_and_disconnect_discards_it() -> Result<(), String>
{
    let (client, added, id, mut settings) = receiver()?;
    let control = |reply: &Value, command: Value| {
        client
            .send(&json!({"type":"signal","target":target(reply),"instance":id,"control":command}))
    };
    let acquire = |reply: &Value| {
        client.send(&json!({"type":"acquire","target":target(reply),"instance":id}))
    };
    let measured = acquire(&control(&added, json!("single"))?)?;
    let selected = control(&measured, json!({"inspect":{"trace":4}}))?;
    let inspection = &panel(&selected)["inspection"];
    let power = &inspection["power"][3];
    assert_eq!(inspection["selected"], 4);
    assert_eq!(power["atPs"], inspection["history"][3]["atPs"]);
    assert_eq!(inspection["history"][3]["durationPs"], 4_000_000);
    // The source is -10 dBm into 50 ohms. 64 samples at 16 MHz span 4 µs.
    level(&power["watts"], 1e-4, 1e-10)?;
    level(&power["dbm"], -10.0, 1e-5)?;
    level(&power["joules"], 4e-10, 1e-15)?;
    settings.impedance_ohms = 100.0;
    let revised = control(&selected, json!({"settings":settings}))?;
    let result = panel(&revised);
    level(&result["inspection"]["power"][3]["watts"], 5e-5, 1e-10)?;
    assert_eq!(result["capture"], panel(&selected)["capture"]);
    assert_eq!(result["inspection"]["selected"], 4);
    let running = control(&revised, json!("run"))?;
    let unplugged = client
        .send(&json!({"type":"update","target":target(&running),"instance":id,"channels":[]}))?;
    assert_eq!(panel(&unplugged)["mode"], "stop");
    assert!(panel(&unplugged)["capture"].is_null());
    assert_eq!(panel(&unplugged)["inspection"]["power"], json!([]));
    let armed = control(&unplugged, json!("single"))?;
    assert!(acquire(&armed).is_err());
    Ok(())
}

#[test]
fn ipc_signal_bandwidth_history_density_and_stopped_marker_inspection() -> Result<(), String> {
    let (client, added, id, mut settings) = receiver()?;
    let control = |reply: &Value, command: Value| {
        client
            .send(&json!({"type":"signal","target":target(reply),"instance":id,"control":command}))
    };
    let acquire = |reply: &Value| {
        client.send(&json!({"type":"acquire","target":target(reply),"instance":id}))
    };
    let run = control(&added, json!("run"))?;
    let measured = acquire(&run)?;
    let frozen = control(&measured, json!("stop"))?;
    assert!(acquire(&frozen).is_err());
    let signal = panel(&frozen);
    level(&signal["band"]["binHz"], 16e6 / 64.0, 1e-6)?;
    level(&signal["band"]["rbwHz"], 1.5 * 16e6 / 64.0, 1e-6)?;
    let rows = &signal["inspection"]["history"];
    let rms = (50.0_f64 * 10.0_f64.powi(-4)).sqrt();
    level(&rows[0]["rmsVolts"][2], rms, 1e-8)?;
    assert_eq!(rows[0], signal["capture"]["spectrogram"][6]);
    let cells = signal["inspection"]["density"]
        .as_array()
        .ok_or("Missing density")?;
    assert!(
        cells
            .iter()
            .any(|cell| cell["bin"] == 2 && cell["hits"] == 7)
    );
    let selected = control(&frozen, json!({"inspect":{"trace":3}}))?;
    let marked = control(&selected, json!({"inspect":{"couple":false}}))?;
    let next = control(&marked, json!({"inspect":{"timePs":rows[1]["atPs"]}}))?;
    assert_eq!(panel(&next)["inspection"]["selected"], 2);
    assert_eq!(panel(&next)["inspection"]["markerTrace"], 3);
    assert_eq!(panel(&next)["capture"], signal["capture"]);
    let cleared = control(&next, json!("clear"))?;
    assert_eq!(panel(&cleared)["inspection"]["density"], json!([]));
    assert_eq!(panel(&cleared)["inspection"]["history"], *rows);
    settings.center_hz = Some(8e6);
    assert!(control(&cleared, json!({"settings": settings})).is_err());
    settings.center_hz = Some(2e6);
    let tuned = control(&cleared, json!({"settings": settings}))?;
    assert_eq!(panel(&tuned)["inspection"]["history"], json!([]));
    Ok(())
}

#[test]
fn ipc_signal_mask_holds_a_single_rf_frame_and_waits_outside_the_band() -> Result<(), String> {
    let (client, added, id, mut settings) = receiver()?;
    let control = |reply: &Value, command: Value| {
        client
            .send(&json!({"type":"signal","target":target(reply),"instance":id,"control":command}))
    };
    let acquire = |reply: &Value| {
        client.send(&json!({"type":"acquire","target":target(reply),"instance":id}))
    };
    let mut mask = Mask {
        start_hz: 1e6,
        stop_hz: 1e6,
        upper: Some([0.06; 2]),
        lower: None,
        criterion: Criterion::Inside,
    };
    settings.trigger = Trigger::Mask;
    settings.mask = Some(mask);
    let configured = control(&added, json!({"settings":settings}))?;
    assert!(control(&configured, json!("run")).is_err());
    let hit = acquire(&control(&configured, json!("single"))?)?;
    assert_eq!(panel(&hit)["mode"], "stop");
    assert_eq!(
        panel(&hit)["capture"]["volts"].as_array().map(Vec::len),
        Some(64)
    );
    assert!(acquire(&hit).is_err());
    mask.start_hz = 1.5e6;
    mask.stop_hz = 1.5e6;
    settings.mask = Some(mask);
    let changed = control(&hit, json!({"settings":settings}))?;
    let waiting = acquire(&control(&changed, json!("single"))?)?;
    assert_eq!(panel(&waiting)["mode"], "single");
    assert!(panel(&waiting)["capture"].is_null());
    let stopped = control(&waiting, json!("stop"))?;
    assert!(acquire(&stopped).is_err());
    Ok(())
}
