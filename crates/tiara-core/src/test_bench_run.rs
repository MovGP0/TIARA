//! Starting a test bench running, and saying so as it goes.
//!
//! The run is announced at each step rather than only at the end, which is
//! what a sequence that can hang in the middle needs: every message names the
//! step that has just finished, so a log that stops tells you where.

/// What one run of the bench is stamped with.
///
/// Part of Ghidra function `FUN_012f3470` at `0x012F3470`.
///
/// Year to second with nothing between, so the stamp sorts as text in the
/// order the runs happened and can be part of a file name.
pub const RUN_STAMP_FORMAT: &str = "yyyymmddhhnnss";

/// What the busy indicator is raised and lowered by.
///
/// Part of Ghidra function `FUN_012f3470` at `0x012F3470`.
///
/// The same number ends it as begins it, which is what lets the two calls sit
/// at opposite ends of the run without either having to know what the other
/// did.
pub const BUSY_TOKEN: u32 = 49000;

/// The two further arguments the busy indicator is raised with.
///
/// Part of Ghidra function `FUN_012f3470` at `0x012F3470`.
///
/// Not recoverable as anything but their values; they are recorded so the
/// call can be reproduced exactly.
pub const BUSY_ARGUMENTS: (u32, u32) = (3, 0x23);

/// Said once the bench has been made ready.
///
/// Part of Ghidra function `FUN_012f3f60` at `0x012F3F60`.
pub const INIT_DONE: &str = "RunTestbench: Init done";

/// Said before the file is read, with the name after it.
///
/// Part of Ghidra function `FUN_012f3f60` at `0x012F3F60`.
pub const FILE_NAME_PREFIX: &str = "RunTestbench: file name: ";

/// Said once the file has been read.
///
/// Part of Ghidra function `FUN_012f3f60` at `0x012F3F60`.
pub const LOAD_DONE: &str = "RunTestbench: Testbench load done";

/// Said either side of the start, so a start that never returns is visible.
///
/// Part of Ghidra function `FUN_012f3f60` at `0x012F3F60`.
pub const BEFORE_START: &str = "RunTestbench: before start testbench";

/// The second half of that pair.
///
/// Part of Ghidra function `FUN_012f3f60` at `0x012F3F60`.
pub const AFTER_START: &str = "RunTestbench: after start testbench";

/// What starting a run needs of the application.
///
/// Part of Ghidra function `FUN_012f3470` at `0x012F3470`.
pub trait TestBenchStartHost {
    /// Raises the busy indicator.
    fn begin_busy(&mut self, token: u32, arguments: (u32, u32));

    /// Lowers it again.
    fn end_busy(&mut self, token: u32);

    /// The time now, in [`RUN_STAMP_FORMAT`].
    fn now_stamp(&self) -> String;

    /// Makes the runner for one file, stamped with one time.
    fn create_run(&mut self, stamp: &str, file_name: &str);

    /// Sets the one flag the runner is told before it starts.
    fn set_run_flag(&mut self, flag: bool);

    /// Sets it going.
    fn start_run(&mut self);
}

/// Implements Ghidra function `FUN_012f3470` at `0x012F3470`.
///
/// Stamps a run with the time and sets it going.
///
/// The runner is put in a global before it is configured or started, so
/// anything that looks there sees it from the moment it exists rather than
/// from the moment it is running — and a run that fails to start leaves the
/// last one that did in place of nothing at all.
///
/// The busy indicator is raised before the stamp is taken and lowered after
/// the run has been set going, not after it has finished; what it covers is
/// the making of the run, not the running.
pub fn start_test_bench<Host: TestBenchStartHost>(host: &mut Host, file_name: &str, flag: bool) {
    host.begin_busy(BUSY_TOKEN, BUSY_ARGUMENTS);
    let stamp = host.now_stamp();
    host.create_run(&stamp, file_name);
    host.set_run_flag(flag);
    host.start_run();
    host.end_busy(BUSY_TOKEN);
}

/// What running a bench needs of the application.
///
/// Part of Ghidra function `FUN_012f3f60` at `0x012F3F60`.
pub trait TestBenchRunHost {
    /// Gets everything ready.
    fn initialise(&mut self);

    /// Says one thing.
    fn log(&mut self, message: &str);

    /// Reads one test bench file.
    fn load(&mut self, file_name: &str);

    /// Settles whatever reading the file left to settle.
    fn after_load(&mut self);

    /// Puts the bench on screen.
    fn show(&mut self);

    /// Starts the run — Ghidra function `FUN_012f3470` at `0x012F3470`.
    fn start(&mut self, file_name: &str, flag: bool);
}

/// Implements Ghidra function `FUN_012f3f60` at `0x012F3F60`.
///
/// Runs one test bench file from beginning to started.
///
/// Every message names the step that has just finished, except the last pair,
/// which brackets the start — so a log ending at `before start testbench` says
/// the start itself is where it stopped, which no single message could.
///
/// Nothing here checks anything: the file name is not tested, the load is not
/// asked whether it worked, and the run is started regardless. The log is the
/// only account of what happened.
pub fn run_test_bench<Host: TestBenchRunHost>(host: &mut Host, file_name: &str, flag: bool) {
    host.initialise();
    host.log(INIT_DONE);
    host.log(&format!("{FILE_NAME_PREFIX}{file_name}"));
    host.load(file_name);
    host.log(LOAD_DONE);
    host.after_load();
    host.show();
    host.log(BEFORE_START);
    host.start(file_name, flag);
    host.log(AFTER_START);
}

#[cfg(test)]
#[path = "test_bench_run_tests.rs"]
mod test_bench_run_tests;
