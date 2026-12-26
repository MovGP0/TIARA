use super::sequence::{panel, placed};
use super::*;

#[test]
fn ipc_placed_supply_records_at_clock_edges_and_analyzes_stopped_data() -> Result<(), String> {
    let (client, added, id) = placed()?;
    let press = |reply: &Value, command: Value| control(&client, reply, &id, &command);
    assert!(press(&added, json!({"recorder":{"start":0}})).is_err());
    let on = press(&added, json!({"all":true}))?;
    let origin = acquire(&client, &on, &id)?;
    let start = origin["status"]["lastPs"]
        .as_u64()
        .ok_or("Missing initial time")?;
    let run = press(&origin, json!({"recorder":{"start":2}}))?;
    assert_eq!(panel(&run)["recorder"]["running"], true);
    assert!(press(&run, json!({"recorder":{"start":1}})).is_err());
    assert!(press(&run, json!({"recorder":"clear"})).is_err());
    let first = acquire(&client, &run, &id)?;
    assert_eq!(first["status"]["lastPs"], start + 2_000_000_000_000);
    let sample = &panel(&first)["recorder"]["samples"][0];
    assert_eq!(sample["seconds"], 2);
    for (i, ohms) in [10., 20., 50.].into_iter().enumerate() {
        let c = &sample["channels"][i];
        near(&c["volts"], 5.)?;
        near(&c["amperes"], 5. / ohms)?;
        near(&c["watts"], 25. / ohms)?;
    }
    let mut settings = panel(&first)["settings"].clone();
    settings["channels"][0]["volts"] = json!(8.);
    let changed = press(&first, json!({"settings":settings}))?;
    let second = acquire(&client, &changed, &id)?;
    let off = press(&second, json!({"all":false}))?;
    let third = acquire(&client, &off, &id)?;
    assert_eq!(third["status"]["lastPs"], start + 6_000_000_000_000);
    let stopped = press(&third, json!({"recorder":"stop"}))?;
    let report = &panel(&stopped)["recorder"];
    assert_eq!(report["stop"], "manual");
    assert_eq!(report["samples"].as_array().map(Vec::len), Some(3));
    near(&report["samples"][2]["channels"][2]["watts"], 0.)?;
    let analyze = |channel: u8| {
        json!({"recorder":{"analyze":{
        "channel":channel, "quantity":"power", "startSeconds":2, "endSeconds":4}}})
    };
    assert!(press(&stopped, analyze(0)).is_err());
    let inspected = press(&stopped, analyze(1))?;
    let result = &panel(&inspected)["recorder"]["analysis"];
    let low = 25. / 10.;
    let high = 64. / 10.;
    assert_eq!(result["count"], 2);
    assert_eq!(result["quantity"], "power");
    near(&result["mean"], f64::midpoint(low, high))?;
    near(&result["variance"], f64::powi((high - low) / 2., 2))?;
    near(&result["range"], high - low)?;
    assert_eq!(panel(&inspected)["recorder"]["samples"], report["samples"]);
    let cleared = press(&inspected, json!({"recorder":"clear"}))?;
    assert_eq!(panel(&cleared)["recorder"]["samples"], json!([]));
    Ok(())
}
