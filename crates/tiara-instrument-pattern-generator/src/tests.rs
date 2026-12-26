use super::*;
use tiara_circuit::{
    logic_gate::{Gate, Logic},
    schematic_document::Id,
};
use tiara_simulation::digital_solver::{
    Wired,
    timing::{Delay, Signal, TimedGate, Transition, simulate},
};

mod protocols;

fn map() -> [Option<u32>; 16] {
    let mut nets = [None; 16];
    nets[0] = Some(1);
    nets[1] = Some(2);
    nets
}

#[test]
fn the_half_adder_observes_every_binary_pair_across_repetitions() -> Result<(), String> {
    let settings = Settings {
        repeats: 2,
        ..Settings::default()
    };
    let generated = settings.waveforms(map(), 8e-6)?;
    let inputs = generated
        .into_iter()
        .map(|(net, edges)| Signal { net, edges })
        .collect::<Vec<_>>();
    let gate = |logic, output| TimedGate {
        wired: Wired {
            part: Id::none(),
            gate: Gate { logic, inputs: 2 },
            inputs: vec![1, 2],
            output,
        },
        delay: Delay::default(),
    };
    let waves = simulate(
        &[gate(Logic::Xor, 3), gate(Logic::And, 4)],
        &inputs,
        8_000_000,
    )?;
    for tick in 0..8 {
        for (net, want) in [(3, matches!(tick % 4, 1 | 2)), (4, tick % 4 == 3)] {
            let last = waves[&net]
                .iter()
                .rev()
                .find(|e| e.at_ps <= tick * 1_000_000)
                .ok_or("Missing edge")?;
            assert_eq!(last.level, PulseLevel::from(want));
        }
    }
    for net in [1, 2] {
        assert_eq!(
            waves[&net].last(),
            Some(&Transition {
                at_ps: 8_000_000,
                level: PulseLevel::HighImpedance
            })
        );
    }
    Ok(())
}

#[test]
fn clock_and_data_use_absolute_ticks_and_preserve_unknowns() -> Result<(), String> {
    let mut settings = Settings {
        clock_hz: 3e6,
        repeats: 0,
        ..Settings::default()
    };
    settings.lanes[0].kind = Kind::Clock;
    settings.lanes[1].bits = "01XZ".into();
    let result = settings.waveforms(map(), 2e-6)?;
    let times = result[&1].iter().map(|e| e.at_ps).collect::<Vec<_>>();
    assert_eq!(times.len(), 13);
    for (i, &tick) in (0_u64..).zip(&times) {
        assert_eq!(tick, (i * 1_000_000 + 3) / 6);
    }
    assert_eq!(result[&2][2].level, PulseLevel::DontCare);
    assert_eq!(result[&2][3].level, PulseLevel::HighImpedance);
    assert_eq!(result[&2][4].level, PulseLevel::Low);
    settings.lanes[0].enabled = false;
    assert!(!settings.waveforms(map(), 2e-6)?.contains_key(&1));
    Ok(())
}

#[test]
fn independent_bindings_and_invalid_patterns() -> Result<(), String> {
    let baseline = Settings::default();
    let mut other = baseline.clone();
    other.lanes[0].kind = Kind::High;
    assert_ne!(
        other.waveforms(map(), 1e-6)?,
        baseline.waveforms(map(), 1e-6)?
    );
    let mut duplicate = map();
    duplicate[1] = duplicate[0];
    assert!(other.waveforms(duplicate, 1e-6).is_err());
    assert!(other.waveforms(map(), f64::NAN).is_err());
    other.lanes[1].bits = "00?1".into();
    assert!(other.validate().is_err());
    other = baseline.clone();
    other.clock_hz = 0.0;
    assert!(other.validate().is_err());
    let saved = serde_json::to_string(&baseline).map_err(|why| why.to_string())?;
    assert_eq!(
        serde_json::from_str::<Settings>(&saved).map_err(|why| why.to_string())?,
        baseline
    );
    Ok(())
}
