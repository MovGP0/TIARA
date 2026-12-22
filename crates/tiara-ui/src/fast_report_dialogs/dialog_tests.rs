use super::*;

#[test]
fn close_query_always_rejects_direct_close() {
    assert!(!DialogForm.can_close());
}
