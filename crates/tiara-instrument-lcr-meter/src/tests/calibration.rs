use super::*;

#[test]
fn extended_reference_still_requires_valid_passive_standards() -> Result<(), String> {
    let mut device = meter(1, "a")?;
    device.press(Control::Dcr)?;
    feed(&mut device, "R1 a 0 1e12", true)?;
    device.begin_calibration()?;
    assert!(capture(&mut device, Standard::Open, &["V1 a 0 1"]).is_err());
    assert!(capture(&mut device, Standard::Open, &["L1 a 0 1m"]).is_err());
    assert_eq!(device.calibration_prompt(), Some(Standard::Open));
    capture(&mut device, Standard::Open, &["C1 a 0 1u"])?;
    assert!(capture(&mut device, Standard::Short, &["C1 a 0 1u"]).is_err());
    assert!(!device.panel().calibrated);
    capture(&mut device, Standard::Short, &["Rlead a 0 1e9"])?;
    assert!(device.panel().calibrated);
    let sample = feed(&mut device, "R1 a 0 1e12", true)?;
    let Value::Number(corrected) = sample.primary else {
        return Err("Missing corrected reading".into());
    };
    check(corrected, 1e12 - 1e9);
    Ok(())
}

fn capture(device: &mut Meter, standard: Standard, cards: &[&str]) -> Result<(), String> {
    let test = device.request();
    let results = solve(std::slice::from_ref(&test), cards).map_err(|why| format!("{why:?}"))?;
    Ok(device.capture_standard(standard, &test, &results)?)
}

#[test]
fn relative_mode_subtracts_the_frozen_reference_and_rejects_bad_inputs() -> Result<(), String> {
    let mut device = meter(1, "a")?;
    assert!(device.press_null().is_err());
    let reference = feed(&mut device, "R1 a 0 100", true)?;
    device.press_hold()?;
    assert!(device.press_null().is_err());
    device.release_hold();
    device.press_null()?;
    assert_eq!(device.fixed, reference.range);
    assert_eq!(device.null_reference(), Some(100.0));
    assert_eq!(
        feed(&mut device, "R1 a 0 75", true)?.primary,
        Value::Number(-25.0)
    );
    device.press_hold()?;
    device.press_hold()?;
    assert_eq!(
        feed(&mut device, "R1 a 0 125", true)?.primary,
        Value::Number(25.0)
    );
    device.press_null()?;
    assert_eq!(
        device.display().ok_or("display")?.primary,
        Value::Number(125.0)
    );
    feed(&mut device, "R1 a 0 300", true)?;
    device.press_null()?;
    assert_eq!(device.null_reference(), Some(300.0));
    Ok(())
}

#[test]
fn standards_remove_series_rl_and_parallel_leakage_only_for_the_calibrated_scale()
-> Result<(), String> {
    let mut device = meter(1, "a")?;
    let setup = Settings {
        function: Function::Impedance,
        ..Settings::default()
    };
    device.configure(setup);
    let open = [
        "Rlead a b 2",
        "Llead b dut 100u",
        "Cstray dut 0 1u",
        "Rleak dut 0 1k",
    ];
    let short = ["Rlead a b 2", "Llead b 0 100u"];
    let dut = [
        open[0],
        open[1],
        open[2],
        open[3],
        "Rdut dut n 50",
        "Ldut n 0 2m",
    ];
    let original = ac(&device, &dut)?;
    assert!(device.begin_calibration().is_err());
    feed(&mut device, "R1 a 0 100", true)?;
    device.begin_calibration()?;
    assert!(capture(&mut device, Standard::Short, &short).is_err());
    assert_eq!(device.calibration_prompt(), Some(Standard::Open));
    capture(&mut device, Standard::Open, &open)?;
    assert_eq!(device.calibration_prompt(), Some(Standard::Short));
    assert!(capture(&mut device, Standard::Short, &open).is_err());
    assert!(read(&device, &dut).is_err());
    capture(&mut device, Standard::Short, &short)?;
    assert_eq!(device.calibration_prompt(), None);
    let corrected = ac(&device, &dut)?;
    check(corrected.series.ohms.ok_or("series")?, 50.0);
    check(corrected.series.henries.ok_or("L")?, 0.002);
    // Analyze the uncorrected fixture by adding the admittances at the DUT.
    let omega = TAU * 1000.0;
    let load = num_complex::Complex64::new(50.0, omega * 0.002);
    let leakage = num_complex::Complex64::new(0.001, omega * 1e-6);
    let leads = num_complex::Complex64::new(2.0, omega * 100e-6);
    let measured = leads + (load.inv() + leakage).inv();
    check(original.magnitude_ohms, measured.norm());
    check(original.phase_degrees, measured.arg().to_degrees());
    check(corrected.magnitude_ohms, load.norm());
    check(corrected.phase_degrees, load.arg().to_degrees());
    assert_eq!(read(&device, &open)?, Measurement::Open);
    assert_eq!(read(&device, &short)?, Measurement::Short);
    device.begin_calibration()?;
    capture(&mut device, Standard::Open, &open)?;
    device.cancel_calibration();
    assert_eq!(ac(&device, &dut)?, corrected);
    device.configure(setup);
    feed(&mut device, "R1 a 0 1000", true)?;
    device.start_recording()?;
    assert_eq!(ac(&device, &dut)?, original);
    device.configure(Settings {
        frequency: Frequency::Hz100,
        ..setup
    });
    let uncorrected = ac(&device, &dut)?;
    feed(&mut device, "R1 a 0 100", true)?;
    device.start_recording()?;
    assert_eq!(ac(&device, &dut)?, uncorrected);
    device.configure(setup);
    feed(&mut device, "R1 a 0 100", true)?;
    device.start_recording()?;
    assert_eq!(ac(&device, &dut)?, corrected);
    Ok(())
}

#[test]
fn dc_calibration_supports_ideal_open_and_rejects_open_short_standard() -> Result<(), String> {
    let mut device = meter(1, "a")?;
    device.configure(Settings {
        function: Function::Dcr,
        ..Settings::default()
    });
    feed(&mut device, "R1 a 0 100", true)?;
    device.begin_calibration()?;
    assert!(capture(&mut device, Standard::Open, &["L1 a 0 1m"]).is_err());
    capture(&mut device, Standard::Open, &["C1 a 0 1u"])?;
    assert!(capture(&mut device, Standard::Short, &["C1 a 0 1u"]).is_err());
    capture(&mut device, Standard::Short, &["Rlead a 0 2"])?;
    let Measurement::DcOhms(r) = read(&device, &["Rlead a b 2", "R1 b 0 100"])? else {
        return Err("Expected DCR".into());
    };
    check(r, 100.0);
    Ok(())
}
