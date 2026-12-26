use super::*;

#[test]
fn ipc_network_segmented_markers_and_solt_do_not_reacquire_or_cross_owners() -> Result<(), String> {
    let (client, start, input, mut output) = fixture(true)?;
    output["number"] = json!(2);
    let mut settings = json!(Network::default());
    settings["fixture"] = json!(true);
    settings["segments"] = json!([
        {"startHz":1e5,"stopHz":3e5,"points":3,"enabled":true},
        {"startHz":2e6,"stopHz":3e6,"points":3,"enabled":true}
    ]);
    settings["markersHz"] = json!([2e5, 1e6]);
    let add = |status: &Value| {
        client.send(&json!({"type":"addNetwork","target":target(status),"settings":settings,"channels":[input,output]}))
    };
    let first = add(&start)?;
    let mut state = add(&first)?;
    let id = &first["added"];
    let command = |current: &Value, control: Value| {
        client.send(
            &json!({"type":"network","target":target(current),"instance":id,"control":control}),
        )
    };
    let panel = |current: &Value| current["status"]["devices"][0]["network"].clone();
    assert!(command(&state, json!({"apply":"solt"})).is_err());
    for port in 0..2 {
        for standard in ["open", "short", "load", "through"] {
            state = command(&state, json!({"collect":{"port":port,"standard":standard}}))?;
        }
    }
    state = command(&state, json!({"apply":"solt"}))?;
    assert!(panel(&state)["trace"].is_null());
    let sweep = |current: &Value| {
        client.send(&json!({"type":"acquire","target":target(current),"instance":id}))
    };
    state = sweep(&state)?;
    let trace = &panel(&state)["trace"];
    assert_eq!(trace["points"].as_array().ok_or("no points")?.len(), 6);
    assert!(trace["markers"][1].is_null());
    level(&trace["points"][4]["db"], gain_db(6e12_f64.sqrt()), 1e-6)?;
    assert!(trace["points"][4]["delaySeconds"].is_number());
    let fixed = command(&state, json!({"fixMarker":{"marker":0,"fixed":true}}))?;
    assert!(panel(&fixed)["markers"][0]["fixed"].is_object());
    assert!(command(&state, json!("reset")).is_err());
    let domain = json!({"direction":"all","slope":"falling","targetDb":gain_db(2e5),"startHz":1e5,"stopHz":3e5,"tracking":true});
    let searched = command(&fixed, json!({"searchMarker":{"marker":1,"search":domain}}))?;
    assert_eq!(panel(&searched)["trace"]["points"], trace["points"]);
    assert_eq!(panel(&searched)["calibration"]["active"], "solt");
    assert!(panel(&searched)["markers"][1]["tracking"].is_object());
    let other = &searched["status"]["devices"][1]["network"];
    assert!(other["trace"].is_null() && other["calibration"]["active"].is_null());
    let disconnected = client.send(
        &json!({"type":"update","target":target(&searched),"instance":id,"channels":[input]}),
    )?;
    assert!(panel(&disconnected)["calibration"]["active"].is_null());
    assert!(sweep(&disconnected).is_err());
    Ok(())
}
#[test]
fn ipc_network_stop_rejects_an_in_flight_sweep() -> Result<(), String> {
    let (client, start, input, mut output) = fixture(true)?;
    output["number"] = json!(2);
    let status=client.send(&json!({"type":"addNetwork","target":target(&start),"settings":Network::default(),"channels":[input,output]}))?;
    let pending = client
        .edit(|workspace| {
            let destination =
                serde_json::from_value(target(&status)).map_err(|why| why.to_string())?;
            crate::editor::instrument_ipc::ReadJob::acquire(
                workspace,
                destination,
                status["added"].as_str().ok_or("Missing network analyzer")?,
            )
        })?
        .execute();
    client.send(&json!({"type":"stop","target":target(&status)}))?;
    client.edit(|workspace| {
        assert!(pending.accept(workspace).is_err());
        Ok(())
    })
}

#[test]
fn ipc_network_extensions_memory_and_limits_reprocess_the_same_stopped_sweep() -> Result<(), String>
{
    let (client, start, input, mut output) = fixture(true)?;
    output["number"] = json!(2);
    let mut settings = json!(Network::default());
    settings["points"] = json!(3);
    let added=client.send(&json!({"type":"addNetwork","target":target(&start),"settings":settings,"channels":[input,output]}))?;
    let id = &added["added"];
    let command = |current: &Value, control: Value| {
        client.send(
            &json!({"type":"network","target":target(current),"instance":id,"control":control}),
        )
    };
    let panel = |current: &Value| current["status"]["devices"][0]["network"].clone();
    let raw = client.send(&json!({"type":"acquire","target":target(&added),"instance":id}))?;
    assert!(command(&raw, json!({"traceMath":"ratio"})).is_err());
    let saved = command(&raw, json!("storeMemory"))?;
    let mut ports = json!([{"enabled":true,"delaySeconds":2.5e-7,"lossDb":6.},{"enabled":false,"delaySeconds":0.,"lossDb":0.}]);
    let extended = command(&saved, json!({"extensions":ports}))?;
    assert_eq!(
        panel(&extended)["processing"]["memory"],
        panel(&raw)["trace"]["points"]
    );
    let ratio = command(&extended, json!({"traceMath":"ratio"}))?;
    let point = &panel(&ratio)["trace"]["points"][2];
    level(&point["phaseDegrees"], 90., 1e-8)?;
    level(&point["db"], 6., 1e-8)?;
    let limits = json!({"enabled":true,"visible":false,"segments":[{"kind":"upper","axis":"magnitude","startHz":1e3,"stopHz":1e6,"start":5.,"stop":5.}]});
    let fail = command(&ratio, json!({"networkLimits":limits}))?;
    assert_eq!(panel(&fail)["limits"]["status"], "fail");
    assert_eq!(panel(&fail)["limits"]["checked"], 3);
    let off = command(&fail, json!({"traceMath":"off"}))?;
    ports[0]["enabled"] = json!(false);
    let restored = command(&off, json!({"extensions":ports}))?;
    assert_eq!(panel(&restored)["limits"]["status"], "pass");
    assert_eq!(panel(&restored)["trace"], panel(&raw)["trace"]);
    settings["format"] = json!("polar");
    let polar = command(&restored, json!({"settings":settings}))?;
    assert_eq!(panel(&polar)["limits"]["status"], "off");
    assert_eq!(panel(&polar)["trace"], panel(&raw)["trace"]);
    Ok(())
}
