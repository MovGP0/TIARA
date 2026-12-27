use super::*;

fn select(device: &mut Meter, function: Function) -> Result<(), String> {
    for _ in 0..4 {
        device.press(Control::Function)?;
        if device.settings().function == function {
            return Ok(());
        }
    }
    Err(format!("Missing {function:?}"))
}

fn pair(device: &Meter) -> (Model, Secondary) {
    let settings = device.settings();
    (settings.model, settings.secondary)
}

#[test]
fn factory_pairs_are_recalled_independently_per_device_and_reset() -> Result<(), String> {
    let mut device = meter(1, "a")?;
    let mut other = meter(2, "b")?;
    for (function, secondary) in [
        (Function::Impedance, Secondary::Phase),
        (Function::Inductance, Secondary::Quality),
        (Function::Capacitance, Secondary::Dissipation),
        (Function::Resistance, Secondary::Phase),
    ] {
        device.press(Control::Function)?;
        assert_eq!(device.settings().function, function);
        assert_eq!(pair(&device), (Model::Series, secondary));
        if function != Function::Capacitance {
            device.press(Control::Model)?;
        }
        device.press(Control::Secondary)?;
    }
    device.press(Control::Frequency)?;
    device.press(Control::Auto)?;
    let saved = serde_json::to_value(device.profile()).map_err(|why| why.to_string())?;
    let mut restored = meter(3, "c")?;
    restored.restore_profile(serde_json::from_value(saved).map_err(|why| why.to_string())?)?;
    for (function, model, secondary) in [
        (Function::Impedance, Model::Parallel, Secondary::Dissipation),
        (Function::Inductance, Model::Parallel, Secondary::Phase),
        (Function::Capacitance, Model::Series, Secondary::Quality),
        (
            Function::Resistance,
            Model::Parallel,
            Secondary::Dissipation,
        ),
    ] {
        for item in [&mut device, &mut restored] {
            item.press(Control::Function)?;
            assert_eq!(item.settings().function, function);
            assert_eq!(pair(item), (model, secondary));
            assert_eq!(item.settings().frequency, Frequency::Khz10);
        }
    }
    select(&mut other, Function::Resistance)?;
    assert_eq!(pair(&other), (Model::Series, Secondary::Phase));
    device.press(Control::Reset)?;
    assert_eq!(device.profile(), Profile::default());
    select(&mut device, Function::Inductance)?;
    assert_eq!(pair(&device), (Model::Series, Secondary::Quality));
    assert_eq!(pair(&restored), (Model::Parallel, Secondary::Dissipation));
    Ok(())
}

#[test]
fn resistance_displays_the_loss_and_quality_of_a_series_rl_network() -> Result<(), String> {
    let mut device = meter(1, "a")?;
    select(&mut device, Function::Resistance)?;
    let cards = ["R1 a b 220", "L1 b 0 10m"];
    let r = 220.0;
    let x = TAU * device.settings().frequency.hertz() * 0.01;
    for (kind, expected) in [
        (Secondary::Dissipation, r / x),
        (Secondary::Quality, x / r),
        (Secondary::Phase, x.atan2(r).to_degrees()),
    ] {
        device.press(Control::Secondary)?;
        let request = device.request();
        let results =
            solve(std::slice::from_ref(&request), &cards).map_err(|why| format!("{why:?}"))?;
        let display = device.update(&request, &results)?;
        let (Value::Number(primary), Some((actual, Value::Number(value)))) =
            (display.primary, display.secondary)
        else {
            return Err("Missing R or secondary readout".into());
        };
        check(primary, r);
        assert_eq!(actual, kind);
        check(value, expected);
    }
    device.press(Control::Secondary)?;
    let pure = feed(&mut device, "R1 a 0 220", true)?;
    assert_eq!(
        pure.secondary,
        Some((Secondary::Dissipation, Value::Unavailable))
    );
    device.press(Control::Dcr)?;
    assert!(device.press(Control::Secondary).is_err());
    assert!(feed(&mut device, "R1 a 0 220", true)?.secondary.is_none());
    select(&mut device, Function::Resistance)?;
    assert_eq!(device.settings().secondary, Secondary::Dissipation);
    Ok(())
}

#[test]
fn automatic_classification_and_recording_locks_do_not_replace_manual_choices() -> Result<(), String>
{
    let mut device = meter(1, "a")?;
    select(&mut device, Function::Resistance)?;
    device.press(Control::Model)?;
    device.press(Control::Secondary)?;
    let saved = device.profile().defaults;
    device.press(Control::Auto)?;
    assert!(device.press(Control::Secondary).is_err());
    let reading = feed(&mut device, "R1 a 0 100", true)?;
    assert_eq!(
        reading.secondary,
        Some((Secondary::Phase, Value::Number(0.0)))
    );
    device.press(Control::Record)?;
    device.press(Control::Frequency)?;
    assert_eq!(device.profile().defaults, saved);
    select(&mut device, Function::Resistance)?;
    assert_eq!(pair(&device), (Model::Parallel, Secondary::Dissipation));
    device.press(Control::Esr)?;
    assert!(device.press(Control::Secondary).is_err());
    Ok(())
}

#[test]
fn legacy_pair_only_migrates_to_its_active_manual_function() -> Result<(), String> {
    for function in [
        Function::Inductance,
        Function::Resistance,
        Function::Auto,
        Function::Dcr,
    ] {
        let active = Settings {
            function,
            model: Model::Parallel,
            secondary: Secondary::Dissipation,
            ..Settings::default()
        };
        let mut saved = serde_json::to_value(Profile {
            settings: active,
            ..Profile::default()
        })
        .map_err(|why| why.to_string())?;
        saved
            .as_object_mut()
            .ok_or("Missing profile")?
            .remove("defaults");
        let mut device = meter(1, "a")?;
        device.restore_profile(serde_json::from_value(saved).map_err(|why| why.to_string())?)?;
        assert_eq!(device.settings(), active);
        for (manual, factory) in [
            (Function::Inductance, Secondary::Quality),
            (Function::Resistance, Secondary::Phase),
        ] {
            select(&mut device, manual)?;
            let expected = if manual == function {
                (Model::Parallel, Secondary::Dissipation)
            } else {
                (Model::Series, factory)
            };
            assert_eq!(pair(&device), expected);
        }
    }
    Ok(())
}
