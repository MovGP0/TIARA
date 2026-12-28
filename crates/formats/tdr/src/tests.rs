use crate as tdr;
use std::collections::BTreeSet;
use tiara_signals::axis::AxisRange;

#[path = "../../../../tests/fixtures/diagrams.rs"]
mod diagrams;

use super::*;

mod analog_options;
mod analog_samples;
mod analog_writer;
mod auxiliary;
mod chart_writer;
mod digital_edit;
mod digital_writer;
mod figures;
mod fourier;
mod noise;
mod presentation;
mod presentation_edits;
mod text;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn append_record(bytes: &mut Vec<u8>, tag: u16, revision: u16, payload: &[u8]) {
    let length = u32::try_from(payload.len()).unwrap_or_else(|_| panic!("record is too large"));
    bytes.extend(tag.to_le_bytes());
    bytes.extend(revision.to_le_bytes());
    bytes.extend(length.to_le_bytes());
    bytes.extend(payload);
}

fn file(count: u32, records: &[(u16, &[u8])]) -> Vec<u8> {
    let mut bytes = obss::MAGIC.to_vec();
    bytes.extend(17_u32.to_le_bytes());
    append_record(
        &mut bytes,
        obss::VERSION_TAG,
        0,
        b"\x10Analysis result\0\x06V1.00\0\0\0\0\0\0\0\0\0",
    );
    append_record(&mut bytes, OBJECT_COUNT, 0x10, &count.to_le_bytes());
    for (tag, payload) in records {
        append_record(&mut bytes, *tag, 0x10, payload);
    }
    append_record(&mut bytes, obss::END_TAG, 0, &[]);
    bytes
}

fn rejects(bytes: &[u8], message: &str) {
    let Err(error) = decode(bytes) else {
        panic!("accepted malformed TDR");
    };
    assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    assert!(error.to_string().contains(message), "{error}");
}

#[test]
fn retains_opaque_record_and_provider_payload() -> TestResult {
    let bytes = file(
        2,
        &[
            (PROVIDER, &1_u32.to_le_bytes()),
            (PROVIDER_SIGNALS, &1_u32.to_le_bytes()),
            (ANALOG_SIGNAL, &[0x95]),
            (PROVIDER_DATA, &[0x59, 0x71]),
            (AUXILIARY, &[0; 12]),
            (PROVIDER_DATA, &[]),
            (0x0408, &[0x39, 0x4a]),
        ],
    );
    let archive = decode(&bytes)?;
    assert_eq!(archive.container_revision, 17);
    assert_eq!(
        archive.objects[0].kind,
        ObjectKind::Provider {
            id: 1,
            signals: Signals::Analog,
            signal_count: 1
        },
    );
    assert_eq!(archive.objects[0].records[3].payload, &[0x59, 0x71]);
    assert!(archive.objects[0].records[5].payload.is_empty());
    assert_eq!(archive.objects[1].kind, ObjectKind::Opaque);
    assert_eq!(
        archive.objects[1].records,
        [Record {
            tag: 0x0408,
            revision: 0x10,
            payload: &[0x39, 0x4a]
        }],
    );
    Ok(())
}

#[test]
fn rejects_inconsistent_counts_or_incomplete_framing() {
    let page = [(PAGE, 3_u32.to_le_bytes())];
    let records = [(page[0].0, &page[0].1[..])];
    rejects(&file(0, &records), "after its declared objects");
    rejects(&file(2, &records), "more objects than it has records");
    let mut bytes = file(1, &records);
    bytes.push(0);
    rejects(&bytes, "end marker");
    bytes.truncate(bytes.len() - 13);
    rejects(&bytes, "fewer");
}

#[test]
fn rejects_missing_provider_records() {
    let root = 1_u32.to_le_bytes();
    let list = 1_u32.to_le_bytes();
    let mut records: Vec<(u16, &[u8])> = vec![
        (PROVIDER, &root),
        (PROVIDER_SIGNALS, &list),
        (DIGITAL_SIGNAL, &[0x95]),
    ];
    rejects(&file(1, &records), "missing record 0x0306");
    records.push((PROVIDER_DATA, &list));
    rejects(&file(1, &records), "missing record 0x0307");
    let mismatch = 2_u32.to_le_bytes();
    records[3].1 = &mismatch;
    rejects(&file(1, &records), "trace count");
    records[2].0 = ANALOG_SIGNAL;
    records.push((AUXILIARY, &[0; 12]));
    rejects(&file(1, &records), "missing record 0x0306");
    rejects(&file(1, &[(DIGITAL_TRACE, &[])]), "outside a provider");
}

fn scalar_trace_file(count: u32, points: &[(f64, u8)]) -> Vec<u8> {
    let one = 1_u32.to_le_bytes();
    let mut trace = count.to_le_bytes().to_vec();
    for (time, state) in points {
        trace.extend(time.to_le_bytes());
        trace.push(*state);
    }
    file(
        1,
        &[
            (PROVIDER, &one),
            (PROVIDER_SIGNALS, &one),
            (DIGITAL_SIGNAL, &0_u32.to_le_bytes()),
            (PROVIDER_DATA, &[1, 0, 0, 0, 20, 0, 0, 0, 10, 0, 0, 0]),
            (DIGITAL_TRACE, &trace),
        ],
    )
}

#[test]
fn rejects_malformed_digital_point_counts() {
    rejects(&scalar_trace_file(u32::MAX, &[(0.0, 0)]), "point count");
    rejects(&scalar_trace_file(0, &[(0.0, 0)]), "point count");
    let trace = Record {
        tag: DIGITAL_TRACE,
        revision: 0x10,
        payload: &[1, 0, 0, 0, 0],
    };
    assert!(digital_event_bytes(trace).is_err());
}

#[test]
fn follows_each_digital_signal_trace_index() -> TestResult {
    let zero = 0_u32.to_le_bytes();
    let one = 1_u32.to_le_bytes();
    let two = 2_u32.to_le_bytes();
    let trace_low = [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    let trace_high = [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];
    let mut records: Vec<(u16, &[u8])> = vec![
        (PROVIDER, &one),
        (PROVIDER_SIGNALS, &two),
        (DIGITAL_SIGNAL, &one),
        (DIGITAL_SIGNAL, &zero),
        (PROVIDER_DATA, &[2, 0, 0, 0, 20, 0, 0, 0, 10, 0, 0, 0]),
        (DIGITAL_TRACE, &trace_low),
        (DIGITAL_TRACE, &trace_high),
    ];
    let bytes = file(1, &records);
    let archive = decode(&bytes)?;
    let provider = &archive.objects[0];
    assert_eq!(
        provider.digital_transitions(0)?[0].state,
        DigitalState::High
    );
    assert_eq!(provider.digital_transitions(1)?[0].state, DigitalState::Low);

    records[2].1 = &two;
    let bytes = file(1, &records);
    let archive = decode(&bytes)?;
    assert!(archive.objects[0].digital_transitions(0).is_err());
    Ok(())
}

#[test]
fn preserves_unmapped_states_and_simultaneous_transitions() -> TestResult {
    let bytes = scalar_trace_file(
        7,
        &[
            (0.0, 1),
            (0.25, 2),
            (0.25, 3),
            (0.5, 4),
            (0.75, 5),
            (1.0, 0xFE),
            (1.0, 0),
        ],
    );
    let archive = decode(&bytes)?;
    let provider = &archive.objects[0];
    let transitions = provider.digital_transitions(0)?;
    let states: Vec<_> = transitions.iter().map(|event| event.state).collect();
    assert_eq!(
        states,
        [
            DigitalState::High,
            DigitalState::Indeterminate,
            DigitalState::HighImpedance,
            DigitalState::Unavailable,
            DigitalState::Other(5),
            DigitalState::Other(0xFE),
            DigitalState::Low,
        ]
    );
    assert_eq!(transitions[1].time.to_bits(), 0.25_f64.to_bits());
    assert_eq!(transitions[2].time.to_bits(), transitions[1].time.to_bits());
    assert_eq!(
        states
            .into_iter()
            .map(DigitalState::symbol)
            .collect::<String>(),
        "1XZ?\\?0"
    );
    assert!(provider.digital_transitions(1).is_err());
    assert!(provider.digital_transitions(usize::MAX).is_err());

    let empty = scalar_trace_file(0, &[]);
    let archive = decode(&empty)?;
    assert!(archive.objects[0].digital_transitions(0)?.is_empty());
    Ok(())
}

#[test]
fn rejects_invalid_digital_timestamps_when_reading_transitions() -> TestResult {
    for second_time in [f64::NAN, f64::INFINITY, 0.0] {
        let bytes = scalar_trace_file(2, &[(0.5, 0), (second_time, 1)]);
        let archive = decode(&bytes)?;
        assert!(archive.objects[0].digital_transitions(0).is_err());
    }
    Ok(())
}

#[test]
fn decodes_independent_pulse_trains_and_held_digital_events() -> TestResult {
    let bytes = diagrams::digital()?;
    let archive = decode(&bytes)?;
    let expected = [
        (
            1,
            0,
            &[
                (0.0, DigitalState::Low),
                (0.25, DigitalState::High),
                (0.5, DigitalState::Low),
                (0.75, DigitalState::High),
            ][..],
        ),
        (1, 15, &[(0.0, DigitalState::High)][..]),
        (
            2,
            1,
            &(0..80)
                .map(|i| {
                    (
                        f64::from(i) / 80.,
                        if i % 2 == 0 {
                            DigitalState::High
                        } else {
                            DigitalState::Low
                        },
                    )
                })
                .collect::<Vec<_>>()[..],
        ),
    ];
    for (id, channel, expected) in expected {
        let provider = archive
            .objects
            .iter()
            .find(|object| {
                matches!(
                    object.kind,
                    ObjectKind::Provider {
                        id: provider_id,
                        signals: Signals::Digital,
                        ..
                    } if provider_id == id
                )
            })
            .ok_or_else(|| invalid("Missing digital provider."))?;
        let actual: Vec<_> = provider
            .digital_transitions(channel)?
            .into_iter()
            .map(|event| (event.time, event.state))
            .collect();
        assert_eq!(actual, expected);
    }
    Ok(())
}

fn append_signal_base(payload: &mut Vec<u8>, name: &str) {
    let name: Vec<_> = name.encode_utf16().collect();
    let count = u32::try_from(name.len()).unwrap_or_else(|_| panic!("signal name too long"));
    payload.push(2);
    payload.extend(count.to_le_bytes());
    payload.extend(name.into_iter().flat_map(u16::to_le_bytes));
    payload.extend([0; 25]);
}

fn bus_definition(trace_index: u32) -> Vec<u8> {
    let mut definition = Vec::new();
    append_signal_base(&mut definition, "Données");
    definition.extend(trace_index.to_le_bytes());
    definition.extend(b"\x07\xC90,D1,\0"); // Short string with the selector.
    definition.push(0);
    definition.extend(2_u32.to_le_bytes());
    for member in ["É0", "D1"] {
        append_signal_base(&mut definition, member);
        definition.extend(0_u32.to_le_bytes());
    }
    definition
}

fn bus_trace(width: u32, count: u32, events: &[(f64, &[u8])]) -> Vec<u8> {
    let mut trace = width.to_le_bytes().to_vec();
    trace.extend(count.to_le_bytes());
    for (time, states) in events {
        trace.extend(time.to_le_bytes());
        trace.extend_from_slice(states);
    }
    trace
}

fn bus_file(definition: &[u8], trace: &[u8]) -> Vec<u8> {
    let one = 1_u32.to_le_bytes();
    file(
        1,
        &[
            (PROVIDER, &one),
            (PROVIDER_SIGNALS, &one),
            (BUS_SIGNAL, definition),
            (PROVIDER_DATA, &[1, 0, 0, 0, 20, 0, 0, 0, 10, 0, 0, 0]),
            (BUS_TRACE, trace),
        ],
    )
}

#[test]
fn decodes_mixed_scalar_and_bus_channels_by_trace_reference() -> TestResult {
    let one = 1_u32.to_le_bytes();
    let two = 2_u32.to_le_bytes();
    let scalar_definition = 0_u32.to_le_bytes();
    let scalar_trace = [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];
    let definition = bus_definition(1);
    let trace = bus_trace(2, 2, &[(-0.25, &[0, 3]), (0.25, &[0xFE, 1])]);
    let mut signals = [
        (BUS_SIGNAL, &definition[..]),
        (DIGITAL_SIGNAL, &scalar_definition),
    ];
    for bus_channel in [0, 1] {
        let bytes = file(
            1,
            &[
                (PROVIDER, &one),
                (PROVIDER_SIGNALS, &two),
                signals[0],
                signals[1],
                (PROVIDER_DATA, &[2, 0, 0, 0, 20, 0, 0, 0, 10, 0, 0, 0]),
                (DIGITAL_TRACE, &scalar_trace),
                (BUS_TRACE, &trace),
            ],
        );
        let archive = decode(&bytes)?;
        let provider = &archive.objects[0];
        let bus = provider.digital_bus(bus_channel)?;
        assert_eq!(bus.name, "Données");
        assert_eq!(bus.selector, b"\xC90,D1,");
        assert_eq!(bus.members, ["É0", "D1"]);
        assert_eq!(
            bus.transitions,
            [
                DigitalBusTransition {
                    time: -0.25,
                    states: vec![DigitalState::Low, DigitalState::HighImpedance],
                },
                DigitalBusTransition {
                    time: 0.25,
                    states: vec![DigitalState::Other(0xFE), DigitalState::High],
                },
            ],
        );
        let scalar_channel = 1 - bus_channel;
        assert_eq!(
            provider.digital_transitions(scalar_channel)?[0].state,
            DigitalState::High
        );
        assert!(provider.digital_bus(scalar_channel).is_err());
        assert!(provider.digital_transitions(bus_channel).is_err());
        assert_eq!(
            provider.records.last().map(|record| record.payload),
            Some(trace.as_slice())
        );
        signals.swap(0, 1);
    }
    Ok(())
}

#[test]
fn rejects_invalid_bus_event_widths_and_counts() {
    let definition = bus_definition(0);
    for width in [0, 101, u32::MAX] {
        rejects(
            &bus_file(&definition, &bus_trace(width, 0, &[])),
            "bus width",
        );
    }
    for count in [0, 2, u32::MAX] {
        let trace = bus_trace(2, count, &[(0.0, &[0, 1])]);
        rejects(&bus_file(&definition, &trace), "point count");
    }
    let trace = bus_trace(2, 1, &[(0.0, &[0])]);
    rejects(&bus_file(&definition, &trace), "point count");
    rejects(&file(1, &[(BUS_TRACE, &[])]), "outside a provider");
}

#[test]
fn rejects_incompatible_bus_references_and_metadata() -> TestResult {
    let definition = bus_definition(0);
    let one_member = bus_trace(1, 1, &[(0.0, &[0])]);
    let trace = bus_trace(2, 1, &[(0.0, &[0, 1])]);
    let bytes = bus_file(&definition, &one_member);
    let archive = decode(&bytes)?;
    assert!(matches!(
        archive.objects[0].digital_bus(0),
        Err(error) if error.to_string().contains("2 members but its trace width is 1")
    ));

    let bytes = bus_file(&bus_definition(1), &trace);
    let archive = decode(&bytes)?;
    assert!(matches!(
        archive.objects[0].digital_bus(0),
        Err(error) if error.to_string().contains("missing trace 1")
    ));

    let mut truncated = definition;
    truncated.pop();
    let bytes = bus_file(&truncated, &trace);
    let archive = decode(&bytes)?;
    assert!(archive.objects[0].digital_bus(0).is_err());
    Ok(())
}

#[test]
fn decodes_empty_bus_and_rejects_invalid_timestamps() -> TestResult {
    let definition = bus_definition(0);
    let bytes = bus_file(&definition, &bus_trace(2, 0, &[]));
    let archive = decode(&bytes)?;
    assert!(archive.objects[0].digital_bus(0)?.transitions.is_empty());

    for time in [f64::NAN, f64::INFINITY, 0.0] {
        let trace = bus_trace(2, 2, &[(1.0, &[0, 0]), (time, &[1, 0])]);
        let bytes = bus_file(&definition, &trace);
        let archive = decode(&bytes)?;
        assert!(archive.objects[0].digital_bus(0).is_err());
    }
    Ok(())
}

#[test]
fn rejects_broken_page_and_axis_references() {
    let one = 1_u32.to_le_bytes();
    let two = 2_u32.to_le_bytes();
    let coordinates = [3_u32.to_le_bytes(), one].concat();
    let wrong_page = [4_u32.to_le_bytes(), two, 3_u32.to_le_bytes()].concat();
    let curve = [4_u32.to_le_bytes(), one, 3_u32.to_le_bytes()].concat();
    let wrong_axis = [
        5_u32.to_le_bytes(),
        3_u32.to_le_bytes(),
        4_u32.to_le_bytes(),
        one,
    ]
    .concat();
    let mut records: Vec<(u16, &[u8])> = vec![(PAGE, &one), (COORDINATES, &coordinates)];
    rejects(&file(1, &records[1..]), "missing page 1");
    records.push((PAGE, &one));
    rejects(&file(3, &records), "Duplicate TDR object ID 1");
    records[2].1 = &two;
    records.push((ANALOG_CURVE, &wrong_page));
    rejects(&file(4, &records), "outside page 2");
    records[3].1 = &curve;
    records.push((GRID, &wrong_axis));
    rejects(&file(5, &records), "references axis 4");
}

#[derive(Default)]
struct Corpus {
    archives: usize,
    provider_revisions: BTreeSet<u16>,
    page_revisions: BTreeSet<u16>,
    digital: usize,
    digital_points: usize,
    analog_with_auxiliary: usize,
    analog_without_auxiliary: usize,
    analog_channels: usize,
    curves: usize,
    labels: usize,
    linked_labels: usize,
}

fn inspect_corpus(corpus: &mut Corpus) -> TestResult {
    for (index, bytes) in diagrams::corpus()?.into_iter().enumerate() {
        let archive = decode(&bytes)?;
        assert_eq!(encode(&archive)?, bytes, "archive {index}");
        corpus.archives += 1;
        let labels = archive.chart_text()?;
        corpus.labels += labels.len();
        corpus.linked_labels += labels.iter().filter(|label| label.curve.is_some()).count();
        let charts = archive
            .chart_pages()
            .map_err(|error| io::Error::new(error.kind(), format!("{index}: {error}")))?;
        corpus.curves += charts
            .iter()
            .flat_map(|page| &page.coordinates)
            .map(|group| group.curves.len())
            .sum::<usize>();
        for object in archive.objects {
            match object.kind {
                ObjectKind::Provider {
                    signals,
                    signal_count,
                    ..
                } => {
                    corpus.provider_revisions.insert(object.records[0].revision);
                    let extra_records = object.records.len() - 3 - signal_count;
                    match signals {
                        Signals::Digital => {
                            assert_eq!(extra_records, signal_count, "archive {index}");
                            corpus.digital += 1;
                            for channel in 0..signal_count {
                                let points = match object.records[2 + channel].tag {
                                    BUS_SIGNAL => {
                                        object.digital_bus(channel).map(|bus| bus.transitions.len())
                                    }
                                    _ => object
                                        .digital_transitions(channel)
                                        .map(|events| events.len()),
                                };
                                corpus.digital_points += points.map_err(|error| {
                                    io::Error::new(error.kind(), format!("{index}: {error}"))
                                })?;
                            }
                        }
                        Signals::Analog => {
                            if let Some(auxiliary) = object.auxiliary_stream()? {
                                assert_eq!(
                                    extra_records,
                                    auxiliary.definitions.len() + 2,
                                    "archive {index}"
                                );
                                assert_eq!(
                                    auxiliary.definitions[0].name,
                                    ArchiveText::Legacy(b"Aux")
                                );
                                assert_eq!(auxiliary.data, &[10, 20, 30, 40]);
                                corpus.analog_with_auxiliary += 1;
                            } else {
                                assert_eq!(extra_records, 0, "archive {index}");
                                corpus.analog_without_auxiliary += 1;
                            }
                            for channel in 0..signal_count {
                                let trace = object.analog_trace(channel)?;
                                if charts[0].title == b"Interleaved" {
                                    let AnalogSamples::Transient(points) = trace.samples else {
                                        panic!("missing interleaved samples");
                                    };
                                    let column = f64::from(u16::try_from(channel)?);
                                    assert_eq!(
                                        points[0][1].to_bits(),
                                        (0. - column / 4.).to_bits()
                                    );
                                    let [time, value] = points[1];
                                    assert!(time > 0.);
                                    assert_eq!(value.to_bits(), (time - column / 4.).to_bits());
                                }
                                corpus.analog_channels += 1;
                            }
                        }
                    }
                }
                ObjectKind::Page { .. } => {
                    corpus.page_revisions.insert(object.records[0].revision);
                }
                _ => {}
            }
        }
    }
    Ok(())
}

#[test]
fn round_trips_sample_layouts_and_supported_revisions() -> TestResult {
    let mut corpus = Corpus::default();
    inspect_corpus(&mut corpus)?;
    // Four revisions × four row counts × two auxiliary layouts × two page
    // layouts for each of the four widths, plus eight specialized examples.
    let per_width = 4 * 4 * 2 * 2;
    let interleaved = per_width * 4;
    let channels = per_width * (1 + 2 + 4 + 8);
    assert_eq!(corpus.archives, interleaved + 8);
    assert_eq!(corpus.labels, interleaved + 5);
    assert_eq!(corpus.linked_labels, interleaved + 4);
    assert!(
        [0x13, 0x14, 0x15, 0x16]
            .iter()
            .all(|revision| corpus.provider_revisions.contains(revision))
    );
    assert!(
        [0x20, 0x30]
            .iter()
            .all(|revision| corpus.page_revisions.contains(revision))
    );
    assert_eq!(corpus.digital, 2);
    assert_eq!(corpus.digital_points, 2 * (4 + 1) + 14 * (4 + 80));
    assert_eq!(corpus.analog_with_auxiliary, interleaved / 2);
    assert_eq!(corpus.analog_without_auxiliary, interleaved / 2 + 11);
    assert_eq!(corpus.analog_channels, channels + 1 + 6 + 8 + 22 + 3);
    assert_eq!(corpus.curves, channels + 1 + 6 + 8 + 23 + 2 + 4);
    Ok(())
}
