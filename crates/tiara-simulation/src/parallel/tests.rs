use std::collections::HashSet;
use std::sync::atomic::AtomicUsize;

use super::*;

#[test]
fn nested_matrix_settings_are_scoped_to_the_analysis() -> Result<(), crate::dc_solver::Error> {
    let outer = MatrixExecution::new(true);
    let inner = MatrixExecution::new(false);
    let cancel = Arc::default();
    let deck = crate::spice_netlist::Netlist {
        lines: vec!["V1 in 0 1".into(), "R1 in 0 1k".into()],
        ..crate::spice_netlist::Netlist::default()
    };
    let solve = || crate::dc_solver::operating_point(&deck);
    with_solver(3, &cancel, &outer, || {
        with_workers(2, &cancel, || map_ordered(&[0., 1., 2., 3.], |_| solve()))?;
        assert_eq!(outer.solves(), 4);
        with_solver(1, &cancel, &inner, solve)?;
        assert_eq!(inner.solves(), 1);
        solve()
    })?;
    assert!(current_matrix().is_none());
    solve()?;
    assert_eq!(outer.solves(), 5);
    assert_eq!(inner.solves(), 1);
    Ok(())
}

#[test]
fn budgets_include_the_caller_and_never_exceed_work() -> Result<(), String> {
    let cancel = Arc::default();
    let points = [0., 1., 2., 3., 4., 5., 6.];
    let caller = thread::current().id();
    for (limit, expected) in [(0, 1), (1, 1), (3, 3), (9, 7)] {
        let rows = with_workers(limit, &cancel, || {
            map_ordered(&points, |point| {
                let id = thread::current().id();
                let nested = map_ordered(&points, |_| Ok::<_, String>(thread::current().id()))?;
                assert!(nested.iter().all(|worker| *worker == id));
                Ok::<_, String>((point, id))
            })
        })?;
        assert_eq!(rows.iter().map(|r| r.0).collect::<Vec<_>>(), points);
        assert_eq!(rows[0].1, caller);
        assert_eq!(
            rows.iter().map(|r| r.1).collect::<HashSet<_>>().len(),
            expected
        );
    }
    Ok(())
}

#[test]
fn cancellation_stops_workers_and_does_not_leak_into_the_next_run() {
    let cancel = Arc::new(AtomicBool::new(false));
    let count = AtomicUsize::new(0);
    let points = [0.; 1024];
    let result = with_workers(3, &cancel, || {
        map_ordered(&points, |_| {
            count.fetch_add(1, Ordering::SeqCst);
            cancel.store(true, Ordering::Release);
            Ok::<_, String>(())
        })
    });
    assert_eq!(result, Err(String::from(Cancelled)));
    assert!((1..=3).contains(&count.load(Ordering::SeqCst)));
    assert!(!cancelled());
    assert_eq!(map_ordered(&[1.], Ok::<_, String>), Ok(vec![1.]));
}

#[test]
fn failures_are_reported_in_grid_order() {
    let rows = with_workers(3, &Arc::default(), || {
        map_ordered(&[1., 2., 3., 4., 5.], |point| {
            if point > 1.0 {
                return Err(point.to_string());
            }
            Ok(point)
        })
    });
    assert_eq!(rows, Err("2".into()));
}
