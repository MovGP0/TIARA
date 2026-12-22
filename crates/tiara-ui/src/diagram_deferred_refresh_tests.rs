use super::{
    DeferredRefreshHandle, DeferredRefreshKind, DiagramDeferredCallbackHost,
    DiagramDeferredRefreshHost, handle_deferred_scroll_refresh, process_deferred_diagram_refresh,
};
use std::collections::HashMap;

struct Host {
    kinds: HashMap<DeferredRefreshHandle, DeferredRefreshKind>,
    events: Vec<String>,
}

impl DiagramDeferredRefreshHost for Host {
    fn begin_refresh_pass(&mut self) {
        self.events.push("begin".to_owned());
    }

    fn refresh_kind(&mut self, element: DeferredRefreshHandle) -> DeferredRefreshKind {
        self.events.push(format!("kind:{}", element.0));
        self.kinds[&element]
    }

    fn invalidate_figure_bounds(&mut self, figure: DeferredRefreshHandle) {
        self.events.push(format!("figure:{}", figure.0));
    }

    fn refresh_cursor_position(&mut self, cursor: DeferredRefreshHandle) {
        self.events.push(format!("cursor:{}", cursor.0));
    }

    fn recalculate_specialized_axis(&mut self, axis: DeferredRefreshHandle) {
        self.events.push(format!("axis:{}", axis.0));
    }

    fn refresh_general_element(&mut self, element: DeferredRefreshHandle) {
        self.events.push(format!("general:{}", element.0));
    }

    fn invalidate_owner(&mut self) {
        self.events.push("owner".to_owned());
    }

    fn clear_refresh_queue(&mut self) {
        self.events.push("clear".to_owned());
    }
}

#[test]
fn queued_elements_use_type_specific_paths_in_order_then_clear() {
    let queued = [
        DeferredRefreshHandle(1),
        DeferredRefreshHandle(2),
        DeferredRefreshHandle(3),
        DeferredRefreshHandle(4),
    ];
    let mut host = Host {
        kinds: [
            (queued[0], DeferredRefreshKind::Figure),
            (queued[1], DeferredRefreshKind::Cursor),
            (queued[2], DeferredRefreshKind::SpecializedAxis),
            (queued[3], DeferredRefreshKind::General),
        ]
        .into_iter()
        .collect(),
        events: Vec::new(),
    };

    assert_eq!(process_deferred_diagram_refresh(&queued, &mut host), 4);
    assert_eq!(
        host.events,
        [
            "begin",
            "kind:1",
            "figure:1",
            "kind:2",
            "cursor:2",
            "owner",
            "kind:3",
            "axis:3",
            "kind:4",
            "general:4",
            "owner",
            "clear",
        ]
    );
}

#[test]
fn empty_pass_still_prepares_and_clears_queue() {
    let mut host = Host {
        kinds: HashMap::new(),
        events: Vec::new(),
    };

    assert_eq!(process_deferred_diagram_refresh(&[], &mut host), 0);
    assert_eq!(host.events, ["begin", "clear"]);
}

#[test]
fn delayed_callback_disables_timer_before_processing_queue() {
    #[derive(Default)]
    struct CallbackHost {
        events: Vec<&'static str>,
    }

    impl DiagramDeferredCallbackHost for CallbackHost {
        fn disable_scroll_timer(&mut self) {
            self.events.push("disable");
        }

        fn process_refresh_queue(&mut self) {
            self.events.push("process");
        }
    }

    let mut host = CallbackHost::default();
    handle_deferred_scroll_refresh(&mut host);

    assert_eq!(host.events, ["disable", "process"]);
}
