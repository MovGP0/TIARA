use super::*;

const A: Input = Input {
    channel: 0,
    threshold: 0.5,
};
const B: Input = Input {
    channel: 1,
    threshold: 0.5,
};
const C: Input = Input {
    channel: 2,
    threshold: 0.5,
};

fn decode(bus: Bus, data: &[[f64; 4]]) -> Result<Vec<Decoded>, String> {
    let trigger = Trigger {
        condition: Condition::Bus {
            bus,
            on: BusMatch::Observe,
        },
        ..Trigger::default()
    };
    trigger.decode(data, [true; 4], 0, 100_000)
}

#[test]
fn parallel_maps_bit_positions_and_clocked_intervals() -> Result<(), String> {
    let signal = [
        [0., 1., 0., 0.],
        [0., 1., 1., 0.],
        [1., 0., 0., 0.],
        [1., 0., 1., 0.],
    ];
    let bus = |clock, edge| Bus::Parallel {
        bits: [Some(B), Some(A), None, None],
        clock,
        edge,
    };
    let events = decode(bus(None, Slope::Rising), &signal)?;
    assert_eq!(
        events.iter().map(|e| e.value).collect::<Vec<_>>(),
        [Some(1), Some(2)]
    );
    assert!((events[0].end_seconds - 2e-7).abs() < 1e-15);
    assert_eq!(decode(bus(Some(C), Slope::Falling), &signal)?.len(), 1);
    assert_eq!(decode(bus(Some(C), Slope::Rising), &signal)?.len(), 2);
    assert!(decode(bus(None, Slope::Rising), &[])?.is_empty());
    assert!(!bus(None, Slope::Rising).connected([true, false, true, true]));
    Ok(())
}

#[test]
fn spi_matches_masked_words_and_obeys_chip_select() -> Result<(), String> {
    let mut signal = Vec::new();
    for (select, bits) in [(1., vec![1, 1]), (0., vec![1, 0, 1, 1, 0, 1])] {
        for b in bits {
            for clk in [0., 1., 0.] {
                signal.push([clk, f64::from(b), select, 0.]);
            }
        }
    }
    for edge in [Slope::Rising, Slope::Falling] {
        let spi = Bus::Spi {
            clock: A,
            data: B,
            select: Some(C),
            active_low: true,
            idle: 1e-6,
            edge,
            width: 4,
            lsb: false,
        };
        let words = decode(spi, &signal)?;
        assert_eq!(words.len(), 1);
        assert!(
            BusMatch::Data {
                value: 0b1001,
                mask: 0b1101
            }
            .matches(&words[0])
        );
        assert_eq!(words[0].value, Some(11));
    }
    signal.splice(6..6, [[0.; 4]; 12]);
    let spi = Bus::Spi {
        clock: A,
        data: B,
        select: None,
        active_low: true,
        idle: 1e-6,
        edge: Slope::Rising,
        width: 4,
        lsb: true,
    };
    assert_eq!(decode(spi, &signal)?[0].value, Some(13));
    Ok(())
}

#[test]
fn i2c_decodes_restart_read_write_payload_and_nack() -> Result<(), String> {
    let mut signal = vec![[1., 1., 0., 0.], [1., 0., 0., 0.]];
    for (word, nack) in [
        (0xa0, false),
        (0x05, false),
        (0x18, false),
        (0xa1, false),
        (0x45, true),
    ] {
        if word == 0xa1 {
            signal.extend([[0., 1., 0., 0.], [1., 1., 0., 0.], [1., 0., 0., 0.]]);
        }
        for bit in (0..8)
            .rev()
            .map(|i| (word >> i) & 1)
            .chain([i32::from(nack)])
        {
            for clk in [0., 1., 0.] {
                signal.push([clk, f64::from(bit), 0., 0.]);
            }
        }
    }
    signal.extend([[0., 0., 0., 0.], [1., 0., 0., 0.], [1., 1., 0., 0.]]);
    let events = decode(Bus::I2c { clock: A, data: B }, &signal)?;
    assert_eq!(
        events.iter().map(|e| e.kind).collect::<Vec<_>>(),
        [
            "Start", "Write", "Data", "Data", "Restart", "Read", "Data", "Stop"
        ]
    );
    assert!(BusMatch::Address { address: 0x50 }.matches(&events[5]));
    assert_eq!(events[6].value, Some(0x45));
    assert!(BusMatch::MissingAck.matches(&events[6]));
    Ok(())
}

fn line(bits: &[bool]) -> Vec<[f64; 4]> {
    bits.iter()
        .flat_map(|&high| [[f64::from(high), 0., 0., 0.]; 10])
        .collect()
}

#[test]
fn uart_matches_good_data_and_flags_parity_framing_and_truncation() -> Result<(), String> {
    let bus = Bus::Uart {
        input: A,
        tx: false,
        inverted: false,
        baud: 1_000_000,
        width: 8,
        lsb: true,
        parity: Parity::Even,
        stop: 1.0,
    };
    let mut bits = vec![true, false];
    bits.extend((0..8).map(|i| 0x61 & (1 << i) != 0));
    bits.extend([true, true]);
    let signal = line(&bits);
    let valid = decode(bus, &signal)?;
    assert_eq!(valid[1].value, Some(0x61));
    assert_eq!(valid[1].error, None);
    assert_eq!(decode(bus, &signal[..70])?.len(), 1);
    let trigger = Trigger {
        condition: Condition::Bus {
            bus,
            on: BusMatch::Data {
                value: 0x61,
                mask: 255,
            },
        },
        ..Trigger::default()
    };
    let mut state = crate::trigger::TriggerState::default();
    assert!(
        state
            .find_all(
                &trigger,
                &signal[..70],
                [true; 4],
                6_900_000,
                100_000,
                (1, 1)
            )?
            .is_empty()
    );
    assert_eq!(
        state
            .find_all(
                &trigger,
                &signal[69..],
                [true; 4],
                11_900_000,
                100_000,
                (1, 1)
            )?
            .len(),
        1
    );
    let restored = state.decode(&trigger, &signal[69..], [true; 4], 6_900_000, 100_000)?;
    assert_eq!(restored, valid[1..]);
    bits[10] = false;
    assert!(BusMatch::Parity.matches(&decode(bus, &line(&bits))?[1]));
    bits[11] = false;
    assert!(BusMatch::Frame.matches(&decode(bus, &line(&bits))?[1]));
    Ok(())
}

fn can_fixture(id: u32, extended: bool, remote: bool) -> Vec<bool> {
    let mut bits = vec![false];
    let word = |value: u32, count| (0..count).rev().map(move |i| value & (1 << i) != 0);
    if extended {
        bits.extend(word(id >> 18, 11));
        bits.extend([true, true]);
        bits.extend(word(id, 18));
    } else {
        bits.extend(word(id, 11));
    }
    bits.extend([remote, false, false]);
    bits.extend(word(2, 4));
    if !remote {
        bits.extend(word(0xf803, 16));
    }
    // Independent long division of the SOF and payload with 15 trailing zeros.
    let mut dividend = bits.clone();
    dividend.extend([false; 15]);
    for i in 0..bits.len() {
        if dividend[i] {
            for (j, b) in word(0xc599, 16).enumerate() {
                dividend[i + j] ^= b;
            }
        }
    }
    bits.extend_from_slice(&dividend[bits.len()..]);
    let mut wire = vec![true; 6];
    for bit in bits {
        wire.push(bit);
        if wire[wire.len() - 5..].iter().all(|&b| b == bit) {
            wire.push(!bit);
        }
    }
    wire.extend([true, false, true]);
    wire.extend([true; 7]);
    wire
}

#[test]
fn can_decodes_classical_frames_and_rejects_stuff_and_partial_records() -> Result<(), String> {
    let bus = Bus::Can {
        input: A,
        signal: CanSignal::Transceiver,
        baud: 1_000_000,
        position: 0.75,
    };
    for (id, extended, remote) in [
        (0x321, false, false),
        (0x123_4567, true, false),
        (0x102, false, true),
    ] {
        let bits = can_fixture(id, extended, remote);
        let events = decode(bus, &line(&bits))?;
        assert_eq!(events.len(), 2);
        let event = &events[1];
        assert_eq!(event.error, None);
        assert!(
            BusMatch::Identifier {
                id,
                extended,
                remote
            }
            .matches(event)
        );
        if !remote {
            assert_eq!(event.bytes, [0xf8, 3]);
            assert!(
                BusMatch::Combined {
                    id,
                    extended,
                    value: 0xf803,
                    mask: 0xffff
                }
                .matches(event)
            );
        }
        assert_eq!(decode(bus, &line(&bits[..bits.len() - 4]))?.len(), 1);
    }
    let mut bits = can_fixture(8, false, false);
    bits.extend([false; 6]);
    assert!(BusMatch::Overload.matches(&decode(bus, &line(&bits))?[2]));
    let broken = decode(
        bus,
        &line(&[true, false, false, false, false, false, false]),
    )?;
    assert!(BusMatch::Stuff.matches(&broken[1]));
    Ok(())
}
