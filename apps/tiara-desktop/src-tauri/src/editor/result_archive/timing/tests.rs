use super::{PulseLevel, TimingResult, encode, project_pages, timing};

#[cfg(feature = "ipc-tests")]
impl crate::Workspace {
    pub(crate) fn digital_archive_fixture(file: &str) -> Result<Self, String> {
        let mut workspace = Self::default();
        let editor = workspace.active_mut();
        *editor = crate::editor::digital::tests::fixture_editor();
        editor.open(
            &std::path::Path::new(env!("TIARA_TEST_FIXTURES"))
                .join("digital")
                .join(file),
        )?;
        Ok(workspace)
    }
}

fn timing_result() -> TimingResult {
    let edge = |at_ps, level| timing::Transition { at_ps, level };
    TimingResult {
        end_ps: 100,
        nets: [
            (2, vec![edge(0, PulseLevel::High), edge(3, PulseLevel::Low)]),
            (
                9,
                vec![
                    edge(0, PulseLevel::DontCare),
                    edge(42, PulseLevel::HighImpedance),
                    edge(42, PulseLevel::High),
                ],
            ),
        ]
        .into(),
        lanes: vec![
            timing::Lane {
                name: "Data".into(),
                net: 9,
            },
            timing::Lane {
                name: "Clock".into(),
                net: 2,
            },
        ],
        inputs: std::collections::BTreeMap::new(),
        buses: Vec::new(),
        next_ps: None,
    }
}

#[test]
fn digital_timing_binds_by_net_in_probe_order_and_keeps_simultaneous_events()
-> Result<(), Box<dyn std::error::Error>> {
    let pages = project_pages(None, encode(&timing_result())?)?;
    let plot = &pages[0]
        .archive
        .as_ref()
        .ok_or("Missing timing chart")?
        .plots[0];
    let lanes = plot.digital.as_ref().ok_or("Missing timing lanes")?;
    assert_eq!(lanes.len(), 2);
    for (lane, name, expected) in [
        (
            &lanes[0],
            "Data",
            &[(0.0, "X"), (42e-12, "Z"), (42e-12, "1")][..],
        ),
        (&lanes[1], "Clock", &[(0.0, "1"), (3e-12, "0")][..]),
    ] {
        assert_eq!(lane.name, name);
        assert_eq!(lane.events.len(), expected.len());
        for (event, &(time, state)) in lane.events.iter().zip(expected) {
            assert_eq!(event.time.to_bits(), f64::to_bits(time));
            assert_eq!(event.value, state);
        }
    }
    Ok(())
}

#[test]
fn digital_timing_bus_merges_unequal_streams_without_losing_same_tick_changes()
-> Result<(), Box<dyn std::error::Error>> {
    use super::tdr::{
        self,
        DigitalState::{High, HighImpedance, Indeterminate, Low},
    };
    let mut result = timing_result();
    result.buses.push(timing::Bus {
        name: "Pair".into(),
        members: vec![("D0".into(), 2), ("D1".into(), 9)],
    });
    let bytes = encode(&result)?;
    let archive = tdr::decode(&bytes)?;
    let bus = archive.objects[0].digital_bus(2)?;
    assert_eq!(bus.name, "Pair");
    assert_eq!(bus.members, ["D0", "D1"]);
    assert!(bus.selector.is_empty());
    let expected = [
        (0.0, [High, Indeterminate]),
        (3e-12, [Low, Indeterminate]),
        (42e-12, [Low, HighImpedance]),
        (42e-12, [Low, High]),
    ];
    assert_eq!(bus.transitions.len(), expected.len());
    for (event, (time, states)) in bus.transitions.iter().zip(expected) {
        assert_eq!(event.time.to_bits(), f64::to_bits(time));
        assert_eq!(event.states, states);
    }
    result.buses[0].members[0].1 = 77;
    assert!(encode(&result).is_err_and(|e| e.to_string().contains("D0")));
    Ok(())
}

#[test]
fn digital_timing_refuses_a_lane_without_a_stream() {
    let mut result = timing_result();
    let assert_missing = |result: &TimingResult| {
        assert!(encode(result).is_err_and(|error| {
            error.kind() == std::io::ErrorKind::InvalidInput
                && error.to_string().contains("'Data'")
                && error.to_string().contains("net 9")
        }));
    };
    result.nets.remove(&9);
    assert_missing(&result);
    result.nets.insert(9, Vec::new());
    assert_missing(&result);
}

#[test]
fn system_verilog_short_run_saves_only_completed_samples_and_keeps_its_owner() -> Result<(), String>
{
    let mut workspace = crate::Workspace::default();
    let prepared = workspace.active_mut().prepare_result_archive();
    let source = include_str!("../../../../../examples/system-verilog/Counter.sv");
    let ((owner, pages), report) = prepared.system_verilog(source, "bench", "40n")?;
    assert!(report.contains("0 passed, 0 failed"));
    assert!(report.contains("36000 count=3"));
    assert!(!report.contains("count=4"));
    let archive = pages[0].archive.as_ref().ok_or("Missing bench diagram")?;
    let reopened = project_pages(None, archive.bytes.to_vec())?;
    let plot = &reopened[0]
        .archive
        .as_ref()
        .ok_or("Missing reopened diagram")?
        .plots[0];
    let lanes = plot.digital.as_ref().ok_or("Missing counter lanes")?;
    let clock = lanes
        .iter()
        .find(|l| l.name == "clk")
        .ok_or("Missing clock")?;
    let last = clock.events.last().ok_or("Missing clock edges")?;
    assert_eq!(last.time.to_bits(), 40e-9_f64.to_bits());
    assert_eq!(last.value, "0");
    workspace.new_document(false);
    assert!(
        workspace
            .active_mut()
            .finish_result_archive(&owner, pages)
            .is_err()
    );
    Ok(())
}

#[test]
fn debug_hdl_does_not_publish_after_document_switch_during_analysis() -> Result<(), String> {
    let mut workspace = crate::Workspace::default();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../examples/verilog/CompareAdders.tsm");
    let editor = workspace.active_mut();
    editor.open(&path)?;
    let prepared =
        editor.prepare_digital_timing(&crate::ComponentLibrary::at(None), "800n", true)?;
    workspace.new_document(false);
    // Even identical contents do not make a second document the owner.
    let other = workspace.active_mut();
    other.open(&path)?;
    let ((owner, pages), trace) = prepared.execute_debug()?;
    assert!(trace.is_some());
    assert!(other.finish_result_archive(&owner, pages).is_err());
    Ok(())
}
