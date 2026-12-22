//! Deferred processing for queued diagram refresh elements.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DeferredRefreshHandle(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeferredRefreshKind {
    Figure,
    Cursor,
    SpecializedAxis,
    General,
}

pub trait DiagramDeferredRefreshHost {
    fn begin_refresh_pass(&mut self);
    fn refresh_kind(&mut self, element: DeferredRefreshHandle) -> DeferredRefreshKind;
    fn invalidate_figure_bounds(&mut self, figure: DeferredRefreshHandle);
    fn refresh_cursor_position(&mut self, cursor: DeferredRefreshHandle);
    fn recalculate_specialized_axis(&mut self, axis: DeferredRefreshHandle);
    fn refresh_general_element(&mut self, element: DeferredRefreshHandle);
    fn invalidate_owner(&mut self);
    fn clear_refresh_queue(&mut self);
}

pub trait DiagramDeferredCallbackHost {
    fn disable_scroll_timer(&mut self);
    fn process_refresh_queue(&mut self);
}

/// Implements Ghidra function `FUN_01ae5650` at `0x01AE5650`.
///
/// Processes queued diagram elements in snapshot order. Figure types
/// invalidate their bounds, cursors rebuild their mapped display state,
/// specialized axes use their recalculation path, and remaining elements use
/// the general Iced-facing drawing path. Cursor and general work also
/// invalidate the diagram owner when available. The queue is cleared after
/// the pass, including an empty pass.
pub fn process_deferred_diagram_refresh(
    queued: &[DeferredRefreshHandle],
    host: &mut impl DiagramDeferredRefreshHost,
) -> usize {
    host.begin_refresh_pass();
    for element in queued {
        match host.refresh_kind(*element) {
            DeferredRefreshKind::Figure => host.invalidate_figure_bounds(*element),
            DeferredRefreshKind::Cursor => {
                host.refresh_cursor_position(*element);
                host.invalidate_owner();
            }
            DeferredRefreshKind::SpecializedAxis => {
                host.recalculate_specialized_axis(*element);
            }
            DeferredRefreshKind::General => {
                host.refresh_general_element(*element);
                host.invalidate_owner();
            }
        }
    }
    host.clear_refresh_queue();
    queued.len()
}

/// Implements Ghidra function `FUN_01ae5d60` at `0x01AE5D60`.
///
/// Handles the Iced-facing post-scroll delay by disabling the one-shot timer
/// before it starts the queued diagram refresh pass. The callback does not
/// re-enable the timer.
pub fn handle_deferred_scroll_refresh(host: &mut impl DiagramDeferredCallbackHost) {
    host.disable_scroll_timer();
    host.process_refresh_queue();
}

#[cfg(test)]
#[path = "diagram_deferred_refresh_tests.rs"]
mod diagram_deferred_refresh_tests;
