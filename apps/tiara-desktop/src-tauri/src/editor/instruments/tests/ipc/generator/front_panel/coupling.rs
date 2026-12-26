//! Exercise front-panel commands against independently loaded placed outputs.
use super::*;

fn link(axis: &str, kind: &str, value: f64) -> Value {
    json!({"couple":{"axis":axis,"relation":{"enabled":true,"kind":kind,"value":value}}})
}

fn channels(status: &Value) -> &Value {
    &generator(status)["settings"]["channels"]
}

#[test]
fn ipc_generator_coupling_works_from_either_channel_without_changing_another_device()
-> Result<(), String> {
    let mut workspace = Workspace::default();
    workspace.new_document(false);
    let editor = workspace.active_mut();
    let first = place_generator(editor, 0)?;
    let second = place_generator(editor, 80)?;
    let owner = editor.interactive_owner();
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let start = client.start(&owner, &json!({"type":"waveform"}))?;
    let mut cfg = Settings::default();
    cfg.channels[0].load_ohms = Some(50.);
    cfg.channels[1].load_ohms = Some(100.);
    let a = add(&client, &start, &first, &cfg)?;
    let id = &a["added"];
    cfg.channels[1].frequency_hz = 3500.;
    let b = add(&client, &a, &second, &cfg)?;
    let other = control(&client, &b, &b["added"], &enable(2))?;
    let untouched = &other["status"]["devices"][1]["generator"];
    assert_eq!(untouched["enabled"], json!([false, true]));

    let mut status = other.clone();
    for cmd in [
        link("frequency", "deviation", 100.),
        link("amplitude", "deviation", 1.),
        link("phase", "deviation", 10.),
    ] {
        status = control(&client, &status, id, &cmd)?;
    }
    let mut settings = generator(&status)["settings"].clone();
    let ch = &mut settings["channels"][0];
    ch["frequencyHz"] = json!(200.);
    ch["amplitudeVpp"] = json!(2.);
    ch["phaseDegrees"] = json!(20.);
    status = control(&client, &status, id, &json!({"settings":settings}))?;
    let b = &channels(&status)[1];
    near(&b["frequencyHz"], 300.)?;
    near(&b["amplitudeVpp"], 3.)?;
    near(&b["phaseDegrees"], 30.)?;

    let mut settings = generator(&status)["settings"].clone();
    settings["channels"][1]["phaseDegrees"] = json!(20.);
    status = control(&client, &status, id, &json!({"settings":settings}))?;
    for value in [
        json!({"periodSeconds":0.005}),
        json!({"rmsVolts":2_f64.sqrt()/2.}),
    ] {
        status = control(
            &client,
            &status,
            id,
            &json!({"entry":{"channel":2,"value":value}}),
        )?;
    }
    let a = &channels(&status)[0];
    near(&a["frequencyHz"], 100.)?;
    near(&a["amplitudeVpp"], 1.)?;
    near(&a["phaseDegrees"], 10.)?;
    for denied in [
        json!({"track":"normal"}),
        json!({"copy":{"from":2}}),
        link("phase", "ratio", 2.),
    ] {
        assert!(control(&client, &status, id, &denied).is_err());
    }
    for n in [1, 2] {
        status = control(&client, &status, id, &enable(n))?;
    }
    assert_eq!(&status["status"]["devices"][1]["generator"], untouched);
    let samples = measure(&client, &status, &first, &[0, 2_500_000_000])?;
    for (sample, angle) in samples.iter().zip([10_f64, 100.]) {
        assert!((sample[0] - angle.to_radians().sin() / 2.).abs() < 1e-8);
        assert!((sample[1] - (2. * angle).to_radians().sin()).abs() < 1e-8);
    }
    Ok(())
}

#[test]
fn ipc_generator_ratio_respects_the_other_shape_limit_and_locks_the_active_factor()
-> Result<(), String> {
    let (client, start, ports) = placed()?;
    let mut cfg = Settings::default();
    cfg.channels[1].shape = Shape::Ramp;
    let added = add(&client, &start, &ports, &cfg)?;
    let id = &added["added"];
    for invalid in [0., -1.] {
        assert!(control(&client, &added, id, &link("frequency", "ratio", invalid)).is_err());
    }
    let mut status = control(&client, &added, id, &link("frequency", "ratio", 2.))?;
    status = program(&client, &status, &json!({"periodSeconds":1e-6}))?;
    near(&channels(&status)[0]["frequencyHz"], 250_000.)?;
    near(&channels(&status)[1]["frequencyHz"], 500_000.)?;
    let mut forged = generator(&status)["settings"].clone();
    forged["coupling"]["frequency"]["value"] = json!(3.);
    assert!(control(&client, &status, id, &json!({"settings":forged})).is_err());
    let mut unlink = link("frequency", "ratio", 2.);
    unlink["couple"]["relation"]["enabled"] = json!(false);
    status = control(&client, &status, id, &unlink)?;
    status = program(&client, &status, &json!({"periodSeconds":1e-6}))?;
    near(&channels(&status)[0]["frequencyHz"], 1_000_000.)?;
    near(&channels(&status)[1]["frequencyHz"], 500_000.)
}

#[test]
fn ipc_generator_copy_round_trips_waveform_data_but_leaves_the_switches_alone() -> Result<(), String>
{
    let (client, start, ports) = placed()?;
    let mut cfg = Settings::default();
    let wave = &mut cfg.channels[1];
    wave.shape = Shape::Arbitrary;
    wave.sample_rate_hz = Some(8000.);
    wave.samples = vec![1., 0.75, 0.5, 0.25, 0., -0.25, -0.5, -1.];
    let added = add(&client, &start, &ports, &cfg)?;
    let id = &added["added"];
    let live = control(&client, &added, id, &enable(1))?;
    for invalid in [0, 3] {
        assert!(control(&client, &live, id, &json!({"copy":{"from":invalid}})).is_err());
    }
    let copied = control(&client, &live, id, &json!({"copy":{"from":2}}))?;
    assert_eq!(channels(&copied)[0], channels(&live)[1]);
    assert_eq!(generator(&copied)["enabled"], json!([true, false]));
    assert!(control(&client, &copied, id, &link("frequency", "ratio", 2.)).is_err());
    let mut edited = generator(&copied)["settings"].clone();
    edited["channels"][0]["samples"][0] = json!(-0.75);
    let changed = control(&client, &copied, id, &json!({"settings":edited}))?;
    near(&channels(&changed)[1]["samples"][0], 1.)?;
    let back = control(&client, &changed, id, &json!({"copy":{"from":1}}))?;
    assert_eq!(channels(&back)[1], channels(&changed)[0]);
    assert_eq!(generator(&back)["enabled"], json!([true, false]));
    let sample = measure(&client, &back, &ports, &[0])?[0];
    assert!((sample[0] + 0.75 / 4.).abs() < 1e-8);
    assert!(sample[1].abs() < 1e-8);
    Ok(())
}

#[test]
fn ipc_generator_tracking_shares_phase_and_inverts_the_complete_loaded_signal() -> Result<(), String>
{
    for (mode, sign) in [("normal", 1.), ("invert", -1.)] {
        let (client, start, ports) = placed()?;
        let mut cfg = Settings::default();
        let wave = &mut cfg.channels[0];
        wave.amplitude_vpp = 2.;
        wave.offset_volts = 0.25;
        let added = add(&client, &start, &ports, &cfg)?;
        let id = &added["added"];
        let active = control(&client, &added, id, &enable(1))?;
        let tracked = control(&client, &active, id, &json!({"track":mode}))?;
        assert_eq!(generator(&tracked)["enabled"], json!([true, false]));
        let faster = program(&client, &tracked, &json!({"periodSeconds":0.0005}))?;
        assert_eq!(channels(&faster)[0], channels(&faster)[1]);
        near(&channels(&faster)[1]["frequencyHz"], 2000.)?;
        for denied in [
            json!({"copy":{"from":1}}),
            link("amplitude", "ratio", 1.),
            json!({"entry":{"channel":2,"value":{"periodSeconds":0.001}}}),
        ] {
            assert!(control(&client, &faster, id, &denied).is_err());
        }
        let preview = &generator(&faster)["preview"];
        near(&preview[1]["volts"][0], sign * 0.25)?;
        let probe =
            client.send(&json!({"type":"add","target":target(&faster),"channels":ports}))?;
        let before =
            client.send(&json!({"type":"read","target":target(&probe),"ticks":[125_000_000]}))?;
        let row = samples(&before, &probe["added"], &[125_000_000])?[0];
        assert!((row[0] - 1.25 / 2.).abs() < 1e-8 && row[1].abs() < 1e-8);
        let both = control(&client, &probe, id, &enable(2))?;
        let ticks = [250_000_000, 375_000_000, 625_000_000];
        let result = client.send(&json!({"type":"read","target":target(&both),"ticks":ticks}))?;
        for (row, v) in samples(&result, &probe["added"], &ticks)?
            .iter()
            .zip([0.25, -0.75, 1.25])
        {
            // Independent 50 Ω source resistances drive 50 Ω and 100 Ω.
            assert!((row[0] - v / 2.).abs() < 1e-8);
            assert!((row[1] - sign * v / 1.5).abs() < 1e-8);
        }
    }
    Ok(())
}

#[test]
fn ipc_generator_tracks_a_manual_burst_when_only_the_follower_is_connected() -> Result<(), String> {
    let (client, start, ports) = placed()?;
    let mut cfg = Settings::default();
    cfg.channels[0].mode = tiara_instrument_waveform_generator::Mode::Burst;
    cfg.channels[0].burst.trigger = tiara_instrument_waveform_generator::Trigger::Manual;
    cfg.channels[0].load_ohms = Some(100.);
    let added = add(&client, &start, &json!([ports[1]]), &cfg)?;
    let id = &added["added"];
    let tracked = control(&client, &added, id, &json!({"track":"invert"}))?;
    assert!(control(&client, &tracked, id, &enable(1)).is_err());
    let live = control(&client, &tracked, id, &enable(2))?;
    assert_eq!(generator(&live)["timing"][1]["state"], "waiting");
    assert!(control(&client, &live, id, &json!({"trigger":{"channel":2}})).is_err());
    let fired = control(&client, &live, id, &json!({"trigger":{"channel":1}}))?;
    assert_eq!(generator(&fired)["enabled"], json!([false, true]));
    assert_eq!(generator(&fired)["timing"][0]["state"], "off");
    assert_eq!(generator(&fired)["timing"][1]["state"], "running");
    let rows = measure(
        &client,
        &fired,
        &ports,
        &[250_000_000, 750_000_000, 1_250_000_000],
    )?;
    for (row, v) in rows.iter().zip([-0.5, 0.5, 0.]) {
        assert!(row[0].abs() < 1e-8);
        assert!((row[1] - v).abs() < 1e-8);
    }
    Ok(())
}
