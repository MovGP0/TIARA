use super::chart_writer::digital_axes;
use super::*;

#[test]
fn scalar_trace_keeps_every_state_byte_and_uses_the_recovered_display_alphabet() -> TestResult {
    let mut expected = 256_u32.to_le_bytes().to_vec();
    let mut transitions = Vec::new();
    for code in 0..=u8::MAX {
        let time = f64::from(code / 2);
        expected.extend(time.to_le_bytes());
        expected.push(code);
        transitions.push(DigitalTransition {
            time,
            state: DigitalState::from_code(code),
        });
    }
    let provider = new_digital_provider(
        1,
        &[NewDigitalChannel {
            name: "All states",
            signal_id: 1,
            samples: NewDigitalSamples::Scalar(&transitions),
        }],
    )?;
    let source = provider.as_object();
    let trace = source
        .records
        .iter()
        .find(|r| r.tag == DIGITAL_TRACE)
        .unwrap();
    assert_eq!(trace.payload, expected);
    let actual = source.digital_transitions(0)?;
    assert_eq!(actual, transitions);
    for (index, event) in actual.iter().enumerate() {
        let symbol = ['0', '1', 'X', 'Z', '?', '\\']
            .get(index)
            .copied()
            .unwrap_or('?');
        assert_eq!(event.state.symbol(), symbol, "state code {index}");
    }
    Ok(())
}

#[test]
fn reopens_an_archive_with_generated_scalar_and_bus_lanes() -> TestResult {
    let clock = [
        DigitalTransition {
            time: -0.5,
            state: DigitalState::Low,
        },
        DigitalTransition {
            time: 0.125,
            state: DigitalState::High,
        },
        DigitalTransition {
            time: 0.125,
            state: DigitalState::Indeterminate,
        },
    ];
    let members = ["Ré0".into(), "D1".into(), "D2".into()];
    let transitions = vec![
        DigitalBusTransition {
            time: 0.0,
            states: vec![
                DigitalState::Unavailable,
                DigitalState::Low,
                DigitalState::HighImpedance,
            ],
        },
        DigitalBusTransition {
            time: 0.25,
            states: vec![
                DigitalState::Other(0xfe),
                DigitalState::High,
                DigitalState::Other(5),
            ],
        },
    ];
    let provider = new_digital_provider(
        10,
        &[
            NewDigitalChannel {
                name: "Données",
                signal_id: u16::MAX,
                samples: NewDigitalSamples::Bus {
                    members: &members,
                    selector: b"R\xe90,D1,",
                    transitions: &transitions,
                },
            },
            NewDigitalChannel {
                name: "CLK",
                signal_id: 2,
                samples: NewDigitalSamples::Scalar(&clock),
            },
        ],
    )?;
    let bytes = encode_charts(&[provider.as_object()], &[waveform_page()])?;
    let archive = decode(&bytes)?;
    let charts = archive.chart_pages()?;
    let curves = &charts[0].coordinates[0].curves;
    let [scalar, bus] = curves.as_slice() else {
        panic!("expected a clock and a bus")
    };
    assert_eq!(scalar.source.kind, CurveSourceKind::ScalarDigital);
    assert_eq!(scalar.source.name, ArchiveText::Unicode("CLK".into()));
    assert_eq!(bus.source.kind, CurveSourceKind::DigitalBus);
    assert_eq!(bus.source.signal_id, u16::MAX);
    assert_eq!(bus.member_selector, Some(b"D1,".as_slice()));
    assert_eq!((scalar.source.channel, bus.source.channel), (1, 0));
    let saved_provider = &archive.objects[0];
    assert_eq!(
        saved_provider.digital_transitions(scalar.source.channel)?,
        clock
    );
    assert_eq!(
        saved_provider.digital_bus(bus.source.channel)?,
        DigitalBus {
            name: "Données".into(),
            selector: b"R\xe90,D1,".to_vec(),
            members: members.to_vec(),
            transitions,
        }
    );
    assert_eq!(
        saved_provider.records[4].payload,
        &[2, 0, 0, 0, 20, 0, 0, 0, 10, 0, 0, 0]
    );
    assert_eq!(saved_provider.records[5].tag, BUS_TRACE);
    assert_eq!(saved_provider.records[6].tag, DIGITAL_TRACE);
    Ok(())
}

pub(super) fn waveform_page() -> NewChartPage<'static> {
    let curve = |signal_id, vertical_axis, member_selector| NewChartCurve {
        provider_id: 10,
        signal_id,
        axes: [0, vertical_axis],
        view: CurveView::Digital,
        pen: ChartPen {
            color: 128,
            style: 0,
            width: 1,
        },
        member_selector,
    };
    let mut axes = digital_axes();
    axes[0].current_range = tiara_signals::axis::AxisRange::new(-1.0, 1.0);
    axes[1].caption = "Données";
    axes.push(NewChartAxis {
        caption: "CLK",
        ..axes[1]
    });
    NewChartPage {
        title: b"Digital",
        coordinates: vec![NewChartCoordinates {
            mode: CoordinateMode::DigitalLanes,
            axes,
            curves: vec![curve(2, 2, None), curve(u16::MAX, 1, Some(b"D1,"))],
            grids: vec![[0, 1], [0, 2]],
        }],
        adjust_x: false,
        adjust_y: false,
    }
}

#[test]
fn writes_an_empty_scalar_and_an_empty_single_member_bus() -> TestResult {
    let provider = new_digital_provider(
        1,
        &[
            NewDigitalChannel {
                name: "Scalar",
                signal_id: 1,
                samples: NewDigitalSamples::Scalar(&[]),
            },
            NewDigitalChannel {
                name: "Bus",
                signal_id: 2,
                samples: NewDigitalSamples::Bus {
                    members: &["only".into()],
                    selector: b"",
                    transitions: &[],
                },
            },
        ],
    )?;
    let object = provider.as_object();
    let bytes = encode_charts(&[object], &[])?;
    let archive = decode(&bytes)?;
    let saved = &archive.objects[0];
    assert!(saved.digital_transitions(0)?.is_empty());
    let bus = saved.digital_bus(1)?;
    assert!(bus.transitions.is_empty());
    assert_eq!(bus.members, ["only"]);
    Ok(())
}

#[test]
fn rejects_invalid_digital_timestamps_and_state_codes() {
    let event = DigitalTransition {
        time: 1.0,
        state: DigitalState::Low,
    };
    let channel: fn(NewDigitalSamples<'_>) -> NewDigitalChannel<'_> = |samples| NewDigitalChannel {
        name: "Scalar",
        signal_id: 1,
        samples,
    };
    for time in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.5] {
        let invalid = DigitalTransition { time, ..event };
        let result =
            new_digital_provider(1, &[channel(NewDigitalSamples::Scalar(&[event, invalid]))]);
        assert!(
            matches!(result, Err(error) if error.to_string().contains("nonfinite or decreasing timestamp"))
        );
    }
    let untyped = DigitalTransition {
        state: DigitalState::Other(2),
        ..event
    };
    let result = new_digital_provider(1, &[channel(NewDigitalSamples::Scalar(&[untyped]))]);
    assert!(matches!(result, Err(error) if error.to_string().contains("named representation")));
    let valid = channel(NewDigitalSamples::Scalar(&[]));
    assert!(
        matches!(new_digital_provider(1, &[valid, valid]), Err(error) if error.to_string().contains("Duplicate TDR signal ID"))
    );
}

#[test]
fn rejects_invalid_bus_shape_and_timestamps() {
    fn refuses(members: &[String], transitions: &[DigitalBusTransition], reason: &str) {
        let result = new_digital_provider(
            1,
            &[NewDigitalChannel {
                name: "Bus",
                signal_id: 1,
                samples: NewDigitalSamples::Bus {
                    members,
                    selector: b"",
                    transitions,
                },
            }],
        );
        assert!(matches!(result, Err(error) if error.to_string().contains(reason)));
    }
    let members = ["a".into(), "b".into()];
    refuses(&[], &[], "bus width");
    refuses(&vec!["m".into(); 101], &[], "bus width");
    refuses(
        &members,
        &[DigitalBusTransition {
            time: 1.0,
            states: vec![DigitalState::Low],
        }],
        "1 states for 2 bus members",
    );
    refuses(
        &members,
        &[
            DigitalBusTransition {
                time: 1.0,
                states: vec![DigitalState::Low; 2],
            },
            DigitalBusTransition {
                time: 0.0,
                states: vec![DigitalState::High; 2],
            },
        ],
        "nonfinite or decreasing timestamp",
    );
}
