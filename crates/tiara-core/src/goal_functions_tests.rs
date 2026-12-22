use super::{AcGoalKind, DcGoalKind};

#[test]
fn recovered_record_types_round_trip() {
    for kind in AcGoalKind::ALL {
        assert_eq!(AcGoalKind::from_record_type(kind.record_type()), Some(kind));
    }
    for kind in DcGoalKind::ALL {
        assert_eq!(DcGoalKind::from_record_type(kind.record_type()), Some(kind));
    }
}

#[test]
fn ac_goal_indexes_and_labels_follow_the_recovered_order() {
    let labels = [
        "Center Frequency",
        "Low Pass",
        "Band Pass",
        "High Pass",
        "Maximum",
        "Minimum",
    ];

    for (index, kind) in AcGoalKind::ALL.into_iter().enumerate() {
        assert_eq!(kind.index(), index);
        assert_eq!(kind.to_string(), labels[index]);
    }
}

#[test]
fn dc_goal_labels_follow_the_recovered_order() {
    let labels = ["Value", "Minimum", "Maximum"];
    for (kind, label) in DcGoalKind::ALL.into_iter().zip(labels) {
        assert_eq!(kind.to_string(), label);
    }
}
