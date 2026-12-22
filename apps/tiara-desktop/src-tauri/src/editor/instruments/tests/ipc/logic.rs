use super::*;
use tiara_instrument_pattern_generator::Settings;

fn fixed() -> Result<(Client, Value, Value), String> {
    let (editor, library, part) = crate::editor::digital::tests::grounded_nand();
    let mut workspace = Workspace::default();
    *workspace.active_mut() = editor;
    let owner = workspace.snapshot().interactive_owner;
    let client = Client::new(workspace, library)?;
    let start = client.start(
        &owner,
        &json!({"type":"digital","endSeconds":1e-6,"ideal":true}),
    )?;
    let pin = json!({"type":"pin","value":{"part":part,"name":"Y"}});
    let channel = json!({"number":1,"port":{"type":"logic","terminal":pin}});
    Ok((client, start, channel))
}

fn add_pattern(
    client: &Client,
    status: &Value,
    channels: &Value,
    settings: &Settings,
) -> Result<Value, String> {
    client.send(&json!({"type":"addPattern","target":target(status),"channels":channels,"settings":settings}))
}

fn run(client: &Client, status: &Value, id: &Value) -> Result<Value, String> {
    client.send(&json!({"type":"pattern","target":target(status),"instance":id,"control":"run"}))
}

#[test]
fn ipc_pattern_rejects_non_input_and_unmapped_run() -> Result<(), String> {
    let (client, start, output) = fixed()?;
    assert_eq!(start["status"]["editableInputs"], json!([]));
    let settings = Settings::default();
    assert!(add_pattern(&client, &start, &json!([output]), &settings).is_err());
    let disconnected = add_pattern(&client, &start, &json!([]), &settings)?;
    assert_eq!(
        disconnected["status"]["devices"][0]["pattern"]["running"],
        false
    );
    assert!(run(&client, &disconnected, &disconnected["added"]).is_err());
    Ok(())
}

#[test]
fn ipc_pattern_uses_installed_pulse_inputs_and_preserves_four_levels() -> Result<(), String> {
    if std::env::var_os("TIARA_TINA_HOME").is_none() {
        return Ok(());
    }
    let mut workspace = Workspace::default();
    let path = std::path::Path::new(env!("TIARA_EXAMPLES")).join("HALF_ADD.TSC");
    let owner = workspace.open(&path)?.interactive_owner;
    let client = Client::new(workspace, ComponentLibrary::at(None))?;
    let start = client.start(
        &owner,
        &json!({"type":"digital","endSeconds":5e-6,"ideal":true}),
    )?;
    let inputs = &start["status"]["editableInputs"];
    assert_eq!(inputs.as_array().map(Vec::len), Some(2));
    let line = json!({"number":1,"port":{"type":"logic","terminal":inputs[0]["terminal"]}});
    let mut settings = Settings::default();
    settings.lanes[0].bits = "01XZ".into();
    let first = add_pattern(&client, &start, &json!([line]), &settings)?;
    let id = &first["added"];
    let active = run(&client, &first, id)?;
    let second = add_pattern(&client, &active, &json!([line]), &settings)?;
    assert!(run(&client, &second, &second["added"]).is_err());
    let request = json!({"type":"read","target":target(&second),"ticks":[0,999_999,1_000_000,2_000_000,3_000_000,4_000_000]});
    let reply = client.send(&request)?;
    for (i, expected) in [
        "low",
        "low",
        "high",
        "dontCare",
        "highImpedance",
        "highImpedance",
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(reply["frames"][i]["readings"][0]["level"], expected);
    }
    assert!(client.send(&request).is_err());
    let stopped = client
        .send(&json!({"type":"pattern","target":target(&second),"instance":id,"control":"stop"}))?;
    let baseline =
        client.send(&json!({"type":"read","target":target(&stopped),"ticks":[1_000_000]}))?;
    assert_eq!(baseline["frames"][0]["readings"][0]["level"], "low");
    let removed = client
        .send(&json!({"type":"update","target":target(&stopped),"instance":id,"channels":[]}))?;
    assert!(run(&client, &removed, id).is_err());
    Ok(())
}
