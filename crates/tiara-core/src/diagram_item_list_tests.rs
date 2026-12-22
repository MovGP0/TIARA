use super::*;

#[test]
fn a_window_at_the_start_cannot_scroll_back() {
    assert_eq!(ItemWindow::new(0, 5).scroll_back(), None);
}

#[test]
fn scrolling_back_moves_one_item() {
    assert_eq!(
        ItemWindow::new(3, 5).scroll_back(),
        Some(ItemWindow::new(2, 5))
    );
}

#[test]
fn scrolling_forward_stops_where_the_windows_end_meets_the_lists() {
    let window = ItemWindow::new(5, 5);

    assert_eq!(window.scroll_forward(11), Some(ItemWindow::new(6, 5)));
    assert_eq!(window.scroll_forward(10), None);
}

#[test]
fn the_last_item_can_reach_the_bottom_of_the_window_and_no_further() {
    let mut window = ItemWindow::new(0, 4);
    while let Some(next) = window.scroll_forward(10) {
        window = next;
    }

    assert_eq!(window.first, 6);
    assert_eq!(window.end(), 10);
}

#[test]
fn a_window_larger_than_the_list_cannot_scroll_at_all() {
    let window = ItemWindow::new(0, 20);

    assert_eq!(window.scroll_forward(5), None);
    assert_eq!(window.scroll_back(), None);
}

#[test]
fn the_shown_indices_are_clipped_to_the_list() {
    assert_eq!(ItemWindow::new(2, 3).shown(10), 2..5);
    assert_eq!(ItemWindow::new(8, 5).shown(10), 8..10);
    assert_eq!(ItemWindow::new(20, 5).shown(10), 10..10);
}

fn sorted(values: &mut Vec<i32>) -> bool {
    let snapshot = std::cell::RefCell::new(std::mem::take(values));
    let total = snapshot.borrow().len();

    let moved = sort_by_exchange(
        total,
        &mut |left, right| snapshot.borrow()[left] > snapshot.borrow()[right],
        &mut |left, right| snapshot.borrow_mut().swap(left, right),
    );

    *values = snapshot.into_inner();
    moved
}

#[test]
fn exchanging_neighbours_puts_the_list_in_order() {
    let mut values = vec![5, 3, 9, 1, 7];

    assert!(sorted(&mut values));
    assert_eq!(values, [1, 3, 5, 7, 9]);
}

#[test]
fn an_ordered_list_is_left_alone_and_says_so() {
    let mut values = vec![1, 2, 3];

    assert!(!sorted(&mut values));
    assert_eq!(values, [1, 2, 3]);
}

#[test]
fn a_reversed_list_is_still_put_in_order() {
    let mut values = vec![5, 4, 3, 2, 1];

    assert!(sorted(&mut values));
    assert_eq!(values, [1, 2, 3, 4, 5]);
}

#[test]
fn lists_too_short_to_have_a_pair_are_untouched() {
    for mut values in [vec![], vec![7]] {
        assert!(!sorted(&mut values));
    }
}

#[test]
fn equal_neighbours_keep_the_order_they_were_in() {
    let order = std::cell::RefCell::new(vec![(1, 'a'), (1, 'b'), (0, 'c')]);

    sort_by_exchange(
        3,
        &mut |left, right| order.borrow()[left].0 > order.borrow()[right].0,
        &mut |left, right| order.borrow_mut().swap(left, right),
    );

    assert_eq!(order.into_inner(), [(0, 'c'), (1, 'a'), (1, 'b')]);
}

#[test]
fn only_neighbouring_pairs_are_ever_compared() {
    let pairs = std::cell::RefCell::new(Vec::new());

    sort_by_exchange(
        5,
        &mut |left, right| {
            pairs.borrow_mut().push((left, right));
            false
        },
        &mut |_, _| unreachable!("nothing is out of order"),
    );

    assert!(
        pairs
            .borrow()
            .iter()
            .all(|(left, right)| *right == left + 1)
    );
}

#[test]
fn the_list_is_told_before_any_of_its_items() {
    let order = std::cell::RefCell::new(Vec::new());

    broadcast(
        3,
        7_u8,
        &mut |subject| order.borrow_mut().push(format!("list:{subject}")),
        &mut |index, subject| order.borrow_mut().push(format!("item{index}:{subject}")),
    );

    assert_eq!(
        order.into_inner(),
        ["list:7", "item0:7", "item1:7", "item2:7"]
    );
}

#[test]
fn an_empty_list_still_hears_it() {
    let order = std::cell::RefCell::new(Vec::new());

    broadcast(
        0,
        (),
        &mut |()| order.borrow_mut().push("list"),
        &mut |_, ()| order.borrow_mut().push("item"),
    );

    assert_eq!(order.into_inner(), ["list"]);
}
