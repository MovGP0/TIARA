//! A list of named tasks, each with its own progress bar.
//!
//! The list is kept as two parallel sequences — the names and whatever each
//! task is carrying — alongside one panel per task in a scrolling container.
//! Everything is addressed by name and resolved to a position, so the three
//! sequences have to stay the same length; that is the invariant the
//! operations here exist to hold.

/// The form's construction and teardown are Ghidra functions `FUN_012cc640`
/// at `0x012CC640` and `FUN_012ce850` at `0x012CE850`.
///
/// The first is the Delphi class-construction wrapper — allocate, store the
/// caller's argument, run the inherited constructor, finalise — and the
/// second releases the four fields it owned. Neither has a counterpart here:
/// this port owns its state through Rust's own lifetimes, so there is nothing
/// left for either to do.
///
/// What the task list needs from the window around it.
pub trait TaskListHost {
    /// Stops the container re-laying itself out while several things change.
    fn begin_update(&mut self);

    /// Lets it lay out again.
    fn end_update(&mut self);

    /// Where one name sits, or `None` when the list does not hold it.
    fn position_of(&mut self, name: &str) -> Option<usize>;

    /// Appends a name.
    fn push_name(&mut self, name: &str);

    /// Appends an empty entry to the parallel data sequence.
    fn push_empty_data(&mut self);

    /// Removes the name at one position.
    fn remove_name(&mut self, position: usize);

    /// Removes the parallel data entry at one position.
    fn remove_data(&mut self, position: usize);

    /// Adds a panel captioned with this text and gives it a progress bar.
    fn add_panel(&mut self, caption: &str);

    /// Frees the panel at one position, along with its progress bar.
    fn remove_panel(&mut self, position: usize);

    /// How many panels there are.
    fn panel_count(&mut self) -> usize;

    /// The height one panel occupied.
    fn panel_height(&mut self, position: usize) -> i32;

    /// Moves one panel up by this many units.
    fn move_panel_up(&mut self, position: usize, amount: i32);

    /// Sets the progress bar at one position.
    fn set_progress(&mut self, position: usize, value: u8);

    /// Sets the parallel data entry at one position.
    fn set_data(&mut self, position: usize, data: TaskData);

    /// Writes the three summary labels from their own format strings.
    fn set_summary(&mut self, totals: SummaryTotals);
}

/// Whatever one task carries alongside its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TaskData(pub usize);

/// The three numbers the summary labels are built from.
///
/// Part of Ghidra function `FUN_012cd110` at `0x012CD110`.
///
/// Each has a format string of its own and its own label, so the three are
/// independent — a caller that knows only one of them still has to supply all
/// three, which is why they travel together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SummaryTotals {
    /// The first total.
    pub first: i32,
    /// The second.
    pub second: i32,
    /// The third.
    pub third: i32,
}

/// The caption one task's panel shows.
///
/// Part of Ghidra function `FUN_012cca00` at `0x012CCA00`.
///
/// The list holds each task's full name but the panel shows only the last
/// part of it, so two tasks from different directories look alike on screen
/// while still being distinct to every operation here — which is why lookup
/// is by the full name and never by what the user can read.
#[must_use]
pub fn panel_caption(name: &str) -> String {
    name.rsplit(['\\', '/']).next().unwrap_or(name).to_owned()
}

/// Implements Ghidra function `FUN_012cca00` at `0x012CCA00`.
///
/// Adds a task to the list.
///
/// The name, the parallel data entry and the panel are added together, in
/// that order, so the three sequences never differ in length even for the
/// moment between two of the three calls.
///
/// The whole addition happens with the container's layout held, so the user
/// sees one change rather than a panel appearing and then the summary
/// catching up.
pub fn add_task(host: &mut impl TaskListHost, name: &str, totals: SummaryTotals) {
    host.begin_update();

    host.push_name(name);
    host.push_empty_data();
    host.add_panel(&panel_caption(name));

    host.set_summary(totals);
    host.end_update();
}

/// Implements Ghidra function `FUN_012ccc10` at `0x012CCC10`.
///
/// Removes a task from the list.
///
/// A name the list does not hold changes nothing at all — not even the
/// layout is held — so asking to remove a task twice is harmless.
///
/// The panels below the removed one are moved up by exactly the height it
/// occupied rather than the container being laid out again. That keeps the
/// ones above it exactly where they were, which matters because the user may
/// be watching one of them.
///
/// Returns whether anything was removed.
pub fn remove_task(host: &mut impl TaskListHost, name: &str, totals: SummaryTotals) -> bool {
    let Some(position) = host.position_of(name) else {
        return false;
    };

    host.begin_update();

    host.remove_name(position);
    host.remove_data(position);

    let height = host.panel_height(position);
    host.remove_panel(position);

    let remaining = host.panel_count();
    for below in position..remaining {
        host.move_panel_up(below, height);
    }

    host.set_summary(totals);
    host.end_update();
    true
}

/// Implements Ghidra function `FUN_012cce60` at `0x012CCE60`.
///
/// Sets one task's progress by name.
///
/// A name the list does not hold is passed over silently, so a task that has
/// already finished and been removed can still report progress without the
/// caller having to check first.
///
/// Returns whether the task was found.
pub fn set_task_progress(host: &mut impl TaskListHost, name: &str, value: u8) -> bool {
    let Some(position) = host.position_of(name) else {
        return false;
    };
    host.set_progress(position, value);
    true
}

/// Implements Ghidra function `FUN_012cd080` at `0x012CD080`.
///
/// Sets what one task carries, by name.
///
/// Passes over an unknown name for the same reason [`set_task_progress`]
/// does.
///
/// Returns whether the task was found.
pub fn set_task_data(host: &mut impl TaskListHost, name: &str, data: TaskData) -> bool {
    let Some(position) = host.position_of(name) else {
        return false;
    };
    host.set_data(position, data);
    true
}

#[cfg(test)]
#[path = "task_progress_list_tests.rs"]
mod task_progress_list_tests;
