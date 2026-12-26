use super::*;

fn test(meter: &mut Meter, cards: &[&str]) -> Result<Reading, String> {
    let request = meter.request()?;
    let results = CIRCUIT
        .test_impedances(std::slice::from_ref(&request), |_| Ok(deck(cards)))
        .map_err(|why| format!("{why:?}"))?;
    meter.measurement(&request, &results)
}

fn settings(mode: Mode) -> Settings {
    Settings {
        mode,
        ..Settings::default()
    }
}

fn kelvin(hi: &str, lo: &str) -> Result<Meter, String> {
    let force = port(1, leads("a", "d"))?;
    let sense = CIRCUIT.connect(
        ChannelId {
            channel: 2,
            ..force.channel()
        },
        leads(hi, lo),
    )?;
    Meter::kelvin(force, sense, settings(Mode::Kelvin))
}

#[test]
fn kelvin_drops_force_lead_loss_and_draws_no_sense_current() -> Result<(), String> {
    let network = [
        "Rhi a b 0.1",
        "Rdut b c 1",
        "Rlo c d 0.1",
        "Rs1 b p 100",
        "Rs2 c n 200",
    ];
    let mut two = Meter::new(port(1, leads("a", "d"))?, settings(Mode::Resistance))?;
    value(
        test(&mut two, &network)?,
        2.0_f64.mul_add(0.1, 1.0),
        Unit::Ohms,
    );
    let mut four = kelvin("p", "n")?;
    value(test(&mut four, &network)?, 1.0, Unit::Ohms);
    value(test(&mut kelvin("c", "b")?, &network)?, -1.0, Unit::Ohms);
    value(test(&mut kelvin("b", "b")?, &network)?, 0.0, Unit::Ohms);
    four.set_hold(true);
    value(
        test(&mut four, &["Rhi a p 3", "Rdut p n 2", "Rlo n d 4"])?,
        1.0,
        Unit::Ohms,
    );
    assert!(
        test(
            &mut kelvin("p", "n")?,
            &["Rhi a b 1", "Rlo c d 1", "R1 p n 5"]
        )
        .is_err()
    );
    assert!(test(&mut kelvin("p", "n")?, &["R1 a d 1", "R2 p n 5"]).is_err());
    assert!(test(&mut kelvin("a", "d")?, &["V1 a d 1"]).is_err());
    assert!(test(&mut kelvin("a", "d")?, &["C1 a d 1u"]).is_err());
    assert!(Meter::new(port(1, leads("a", "d"))?, settings(Mode::Kelvin)).is_err());
    assert!(
        Meter::kelvin(
            port(1, leads("a", "d"))?,
            port(2, leads("b", "c"))?,
            settings(Mode::Kelvin)
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn capacitance_series_parallel_hold_and_test_release() -> Result<(), String> {
    let mut cap = Meter::new(port(1, leads("a", "0"))?, settings(Mode::Capacitance))?;
    value(test(&mut cap, &["C1 a 0 3n"])?, 3e-9, Unit::Farads);
    let expected = 1.0 / (1.0 / 3e-9 + 1.0 / 6e-9);
    value(
        test(&mut cap, &["C1 a b 3n", "C2 b 0 6n"])?,
        expected,
        Unit::Farads,
    );
    cap.set_hold(true);
    let parallel = ["C1 a 0 3n", "C2 a 0 6n", "R1 other 0 1k"];
    value(test(&mut cap, &parallel)?, expected, Unit::Farads);
    cap.set_hold(false);
    value(test(&mut cap, &parallel)?, 3e-9 + 6e-9, Unit::Farads);
    assert_eq!(test(&mut cap, &["C1 b 0 1n"])?, Reading::Open);
    let mut other = Meter::new(port(2, leads("b", "0"))?, settings(Mode::Capacitance))?;
    value(test(&mut other, &["C1 b 0 1n"])?, 1e-9, Unit::Farads);
    cap.configure(Settings::default())?;
    assert!(cap.request().is_err());
    assert_eq!(cap.reading(), Reading::Waiting);
    Ok(())
}

#[test]
fn capacitance_rejects_power_loss_storage_and_short() -> Result<(), String> {
    let mut cap = Meter::new(port(1, leads("a", "0"))?, settings(Mode::Capacitance))?;
    for cards in [
        &["C1 a 0 1u", "V1 a 0 5"][..],
        &["C1 a 0 1u", "R1 a 0 1meg"],
        &["C1 a b 1u", "R1 b 0 1"],
        &["C1 a 0 1u", "L1 a 0 1"],
        &["C1 a 0 1u IC=1"],
        &["R1 a 0 0"],
    ] {
        assert!(test(&mut cap, cards).is_err(), "{cards:?}");
    }
    Ok(())
}
