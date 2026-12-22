use super::{
    AdvanceResult, BackendKind, BackendModel, RecordedSeries, SimulationScenario,
    common_recorded_interval,
};

#[test]
fn common_interval_uses_greatest_lower_and_smallest_upper_bounds() {
    let series = [
        RecordedSeries {
            event_times: vec![1.0, 4.0, 8.0],
        },
        RecordedSeries {
            event_times: vec![2.0, 5.0, 7.0],
        },
    ];
    let interval = common_recorded_interval(&series, 6.0, 100.0);
    assert!((interval.lower - 5.0).abs() <= f64::EPSILON);
    assert!((interval.upper - 7.0).abs() <= f64::EPSILON);
}

#[test]
fn backend_advances_to_strictly_later_events_then_stops() {
    let mut backend = BackendModel::new(BackendKind::Normal, false, SimulationScenario::default());
    assert_eq!(backend.advance_after(0.0), AdvanceResult::Advanced(1.0));
    assert_eq!(backend.advance_after(4.0), AdvanceResult::Terminal);
}

#[test]
fn alternate_backend_uses_recovered_fixed_buffer_size() {
    let backend = BackendModel::new(BackendKind::Alternate, false, SimulationScenario::default());
    assert_eq!(backend.current_nodes.len(), 0x2711);
    assert_eq!(backend.previous_nodes.len(), 0x2711);
}
