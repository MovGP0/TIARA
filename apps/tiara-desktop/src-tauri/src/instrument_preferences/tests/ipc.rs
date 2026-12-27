use super::*;
use serde_json::{Value, json};
use tauri::{
    Manager, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test,
    webview::InvokeRequest,
};

fn client(dir: &Scratch) -> Result<impl Fn(Value) -> Result<Value, String> + use<>, String> {
    let app = test::mock_builder()
        .manage(Shared::new(std::sync::Mutex::new(dir.store())))
        .invoke_handler(tauri::generate_handler![
            crate::instrument_preferences::instrument_preferences
        ])
        .build(test::mock_context(test::noop_assets()))
        .map_err(|why| why.to_string())?;
    WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default())
        .build()
        .map_err(|why| why.to_string())?;
    Ok(move |action| {
        let window = app
            .get_webview_window("main")
            .ok_or("Missing preferences window")?;
        test::get_ipc_response(
            &window,
            InvokeRequest {
                cmd: "instrument_preferences".into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: url::Url::parse("http://tauri.localhost").map_err(|why| why.to_string())?,
                body: InvokeBody::Json(json!({"action":action})),
                headers: tauri::http::HeaderMap::new(),
                invoke_key: test::INVOKE_KEY.to_owned(),
            },
        )
        .map_err(|why| why.to_string())?
        .deserialize()
        .map_err(|why| why.to_string())
    })
}

#[test]
fn ipc_restores_resets_and_rejects_stale_saves_without_a_circuit()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = Scratch::new()?;
    let send = client(&dir)?;
    let read = json!({"type":"read","key":FIRST});
    let initial = send(read.clone())?;
    assert_eq!(
        initial["profile"]["settings"],
        json!({"mode":"impedance","frequencyHz":1000.0})
    );
    let save = json!({"type":"save","key":FIRST,"profile":DC,"revision":0});
    let stored = send(save.clone())?;
    assert_eq!(stored["revision"], 1);
    assert_eq!(stored["profile"]["settings"]["mode"], "resistance");
    assert!(send(save).is_err());
    drop(send);
    let reopened = client(&dir)?;
    assert_eq!(reopened(read.clone())?, stored);
    assert_eq!(
        reopened(json!({"type":"read","key":{"slot":2,"device":"impedance"}}))?["revision"],
        0
    );
    let reset = reopened(json!({"type":"reset","key":FIRST,"revision":1}))?;
    assert_eq!(reset["profile"], initial["profile"]);
    assert_eq!(reset["revision"], 2);
    assert_eq!(reopened(read)?, reset);
    Ok(())
}

#[test]
fn ipc_quick_meter_slots_restore_only_compatible_controls() -> Result<(), Box<dyn std::error::Error>>
{
    let dir = Scratch::new()?;
    for (device, range) in [("voltmeter", "mv600"), ("ammeter", "a6")] {
        let send = client(&dir)?;
        let key = json!({"device":device,"slot":1});
        let read = json!({"type":"read","key":key});
        let initial = send(read.clone())?;
        assert_eq!(initial["profile"]["settings"], json!({"mode":"dc"}));
        let save = |settings: Value| {
            send(
                json!({"type":"save","key":key,"revision":0,"profile":{"device":device,"settings":settings}}),
            )
        };
        assert!(save(json!({"mode":"acRms","range":"unsupported"})).is_err());
        assert!(save(json!({"mode":"acRms","range":range,"held":true})).is_err());
        let stored = save(json!({"mode":"acRms","range":range}))?;
        assert_eq!(stored["profile"]["settings"], json!({"mode":"acRms"}));
        drop(send);
        let reopened = client(&dir)?;
        assert_eq!(reopened(read)?, stored);
        assert_eq!(
            reopened(json!({"type":"read","key":{"slot":2,"device":device}}))?["revision"],
            0
        );
    }
    Ok(())
}

#[test]
fn ipc_scope_persists_controls_without_circuit_or_samples() -> Result<(), Box<dyn std::error::Error>>
{
    let dir = Scratch::new()?;
    let send = client(&dir)?;
    let key = json!({"device":"oscilloscope", "slot":1});
    let read = json!({"type":"read","key":key});
    let initial = send(read.clone())?;
    let mut profile = initial["profile"].clone();
    assert_eq!(profile["settings"], json!(Oscilloscope::default()));
    let save =
        |profile: &Value| send(json!({"type":"save","key":key,"revision":0,"profile":profile}));
    profile["settings"]["trigger"]["source"] = json!(4);
    assert!(save(&profile).is_err());
    profile["settings"]["trigger"]["source"] = json!(3);
    profile["settings"]["channels"][3]["offsetVolts"] = json!(-6.0);
    profile["settings"]["cursors"]["enabled"] = json!(true);
    let mut invalid = profile.clone();
    invalid["settings"]["capture"] = json!([]);
    assert!(save(&invalid).is_err());
    assert_eq!(save(&profile)?["profile"], profile);
    assert!(save(&profile).is_err());
    drop(send);
    assert_eq!(client(&dir)?(read)?["profile"], profile);
    Ok(())
}

#[test]
fn ipc_generator_restores_waveform_but_never_arms_outputs() -> Result<(), Box<dyn std::error::Error>>
{
    let dir = Scratch::new()?;
    let send = client(&dir)?;
    let key = json!({"device":"generator","slot":1});
    let read = json!({"type":"read","key":key});
    let mut profile = send(read.clone())?["profile"].clone();
    let save =
        |profile: &Value| send(json!({"type":"save","key":key,"revision":0,"profile":profile}));
    // Older profiles only had the independent channel settings.
    let settings = profile["settings"]
        .as_object_mut()
        .ok_or("Missing settings")?;
    settings.remove("track");
    settings.remove("counter");
    settings.remove("syncOutputs");
    settings.remove("coupling");
    let first = &mut profile["settings"]["channels"][0];
    for key in [
        "riseSeconds",
        "fallSeconds",
        "sampleRateHz",
        "noiseSeed",
        "harmonics",
        "modulation",
        "sum",
        "sweep",
        "burst",
    ] {
        first.as_object_mut().ok_or("Missing channel")?.remove(key);
    }
    profile["settings"]["channels"][1]["shape"] = json!("arbitrary");
    profile["settings"]["channels"][1]["samples"] = json!([1.0]);
    assert!(save(&profile).is_err());
    profile["settings"]["channels"][1]["samples"] = json!([0, 1, 1, 0, 0, -1, -1, 0]);
    profile["settings"]["channels"][1]["sampleRateHz"] = json!(32_000.);
    profile["settings"]["channels"][1]["noiseSeed"] = json!(47);
    profile["settings"]["channels"][1]["harmonics"]["orders"][2]["phaseDegrees"] = json!(83.);
    let mut invalid = profile.clone();
    invalid["settings"]["enabled"] = json!([false, true]);
    assert!(save(&invalid).is_err());
    let stored = save(&profile)?;
    drop(send);
    let restored = client(&dir)?(read)?;
    assert_eq!(restored, stored);
    let channels = &restored["profile"]["settings"]["channels"];
    assert_eq!(channels[0]["riseSeconds"], 1e-8);
    assert!(channels[0]["sampleRateHz"].is_null());
    assert_eq!(restored["profile"]["settings"]["track"], "off");
    let sync = json!({"enabled":true, "inverted":false, "delaySeconds":0.0});
    assert_eq!(
        restored["profile"]["settings"]["syncOutputs"],
        json!([sync, sync])
    );
    assert_eq!(restored["profile"]["settings"]["counter"]["coupling"], "ac");
    assert_eq!(
        restored["profile"]["settings"]["coupling"]["phase"]["enabled"],
        false
    );
    assert_eq!(channels[0]["sweep"]["kind"], "linear");
    assert_eq!(channels[0]["burst"]["kind"], "finite");
    assert_eq!(channels[0]["burst"]["trigger"], "internal");
    assert_eq!(channels[0]["sum"]["enabled"], false);
    assert_eq!(channels[0]["modulation"]["kind"], "am");
    assert_eq!(channels[1]["sampleRateHz"], 32_000.);
    assert_eq!(channels[1]["noiseSeed"], 47);
    assert_eq!(channels[1]["harmonics"]["orders"][2]["phaseDegrees"], 83.);
    Ok(())
}

#[test]
fn ipc_generator_saves_timing_controls_without_trigger_or_gate_state()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = Scratch::new()?;
    let send = client(&dir)?;
    let key = json!({"device":"generator","slot":1});
    let read = json!({"type":"read","key":key});
    let mut profile = send(read.clone())?["profile"].clone();
    let channels = &mut profile["settings"]["channels"];
    channels[0]["mode"] = json!("sweep");
    channels[0]["sweep"]["kind"] = json!("step");
    channels[0]["sweep"]["points"] = json!(1024);
    channels[0]["sweep"]["trigger"] = json!("manual");
    channels[0]["sweep"]["returnSeconds"] = json!(0.125);
    channels[1]["mode"] = json!("burst");
    channels[1]["burst"]["kind"] = json!("gated");
    channels[1]["burst"]["trigger"] = json!("external");
    channels[1]["burst"]["falling"] = json!(true);
    channels[1]["burst"]["idle"] = json!("bottom");
    let save = |value: &Value| send(json!({"type":"save","key":key,"revision":0,"profile":value}));
    let mut invalid = profile.clone();
    profile["settings"]["counter"]["gateSeconds"] = json!(0.025);
    profile["settings"]["counter"]["statistics"] = json!(true);
    invalid["settings"]["counter"]["state"] = json!("run");
    assert!(save(&invalid).is_err());
    invalid = profile.clone();
    invalid["settings"]["timing"] = json!([{"state":"running","externalHigh":true},null]);
    assert!(save(&invalid).is_err());
    save(&profile)?;
    drop(send);
    let restored = client(&dir)?(read)?;
    assert_eq!(restored["profile"], profile);
    assert!(restored["profile"]["settings"].get("timing").is_none());
    Ok(())
}

#[test]
fn ipc_generator_restores_distinct_coupling_and_tracking_profiles()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = Scratch::new()?;
    let send = client(&dir)?;
    let key = |slot| json!({"device":"generator","slot":slot});
    let read = |slot| json!({"type":"read","key":key(slot)});
    let save = |slot, profile: &Value| {
        send(json!({"type":"save","key":key(slot),"revision":0,"profile":profile}))
    };
    let mut coupled = send(read(1))?["profile"].clone();
    let mut tracked = send(read(2))?["profile"].clone();
    coupled["settings"]["coupling"]["frequency"] =
        json!({"enabled":true,"kind":"ratio","value":2.});
    assert!(save(1, &coupled).is_err());
    coupled["settings"]["channels"][1]["frequencyHz"] = json!(2000.);
    save(1, &coupled)?;
    tracked["settings"]["track"] = json!("invert");
    tracked["settings"]["channels"][1] = tracked["settings"]["channels"][0].clone();
    let mut mixed = tracked.clone();
    mixed["settings"]["coupling"]["phase"]["enabled"] = json!(true);
    assert!(save(2, &mixed).is_err());
    save(2, &tracked)?;
    drop(send);
    let load = client(&dir)?;
    assert_eq!(load(read(1))?["profile"], coupled);
    assert_eq!(load(read(2))?["profile"], tracked);
    Ok(())
}

#[test]
fn ipc_generator_keeps_external_stimuli_and_sum_settings_with_their_own_channels()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = Scratch::new()?;
    let send = client(&dir)?;
    let key = json!({"device":"generator","slot":2});
    let read = json!({"type":"read","key":key});
    let mut profile = send(read.clone())?["profile"].clone();
    let channels = &mut profile["settings"]["channels"];
    channels[0]["mode"] = json!("modulation");
    let m = &mut channels[0]["modulation"];
    m["source"] = json!("external");
    m["kind"] = json!("fsk");
    m["externalRateHz"] = json!(2400.);
    m["bits"] = json!([true, false, false, true, false]);
    m["externalVolts"] = json!([-3.5, 4., 1.]);
    channels[1]["sum"] =
        json!({"enabled":true,"source":"ramp","frequencyHz":750.,"ratioPercent":30.});
    let mut bad = profile.clone();
    bad["settings"]["channels"][0]["modulation"]["bits"] = json!([]);
    let save = |value: &Value| send(json!({"type":"save","key":key,"revision":0,"profile":value}));
    assert!(save(&bad).is_err());
    save(&profile)?;
    drop(send);
    let restored = client(&dir)?(read)?;
    assert_eq!(restored["profile"], profile);
    assert!(restored["profile"]["settings"].get("enabled").is_none());
    Ok(())
}

#[test]
fn ipc_logic_analyzer_saves_trigger_without_capture() -> Result<(), Box<dyn std::error::Error>> {
    let dir = Scratch::new()?;
    let send = client(&dir)?;
    let key = json!({"device":"analyzer","slot":1});
    let read = json!({"type":"read","key":key});
    let mut profile = send(read.clone())?["profile"].clone();
    let save =
        |profile: &Value| send(json!({"type":"save","key":key,"revision":0,"profile":profile}));
    profile["settings"]["trigger"]["kind"] = json!("pattern");
    assert!(save(&profile).is_err());
    profile["settings"]["trigger"]["pattern"] = json!("01XZ------------");
    let mut invalid = profile.clone();
    invalid["settings"]["capture"] = Value::Null;
    assert!(save(&invalid).is_err());
    let stored = save(&profile)?;
    drop(send);
    assert_eq!(client(&dir)?(read)?, stored);
    Ok(())
}

#[test]
fn ipc_rf_saves_only_valid_controls() -> Result<(), Box<dyn std::error::Error>> {
    let dir = Scratch::new()?;
    let send = client(&dir)?;
    let key = json!({"device":"rf","slot":2});
    let read = json!({"type":"read","key":key});
    let mut profile = send(read.clone())?["profile"].clone();
    let save =
        |profile: &Value| send(json!({"type":"save","key":key,"revision":0,"profile":profile}));
    profile["settings"]["levelDbm"] = json!(25);
    assert!(save(&profile).is_err());
    profile["settings"]["levelDbm"] = json!(-25);
    let mut invalid = profile.clone();
    invalid["settings"]["running"] = json!(true);
    assert!(save(&invalid).is_err());
    let stored = save(&profile)?;
    drop(send);
    assert_eq!(client(&dir)?(read)?, stored);
    Ok(())
}

#[test]
fn ipc_spectrum_saves_only_valid_controls() -> Result<(), Box<dyn std::error::Error>> {
    let dir = Scratch::new()?;
    let send = client(&dir)?;
    let key = json!({"device":"spectrum","slot":2});
    let read = json!({"type":"read","key":key});
    let mut profile = send(read.clone())?["profile"].clone();
    let save =
        |profile: &Value| send(json!({"type":"save","key":key,"revision":0,"profile":profile}));
    profile["settings"]["rbwHz"] = json!(0);
    assert!(save(&profile).is_err());
    profile["settings"]["rbwHz"] = json!(10000);
    let mut invalid = profile.clone();
    invalid["settings"]["running"] = json!(true);
    assert!(save(&invalid).is_err());
    let stored = save(&profile)?;
    drop(send);
    assert_eq!(client(&dir)?(read)?, stored);
    Ok(())
}

#[test]
fn ipc_network_saves_only_valid_controls() -> Result<(), Box<dyn std::error::Error>> {
    let dir = Scratch::new()?;
    let send = client(&dir)?;
    let key = json!({"device":"network","slot":2});
    let read = json!({"type":"read","key":key});
    let mut profile = send(read.clone())?["profile"].clone();
    let save =
        |profile: &Value| send(json!({"type":"save","key":key,"revision":0,"profile":profile}));
    profile["settings"]["points"] = json!(1);
    assert!(save(&profile).is_err());
    profile["settings"]["points"] = json!(301);
    let mut invalid = profile.clone();
    invalid["settings"]["running"] = json!(true);
    assert!(save(&invalid).is_err());
    let stored = save(&profile)?;
    drop(send);
    assert_eq!(client(&dir)?(read)?, stored);
    Ok(())
}

#[test]
fn ipc_signal_saves_only_valid_controls() -> Result<(), Box<dyn std::error::Error>> {
    let dir = Scratch::new()?;
    let send = client(&dir)?;
    let key = json!({"device":"signal","slot":2});
    let read = json!({"type":"read","key":key});
    let mut profile = send(read.clone())?["profile"].clone();
    let save =
        |profile: &Value| send(json!({"type":"save","key":key,"revision":0,"profile":profile}));
    profile["settings"]["fftSize"] = json!(65);
    assert!(save(&profile).is_err());
    profile["settings"]["fftSize"] = json!(64);
    let mut invalid = profile.clone();
    invalid["settings"]["running"] = json!(true);
    assert!(save(&invalid).is_err());
    let stored = save(&profile)?;
    drop(send);
    assert_eq!(client(&dir)?(read)?, stored);
    Ok(())
}

#[test]
fn ipc_xy_saves_only_valid_controls() -> Result<(), Box<dyn std::error::Error>> {
    let dir = Scratch::new()?;
    let send = client(&dir)?;
    let key = json!({"device":"xy","slot":2});
    let read = json!({"type":"read","key":key});
    let mut profile = send(read.clone())?["profile"].clone();
    let save =
        |profile: &Value| send(json!({"type":"save","key":key,"revision":0,"profile":profile}));
    profile["settings"]["window"] = json!(0);
    assert!(save(&profile).is_err());
    profile["settings"]["window"] = json!(64);
    let mut invalid = profile.clone();
    invalid["settings"]["running"] = json!(true);
    assert!(save(&invalid).is_err());
    let stored = save(&profile)?;
    drop(send);
    assert_eq!(client(&dir)?(read)?, stored);
    Ok(())
}

#[test]
fn ipc_pattern_persists_valid_lanes_without_arming() -> Result<(), Box<dyn std::error::Error>> {
    let dir = Scratch::new()?;
    let send = client(&dir)?;
    let key = json!({"device":"pattern","slot":2});
    let read = json!({"type":"read","key":key});
    let mut profile = send(read.clone())?["profile"].clone();
    let save =
        |profile: &Value| send(json!({"type":"save","key":key,"revision":0,"profile":profile}));
    profile["settings"]["lanes"][0]["bits"] = json!("0Y1Z");
    assert!(save(&profile).is_err());
    profile["settings"]["lanes"][0]["bits"] = json!("0X1Z");
    let mut armed = profile.clone();
    armed["settings"]["running"] = json!(true);
    assert!(save(&armed).is_err());
    let stored = save(&profile)?;
    drop(send);
    assert_eq!(client(&dir)?(read)?, stored);
    Ok(())
}

#[test]
fn ipc_load_persists_controls_without_input_or_trip_state() -> Result<(), Box<dyn std::error::Error>>
{
    let dir = Scratch::new()?;
    let send = client(&dir)?;
    let key = json!({"device":"load","slot":1});
    let read = json!({"type":"read","key":key});
    let initial = send(read.clone())?;
    let mut profile = initial["profile"].clone();
    let save =
        |profile: &Value| send(json!({"type":"save","key":key,"revision":0,"profile":profile}));
    profile["settings"]["amperes"] = json!(41);
    assert!(save(&profile).is_err());
    profile["settings"]["amperes"] = json!(0.5);
    let mut invalid = profile.clone();
    invalid["settings"]["enabled"] = json!([true]);
    assert!(save(&invalid).is_err());
    let stored = save(&profile)?;
    drop(send);
    assert_eq!(client(&dir)?(read)?, stored);
    Ok(())
}

#[test]
fn ipc_supply_saves_rated_setpoints_without_live_outputs() -> Result<(), Box<dyn std::error::Error>>
{
    let dir = Scratch::new()?;
    let send = client(&dir)?;
    let key = json!({"device":"supply","slot":1});
    let read = json!({"type":"read","key":key});
    let initial = send(read.clone())?;
    let mut profile = initial["profile"].clone();
    let save =
        |profile: &Value| send(json!({"type":"save","key":key,"revision":0,"profile":profile}));
    profile["settings"]["channels"][2]["volts"] = json!(6);
    assert!(save(&profile).is_err());
    profile["settings"]["channels"][2]["volts"] = json!(1.8);
    let mut invalid = profile.clone();
    invalid["settings"]["enabled"] = json!([true, false, false]);
    assert!(save(&invalid).is_err());
    let stored = save(&profile)?;
    drop(send);
    assert_eq!(client(&dir)?(read)?, stored);
    Ok(())
}

#[test]
fn ipc_multimeter_saves_only_valid_functions() -> Result<(), Box<dyn std::error::Error>> {
    let dir = Scratch::new()?;
    let send = client(&dir)?;
    let key = json!({"device":"multimeter","slot":2});
    let read = json!({"type":"read","key":key});
    assert_eq!(
        send(read.clone())?["profile"]["settings"]["mode"],
        "dcVolts"
    );
    let save = |settings: Value| {
        send(
            json!({"type":"save","key":key,"revision":0,"profile":{"device":"multimeter","settings":settings}}),
        )
    };
    assert!(save(json!({"mode":"acVolts","range":5})).is_err());
    assert!(save(json!({"mode":"dcVolts","held":true})).is_err());
    let result = save(json!({"mode":"acAmperes"}))?;
    drop(send);
    assert_eq!(client(&dir)?(read)?, result);
    Ok(())
}

#[test]
fn ipc_migrates_lcr_function_preferences_on_save_and_resets_only_the_requested_meter()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = Scratch::new()?;
    let send = client(&dir)?;
    let read = json!({"type":"read", "key":LCR});
    let second = json!({"type":"read", "key":{"device":"lcr", "slot":2}});
    let factory = send(read.clone())?["profile"].clone();
    let mut legacy = factory.clone();
    let old = legacy["settings"]
        .as_object_mut()
        .ok_or("Missing LCR controls")?;
    old.remove("defaults");
    old.remove("preferredLimit");
    legacy["settings"]["settings"] = json!({
        "function":"inductance", "model":"parallel", "secondary":"phase", "frequency":"khz1"
    });
    let file = dir.store().path(LCR);
    let original = serde_json::to_vec(&json!({
        "version":1, "slot":1, "revision":7, "profile":legacy
    }))?;
    fs::create_dir_all(dir.store().directory)?;
    fs::write(&file, &original)?;
    let mut profile = send(read.clone())?["profile"].clone();
    assert_eq!(fs::read(&file)?, original);
    let controls = &mut profile["settings"];
    assert_eq!(
        controls["preferredLimit"],
        json!({"type":"factory","value":1})
    );
    controls["preferredLimit"] = json!({"type":"user","value":16});
    assert_eq!(
        controls["defaults"]["inductance"],
        json!({"model":"parallel", "secondary":"phase"})
    );
    assert_eq!(
        controls["defaults"]["capacitance"]["secondary"],
        "dissipation"
    );
    assert_eq!(controls["defaults"]["resistance"]["secondary"], "phase");
    controls["defaults"]["resistance"]["secondary"] = json!("quality");
    let saved = send(json!({"type":"save","key":LCR,"revision":7,"profile":profile}))?;
    assert_eq!(saved["revision"], 8);
    assert_eq!(saved["profile"], profile);
    drop(send);

    let reopen = client(&dir)?;
    assert_eq!(reopen(read.clone())?, saved);
    assert_eq!(reopen(second.clone())?["profile"], factory);
    reopen(json!({"type":"reset","key":second["key"],"revision":0}))?;
    assert_eq!(reopen(read)?, saved);
    let reset = reopen(json!({"type":"reset","key":LCR,"revision":8}))?;
    assert_eq!(reset["profile"], factory);
    assert_eq!(
        reset["profile"]["settings"]["defaults"]["inductance"]["secondary"],
        "quality"
    );
    Ok(())
}

#[test]
fn ipc_validates_device_controls_and_slot_before_saving() -> Result<(), Box<dyn std::error::Error>>
{
    let dir = Scratch::new()?;
    let send = client(&dir)?;
    let read = json!({"type":"read","key":LCR});
    let initial = send(read.clone())?;
    let mut profile = initial["profile"].clone();
    assert_eq!(profile["settings"]["settings"]["frequency"], "khz1");
    assert_eq!(
        profile["settings"]["limits"].as_array().map(Vec::len),
        Some(16)
    );
    let save =
        |profile: &Value| send(json!({"type":"save","key":LCR,"revision":0,"profile":profile}));
    profile["settings"]["threshold"] = json!(46);
    assert!(save(&profile).is_err());
    assert!(save(&json!(DC)).is_err());
    for slot in [0, -1, 65_536] {
        assert!(send(json!({"type":"read","key":{"device":"lcr","slot":slot}})).is_err());
    }
    assert!(send(json!({"type":"read","key":{"device":"../unknown","slot":1}})).is_err());
    assert_eq!(send(read.clone())?, initial);
    profile["settings"]["threshold"] = json!(25);
    let result = save(&profile)?;
    assert_eq!(result["profile"], profile);
    assert_eq!(send(read)?, result);
    Ok(())
}

#[test]
fn ipc_generator_saves_sync_preferences_without_arming_or_claiming_connectors()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = Scratch::new()?;
    let send = client(&dir)?;
    let key = json!({"device":"generator","slot":1});
    let read = json!({"type":"read","key":key});
    let mut profile = send(read.clone())?["profile"].clone();
    let save = |value: &Value| send(json!({"type":"save","key":key,"revision":0,"profile":value}));
    profile["settings"]["syncOutputs"][0]["delaySeconds"] = json!(0.00004);
    profile["settings"]["syncOutputs"][0]["inverted"] = json!(true);
    profile["settings"]["syncOutputs"][1]["enabled"] = json!(false);
    let mut invalid = profile.clone();
    invalid["settings"]["syncOutputs"][0]["delaySeconds"] = json!(0.01);
    assert!(save(&invalid).is_err());
    let mut live = profile.clone();
    live["settings"]["syncConnected"] = json!([true, true]);
    assert!(save(&live).is_err());
    save(&profile)?;
    drop(send);
    let restored = client(&dir)?(read)?;
    assert_eq!(restored["profile"], profile);
    Ok(())
}
