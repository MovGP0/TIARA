use super::modulation::{carrier, running};
use super::*;

#[test]
fn ask_selects_low_then_high_regardless_of_entered_order_and_inverts_on_command()
-> Result<(), String> {
    let mut c = carrier(ModulationKind::Ask);
    c.shape = Shape::Square;
    c.modulation.rate_hz = 500.;
    for source in [Source::Internal, Source::External] {
        c.modulation.source = source;
        for (alternate, low, high) in [(1., 0.5, 1.), (4., 1., 2.)] {
            c.modulation.alternate_vpp = alternate;
            for inverted in [false, true] {
                c.modulation.inverted = inverted;
                let d = running(c.clone())?;
                let (a, b) = if inverted { (high, low) } else { (low, high) };
                close(matched(&d, 0)?, a);
                close(matched(&d, MS - 1)?, -a);
                close(matched(&d, MS)?, b);
                close(matched(&d, 2 * MS - 1)?, -b);
                close(matched(&d, 2 * MS)?, a);
            }
        }
    }
    c.modulation.alternate_vpp = 10.1;
    assert!(c.validate().is_err());
    Ok(())
}

#[test]
fn fsk_accumulates_the_time_at_each_frequency_instead_of_resetting_phase() -> Result<(), String> {
    let mut c = carrier(ModulationKind::Fsk);
    c.frequency_hz = 1250.;
    c.modulation.hop_hz = 1750.;
    c.modulation.rate_hz = 500.;
    for source in [Source::Internal, Source::External] {
        c.modulation.source = source;
        for inverted in [false, true] {
            c.modulation.inverted = inverted;
            let d = running(c.clone())?;
            let at_edge = if inverted { -1. } else { 1. };
            for at in [MS - 1, MS, MS + 1, 3 * MS] {
                close(matched(&d, at)?, at_edge);
            }
            close(matched(&d, 2 * MS)?, 0.);
        }
    }
    c.modulation.inverted = false;
    c.modulation.bits = vec![true, true, false];
    let d = running(c.clone())?;
    close(c.modulation.repetition_hz(), 1000. / 3.);
    // Two 1.75-turn intervals and one 1.25-turn interval = 4.75 turns.
    close(matched(&d, 3 * MS)?, -1.);
    close(matched(&d, 6 * MS)?, 0.);
    close(matched(&d, 9 * MS)?, 1.);
    c.shape = Shape::Ramp;
    c.modulation.hop_hz = 500_001.;
    assert!(c.validate().is_err());
    Ok(())
}

#[test]
fn psk_replaces_the_phase_and_changing_one_keyer_preserves_the_other() -> Result<(), String> {
    let mut c = carrier(ModulationKind::Psk);
    c.phase_degrees = 30.;
    c.modulation.alternate_degrees = 270.;
    c.modulation.rate_hz = 500.;
    let mut d = running(c.clone())?;
    let mut settings = d.settings().clone();
    settings.channels[1] = c;
    settings.channels[1].modulation.source = Source::External;
    settings.channels[1].modulation.inverted = true;
    d.configure(settings.clone(), 0)?;
    d.set_enabled(1, true, 0)?;
    close(matched(&d, 0)?, 0.5);
    close(matched(&d, MS)?, -1.);
    close(source(&d, 1, 0)?, -2.);
    close(source(&d, 1, MS)?, 1.);
    let at = MS + MS / 4;
    let second = source(&d, 1, at)?;
    settings.channels[0].modulation.rate_hz = 1e3;
    d.configure(settings.clone(), at)?;
    close(matched(&d, at)?, 0.5);
    close(source(&d, 1, at)?, second);
    settings.channels[0].modulation.alternate_degrees = 361.;
    assert!(d.configure(settings, at).is_err());
    Ok(())
}
