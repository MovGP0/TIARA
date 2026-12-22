use super::*;

#[test]
fn a_matrix_has_room_for_every_one_of_its_numbers() {
    let matrix = allocate_matrix(3, 4).expect("a three by four matrix");

    assert_eq!(matrix.values.len(), 12);
    assert_eq!(matrix.rows, 3);
    assert_eq!(matrix.columns, 4);
}

#[test]
fn the_stride_begins_equal_to_the_columns() {
    let matrix = allocate_matrix(3, 4).expect("a three by four matrix");

    assert_eq!(matrix.stride, matrix.columns);
}

#[test]
fn the_header_carries_its_two_flags_from_the_start() {
    let matrix = allocate_matrix(1, 1).expect("a one by one matrix");

    assert_eq!(matrix.first_flag, 1);
    assert_eq!(matrix.second_flag, 0);
}

#[test]
fn a_first_dimension_of_nothing_is_refused() {
    assert_eq!(allocate_matrix(0, 4), Err(MatrixError::DimensionOne));
}

#[test]
fn a_second_dimension_of_nothing_is_refused_too() {
    assert_eq!(allocate_matrix(3, 0), Err(MatrixError::DimensionTwo));
}

#[test]
fn the_first_dimension_is_tested_before_the_second() {
    assert_eq!(allocate_matrix(0, 0), Err(MatrixError::DimensionOne));
}

#[test]
fn a_negative_dimension_goes_past_a_message_that_says_it_must_be_positive() {
    // Only nothing is refused, never less than nothing.
    let matrix = allocate_matrix(-2, -3).expect("the check does not catch this");

    assert_eq!(matrix.rows, -2);
    assert_eq!(matrix.columns, -3);
    assert_eq!(matrix.values.len(), 6);
}

#[test]
fn one_negative_dimension_leaves_nothing_that_can_be_allocated() {
    assert_eq!(allocate_matrix(-2, 3), Err(MatrixError::NoBlockRoom));
}

#[test]
fn a_bad_dimension_rates_half_what_a_failed_allocation_does() {
    assert_eq!(MatrixError::DimensionOne.severity(), DIMENSION_SEVERITY);
    assert_eq!(MatrixError::NoBlockRoom.severity(), ALLOCATION_SEVERITY);
    assert_eq!(ALLOCATION_SEVERITY, DIMENSION_SEVERITY * 2);
}

#[test]
fn each_failure_says_which_of_the_four_it_was() {
    let messages = [
        MatrixError::DimensionOne,
        MatrixError::DimensionTwo,
        MatrixError::NoHeaderRoom,
        MatrixError::NoBlockRoom,
    ]
    .map(MatrixError::message);
    let mut distinct = messages.to_vec();
    distinct.sort_unstable();
    distinct.dedup();

    assert_eq!(distinct.len(), messages.len());
}

#[test]
fn the_two_dimension_messages_name_the_dimension_they_are_about() {
    assert!(DIMENSION_ONE_MESSAGE.contains("n1"));
    assert!(DIMENSION_TWO_MESSAGE.contains("n2"));
}

#[test]
fn the_two_allocations_are_reported_apart_because_they_are_made_apart() {
    assert_ne!(STRUCT_MESSAGE, BLOCK_MESSAGE);
    assert!(STRUCT_MESSAGE.contains("struct"));
    assert!(BLOCK_MESSAGE.contains("block"));
}

#[test]
fn the_header_is_thirty_two_bytes_however_large_the_matrix_is() {
    assert_eq!(HEADER_SIZE, 32);
}
