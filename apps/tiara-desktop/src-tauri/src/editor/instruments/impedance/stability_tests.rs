use super::{
    ChannelId, CircuitId, Compact, ImpedanceReadings, InstrumentId, Lcr, Meter, Netlist, Port,
    PortImpedance, Settings, lcr,
};
use lcr::{Control, Hold, Value};

const CIRCUIT: CircuitId = CircuitId(37);

fn connection(positive: Option<&str>) -> Result<super::super::Connection, String> {
    let source = ChannelId {
        instrument: InstrumentId {
            circuit: CIRCUIT,
            instance: 1,
        },
        channel: 0,
    };
    CIRCUIT.connect(
        source,
        Port::Terminals([positive.map(str::to_owned), Some("0".into())]),
    )
}

fn display() -> Result<Lcr, String> {
    Ok(Lcr::new(lcr::Meter::new(connection(Some("probe"))?)?))
}

#[test]
fn compact_impedance_qualifies_whole_ac_pairs_and_never_accepts_invalid_data() -> Result<(), String>
{
    use tiara_simulation::ac_solver::ComplexQuantity;
    let mut device = Compact::new(Meter::new(connection(Some("probe"))?)?);
    let request = device.meter.request();
    let load = |imaginary: f64| {
        let phase = imaginary * 90.0;
        let impedance = ComplexQuantity {
            real: 0.0,
            imaginary,
            magnitude: 1.0,
            phase,
        };
        let admittance = ComplexQuantity {
            imaginary: -imaginary,
            phase: -phase,
            ..impedance
        };
        ImpedanceReadings::from([(
            request.connection.channel(),
            PortImpedance::Finite {
                impedance,
                admittance,
            },
        )])
    };
    device.observe(&request, &load(1.0))?;
    assert_eq!(device.sample, 1);
    assert!(!device.stability.settled);
    device.observe(&request, &load(1.0))?;
    assert!(device.stability.settled);
    device.observe(&request, &load(-1.0))?;
    assert!(!device.stability.settled);
    assert!(device.observe(&request, &load(f64::NAN)).is_err());
    assert!(device.observe(&request, &ImpedanceReadings::new()).is_err());
    assert_eq!(device.sample, 3);
    device.observe(&request, &load(-1.0))?;
    assert!(device.stability.settled);
    assert_eq!(device.sample, 4);
    Ok(())
}

#[test]
fn compact_impedance_distinguishes_a_missing_lead_from_a_connected_open() -> Result<(), String> {
    for positive in [None, Some("probe")] {
        let mut meter = Meter::new(connection(positive)?)?;
        meter.configure(Settings::Resistance {})?;
        let mut device = Compact::new(meter);
        let request = device.meter.request();
        for port in [PortImpedance::Open, PortImpedance::Short] {
            let readings = ImpedanceReadings::from([(request.connection.channel(), port)]);
            device.observe(&request, &readings)?;
            assert!(!device.stability.settled);
            device.observe(&request, &readings)?;
            assert_eq!(device.stability.settled, positive.is_some());
        }
        assert_eq!(device.sample, if positive.is_some() { 4 } else { 0 });
    }
    Ok(())
}

// Run actual passive solves while varying the load at one fixed port. Unlike
// a schematic edit this does not tear down the instrument session.
fn solve(display: &mut Lcr, resistance: &str) -> Result<(), String> {
    let request = display.meter.request();
    let readings = CIRCUIT
        .test_impedances(std::slice::from_ref(&request), |_| {
            Ok(Netlist {
                lines: vec![format!("R1 probe 0 {resistance}")],
                ..Netlist::default()
            })
        })
        .map_err(|why| format!("{why:?}"))?;
    Ok(display.observe(&request, &readings)?)
}

fn check(display: &Lcr, resistance: f64) -> Result<(), String> {
    let panel = display.panel();
    let Value::Number(ohms) = panel.display.ok_or("Missing LCR reading")?.primary else {
        return Err("Expected a resistance".into());
    };
    assert!((ohms - resistance).abs() < 1e-8, "{ohms} vs {resistance}");
    Ok(())
}

#[test]
fn lcr_next_keeps_the_old_reading_until_settled_then_refreshes_once() -> Result<(), String> {
    let mut device = display()?;
    solve(&mut device, "100")?;
    device.press(Control::Hold)?;
    device.press(Control::Hold)?;
    for load in ["110", "120", "140"] {
        solve(&mut device, load)?;
        assert!(device.panel().pending);
        assert!(matches!(device.meter.hold(), Hold::Waiting(_)));
        check(&device, 100.0)?;
    }
    solve(&mut device, "140")?;
    assert!(!device.panel().pending);
    assert!(matches!(device.meter.hold(), Hold::Frozen(_)));
    check(&device, 140.0)?;
    solve(&mut device, "160")?;
    solve(&mut device, "160")?;
    check(&device, 140.0)?;
    device.press(Control::Hold)?;
    solve(&mut device, "160")?;
    check(&device, 160.0)
}

#[test]
fn lcr_record_skips_changed_loads_before_rounding_and_isolates_displays() -> Result<(), String> {
    // Two displays watch the same terminals. Only the second starts recording.
    let mut held = display()?;
    let mut recording = display()?;
    for device in [&mut held, &mut recording] {
        solve(device, "100")?;
    }
    held.press(Control::Hold)?;
    held.press(Control::Hold)?;
    recording.press(Control::Record)?;
    assert!(recording.panel().pending);
    solve(&mut recording, "100")?;
    assert_eq!(recording.panel().samples, 1);
    assert!(!recording.panel().pending);
    // Even changes below the locked range resolution count as motion.
    for load in ["100.0001", "100.0002", "170", "110"] {
        solve(&mut recording, load)?;
        assert!(recording.panel().pending);
        assert_eq!(recording.panel().samples, 1);
        check(&recording, 100.0)?;
    }
    assert!(held.panel().pending);
    solve(&mut held, "110")?;
    assert!(held.panel().pending);
    check(&held, 100.0)?;
    solve(&mut recording, "110")?;
    assert_eq!(recording.panel().samples, 2);
    assert!(!recording.panel().pending);
    check(&recording, 110.0)?;
    assert_eq!(held.panel().samples, 0);
    check(&held, 100.0)?;
    Ok(())
}

#[test]
fn lcr_frequency_and_reset_require_a_new_baseline() -> Result<(), String> {
    let mut device = display()?;
    for control in [Control::Frequency, Control::Reset] {
        solve(&mut device, "100")?;
        device.press(Control::Record)?;
        solve(&mut device, "100")?;
        assert_eq!(device.panel().samples, 1);
        device.press(control)?;
        assert_eq!(device.panel().samples, 0);
        assert!(device.meter.recording().is_none());
        assert!(device.stability.previous.is_none());
        assert!(!device.panel().pending);
        solve(&mut device, "100")?;
        assert!(!device.stability.settled);
        solve(&mut device, "100")?;
        assert!(device.stability.settled);
    }
    Ok(())
}
