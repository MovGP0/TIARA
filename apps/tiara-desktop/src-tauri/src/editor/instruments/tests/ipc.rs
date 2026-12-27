use super::*;

mod bench;
mod generator;
mod logic;
mod power;
mod quick;
mod rf;
mod scope;
use serde_json::{Value, json};
use std::sync::Mutex;
use tauri::{
    Manager, WebviewWindow, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test::{self, MockRuntime},
    webview::InvokeRequest,
};

struct Client {
    app: tauri::App<MockRuntime>,
    window: WebviewWindow<MockRuntime>,
}

impl Client {
    fn new(workspace: Workspace, library: ComponentLibrary) -> Result<Self, String> {
        let app = test::mock_builder()
            .manage(Mutex::new(workspace))
            .manage(Mutex::new(library))
            .invoke_handler(tauri::generate_handler![
                crate::desktop::instruments::instrument_action,
                crate::desktop::instruments::multimeter_characteristics
            ])
            .build(test::mock_context(test::noop_assets()))
            .map_err(|why| why.to_string())?;
        let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default())
            .build()
            .map_err(|why| why.to_string())?;
        Ok(Self { app, window })
    }

    fn send(&self, action: &Value) -> Result<Value, String> {
        self.invoke("instrument_action", json!({"action":action}))
    }

    fn invoke(&self, command: &str, body: Value) -> Result<Value, String> {
        let request = InvokeRequest {
            cmd: command.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: url::Url::parse("http://tauri.localhost").map_err(|why| why.to_string())?,
            body: InvokeBody::Json(body),
            headers: tauri::http::HeaderMap::new(),
            invoke_key: test::INVOKE_KEY.to_owned(),
        };
        test::get_ipc_response(&self.window, request)
            .map_err(|why| why.to_string())?
            .deserialize()
            .map_err(|why| why.to_string())
    }

    fn start(&self, owner: &str, mode: &Value) -> Result<Value, String> {
        let initial = self.send(&json!({"type":"status", "owner":owner}))?;
        let request = json!({"type":"start", "owner":owner, "revision":initial["status"]["revision"], "mode":mode});
        let started = self.send(&request)?;
        assert_eq!(started["status"]["ready"], true);
        assert!(self.send(&request).is_err());
        Ok(started)
    }

    fn edit<T>(
        &self,
        action: impl FnOnce(&mut Workspace) -> Result<T, String>,
    ) -> Result<T, String> {
        let state = self.app.state::<Mutex<Workspace>>();
        let mut workspace = state.lock().map_err(|why| why.to_string())?;
        action(&mut workspace)
    }
}

fn target(status: &Value) -> Value {
    json!({"session":status["status"]["session"], "revision":status["status"]["revision"]})
}

fn voltage(wire: Id) -> Value {
    json!({"number":0,"port":{"type":"voltage","leads":[{"type":"wire","value":wire},{"type":"ground"}]}})
}

#[test]
fn ipc_waveform_keeps_capacitor_charge_between_reads() -> Result<(), String> {
    use tiara_circuit::schematic_document::Pin;
    use tiara_simulation::analysis_request::StartingPoint;
    let mut workspace = Workspace::default();
    workspace.new_document(true);
    let editor = workspace.active_mut();
    editor.sheet.place_pinned_with_value(
        "C",
        Point::new(44, 20),
        vec![
            Pin::new("1", Point::default()),
            Pin::new("2", Point::new(0, 6)),
        ],
        "1u",
    );
    editor.analysis_settings.transient.end_display = "1m".into();
    editor.analysis_settings.transient.starting_point = StartingPoint::ZeroInitialValues;
    let probe = voltage(output(editor)?);
    let owner = editor.interactive_owner();
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let start = client.start(&owner, &json!({"type":"transient"}))?;
    let added = client.send(&json!({"type":"add","target":target(&start),"channels":[probe]}))?;
    for ticks in [[0_u32, 250_000_000], [500_000_000, 750_000_000]] {
        let reply = client.send(&json!({"type":"read","target":target(&added),"ticks":ticks}))?;
        for (i, tick) in ticks.into_iter().enumerate() {
            let volts = reply["frames"][i]["readings"][0]["volts"]
                .as_f64()
                .ok_or("Missing voltage")?;
            let expected = 5.0 * (1.0 - (-f64::from(tick) * 1e-12 / (500.0 * 1e-6)).exp());
            assert!((volts - expected).abs() < 0.003, "{volts} vs {expected}");
        }
    }
    Ok(())
}

#[test]
fn ipc_half_adder_samples_both_sides_of_input_transitions() -> Result<(), String> {
    let mut workspace = Workspace::default();
    *workspace.active_mut() = crate::editor::digital::tests::fixture_editor();
    let path = std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/adder.tsc");
    let owner = workspace.active_mut().open(&path)?.interactive_owner;
    // Input_A is the displayed lane. PSG1 drives it from pin 2.
    let input = workspace
        .active_mut()
        .sheet
        .part_called("PSG1")
        .ok_or("Missing PSG1")?;
    let terminal = json!({"type":"pin","value":{"part":input,"name":"2"}});
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let start = client.start(
        &owner,
        &json!({"type":"digital","endSeconds":0.001,"ideal":true}),
    )?;
    let channel = json!({"number":0,"port":{"type":"logic","terminal":terminal}});
    let added = client.send(&json!({"type":"add","target":target(&start),"channels":[channel]}))?;
    let reply = client.send(&json!({"type":"read","target":target(&added),
        "ticks":[199_999_999,200_000_000,599_999_999,600_000_000]}))?;
    for (index, expected) in ["low", "high", "high", "low"].into_iter().enumerate() {
        assert_eq!(reply["frames"][index]["readings"][0]["level"], expected);
    }
    Ok(())
}

#[test]
fn ipc_divider_devices_tabs_updates_disconnect_and_restart() -> Result<(), String> {
    let mut workspace = Workspace::default();
    let first = workspace.new_document(true);
    let probe = voltage(output(workspace.active_mut())?);
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let dc = client.start(&first.interactive_owner, &json!({"type":"dc"}))?;
    let add = json!({"type":"add","target":target(&dc),"channels":[probe]});
    let a = client.send(&add)?;
    assert!(client.send(&add).is_err());
    let b = client.send(&json!({"type":"add","target":target(&a),"channels":[probe]}))?;
    assert_ne!(a["added"], b["added"]);
    assert_eq!(
        b["status"]["devices"][0]["channels"][0]["units"],
        json!(["V"])
    );
    let read = json!({"type":"read","target":target(&b),"ticks":[0,1,2]});
    let frames = client.send(&read)?;
    assert_eq!(frames["frames"][2]["atPs"], 2);
    assert_eq!(frames["frames"][0]["readings"][0]["volts"], 5.0);
    assert_eq!(frames["frames"][2]["readings"][1]["instance"], b["added"]);
    assert!(client.send(&read).is_err());
    let disconnected = client
        .send(&json!({"type":"update","target":target(&b),"instance":a["added"],"channels":[]}))?;
    assert_eq!(disconnected["status"]["devices"][0]["channels"], json!([]));
    let removed = client
        .send(&json!({"type":"remove","target":target(&disconnected),"instance":a["added"]}))?;
    assert!(
        client
            .send(&json!({"type":"stop","target":target(&b)}))
            .is_err()
    );

    let second = client.edit(|workspace| Ok(workspace.new_document(true)))?;
    let next = client.start(&second.interactive_owner, &json!({"type":"transient"}))?;
    let added = client.send(&json!({"type":"add","target":target(&next),"channels":[probe]}))?;
    let batch = client.send(&json!({"type":"read","target":target(&added),"ticks":[0,100,200]}))?;
    assert_eq!(batch["frames"][2]["readings"][0]["volts"], 5.0);
    let earlier = client.send(&json!({"type":"read","target":target(&removed),"ticks":[3]}))?;
    assert_eq!(earlier["frames"][0]["readings"][0]["instance"], b["added"]);
    client.edit(|workspace| {
        assert_eq!(workspace.snapshot().document_id, second.document_id);
        let close = workspace.prepare_close();
        workspace.finish_close(&close, true)?;
        Ok(())
    })?;
    assert!(
        client
            .send(&json!({"type":"read","target":target(&added),"ticks":[500]}))
            .is_err()
    );
    client.send(&json!({"type":"stop","target":target(&removed)}))?;
    let restart = client.start(&first.interactive_owner, &json!({"type":"dc"}))?;
    assert_ne!(restart["status"]["session"], removed["status"]["session"]);
    assert!(
        client
            .send(&json!({"type":"stop","target":target(&removed)}))
            .is_err()
    );
    Ok(())
}

#[test]
fn ipc_digital_trace_rejects_unknown_channels_and_invalid_batches() -> Result<(), String> {
    let (editor, library, part) = crate::editor::digital::tests::grounded_nand();
    let mut workspace = Workspace::default();
    *workspace.active_mut() = editor;
    let owner = workspace.snapshot().interactive_owner;
    let client = Client::new(workspace, library)?;
    let start = client.start(
        &owner,
        &json!({"type":"digital","endSeconds":1e-6,"ideal":true}),
    )?;
    assert_eq!(start["status"]["ports"], json!(["logic"]));
    assert!(
        client
            .send(&json!({"type":"add","target":target(&start),"channels":[voltage(part)]}))
            .is_err()
    );
    assert!(
        client
            .send(&json!({"type":"add","target":target(&start),"channels":[],"extra":1}))
            .is_err()
    );
    let logic = json!({"type":"logic","terminal":{"type":"pin","value":{"part":part,"name":"Y"}}});
    let added = client.send(
        &json!({"type":"add","target":target(&start),"channels":[{"number":1,"port":logic}]}),
    )?;
    for ticks in [json!([1, 1]), json!([-1]), json!([]), json!([0, 1_000_001])] {
        assert!(
            client
                .send(&json!({"type":"read","target":target(&added),"ticks":ticks}))
                .is_err()
        );
    }
    let batch =
        client.send(&json!({"type":"read","target":target(&added),"ticks":[0,1_000_000]}))?;
    assert_eq!(batch["frames"][1]["readings"][0]["level"], "high");
    Ok(())
}

#[test]
fn ipc_schematic_meter_follows_native_lc_and_applies_temporary_frequency() -> Result<(), String> {
    let path = std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("measurements/series.tsc");
    let mut workspace = Workspace::default();
    workspace.active_mut().symbols = crate::editor::measurement_symbols::symbols();
    let snapshot = workspace.active_mut().open(&path)?;
    let info = serde_json::to_value(&snapshot).map_err(|why| why.to_string())?;
    let meter = &info["impedanceMeters"][0];
    assert_eq!(meter["connected"], true);
    assert_eq!(meter["supportsDc"], true);
    assert_eq!(meter["settings"]["frequencyHz"], 1000.0);
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let start = client.start(&snapshot.interactive_owner, &json!({"type":"impedance"}))?;
    let mut port = json!({"type":"schematicImpedance","meter":meter["id"],"settings":null});
    let mut status = client.send(
        &json!({"type":"add","target":target(&start),"channels":[{"number":7,"port":port}]}),
    )?;
    let instance = status["added"].clone();
    for hz in [1000.0, 100_000.0] {
        let channel = &status["status"]["devices"][0]["channels"][0];
        assert_eq!(channel["kind"], "schematicImpedance");
        assert_eq!(channel["frequencyHz"], hz);
        let reply = client.send(&json!({"type":"measure","target":target(&status)}))?;
        let sample = &reply["readings"][0];
        assert_eq!(sample["instance"], instance);
        assert_eq!(sample["channel"], 7);
        let omega = std::f64::consts::TAU * hz;
        let expected = omega.mul_add(6e-3, -1.0 / (omega * 22e-9));
        let x = sample["impedance"]["imaginary"]
            .as_f64()
            .ok_or("Missing reactance")?;
        assert!((x - expected).abs() < 1e-7);
        port["settings"] = json!({"mode":"impedance","frequencyHz":100_000.0});
        status = client.send(
            &json!({"type":"update","target":target(&status),"instance":instance,
            "channels":[{"number":7,"port":port}]}),
        )?;
    }
    let mut profile = tiara_instrument_lcr_meter::Profile::default();
    profile.settings.frequency = tiara_instrument_lcr_meter::Frequency::Khz100;
    let both = add_lcr(&client, &status, &meter["id"], profile)?;
    let readings = client.send(&json!({"type":"measure","target":target(&both)}))?;
    let panel = &readings["readings"][1]["panel"];
    let omega = std::f64::consts::TAU * 100_000.0;
    let expected = 6e-3 - 1.0 / (omega * omega * 22e-9);
    let inductance = panel["display"]["primary"]["value"]
        .as_f64()
        .ok_or("Missing inductance")?;
    assert!(
        (inductance - expected).abs()
            <= panel["resolution"].as_f64().ok_or("Missing resolution")? / 2.0
    );
    status = both;
    client.send(&json!({"type":"stop","target":target(&status)}))?;
    client.edit(|workspace| {
        let after = serde_json::to_value(workspace.snapshot()).map_err(|why| why.to_string())?;
        assert_eq!(after["impedanceMeters"], info["impedanceMeters"]);
        assert_eq!(after["modified"], info["modified"]);
        Ok(())
    })
}

fn series_meter(kind: &str) -> Result<(Client, Value, Id), String> {
    use tiara_circuit::schematic_document::{Pin, WireKind};
    let mut workspace = Workspace::default();
    let editor = workspace.active_mut();
    let sheet = &mut editor.sheet;
    let pins = || {
        vec![
            Pin::new("1", Point::default()),
            Pin::new("2", Point::new(0, 8)),
        ]
    };
    sheet.place_pinned_with_value("R", Point::default(), pins(), "220");
    let value = match kind {
        "L" => "10m",
        "C" => "1u",
        _ => "100",
    };
    sheet.place_pinned_with_value(kind, Point::new(0, 12), pins(), value);
    sheet.draw_wire(Point::new(0, 8), Point::new(0, 12), WireKind::Wire);
    let id = sheet.place_pinned_with_value(
        "ImpedanceMeter",
        Point::new(8, 0),
        vec![
            Pin::new("+", Point::default()),
            Pin::new("-", Point::new(0, 20)),
        ],
        "120",
    );
    for y in [0, 20] {
        sheet.draw_wire(Point::new(0, y), Point::new(8, y), WireKind::Wire);
    }
    let owner = editor.interactive_owner();
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let start = client.start(&owner, &json!({"type":"impedance"}))?;
    Ok((client, start, id))
}

fn add_lcr(
    client: &Client,
    status: &Value,
    meter: &Value,
    profile: tiara_instrument_lcr_meter::Profile,
) -> Result<Value, String> {
    client.send(&json!({"type":"add","target":target(status),"channels":[{"number":4,"port":{"type":"schematicLcr","meter":meter,"profile":profile}}]}))
}

#[test]
fn ipc_quick_and_lcr_use_the_same_signed_impedance_and_correct_equivalents() -> Result<(), String> {
    use tiara_instrument_lcr_meter::{Function, Profile, Settings};
    let omega = std::f64::consts::TAU * 1000.0;
    for (kind, function, x) in [
        ("L", Function::Inductance, omega * 0.01),
        ("C", Function::Capacitance, -1.0 / (omega * 1e-6)),
    ] {
        let (client, start, id) = series_meter(kind)?;
        let quick=client.send(&json!({"type":"add","target":target(&start),"channels":[{"number":0,"port":{
            "type":"schematicImpedance","meter":id,"settings":{"mode":"impedance","frequencyHz":1000.0}}}]}))?;
        let profile = Profile {
            settings: Settings {
                function,
                ..Settings::default()
            },
            ..Profile::default()
        };
        let mut status = add_lcr(&client, &quick, &json!(id), profile)?;
        let instance = status["added"].clone();
        for key in ["representation", "model"] {
            let control = if key == "model" {
                json!({"type":key})
            } else {
                json!({"type":key,"value":"rectangular"})
            };
            status=client.send(&json!({"type":"lcr","target":target(&status),"instance":instance,"channel":4,"control":control}))?;
            let reply = client.send(&json!({"type":"measure","target":target(&status)}))?;
            let z = &reply["readings"][0]["impedance"];
            let panel = &reply["readings"][1]["panel"];
            let display = &panel["display"];
            assert_eq!(panel["profile"]["representation"], "rectangular");
            let r = 220.0_f64;
            for (name, expected) in [
                ("real", r),
                ("imaginary", x),
                ("magnitude", x.hypot(r)),
                ("phase", x.atan2(r).to_degrees()),
            ] {
                for actual in [&display["impedance"][name], &z[name]] {
                    assert!((actual.as_f64().ok_or("Missing coordinate")? - expected).abs() < 1e-7);
                }
            }
            let equivalent = if key == "model" {
                x.mul_add(x, r * r) / x
            } else {
                x
            };
            let expected = if kind == "L" {
                equivalent / omega
            } else {
                -1.0 / (omega * equivalent)
            };
            let actual = display["primary"]["value"]
                .as_f64()
                .ok_or("Missing component")?;
            assert!(
                (actual - expected).abs()
                    <= panel["resolution"].as_f64().ok_or("Missing resolution")? / 2.0
            );
        }
        let one =
            client.send(&json!({"type":"remove","target":target(&status),"instance":instance}))?;
        let reply = client.send(&json!({"type":"measure","target":target(&one)}))?;
        assert_eq!(reply["readings"][0]["instance"], quick["added"]);
    }
    Ok(())
}

#[test]
fn ipc_lcr_manual_resistance_reports_d_and_q_and_recalls_its_defaults() -> Result<(), String> {
    use tiara_instrument_lcr_meter::{Function, Profile, Settings};

    let (client, start, id) = series_meter("L")?;
    let profile = Profile {
        settings: Settings {
            function: Function::Resistance,
            ..Settings::default()
        },
        ..Profile::default()
    };
    let mut status = add_lcr(&client, &start, &json!(id), profile)?;
    let instance = status["added"].clone();
    let press = |status: &Value, key: &str| {
        client.send(&json!({
            "type": "lcr", "target": target(status), "instance": instance,
            "channel": 4, "control": { "type": key }
        }))
    };
    let x = std::f64::consts::TAU * 1000.0 * 0.01;
    for (name, expected) in [("dissipation", 220.0 / x), ("quality", x / 220.0)] {
        status = press(&status, "secondary")?;
        let reply = client.send(&json!({"type":"measure","target":target(&status)}))?;
        let panel = &reply["readings"][0]["panel"];
        assert_eq!(
            panel["profile"]["defaults"]["resistance"]["secondary"],
            name
        );
        assert_eq!(panel["display"]["function"], "resistance");
        let secondary = &panel["display"]["secondary"];
        assert_eq!(secondary[0], name);
        let value = secondary[1]["value"]
            .as_f64()
            .ok_or("Missing D/Q reading")?;
        assert!((value - expected).abs() < 1e-10);
    }
    for (function, secondary) in [
        ("impedance", "phase"),
        ("inductance", "quality"),
        ("capacitance", "dissipation"),
        ("resistance", "quality"),
    ] {
        status = press(&status, "function")?;
        let panel = &status["status"]["devices"][0]["channels"][0]["lcr"];
        assert_eq!(panel["profile"]["settings"]["function"], function);
        assert_eq!(panel["profile"]["settings"]["secondary"], secondary);
    }
    Ok(())
}

#[test]
fn ipc_lcr_shares_one_test_with_independent_hold_and_recording() -> Result<(), String> {
    use tiara_instrument_lcr_meter::{Function, Profile, Settings};
    for (kind, function, expected) in [
        ("L", Function::Inductance, 0.01),
        ("C", Function::Capacitance, 1e-6),
        ("R", Function::Resistance, 320.0),
    ] {
        let (client, start, id) = series_meter(kind)?;
        let profile = Profile {
            settings: Settings {
                function,
                ..Settings::default()
            },
            ..Profile::default()
        };
        let first = add_lcr(&client, &start, &json!(id), profile)?;
        let both = add_lcr(&client, &first, &json!(id), profile)?;
        let measure =
            |status: &Value| client.send(&json!({"type":"measure","target":target(status)}));
        let press = |status: &Value, instance: &Value, key: &str| {
            client.send(&json!({"type":"lcr","target":target(status),"instance":instance,"channel":4,"control":{"type":key}}))
        };
        let reply = measure(&both)?;
        for index in 0..2 {
            let reading = &reply["readings"][index];
            assert_eq!(reading["type"], "lcr");
            let number = reading["panel"]["display"]["primary"]["value"]
                .as_f64()
                .ok_or("Missing LCR value")?;
            assert!(
                (number - expected).abs() < expected * 1e-10,
                "{kind} {number}"
            );
        }
        let held = press(&both, &first["added"], "hold")?;
        assert!(measure(&both).is_err());
        assert!(press(&held, &both["added"], "frequency").is_err());
        assert!(press(&held, &json!("0"), "hold").is_err());
        let waiting = press(&held, &first["added"], "hold")?;
        let record = press(&waiting, &both["added"], "record")?;
        let channels = &record["status"]["devices"];
        assert_eq!(channels[0]["channels"][0]["lcr"]["hold"], "waiting");
        for index in 0..2 {
            assert_eq!(channels[index]["channels"][0]["lcr"]["pending"], true);
        }
        let reply = measure(&record)?;
        for index in 0..2 {
            assert_eq!(reply["readings"][index]["panel"]["pending"], false);
        }
        assert_eq!(reply["readings"][0]["panel"]["hold"], "frozen");
        assert_eq!(reply["readings"][0]["panel"]["samples"], 0);
        assert_eq!(reply["readings"][1]["panel"]["samples"], 1);
        let one = client
            .send(&json!({"type":"remove","target":target(&record),"instance":first["added"]}))?;
        assert!(press(&one, &both["added"], "dcr").is_err());
        let next = press(&one, &both["added"], "frequency")?;
        let reset = &next["status"]["devices"][0]["channels"][0]["lcr"];
        assert_eq!(reset["samples"], 0);
        assert_eq!(reset["pending"], false);
        assert!(reset["recording"].is_null());
        assert_eq!(
            next["status"]["devices"][0]["channels"][0]["frequencyHz"],
            10000.0
        );
    }
    Ok(())
}

#[test]
fn ipc_schematic_meter_checks_series_networks_and_rejects_bad_updates() -> Result<(), String> {
    for kind in ["R", "C", "L"] {
        let (client, start, id) = series_meter(kind)?;
        let channel = |settings: Value| json!({"number":0,"port":{"type":"schematicImpedance","meter":id,"settings":settings}});
        let mut status = client.send(
            &json!({"type":"add","target":target(&start),"channels":[channel(Value::Null)]}),
        )?;
        let instance = status["added"].clone();
        for hz in [120.0, 10_000.0] {
            let update = |settings| {
                client.send(&json!({"type":"update","target":target(&status),"instance":instance,"channels":[channel(settings)]}))
            };
            assert!(update(json!({"mode":"resistance"})).is_err());
            assert!(update(json!({"mode":"impedance","frequencyHz":0})).is_err());
            status = update(json!({"mode":"impedance","frequencyHz":hz}))?;
            let measure = || client.send(&json!({"type":"measure","target":target(&status)}));
            let first = measure()?;
            assert_eq!(first["readings"][0]["sample"], 1);
            assert_eq!(first["readings"][0]["settled"], false);
            let reply = measure()?;
            assert_eq!(reply["readings"][0]["sample"], 2);
            assert_eq!(reply["readings"][0]["settled"], true);
            assert_eq!(
                first["readings"][0]["impedance"],
                reply["readings"][0]["impedance"]
            );
            let omega = std::f64::consts::TAU * hz;
            let (r, x) = match kind {
                "L" => (220.0, omega * 0.01),
                "C" => (220.0, -1.0 / (omega * 1e-6)),
                _ => (320.0, 0.0),
            };
            for (name, expected) in [
                ("magnitude", x.hypot(r)),
                ("phase", x.atan2(r).to_degrees()),
            ] {
                let result = reply["readings"][0]["impedance"][name]
                    .as_f64()
                    .ok_or("Missing impedance")?;
                assert!(
                    (result - expected).abs() < 1e-7,
                    "{kind} {hz} Hz {name} {result} vs {expected}"
                );
            }
        }
    }
    Ok(())
}

#[test]
fn ipc_compact_impedance_keeps_dc_samples_independent_on_one_meter() -> Result<(), String> {
    use tiara_circuit::schematic_document::Pin;
    let (mut editor, _) = super::impedance::network()?;
    let meter = editor.sheet.place_pinned(
        "Ohmmeter",
        Point::new(28, 0),
        vec![
            Pin::new("1", Point::default()),
            Pin::new("2", Point::new(0, 8)),
        ],
    );
    let mut workspace = Workspace::default();
    *workspace.active_mut() = editor;
    let owner = workspace.snapshot().interactive_owner;
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let start = client.start(&owner, &json!({"type":"impedance"}))?;
    let add = |status: &Value| {
        client.send(&json!({
            "type":"add", "target":target(status), "channels":[{"number":0,
            "port":{"type":"schematicImpedance","meter":meter,"settings":{"mode":"resistance"}}}]
        }))
    };
    let measure = |status: &Value| client.send(&json!({"type":"measure","target":target(status)}));
    let first = add(&start)?;
    let initial = measure(&first)?;
    assert_eq!(initial["readings"][0]["settled"], false);
    let both = add(&first)?;
    let reply = measure(&both)?;
    for (index, sample) in [(0, 2), (1, 1)] {
        let reading = &reply["readings"][index];
        assert_eq!(reading["impedance"]["real"], 2000.0);
        assert_eq!(reading["impedance"]["imaginary"], 0.0);
        assert_eq!(reading["sample"], sample);
        assert_eq!(reading["settled"], index == 0);
    }
    let stopped =
        client.send(&json!({"type":"remove","target":target(&both),"instance":first["added"]}))?;
    assert!(measure(&both).is_err());
    let reply = measure(&stopped)?;
    assert_eq!(reply["readings"][0]["instance"], both["added"]);
    assert_eq!(reply["readings"][0]["sample"], 2);
    assert_eq!(reply["readings"][0]["settled"], true);
    Ok(())
}

#[test]
fn ipc_impedance_reports_finite_open_and_short_with_explicit_channel_ids() -> Result<(), String> {
    let (editor, [_, _, wire]) = super::impedance::network()?;
    let mut workspace = Workspace::default();
    *workspace.active_mut() = editor;
    let owner = workspace.snapshot().interactive_owner;
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let start = client.start(&owner, &json!({"type":"impedance"}))?;
    let r = json!({"type":"wire","value":wire});
    let g = json!({"type":"ground"});
    let channels = json!([
        {"number":1,"port":{"type":"impedance","leads":[r,g]}},
        {"number":2,"port":{"type":"impedance","leads":[null,g],"frequencyHz":120.0}},
        {"number":3,"port":{"type":"impedance","leads":[r,r],"frequencyHz":1000.0}}
    ]);
    let added = client.send(&json!({"type":"add","target":target(&start),"channels":channels}))?;
    let reply = client.send(&json!({"type":"measure","target":target(&added)}))?;
    assert_eq!(reply["readings"][0]["impedance"]["real"], 2000.0);
    assert_eq!(reply["readings"][1]["type"], "open");
    assert_eq!(reply["readings"][2]["type"], "short");
    assert_eq!(reply["readings"][2]["channel"], 3);
    for index in 0..3 {
        let reading = &reply["readings"][index];
        assert!(reading.get("sample").is_none());
        assert!(reading.get("settled").is_none());
    }
    Ok(())
}
