use super::*;
use Corner::{Maximum, Minimum, Typical};

const IO: &str = include_str!("../../../../../../tests/fixtures/IBIS/io.ibs");

#[test]
fn io_resolves_one_physical_selection_and_thresholds_in_both_modes() -> io::Result<()> {
    let text = IO.replace(
        "1 BUS IO",
        "1 BUS Bank\n[Model Selector] Bank\nIO bidirectional",
    );
    let lib = DeviceLibrary::read(text.as_bytes())?;
    assert!(lib.driver("Demo", "1", None, Typical).is_err());
    assert!(lib.receiver("Demo", "1", None, Typical).is_err());
    for (corner, resistance, low, high, power) in [
        (Typical, 10., 0.8, 2., 3.),
        (Minimum, 5., 0.7, 1.8, 2.7),
        (Maximum, 15., 0.9, 2.2, 3.3),
    ] {
        let tx = lib.driver("Demo", "1", Some("IO"), corner)?;
        let rx = lib.receiver("Demo", "1", Some("IO"), corner)?;
        assert!(std::ptr::eq(tx.selected.model, rx.selected.model));
        assert!(std::ptr::eq(tx.selected.pin, rx.selected.pin));
        assert_eq!(tx.selected.corner, corner);
        assert_eq!(rx.selected.corner, corner);
        assert_eq!(tx.parasitics(), rx.parasitics());
        assert!((rx.parasitics().resistance - resistance).abs() < 1e-12);
        assert_eq!(tx.input_low, Some(low));
        assert_eq!(tx.input_high, Some(high));
        assert_eq!(rx.input_low, tx.input_low);
        assert_eq!(rx.input_high, tx.input_high);
        assert_eq!(tx.enable_active_high, Some(true));
        assert_eq!(tx.ground(), rx.ground());
        assert_eq!(tx.power(), rx.power());
        assert!((rx.power_reference - power).abs() < 1e-12);
        assert!(tx.ground_reference.abs() < 1e-12);
        assert!((tx.die_capacitance - 2e-12).abs() < 1e-24);
        assert!((rx.die_capacitance - 2e-12).abs() < 1e-24);
    }
    Ok(())
}

#[test]
fn reject_unsupported_io_topologies_and_invalid_limits_by_name() -> io::Result<()> {
    for (field, replacement, reason) in [
        ("I/O", "I/O_open_drain", "I/O_open_drain"),
        ("I/O", "I/O_ECL", "I/O_ECL"),
        ("Vinl 0.8 0.7 0.9", "Vinl 2 0.7 0.9", "Vinl"),
        ("Enable Active-High", "Enable both", "both"),
        ("[Ramp]", "[Falling Waveform]", "FALLING WAVEFORM"),
    ] {
        let source = DeviceLibrary::read(IO.replace(field, replacement).as_bytes())?;
        assert!(
            source
                .driver("Demo", "1", None, Typical)
                .is_err_and(|e| e.to_string().contains(reason))
        );
        assert!(
            source
                .receiver("Demo", "1", None, Typical)
                .is_err_and(|e| e.to_string().contains(reason))
        );
    }
    Ok(())
}

const INPUT: &str = include_str!("../../../../../../tests/fixtures/IBIS/driver.ibs");

#[test]
fn separate_references_and_corner_selection_preserve_signed_currents() -> io::Result<()> {
    let text = INPUT
        .replace(
            "2 BUS TRI",
            "2 BUS Choices\n[Model Selector] Choices\nTRI active-low driver",
        )
        .replace(
            "[GND Clamp]",
            "[Pulldown Reference] 0 0.1 0.2\n[Pullup Reference] 3 2.8 3.5\n[GND Clamp]",
        );
    let device = DeviceLibrary::read(text.as_bytes())?;
    assert!(device.driver("Demo", "2", None, Typical).is_err());
    let tx = device.driver("Demo", "2", Some("TRI"), Maximum)?;
    assert_eq!(tx.enable_active_high, Some(false));
    assert!(!tx.inverting);
    let pullup = tx.table(IvTable::Pullup);
    let pulldown = tx.table(IvTable::Pulldown);
    assert_eq!(
        pullup[0],
        Sample {
            die_voltage: 3.5 - 7.0,
            current: -0.28
        }
    );
    assert_eq!(
        pulldown[1],
        Sample {
            die_voltage: 0.2,
            current: 0.0
        }
    );
    assert_eq!(
        tx.ground()[1],
        Sample {
            die_voltage: -0.5,
            current: 0.0
        }
    );
    assert_eq!(
        tx.power()[1],
        Sample {
            die_voltage: 3.8,
            current: 0.0
        }
    );
    assert!((tx.rise_seconds - 1e-9).abs() < 1e-22);
    assert!((tx.fall_seconds - 2e-9).abs() < 1e-22);
    assert!(device.receiver("Demo", "2", Some("TRI"), Typical).is_err());
    Ok(())
}

#[test]
fn missing_unsupported_or_misplaced_driver_data_fails_closed() -> io::Result<()> {
    for (field, change, reason) in [
        ("[Ramp]", "[Driver Schedule]", "DRIVER SCHEDULE"),
        ("[Pullup]", "[Rising Waveform]", "RISING WAVEFORM"),
        ("[Pulldown]", "[Pulldown]\n[Pulldown]", "Duplicate"),
        (
            "[Pullup]\n-4 80m 40m 160m\n0 0 0 0\n7 -140m -70m -280m",
            "",
            "Pullup",
        ),
        (
            "dV/dt_f 0.9/2.772588722239781n 0.54/4n 1.32/2n",
            "",
            "dV/dt_f",
        ),
        ("R_load = 50", "R_load = 0", "R_load"),
        (
            "[Pullup]",
            "[Pullup Reference] 3 NA 3.3\n[Pullup]",
            "Minimum",
        ),
        ("Polarity Non-Inverting", "Polarity Unknown", "Inverting"),
        ("Enable Active-Low", "Enable Later", "Active-High"),
        ("R_load = 50", "Enable Active-High", "Enable"),
    ] {
        let text = INPUT.replace("\r\n", "\n").replace(field, change);
        let source = DeviceLibrary::read(text.as_bytes())?;
        let err = source
            .driver("Demo", "2", None, Minimum)
            .err()
            .ok_or_else(|| invalid(format!("Accepted invalid {field}")))?;
        assert!(err.to_string().contains(reason), "{field}: {err}");
    }
    Ok(())
}

#[test]
fn unselected_vendor_data_does_not_change_default_logic() -> io::Result<()> {
    let text = INPUT
        .replace("Enable Active-Low", "Vmeas = 1.5V")
        .replace("Polarity Non-Inverting", "")
        .replace("R_load = 50", "")
        .replace("[Model] TRI", "[Opaque]\nignore\n[Model] TRI");
    let source = DeviceLibrary::read(text.as_bytes())?;
    let tx = source.driver("Demo", "2", None, Typical)?;
    assert!(!tx.inverting);
    assert_eq!(tx.enable_active_high, Some(true));
    assert!((tx.load_ohms - 50.0).abs() < 1e-12);
    assert!(source.driver("Demo", "1", None, Typical).is_err());
    Ok(())
}
