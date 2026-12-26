//! Exercise the actual Tauri wire representation and the settled DC scheduler.
use super::{Client, Value, acquire, add_supply, circuit, control, json, limits, near, target};

const SAFE: u64 = (1 << 53) - 1;
const SECOND: u64 = 1_000_000_000_000;
const HOURS_80: u64 = 288_000 * SECOND;

fn advance(client: &Client, state: &Value, id: &Value, delta: u64) -> Result<Value, String> {
    let delta_ps = if delta <= SAFE {
        json!(delta)
    } else {
        json!(delta.to_string())
    };
    client.send(&json!({
        "type":"advancePower", "target":target(state), "instance":id, "deltaPs":delta_ps
    }))
}

#[test]
fn ipc_dc_reads_keep_adjacent_ticks_exact_and_reject_lossy_or_reordered_batches()
-> Result<(), String> {
    let (client, start, channels) = circuit()?;
    let probe = client.send(&json!({"type":"add","target":target(&start),"channels":channels}))?;
    let read =
        |times: Value| client.send(&json!({"type":"read","target":target(&probe),"ticks":times}));
    let last = || {
        client
            .send(&json!({"type":"status","owner":probe["status"]["owner"]}))
            .map(|report| report["status"]["lastPs"].clone())
    };

    let short = read(json!([0, 1]))?;
    assert_eq!(short["frames"][0]["atPs"], 0);
    assert_eq!(short["frames"][1]["atPs"], 1);
    assert_eq!(last()?, 1);
    for invalid in [
        json!([SAFE, SAFE + 1]),
        json!([SAFE, "9007199254740992", "9007199254740992"]),
        json!(["9007199254740992", SAFE]),
        json!(["9007199254740992.0"]),
        json!(["9.007199254740992e15"]),
        json!(["09007199254740992"]),
        json!(["1000000000000000001"]),
        json!(["18446744073709551616"]),
    ] {
        assert!(read(invalid).is_err());
        assert_eq!(last()?, 1);
    }
    let edges = read(json!([
        SAFE - 1,
        SAFE,
        "9007199254740992",
        "9007199254740993"
    ]))?;
    for (i, expected) in [
        json!(SAFE - 1),
        json!(SAFE),
        json!("9007199254740992"),
        json!("9007199254740993"),
    ]
    .iter()
    .enumerate()
    {
        let frame = &edges["frames"][i];
        assert_eq!(&frame["atPs"], expected);
        near(&frame["readings"][0]["volts"], 0.0)?;
    }
    assert_eq!(last()?, "9007199254740993");
    assert!(read(json!(["9007199254740993"])).is_err());
    let tail = read(json!(["9007199254740994"]))?;
    assert_eq!(tail["frames"][0]["atPs"], "9007199254740994");
    let end = read(json!(["999999999999999999", "1000000000000000000"]))?;
    assert_eq!(end["frames"][0]["atPs"], "999999999999999999");
    assert_eq!(last()?, "1000000000000000000");
    Ok(())
}

fn trace(frame: &Value) -> &Value {
    &frame["status"]["devices"][1]["load"]["waveform"]["samples"]
}

#[test]
fn ipc_placed_load_rolls_at_eighty_hours_and_keeps_one_picosecond_timer_edges() -> Result<(), String>
{
    let (client, added, id) = limits::placed()?;
    let supply = &added["status"]["devices"][0]["instance"];
    let press = |state: &Value, command: Value| {
        client.send(&json!({"type":"load","target":target(state),"instance":id,"control":command}))
    };
    // Legacy profiles omit optional range, test, sense and program fields.
    let settings = json!({
        "mode":"cc", "amperes":0.2, "volts":5.0, "ohms":10.0, "watts":5.0,
        "dynamic":false, "highAmperes":0.5, "lowSeconds":0.001, "highSeconds":0.001,
        "slewAmperesPerSecond":2.5e6
    });
    let configured = press(&added, json!({"settings":settings}))?;
    let view = press(
        &configured,
        json!({"display":{"view":{
            "mode":"roll", "seconds":288_000, "quantity":"power"
        }}}),
    )?;
    let display = press(&view, json!({"display":{"enabled":true}}))?;
    let on = press(&display, json!({"all":true}))?;
    let mut frame = acquire(&client, &on, &id)?;
    assert_eq!(frame["status"]["lastPs"], 0);
    assert!(advance(&client, &frame, &id, 0).is_err());
    assert!(advance(&client, &frame, &id, 1_000_000_000_000_000_001).is_err());
    assert!(
        client
            .send(&json!({
                "type":"advancePower","target":target(&frame),"instance":id,"deltaPs":SAFE+1
            }))
            .is_err()
    );
    let ticks = [
        json!(0),
        json!(1),
        json!(SAFE - 1),
        json!(SAFE),
        json!("9007199254740992"),
        json!("9007199254740993"),
        json!("288000000000000000"),
    ];
    for (i, delta) in [1, SAFE - 2, 1, 1, 1, HOURS_80 - (SAFE + 2)]
        .into_iter()
        .enumerate()
    {
        frame = advance(&client, &frame, &id, delta)?;
        assert_eq!(frame["status"]["lastPs"], ticks[i + 1]);
    }
    // A valid standalone delta can still overflow the current clock.
    assert!(advance(&client, &frame, &id, 1_000_000 * SECOND).is_err());
    assert_eq!(trace(&frame).as_array().map(Vec::len), Some(ticks.len()));
    for (index, tick) in ticks.iter().enumerate() {
        let sample = &trace(&frame)[index];
        assert_eq!(&sample["atPs"], tick);
        near(&sample["volts"], 5.)?;
        near(&sample["amperes"], 0.2)?;
    }
    let channels = &frame["status"]["devices"][0]["supply"]["settings"]["channels"];
    let programmed = control(
        &client,
        &frame,
        supply,
        &json!({"settings":{
            "channels":channels, "programs":[{"cycles":1,"end":"last","groups":[
                {"volts":5.,"currentLimit":1.,"seconds":1e-12},
                {"volts":4.,"currentLimit":1.,"seconds":0.001}
            ]},null,null]
        }}),
    )?;
    let armed = control(
        &client,
        &programmed,
        supply,
        &json!({"timer":{"channel":1,"enabled":true}}),
    )?;
    // The pending start and timer edge must both precede the requested jump.
    let first = advance(&client, &armed, &id, SECOND)?;
    assert_eq!(first["status"]["lastPs"], "288000000000000001");
    assert_eq!(trace(&first)[0]["atPs"], 1);
    let timer =
        |state: &Value| state["status"]["devices"][0]["supply"]["timers"][0]["nextPs"].clone();
    assert_eq!(timer(&first), "288000000000000002");
    let second = advance(&client, &first, &id, SECOND)?;
    assert_eq!(second["status"]["lastPs"], "288000000000000002");
    assert_eq!(timer(&second), "288000001000000002");
    assert_eq!(trace(&second)[0]["atPs"], SAFE - 1);
    let last = trace(&second)
        .as_array()
        .and_then(|rows| rows.last())
        .ok_or("Missing rolled sample")?;
    assert_eq!(last["atPs"], "288000000000000002");
    near(&last["volts"], 4.)?;
    let done = advance(&client, &second, &id, SECOND)?;
    assert_eq!(done["status"]["lastPs"], "288000001000000002");
    assert!(timer(&done).is_null());
    Ok(())
}

fn samples(state: &Value, index: usize) -> &Value {
    &state["status"]["devices"][index]["supply"]["recorder"]["samples"]
}

#[test]
fn ipc_power_advance_honors_dynamic_load_sampling_after_a_long_idle_period() -> Result<(), String> {
    let (client, added, id) = limits::placed()?;
    let press = |state: &Value, command: Value| {
        client.send(&json!({"type":"load","target":target(state),"instance":id,"control":command}))
    };
    let initial = acquire(&client, &added, &id)?;
    let epoch = advance(&client, &initial, &id, HOURS_80)?;
    let mut settings = epoch["status"]["devices"][1]["load"]["settings"].clone();
    settings["dynamic"] = json!(true);
    settings["amperes"] = json!(0.1);
    settings["highAmperes"] = json!(0.5);
    settings["lowSeconds"] = json!(0.001);
    settings["highSeconds"] = json!(0.001);
    let configured = press(&epoch, json!({"settings":settings}))?;
    let running = press(&configured, json!({"all":true}))?;
    let start = acquire(&client, &running, &id)?;
    assert_eq!(start["status"]["lastPs"], (HOURS_80 + 1).to_string());
    // The usual ten samples per dwell still apply after entering a long epoch.
    let sampled = advance(&client, &start, &id, SECOND)?;
    assert_eq!(
        sampled["status"]["lastPs"],
        (HOURS_80 + 1 + 100_000_000).to_string()
    );
    let precise = advance(&client, &sampled, &id, 1)?;
    assert_eq!(
        precise["status"]["lastPs"],
        (HOURS_80 + 2 + 100_000_000).to_string()
    );
    near(
        &precise["status"]["devices"][1]["load"]["readings"][0]["amperes"],
        0.1,
    )
}

#[test]
fn ipc_supply_recorders_keep_independent_periods_and_an_exact_long_epoch() -> Result<(), String> {
    let (client, start, channels) = circuit()?;
    let one = add_supply(&client, &start, &channels)?;
    let first = &one["added"];
    let two = add_supply(&client, &one, &channels)?;
    let second = &two["added"];
    // Both recorders observe the same clock, but only one supply drives the load.
    let on = control(
        &client,
        &two,
        first,
        &json!({"output":{"channel":1,"enabled":true}}),
    )?;
    let initial = acquire(&client, &on, first)?;
    let epoch = advance(&client, &initial, first, SAFE + 2)?;
    let slow = control(&client, &epoch, first, &json!({"recorder":{"start":99999}}))?;
    let both = control(&client, &slow, second, &json!({"recorder":{"start":50000}}))?;
    let fast = advance(&client, &both, first, HOURS_80)?;
    assert_eq!(
        fast["status"]["lastPs"],
        (SAFE + 2 + 50_000 * SECOND).to_string()
    );
    assert_eq!(samples(&fast, 0), &json!([]));
    let zero = &samples(&fast, 1)[0];
    assert_eq!(zero["atPs"], fast["status"]["lastPs"]);
    assert_eq!(zero["seconds"], 50_000);
    near(&zero["channels"][0]["watts"], 0.)?;
    let next = acquire(&client, &fast, second)?;
    let due = SAFE + 2 + 99_999 * SECOND;
    assert_eq!(next["status"]["lastPs"], due.to_string());
    let row = &samples(&next, 0)[0];
    assert_eq!(row["atPs"], due.to_string());
    assert_eq!(row["seconds"], 99_999);
    near(&row["channels"][0]["watts"], 25. / 100.)?;
    let stopped = control(&client, &next, second, &json!({"recorder":"stop"}))?;
    let last = advance(&client, &stopped, first, HOURS_80)?;
    let channel = &samples(&last, 0)[1];
    assert_eq!(channel["atPs"], (due + 99_999 * SECOND).to_string());
    assert_eq!(channel["seconds"], 199_998);
    assert_eq!(samples(&last, 1), samples(&fast, 1));
    let cleared = control(&client, &last, second, &json!({"recorder":"clear"}))?;
    assert_eq!(samples(&cleared, 1), &json!([]));
    assert_eq!(samples(&cleared, 0), samples(&last, 0));
    Ok(())
}

#[test]
fn ipc_dc_meters_attached_after_eighty_hours_publish_exact_sample_times() -> Result<(), String> {
    let (client, start, channels) = circuit()?;
    let added = add_supply(&client, &start, &channels)?;
    let id = &added["added"];
    let on = control(
        &client,
        &added,
        id,
        &json!({"output":{"channel":1,"enabled":true}}),
    )?;
    let first = acquire(&client, &on, id)?;
    let epoch = advance(&client, &first, id, HOURS_80)?;
    let pair = super::meters(&client, &epoch, &channels)?;
    let measured = advance(&client, &pair, id, 1)?;
    for index in [1, 2] {
        let meter = &measured["status"]["devices"][index]["meter"];
        assert_eq!(
            meter["schedule"]["lastReadingPs"],
            (HOURS_80 + 1).to_string()
        );
        assert!(meter["schedule"]["nextPs"].is_string());
        near(&meter["reading"]["value"], 5.)?;
    }
    Ok(())
}

#[test]
fn ipc_automatic_dc_step_stops_on_the_last_representable_tick() -> Result<(), String> {
    let (client, start, channels) = circuit()?;
    let added = add_supply(&client, &start, &channels)?;
    let id = &added["added"];
    let first = acquire(&client, &added, id)?;
    let near_end = advance(&client, &first, id, 1_000_000 * SECOND - 1)?;
    let final_point = acquire(&client, &near_end, id)?;
    assert_eq!(final_point["status"]["lastPs"], "1000000000000000000");
    assert!(acquire(&client, &final_point, id).is_err());
    Ok(())
}
