use super::*;
use crate::{Capture, Settings};
use std::{collections::BTreeMap, fmt::Write};
use tiara_simulation::digital_solver::timing::TimingResult;

const BIT: u64 = 1_000_000;
fn wire(bits: &str, step: u64) -> Vec<Transition> {
    let mut edges = Vec::<Transition>::new();
    for (i, c) in bits.chars().enumerate() {
        let level = match c {
            '0' => PulseLevel::Low,
            '1' => PulseLevel::High,
            'X' => PulseLevel::DontCare,
            'Z' => PulseLevel::HighImpedance,
            _ => panic!(),
        };
        if edges.last().is_none_or(|e| e.level != level) {
            edges.push(Transition {
                at_ps: i as u64 * step,
                level,
            });
        }
    }
    edges
}

fn setup(bus: Protocol, on: Condition, value: i64) -> Serial {
    Serial {
        bus,
        on,
        value,
        compare: Compare::Equal,
    }
}

fn capture(serial: Serial, lanes: &[(usize, &str)], step: u64) -> Option<Capture> {
    let mut map = [None; 16];
    let mut trace = TimingResult {
        end_ps: 0,
        nets: BTreeMap::new(),
        lanes: Vec::new(),
        inputs: BTreeMap::new(),
        buses: Vec::new(),
        next_ps: None,
    };
    for &(lane, bits) in lanes {
        let net = u32::try_from(lane + 1).unwrap();
        map[lane] = Some(net);
        trace.nets.insert(net, wire(bits, step));
        trace.end_ps = trace.end_ps.max(bits.len() as u64 * step);
    }
    let settings = Settings {
        seconds_per_div: 1e-9,
        position_div: -5.0,
        serial: Some(serial),
        ..Settings::default()
    };
    settings.capture(map, &trace).unwrap()
}

fn decode(bus: Protocol, lanes: &[(usize, &str)], step: u64) -> Vec<Event> {
    let mut signals: [Vec<Transition>; 16] = Default::default();
    let mut limit = 0;
    for &(lane, bits) in lanes {
        signals[lane] = wire(bits, step);
        limit = limit.max(bits.len() as u64 * step);
    }
    let serial = setup(bus, Condition::Observe, 0);
    serial.validate().unwrap();
    serial
        .decode(&signals.each_ref().map(Vec::as_slice), limit)
        .unwrap()
}

#[test]
fn uart_both_directions_parity_partial_and_unknown() {
    let bus = Protocol::Uart {
        rx: Some(15),
        tx: Some(3),
        baud: 1_000_000,
        width: 8,
        lsb: true,
        inverted: false,
        parity: Parity::Even,
        stop_halves: 2,
    };
    let rx = "101000011011"; // 0x61 plus even parity
    let tx = "100000000001";
    let lanes = [(15, rx), (3, tx)];
    let events = decode(bus, &lanes, BIT);
    assert_eq!(
        (events[0].kind, events[0].value),
        (SerialEventKind::Rx, Some(0x61))
    );
    assert_eq!(
        (events[1].kind, events[1].value),
        (SerialEventKind::Tx, Some(0))
    );
    let found = capture(setup(bus, Condition::Rx, 0x61), &lanes, BIT).unwrap();
    assert_eq!(found.trigger_ps, Some(11 * BIT + BIT / 2));
    assert_eq!(found.events, events);
    assert!(capture(setup(bus, Condition::Tx, 0x61), &lanes, BIT).is_none());
    let broken = [(15, "101000011001"), (3, tx)];
    assert!(capture(setup(bus, Condition::Parity, 0), &broken, BIT).is_some());
    assert!(capture(setup(bus, Condition::Rx, 0x61), &broken, BIT).is_none());
    for (bits, reason) in [
        ("101000", SerialError::Truncated),
        ("10X000", SerialError::Unknown),
        ("10Z000", SerialError::HighImpedance),
    ] {
        let e = decode(bus, &[(15, bits), (3, "1")], BIT);
        assert_eq!(e[0].error, Some(reason));
        assert_eq!(e[0].value, None);
    }
}

#[test]
fn i2c_addresses_restart_direction_nack_and_release() {
    let bus = Protocol::I2c { clock: 0, data: 1 };
    let mut clock = String::from("11");
    let mut data = String::from("10");
    for (byte, nack) in [(0xa0, '0'), (0xa1, '0'), (0x43, '1')] {
        if byte == 0xa1 {
            clock.push_str("011");
            data.push_str("110");
        }
        for c in format!("{byte:08b}{nack}").chars() {
            clock.push_str("010");
            data.extend([c; 3]);
        }
    }
    let lanes = [(0, clock.as_str()), (1, data.as_str())];
    let e = decode(bus, &lanes, BIT);
    assert_eq!(
        e.iter().map(|e| e.kind).collect::<Vec<_>>(),
        [
            SerialEventKind::Start,
            SerialEventKind::Write,
            SerialEventKind::Restart,
            SerialEventKind::Read,
            SerialEventKind::Data,
            SerialEventKind::I2c
        ]
    );
    assert_eq!((e[1].id, e[1].ack), (Some(0x50), Some(true)));
    assert_eq!((e[4].value, e[4].ack), (Some(0x43), Some(false)));
    assert_eq!(e[5].error, Some(SerialError::NoStop));
    for (on, value, i) in [
        (Condition::Address, 0x50, 1),
        (Condition::Restart, 0, 2),
        (Condition::MissingAck, 0, 4),
    ] {
        assert_eq!(
            capture(setup(bus, on, value), &lanes, BIT)
                .unwrap()
                .trigger_ps,
            Some(e[i].end_ps)
        );
    }
    assert!(capture(setup(bus, Condition::Stop, 0), &lanes, BIT).is_none());
    clock.push_str("011");
    data.push_str("001");
    let lanes = [(0, clock.as_str()), (1, data.as_str())];
    assert!(capture(setup(bus, Condition::Stop, 0), &lanes, BIT).is_some());
    assert_eq!(
        decode(bus, &[(0, "111"), (1, "10Z")], BIT)[1].error,
        Some(SerialError::HighImpedance)
    );
}

#[test]
fn spi_chip_select_timeout_edges_bit_order_partial() {
    let spi = |select, falling, lsb| Protocol::Spi {
        clock: 0,
        mosi: Some(1),
        miso: Some(2),
        select,
        active_low: true,
        timeout_ps: 4 * BIT,
        falling,
        width: 4,
        lsb,
    };
    let lanes = [
        (0, "01010101010100"),
        (1, "11001111111111"),
        (2, "00110011000000"),
        (3, "00000000000001"),
    ];
    let bus = spi(Some(3), false, false);
    let events = decode(bus, &lanes, BIT);
    assert_eq!(events[0].value, Some(0b1011));
    assert_eq!(events[1].value, Some(0b0101));
    assert_eq!(events[2].error, Some(SerialError::PartialWord));
    assert_eq!(
        capture(setup(bus, Condition::Miso, 5), &lanes, BIT)
            .unwrap()
            .trigger_ps,
        Some(7 * BIT)
    );
    assert!(capture(setup(bus, Condition::Mosi, 5), &lanes, BIT).is_none());
    assert_eq!(
        decode(spi(None, false, true), &lanes, BIT)[0].value,
        Some(0b1101)
    );
    assert_eq!(
        decode(spi(None, true, false), &lanes, BIT)[0].value,
        Some(0b0111)
    );
    let idle = [(0, "010100000010101010"), (1, "1"), (2, "Z")];
    let e = decode(spi(None, false, false), &idle, BIT);
    assert_eq!(e[0].error, Some(SerialError::PartialWord));
    assert_eq!(e[2].value, Some(15));
    assert_eq!(e[3].error, Some(SerialError::HighImpedance));
}

#[test]
fn i2s_alignment_signed_limits_both_sides_and_missing_clock() {
    let bus = |alignment| Protocol::I2s {
        clock: 0,
        ws: 1,
        data: 2,
        falling: false,
        width: 4,
        alignment,
    };
    let clocks = "01".repeat(12);
    let select = "100000000001111111111000";
    let data = |bits: &str| bits.chars().flat_map(|b| [b; 2]).collect::<String>();
    for (alignment, bits) in [
        (Alignment::Left, "100000111000"),
        (Alignment::Right, "010000011100"),
        (Alignment::I2s, "010000011100"),
    ] {
        let samples = data(bits);
        let lanes = [(0, clocks.as_str()), (1, select), (2, &samples)];
        let i2s = bus(alignment);
        let e = decode(i2s, &lanes, BIT);
        assert_eq!((e[0].kind, e[0].value), (SerialEventKind::Left, Some(-8)));
        assert_eq!((e[1].kind, e[1].value), (SerialEventKind::Right, Some(7)));
        for (on, compare) in [
            (Condition::Left, Compare::Less),
            (Condition::Right, Compare::Greater),
        ] {
            let serial = Serial {
                compare,
                ..setup(i2s, on, 0)
            };
            assert!(capture(serial, &lanes, BIT).is_some());
        }
    }
    let missing = decode(
        bus(Alignment::Left),
        &[(0, "0"), (1, select), (2, "1")],
        BIT,
    );
    assert_eq!(missing[0].error, Some(SerialError::MissingClock));
}

// Independent polynomial long division, used only to construct synthetic traffic.
fn check(bits: &str, initial: u32, width: usize, poly: u32) -> String {
    let mut dividend = bits.bytes().map(|b| b == b'1').collect::<Vec<_>>();
    dividend.resize(bits.len() + width, false);
    for (i, b) in dividend.iter_mut().take(width).enumerate() {
        *b ^= initial & (1 << (width - i - 1)) != 0;
    }
    for i in 0..bits.len() {
        if dividend[i] {
            for j in 0..=width {
                dividend[i + j] ^= poly & (1 << (width - j)) != 0;
            }
        }
    }
    dividend[bits.len()..]
        .iter()
        .map(|&b| if b { '1' } else { '0' })
        .collect()
}

fn can_signal(corrupt: bool) -> String {
    let body = format!("0{:011b}0000010{:016b}", 0x321, 0xf803);
    let mut crc = check(&body, 0, 15, 0xc599);
    if corrupt {
        crc.replace_range(..1, if crc.starts_with('1') { "0" } else { "1" });
    }
    let mut wire = String::from("111111");
    for b in (body + &crc).chars() {
        wire.push(b);
        if wire.ends_with("00000") {
            wire.push('1');
        }
        if wire.ends_with("11111") {
            wire.push('0');
        }
    }
    wire + "10111111111"
}

#[test]
fn can_stuffed_frame_id_data_crc_and_stuff_error() {
    let bus = Protocol::Can {
        input: 4,
        baud: 1_000_000,
        sample_percent: 75,
    };
    let good = can_signal(false);
    let bad = can_signal(true);
    let lanes = [(4, good.as_str())];
    let e = decode(bus, &lanes, BIT);
    assert_eq!(e[0].bytes, [0xf8, 3]);
    assert_eq!(e[0].ack, Some(true));
    assert_eq!(e[0].end_ps, (good.len() as u64 - 2) * BIT + BIT * 3 / 4);
    for (on, value) in [
        (Condition::Frame, 0),
        (Condition::Identifier, 0x321),
        (Condition::Data, 0xf803),
    ] {
        assert!(capture(setup(bus, on, value), &lanes, BIT).is_some());
        assert!(capture(setup(bus, on, value), &[(4, &bad)], BIT).is_none());
    }
    for (signal, reason) in [
        (bad.as_str(), SerialError::Crc),
        ("10000000", SerialError::Stuff),
    ] {
        let caught = capture(setup(bus, Condition::Error, 0), &[(4, signal)], BIT).unwrap();
        assert_eq!(caught.events[0].error, Some(reason));
    }
}

fn lin_signal(sync: u8, checksum: u8) -> String {
    let mut bits = String::from("100000000000001");
    for byte in [sync, 0x92, 0xff, 0x23, checksum] {
        write!(bits, "0{:08b}1", byte.reverse_bits()).unwrap();
    }
    bits
}

#[test]
fn lin_sync_protected_id_checksum_and_missing_sync() {
    let bus = Protocol::Lin {
        input: 5,
        baud: 20_000,
        length: 2,
        enhanced: false,
    };
    let bits = lin_signal(0x55, !0x23);
    let idle = format!("100000000000001{}", "1".repeat(45));
    let missing = capture(setup(bus, Condition::Error, 0), &[(5, &idle)], 50 * BIT).unwrap();
    assert_eq!(missing.events[0].error, Some(SerialError::MissingSync));
    let short = decode(bus, &[(5, "1000000000000011")], 50 * BIT);
    assert_eq!(short[0].error, Some(SerialError::Truncated));
    let lanes = [(5, bits.as_str())];
    let e = decode(bus, &lanes, 50 * BIT);
    assert_eq!(e[0].value, Some(0x55));
    assert_eq!(e[1].bytes, [0xff, 0x23]);
    assert_eq!(e[1].checksum, Some(!0x23));
    assert_eq!(e[1].error, None);
    for (on, i) in [(Condition::Sync, 0), (Condition::Identifier, 1)] {
        assert_eq!(
            capture(setup(bus, on, 0x12), &lanes, 50 * BIT)
                .unwrap()
                .trigger_ps,
            Some(e[i].end_ps)
        );
    }
    for (sync, reason) in [
        (0x54, SerialError::MissingSync),
        (0x55, SerialError::Checksum),
    ] {
        let broken = lin_signal(sync, 0);
        let caught = capture(setup(bus, Condition::Error, 0), &[(5, &broken)], 50 * BIT).unwrap();
        assert_eq!(caught.events[0].error, Some(reason));
    }
}

fn flex_signal(channel_b: bool, bad_header: bool) -> String {
    let fields = format!("00{:011b}0000001", 0x345);
    let header = check(&fields, 0x1a, 11, 0xb85);
    let mut body = format!("001{fields}{header}0000101010101001010101");
    if bad_header {
        body.replace_range(23..34, "00000000000");
    }
    let crc = check(
        &body,
        if channel_b { 0xab_cdef } else { 0xfe_dcba },
        24,
        0x015d_6dcb,
    );
    let mut bits = String::from("10000001");
    for byte in (body + &crc).as_bytes().chunks(8) {
        bits.push_str("10");
        bits.push_str(std::str::from_utf8(byte).unwrap());
    }
    bits + "011"
}

#[test]
fn flexray_headers_channels_timing_and_symbols() {
    let bus = |channel_b, baud| Protocol::FlexRay {
        input: 8,
        baud,
        channel_b,
    };
    for channel_b in [true, false] {
        let signal = flex_signal(channel_b, false);
        let lanes = [(8, signal.as_str())];
        let configured = bus(channel_b, 10_000_000);
        let e = decode(configured, &lanes, BIT / 10);
        assert_eq!(e[0].error, None);
        assert_eq!(e[0].id, Some(0x345));
        assert_eq!(e[0].cycle, Some(2));
        assert_eq!(e[0].bytes, [0xaa, 0x55]);
        assert!(capture(setup(configured, Condition::Frame, 0), &lanes, BIT / 10).is_some());
        assert!(
            capture(
                setup(bus(channel_b, 5_000_000), Condition::Frame, 0),
                &lanes,
                BIT / 10
            )
            .is_none()
        );
        assert!(
            capture(
                setup(bus(channel_b, 5_000_000), Condition::Error, 0),
                &lanes,
                BIT / 10
            )
            .is_some()
        );
        assert_eq!(
            decode(bus(!channel_b, 10_000_000), &lanes, BIT / 10)[0].error,
            Some(SerialError::Crc)
        );
        let malformed = flex_signal(channel_b, true);
        assert_eq!(
            decode(configured, &[(8, &malformed)], BIT / 10)[0].error,
            Some(SerialError::Header)
        );
        let symbol = format!("1{}1111", "0".repeat(36));
        assert!(
            capture(
                setup(configured, Condition::Symbol, 0),
                &[(8, &symbol)],
                BIT / 10
            )
            .is_some()
        );
    }
}

#[test]
fn observe_preserves_lane_trigger_and_ignores_unsettled_samples() {
    let bus = Protocol::Uart {
        rx: Some(0),
        tx: None,
        baud: 1_000_000,
        width: 8,
        lsb: true,
        inverted: false,
        parity: Parity::None,
        stop_halves: 2,
    };
    let mut trace = TimingResult {
        end_ps: 40 * BIT,
        buses: Vec::new(),
        next_ps: Some(10 * BIT),
        lanes: Vec::new(),
        inputs: BTreeMap::new(),
        nets: BTreeMap::from([(1, wire("10100001101", BIT))]),
    };
    let mut map = [None; 16];
    map[0] = Some(1);
    let mut settings = Settings {
        serial: Some(setup(bus, Condition::Observe, 0)),
        position_div: -5.0,
        ..Settings::default()
    };
    settings.trigger.kind = crate::Kind::Falling;
    assert!(settings.capture(map, &trace).unwrap().is_none());
    trace.next_ps = None;
    let observed = settings.capture(map, &trace).unwrap().unwrap();
    assert_eq!(observed.trigger_ps, Some(BIT));
    assert_eq!(observed.events[0].value, Some(0x61));
    settings.serial = Some(setup(bus, Condition::Rx, 0x61));
    let armed = settings.capture(map, &trace).unwrap().unwrap();
    assert_eq!(armed.trigger_ps, Some(10 * BIT + BIT / 2));
    settings.channels[0].enabled = false;
    assert!(settings.capture(map, &trace).is_err());
}

#[test]
fn invalid_lanes_conditions_and_limits_are_rejected() {
    let i2c = Protocol::I2c { clock: 0, data: 1 };
    assert!(i2c.connected([false; 16]).is_err());
    assert!(setup(i2c, Condition::Address, 128).validate().is_err());
    assert!(setup(i2c, Condition::Symbol, 0).validate().is_err());
    assert!(
        setup(Protocol::I2c { clock: 1, data: 1 }, Condition::Observe, 0)
            .validate()
            .is_err()
    );
    assert!(
        setup(
            Protocol::Can {
                input: 0,
                baud: 0,
                sample_percent: 75
            },
            Condition::Observe,
            0
        )
        .validate()
        .is_err()
    );
    let protocol = setup(
        Protocol::I2s {
            clock: 1,
            data: 2,
            ws: 3,
            width: 16,
            falling: false,
            alignment: Alignment::I2s,
        },
        Condition::Left,
        -32768,
    );
    assert!(protocol.validate().is_ok());
    let json = serde_json::to_value(protocol).unwrap();
    assert_eq!(json["bus"]["protocol"], "i2s");
    assert_eq!(serde_json::from_value::<Serial>(json).unwrap(), protocol);
}
