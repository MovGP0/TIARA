use super::*;

#[test]
fn profiles_round_trip_without_acquisition_state_or_leads() -> Result<(), String> {
    let mut source = meter(1, "a")?;
    let mut destination = meter(2, "b")?;
    let connection = destination.request().connection;
    source.configure(Settings {
        function: Function::Resistance,
        frequency: Frequency::Khz10,
        model: Model::Parallel,
        secondary: Secondary::Quality,
    });
    source.set_threshold(45)?;
    for n in 1..=16 {
        source.set_user_limits(
            n,
            Limits {
                low: u16::from(n),
                high: 19_999,
            },
        )?;
    }
    feed(&mut source, "R1 a 0 1k", true)?;
    source.start_recording()?;
    feed(&mut source, "R1 a 0 2k", true)?;
    let saved = source.profile();
    let mut json = serde_json::to_value(saved).map_err(|why| why.to_string())?;
    for transient in ["display", "recording", "hold", "pending", "connection"] {
        assert!(json.get(transient).is_none());
    }
    assert_eq!(json["defaults"]["resistance"]["model"], "parallel");
    assert_eq!(json["defaults"]["resistance"]["secondary"], "quality");
    assert!(json.get("fixedRange").is_none());
    json["fixedRange"] = serde_json::json!(4);
    assert_eq!(json["settings"]["frequency"], "khz10");
    feed(&mut destination, "R2 b 0 30", true)?;
    destination.press_hold()?;
    destination.restore_profile(serde_json::from_value(json).map_err(|why| why.to_string())?)?;
    assert_eq!(destination.request().connection, connection);
    assert_eq!(destination.profile(), saved);
    assert!(destination.fixed.is_none());
    assert_eq!(destination.display(), None);
    assert_eq!(destination.hold(), Hold::Live);
    assert!(destination.recording().is_none());
    destination.restore_profile(Profile::default())?;
    assert_eq!(destination.profile(), meter(3, "c")?.profile());
    assert_eq!(source.profile(), saved);
    assert!(source.recording().is_some());
    Ok(())
}

#[test]
fn malformed_profiles_cannot_replace_the_last_display() -> Result<(), String> {
    let mut device = meter(1, "a")?;
    let display = feed(&mut device, "R1 a 0 100", true)?;
    let initial = device.profile();
    for change in [
        serde_json::json!({"threshold": 4}),
        serde_json::json!({"threshold": 46}),
    ] {
        let mut bad = serde_json::to_value(initial).map_err(|e| e.to_string())?;
        for (name, value) in change.as_object().ok_or("Expected object")? {
            bad[name] = value.clone();
        }
        let profile = serde_json::from_value(bad).map_err(|e| e.to_string())?;
        assert!(device.restore_profile(profile).is_err());
    }
    for limits in [
        Limits { low: 2, high: 1 },
        Limits {
            low: 0,
            high: 20_000,
        },
    ] {
        let mut bad = initial;
        bad.limits[15] = limits;
        assert!(device.restore_profile(bad).is_err());
    }
    for pointer in [
        "/settings/frequency",
        "/settings/model",
        "/settings/function",
        "/settings/secondary",
        "/defaults/inductance/model",
        "/defaults/resistance/secondary",
        "/limits",
    ] {
        let mut bad = serde_json::to_value(initial).map_err(|e| e.to_string())?;
        *bad.pointer_mut(pointer).ok_or("Expected profile field")? = if pointer == "/limits" {
            serde_json::json!([])
        } else {
            serde_json::json!("unknown")
        };
        assert!(serde_json::from_value::<Profile>(bad).is_err());
    }
    assert_eq!(device.display(), Some(display));
    assert_eq!(device.profile(), initial);
    Ok(())
}
