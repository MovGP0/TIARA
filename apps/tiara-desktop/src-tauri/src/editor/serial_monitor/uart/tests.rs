use super::{Format, LAST_TICK, MAX_BYTES, Parity, PulseLevel, Transition};
use PulseLevel::{DontCare, High, HighImpedance, Low};

const BIT: u64 = 1_000_000;
const UART: Format = Format {
    baud: 1_000_000,
    data_bits: 8,
    stop_bits: 1,
    parity: Parity::None,
};

const fn at(bit: u64, level: PulseLevel) -> Transition {
    Transition {
        at_ps: bit * BIT,
        level,
    }
}

#[test]
fn start_data_stop_and_back_to_back_frames() -> Result<(), String> {
    // At 1 Mbaud each bit lasts one microsecond. 0x41 is 10000010 on the wire.
    let (edges, end) = UART.frames(&[(0, vec![0x41]), (10 * BIT, vec![0xff])])?;
    assert_eq!(
        edges,
        [
            at(0, High),
            at(1, Low),
            at(2, High),
            at(3, Low),
            at(8, High),
            at(9, Low),
            at(10, High),
            at(11, Low),
            at(12, High),
        ]
    );
    assert_eq!(end, 31 * BIT);
    assert_eq!(UART.decode(&edges, end)?, [0x41, 0xff]);
    assert!(UART.decode(&[at(0, High)], end)?.is_empty());
    assert_eq!(UART.frames(&[(0, vec![])])?.0, [at(0, High)]);
    Ok(())
}

#[test]
fn uneven_bit_period_does_not_accumulate_error() -> Result<(), String> {
    let uart = Format {
        baud: 115_200,
        ..UART
    };
    let bytes = (0..=u8::MAX).cycle().take(MAX_BYTES).collect::<Vec<_>>();
    let (mut edges, end) = uart.frames(&[(0, bytes.clone())])?;
    // The final byte is FF. Its first data bit raises the line after 4095 frames and a start bit.
    let ticks = |bits: u64| (bits * 1_000_000_000_000 + 57_600) / 115_200;
    let rows = [(0, vec![1]), (ticks(10), vec![2]), (ticks(20), vec![3])];
    assert_eq!(uart.frames(&rows)?, uart.frames(&[(0, vec![1, 2, 3])])?);
    assert_eq!(
        edges.last().map(|edge| edge.at_ps),
        Some(ticks(1) + ticks(4095 * 10 + 1))
    );
    for edge in &mut edges[1..] {
        edge.at_ps += 20_000;
    }
    assert_eq!(uart.decode(&edges, end)?, bytes);
    Ok(())
}

#[test]
fn parity_and_stop_bits_are_sampled_even_after_delayed_start() -> Result<(), String> {
    // 5E2. Three data ones require another one for even parity.
    let uart = Format {
        data_bits: 5,
        stop_bits: 2,
        parity: Parity::Even,
        ..UART
    };
    let (edges, end) = uart.frames(&[(5 * BIT, vec![7])])?;
    assert_eq!(
        edges,
        [
            at(0, High),
            at(6, Low),
            at(7, High),
            at(10, Low),
            at(12, High)
        ]
    );
    assert_eq!(uart.decode(&edges, end)?, [7]);
    let odd = Format {
        parity: Parity::Odd,
        ..uart
    };
    assert!(odd.decode(&edges, end).is_err_and(|e| e.contains("parity")));
    let mut broken = edges;
    broken.push(at(14, Low));
    assert!(uart.decode(&broken, end).is_err_and(|e| e.contains("stop")));
    Ok(())
}

#[test]
fn growing_trace_defers_only_an_incomplete_last_frame() -> Result<(), String> {
    let (edges, end) = UART.frames(&[(0, vec![0x41, 0x42])])?;
    let cut = 15 * BIT;
    let partial = &edges[..edges.partition_point(|e| e.at_ps <= cut)];
    assert_eq!(UART.decode_available(partial, cut)?, [0x41]);
    assert!(
        UART.decode(partial, cut)
            .is_err_and(|e| e.contains("Truncated"))
    );
    assert_eq!(UART.decode_available(&edges, end)?, [0x41, 0x42]);
    let glitch = [
        at(0, High),
        at(1, Low),
        Transition {
            at_ps: BIT + 1,
            level: High,
        },
    ];
    assert!(
        UART.decode_available(&glitch, 2 * BIT)
            .is_err_and(|e| e.contains("start bit"))
    );
    Ok(())
}

#[test]
fn malformed_rx_reports_the_failure() {
    for (edges, reason) in [
        (vec![at(0, Low)], "idle high"),
        (vec![at(0, High), at(1, DontCare)], "unknown"),
        (vec![at(0, High), at(1, HighImpedance)], "impedance"),
        (vec![at(1, High)], "zero"),
        (vec![at(0, High), at(1, Low), at(1, High)], "time order"),
        (vec![at(0, High), at(2, Low), at(1, High)], "time order"),
        (vec![at(0, High), at(21, Low)], "acquisition"),
        (vec![at(0, High), at(18, Low)], "Truncated"),
        (vec![at(0, High), at(1, Low)], "stop"),
        (
            vec![
                at(0, High),
                at(1, Low),
                Transition {
                    at_ps: BIT + 1,
                    level: High,
                },
            ],
            "start bit",
        ),
    ] {
        let result = UART.decode(&edges, 20 * BIT);
        assert!(
            result.as_ref().is_err_and(|e| e.contains(reason)),
            "{result:?} should report {reason}"
        );
    }
}

#[test]
fn refuses_invalid_formats_payloads_and_schedules() {
    for invalid in [
        Format { baud: 0, ..UART },
        Format {
            baud: 100_000_001,
            ..UART
        },
        Format {
            data_bits: 4,
            ..UART
        },
        Format {
            data_bits: 9,
            ..UART
        },
        Format {
            stop_bits: 0,
            ..UART
        },
        Format {
            stop_bits: 3,
            ..UART
        },
    ] {
        assert!(invalid.validate().is_err());
    }
    let narrow = Format {
        data_bits: 7,
        ..UART
    };
    assert!(narrow.frames(&[(0, vec![128])]).is_err());
    assert!(
        UART.frames(&[(0, vec![1]), (10 * BIT - 1, vec![2])])
            .is_err()
    );
    assert!(UART.frames(&[(0, vec![0; MAX_BYTES + 1])]).is_err());
    assert!(UART.frames(&[(LAST_TICK, vec![0])]).is_err());
    assert!(UART.frames(&[(u64::MAX, vec![0])]).is_err());
}
