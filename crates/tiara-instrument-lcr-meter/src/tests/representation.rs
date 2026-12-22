use super::*;

#[test]
fn coordinates_belong_to_the_held_sample_and_survive_format_changes() -> Result<(), String> {
    let mut m = meter(1, "a")?;
    let z = feed(&mut m, "C1 a 0 1u", true)?
        .impedance
        .ok_or("Missing impedance")?;
    check(z.real, 0.0);
    check(z.imaginary, -1.0 / (TAU * 1000.0 * 1e-6));
    check(z.phase, -90.0);
    let request = m.request();
    m.press(Control::Hold)?;
    feed(&mut m, "L1 a 0 1m", true)?;
    for angle in [Angle::Gon, Angle::Rad, Angle::Deg] {
        m.press(Control::Angle { value: angle })?;
        for representation in [
            Representation::Rectangular,
            Representation::Polar,
            Representation::Component,
        ] {
            m.press(Control::Representation {
                value: representation,
            })?;
            assert_eq!(m.request().frequency_hz, request.frequency_hz);
            assert_eq!(m.panel().display.and_then(|d| d.impedance), Some(z));
            assert_eq!(m.profile().angle, angle);
            assert_eq!(m.profile().representation, representation);
        }
    }
    m.press(Control::Release)?;
    let live = m
        .display()
        .and_then(|d| d.impedance)
        .ok_or("Missing inductor")?;
    check(live.imaginary, TAU * 1000.0 * 1e-3);
    check(live.phase, 90.0);
    m.press(Control::Record)?;
    feed(&mut m, "L1 a 0 1m", true)?;
    assert!(m.display().and_then(|d| d.impedance).is_none());
    m.press(Control::Dcr)?;
    assert!(feed(&mut m, "R1 a 0 100", true)?.impedance.is_none());
    Ok(())
}

#[test]
fn legacy_profiles_default_to_component_and_degrees() -> Result<(), String> {
    let mut old = serde_json::to_value(Profile::default()).map_err(|why| why.to_string())?;
    let map = old.as_object_mut().ok_or("Expected profile")?;
    map.remove("angle");
    map.remove("representation");
    let profile: Profile = serde_json::from_value(old).map_err(|why| why.to_string())?;
    assert_eq!(profile, Profile::default());
    let saved = Profile {
        angle: Angle::Rad,
        representation: Representation::Polar,
        ..profile
    };
    let mut m = meter(1, "a")?;
    m.restore_profile(saved)?;
    assert_eq!(m.profile(), saved);
    Ok(())
}
