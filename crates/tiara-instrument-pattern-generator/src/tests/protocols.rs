use super::{Settings, map};
use crate::{Kind, Parity, Protocol, PulseLevel, Schedule, Trigger};
use PulseLevel::{High, HighImpedance as Z, Low};
use tiara_simulation::digital_solver::timing::Waveforms;

// The tests use 1 MHz and sample in quarter-microseconds.
fn at(waves: &Waveforms, net: u32, tick: u32) -> Option<PulseLevel> {
    waves
        .get(&net)?
        .iter()
        .rev()
        .find(|edge| edge.at_ps <= u64::from(tick) * 250_000)
        .map(|edge| edge.level)
}

#[test]
fn presets_restart_and_follow_the_polynomial_recurrence_per_generator() -> Result<(), String> {
    let mut device = Settings {
        length: 128,
        repeats: 2,
        ..Settings::default()
    };
    for lane in &mut device.lanes {
        lane.bits = "0".repeat(128);
    }
    device.lanes[1].kind = Kind::Alternating;
    for (kind, width, powers) in [
        (Kind::Prbs8, 8, [0, 4, 5, 6]),
        (Kind::Prbs16, 16, [0, 11, 13, 14]),
        (Kind::Prbs32, 32, [0, 1, 2, 22]),
    ] {
        device.lanes[0].kind = kind;
        let waves = device.waveforms(map(), 256e-6)?;
        let mut sequence = vec![false; width];
        sequence[0] = true;
        for i in width..128 {
            sequence.push(
                powers
                    .iter()
                    .fold(false, |bit, &power| bit ^ sequence[i - width + power]),
            );
        }
        let mut second = device.clone();
        second.lanes[0].kind = Kind::Low;
        assert_eq!(at(&second.waveforms(map(), 1e-6)?, 1, 0), Some(Low));
        for step in 0..256 {
            assert_eq!(
                at(&waves, 1, step * 4),
                Some(sequence[(step % 128) as usize].into())
            );
            assert_eq!(at(&waves, 2, step * 4), Some((step % 2 == 1).into()));
        }
        assert_eq!(at(&waves, 1, 256 * 4), Some(Z));
    }
    Ok(())
}

fn parallel() -> Settings {
    Settings {
        protocol: Protocol::Parallel {
            clock: 0,
            phase: 0,
            msb_first: false,
            mask: None,
            tri_state: 0,
        },
        ..Settings::default()
    }
}

#[test]
fn tagged_desktop_actions_round_trip_addressed_memory() -> Result<(), String> {
    #[derive(serde::Deserialize)]
    #[serde(tag = "type")]
    enum Action {
        Load { settings: Box<Settings> },
    }

    let mut source = parallel();
    source.memory.words = [(0, 0xabcd), (131_071, 0xffff)].into();
    let mut action = serde_json::json!({"type": "Load", "settings": source});
    let Action::Load { settings } =
        serde_json::from_value(action.clone()).map_err(|why| why.to_string())?;
    assert_eq!(*settings, source);
    action["settings"]["memory"]["words"]["00"] = serde_json::json!(42);
    assert!(serde_json::from_value::<Action>(action).is_err());
    Ok(())
}

#[test]
fn odd_offsets_and_final_byte_use_little_endian_word_memory() -> Result<(), String> {
    let mut s = parallel();
    s.memory.words = [(0, 0x0201), (1, 0x8004), (131_071, 0x0102)].into();
    assert_eq!(at(&s.waveforms(map(), 1e-6)?, 1, 0), Some(High));
    s.memory.offset = 1;
    assert_eq!(at(&s.waveforms(map(), 1e-6)?, 2, 0), Some(High));
    assert_eq!(s.memory.byte(1), 4);
    s.memory.offset = 262_143;
    assert!(s.validate().is_err());
    s.memory.count = 1;
    assert_eq!(at(&s.waveforms(map(), 1e-6)?, 1, 0), Some(High));
    assert_eq!(s.memory.byte(1), 0);
    s.memory.words.insert(131_072, 1);
    assert!(s.validate().is_err());
    s.memory.words.clear();
    s.memory.offset = u32::MAX;
    assert!(s.validate().is_err());
    let mut defaults = serde_json::to_value(Settings::default()).map_err(|why| why.to_string())?;
    for field in ["memory", "schedule", "protocol", "pod"] {
        defaults
            .as_object_mut()
            .ok_or("Missing settings")?
            .remove(field);
    }
    assert_eq!(
        serde_json::from_value::<Settings>(defaults).map_err(|why| why.to_string())?,
        Settings::default()
    );
    Ok(())
}

#[test]
fn pod_links_voltage_edits_and_releases_disabled_banks() -> Result<(), String> {
    use crate::{Bank, Pod};
    let mut pod = Pod::default();
    for digital_v in [1.4, 1.8, 2.5, 3.3, 4., 4.2] {
        let old = pod;
        pod.digital_v = digital_v;
        pod.link_edit(old);
        assert_eq!(pod.voltage(Protocol::Lanes, High)?, Some(digital_v));
        assert_eq!(pod.voltage(Protocol::Lanes, Low)?, Some(0.));
        assert_eq!(pod.voltage(Protocol::Lanes, Z)?, None);
        assert_eq!(pod.analog_v.to_bits(), digital_v.to_bits());
    }
    let old = pod;
    pod.analog_v = 4.9;
    pod.link_edit(old);
    assert_eq!(pod.voltage(Protocol::Lanes, High)?, Some(4.9 * 3. / 8.));
    pod.digital_on = false;
    assert_eq!(pod.voltage(Protocol::Lanes, High)?, None);
    pod.bank = Bank::Analog;
    assert_eq!(pod.voltage(Protocol::Lanes, High)?, Some(4.9));
    assert!(pod.voltage(Protocol::Lanes, PulseLevel::DontCare).is_err());
    let rs = Protocol::Rs232 {
        tx: 0,
        data_bits: 8,
        parity: Parity::None,
        stop_halves: 2,
    };
    pod.bank = Bank::Digital;
    pod.rs232_v = 4.5;
    assert_eq!(pod.voltage(rs, High)?, Some(-4.5));
    assert_eq!(pod.voltage(rs, Low)?, Some(4.5));
    pod.analog_on = false;
    assert_eq!(pod.voltage(rs, Low)?, None);
    for invalid in [
        Pod {
            digital_v: 1.39,
            ..pod
        },
        Pod {
            analog_v: 4.91,
            ..pod
        },
        Pod {
            rs232_v: 1.9,
            ..pod
        },
        Pod {
            digital_v: f64::NAN,
            ..pod
        },
        Pod {
            digital_v: 3.3,
            ..pod
        },
    ] {
        assert!(invalid.validate().is_err());
    }
    Ok(())
}

#[test]
fn voltage_windows_skip_elapsed_repetitions_and_keep_the_held_level() -> Result<(), String> {
    let settings = Settings {
        repeats: 0,
        ..Settings::default()
    };
    let mut nets = [None; 18];
    nets[0] = Some(1);
    let start = 2_000_001_500_000;
    let result = settings.scheduled_window(nets, start, 2.000_003, &[])?;
    let levels: Vec<_> = result[&1]
        .iter()
        .map(|edge| (edge.at_ps - start, edge.level))
        .collect();
    assert_eq!(levels, [(0, High), (500_000, Low), (1_500_000, High)]);
    Ok(())
}

#[test]
fn rs232_idles_high_and_truncates_before_check_bits_and_stop_intervals() -> Result<(), String> {
    let mut s = Settings::default();
    s.memory.words.insert(0, 0x01b3);
    for bits in 5..=8 {
        for halves in 2..=4 {
            for parity in [
                Parity::None,
                Parity::Odd,
                Parity::Even,
                Parity::Fixed0,
                Parity::Fixed1,
            ] {
                s.protocol = Protocol::Rs232 {
                    tx: 1,
                    data_bits: bits,
                    parity,
                    stop_halves: halves,
                };
                let wave = s.waveforms(map(), 30e-6)?;
                assert!(!wave.contains_key(&1));
                assert_eq!(at(&wave, 2, 3), Some(High));
                assert_eq!(at(&wave, 2, 4), Some(Low));
                let binary = [true, true, false, false, true, true, false, true];
                let mut t = 8;
                let included = &binary[..usize::from(bits)];
                for &level in included {
                    assert_eq!(at(&wave, 2, t), Some(level.into()));
                    t += 4;
                }
                let odd = included.iter().fold(false, |ones, value| ones ^ value);
                let expected = match parity {
                    Parity::None => None,
                    Parity::Even => Some(odd),
                    Parity::Odd => Some(!odd),
                    Parity::Fixed0 => Some(false),
                    Parity::Fixed1 => Some(true),
                };
                if let Some(level) = expected {
                    assert_eq!(at(&wave, 2, t), Some(level.into()));
                    t += 4;
                }
                assert_eq!(at(&wave, 2, t), Some(High));
                t += u32::from(halves) * 2;
                assert_eq!(at(&wave, 2, t - 1), Some(High));
                assert_eq!(at(&wave, 2, t), Some(Low));
                assert_eq!(at(&wave, 2, t + 4), Some(High));
            }
        }
    }
    Ok(())
}

#[test]
fn spi_sampling_edges_recover_zero_padded_frames_in_all_modes() -> Result<(), String> {
    let mut s = Settings::default();
    s.memory.words = [(0, 0x920d), (1, 0xff38)].into();
    s.memory.count = 3;
    let mut nets = map();
    nets[2] = Some(3);
    for mode in 0..8 {
        let cpol = mode & 2 != 0;
        let cpha = mode & 1 != 0;
        let lsb_first = mode & 4 != 0;
        s.protocol = Protocol::Spi {
            clock: 0,
            data: 1,
            cs: 2,
            cpol,
            cpha,
            cs_high: lsb_first,
            lsb_first,
            frame_bytes: 2,
        };
        let waves = s.waveforms(nets, 40e-6)?;
        let mut words = Vec::new();
        let mut byte = 0u8;
        let mut sampled = 0;
        for t in 1..144 {
            let clock = at(&waves, 1, t);
            if clock != at(&waves, 1, t - 1) && clock == Some((cpol == cpha).into()) {
                assert_eq!(at(&waves, 3, t), Some(lsb_first.into()));
                let data = at(&waves, 2, t);
                assert_eq!(data, at(&waves, 2, t - 1));
                byte |= u8::from(data == Some(High))
                    << if lsb_first {
                        sampled % 8
                    } else {
                        7 - sampled % 8
                    };
                sampled += 1;
                if sampled % 8 == 0 {
                    words.push(byte);
                    byte = 0;
                }
            }
        }
        assert_eq!(words, [0x0d, 0x92, 0x38, 0]);
        assert_eq!(at(&waves, 3, 72), Some((!lsb_first).into()));
    }
    if let Protocol::Spi { ref mut cs, .. } = s.protocol {
        *cs = 1;
    }
    assert!(s.validate().is_err());
    Ok(())
}

#[test]
fn i2c_drives_start_address_and_stop_but_releases_ack_and_read_bits() -> Result<(), String> {
    let mut s = Settings::default();
    s.memory.words.insert(0, 0x8c15);
    for read in [false, true] {
        s.protocol = Protocol::I2c {
            clock: 0,
            data: 1,
            address: Some(0x53),
            read,
        };
        let waves = s.waveforms(map(), 40e-6)?;
        assert_eq!(
            (at(&waves, 1, 2), at(&waves, 2, 1), at(&waves, 2, 2)),
            (Some(High), Some(High), Some(Low))
        );
        for (frame, byte) in (0..).zip([0xa6 | u8::from(read), 0x15, 0x8c]) {
            for bit in 0..8 {
                let time = 6 + frame * 36 + bit * 4;
                let expected = if read && frame != 0 {
                    Z
                } else {
                    (byte & (0x80 >> bit) != 0).into()
                };
                assert_eq!(at(&waves, 1, time - 1), Some(Low));
                assert_eq!(at(&waves, 1, time), Some(High));
                assert_eq!(at(&waves, 2, time), Some(expected));
            }
            assert_eq!(
                at(&waves, 2, 38 + frame * 36),
                Some(if read && frame == 1 { Low } else { Z })
            );
        }
        assert_eq!(
            (at(&waves, 1, 115), at(&waves, 2, 114), at(&waves, 2, 115)),
            (Some(High), Some(Low), Some(High))
        );
    }
    s.protocol = Protocol::I2c {
        clock: 0,
        data: 0,
        address: None,
        read: false,
    };
    assert!(s.validate().is_err());
    Ok(())
}

#[test]
fn parallel_mask_uses_word_zero_independently_of_data_and_clock_phase() -> Result<(), String> {
    let mut s = parallel();
    s.memory.words = [(0, 8), (1, 0), (2, 0x8002), (3, 0x4001)].into();
    s.memory.offset = 4;
    s.memory.count = 4;
    let mut nets = [None; 18];
    for (index, net) in [(0, 1), (1, 2), (16, 3), (17, 4)] {
        nets[index] = Some(net);
    }
    for phase in [0, 90, 180, 270] {
        for msb_first in [false, true] {
            let clock = u8::from(msb_first);
            s.protocol = Protocol::Parallel {
                clock,
                phase,
                msb_first,
                mask: Some(3),
                tri_state: 1,
            };
            let waves = s.scheduled(nets, 3e-6, &[])?;
            assert_eq!(at(&waves, 1, 0), Some(Z));
            assert_eq!(at(&waves, 2, 0), Some((!msb_first).into()));
            assert_eq!(at(&waves, 1, 4), Some((!msb_first).into()));
            assert_eq!(at(&waves, 2, 4), Some(msb_first.into()));
            let clk = u32::from(clock) + 3;
            assert!(!waves.contains_key(&(7 - clk)));
            let high = match phase {
                0 => [0, 1],
                90 => [1, 2],
                180 => [2, 3],
                _ => [3, 0],
            };
            for tick in 0..8 {
                assert_eq!(
                    at(&waves, clk, tick),
                    Some(high.contains(&(tick % 4)).into())
                );
            }
        }
    }
    Ok(())
}

#[test]
fn independent_auto_and_burst_timelines_refuse_retriggers_and_overflow() -> Result<(), String> {
    let auto = Settings {
        repeats: 0,
        schedule: Schedule::Auto {
            interval_seconds: 2e-6,
        },
        ..Settings::default()
    };
    let mut burst = Settings {
        schedule: Schedule::Burst {
            source: Trigger::External,
        },
        ..Settings::default()
    };
    let mut nets = [None; 18];
    nets[0] = Some(1);
    let other = auto.waveforms(map(), 15e-6)?;
    let waves = burst.scheduled(nets, 15e-6, &[2e-6, 9e-6])?;
    for t in 0..15 {
        let expected = match t {
            2 | 4 | 9 | 11 => Low,
            3 | 5 | 10 | 12 => High,
            _ => Z,
        };
        assert_eq!(at(&waves, 1, t * 4), Some(expected));
        assert_eq!(
            at(&other, 1, t * 4),
            Some(match t % 6 {
                0 | 2 => Low,
                1 | 3 => High,
                _ => Z,
            })
        );
    }
    assert!(burst.check_event(Trigger::Manual, None, 0.0).is_err());
    assert!(burst.scheduled(nets, 15e-6, &[2e-6, 4e-6]).is_err());
    assert_eq!(at(&burst.waveforms(map(), 10e-6)?, 1, 8), Some(Z));
    burst.schedule = Schedule::Burst {
        source: Trigger::Internal,
    };
    assert_eq!(at(&burst.waveforms(map(), 10e-6)?, 1, 24), Some(Z));
    assert!(auto.waveforms(map(), 3.0).is_err());
    Ok(())
}
