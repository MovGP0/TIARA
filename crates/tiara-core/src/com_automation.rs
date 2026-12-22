//! The recovered COM automation idioms.
//!
//! Several of the application's outboard tools are driven over COM rather
//! than linked in, and the recovered code reaches them through the same three
//! habits everywhere: a result code that is checked rather than returned, an
//! interface created the first time it is wanted, and a command that is one
//! call on a vtable slot with nothing to say back.
//!
//! Those habits are what this module carries. The interface itself is not
//! named by the symbols, but the shapes of its first slots are distinctive:
//! two methods taking nothing at slots `0x38` and `0x40`, and one at `0x58`
//! taking an address followed by four optional arguments the caller always
//! leaves empty. That is the shape of a web browser control's `GoBack`,
//! `GoForward` and `Navigate`, and the commands are named for it — with the
//! slot kept alongside, since the naming is inference from shape and not a
//! recovered symbol.

use std::fmt;

/// A COM result code.
///
/// Negative values are failures; everything else, including values other than
/// zero, is a success. That is why the recovered check tests the sign rather
/// than comparing against zero: a call that succeeds with something to report
/// must not be treated as an error.
pub type HResult = i32;

/// The result code for an unremarkable success.
pub const S_OK: HResult = 0;

/// A COM call that failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComError {
    /// The result code the call returned.
    pub code: HResult,
}

impl fmt::Display for ComError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "COM call failed with result {:#010x}", self.code)
    }
}

impl std::error::Error for ComError {}

/// Implements Ghidra function `FUN_0041d630` at `0x0041D630`.
///
/// Turns a COM result code into a failure, or passes it through.
///
/// The recovered helper raises rather than returning, which is why the call
/// sites read as though COM calls cannot fail — every one of them is written
/// as a plain statement with the check wrapped around it. A negative code
/// also goes first to a globally installed reporter, when one has been
/// installed, so the failure is recorded before it is raised.
///
/// The check is on the sign alone. A positive code is a success that has
/// something to say, and passing it back rather than swallowing it is what
/// lets a caller tell `S_OK` from the other successes.
///
/// # Errors
///
/// Returns [`ComError`] when the code is negative.
pub const fn ole_check(code: HResult) -> Result<HResult, ComError> {
    if code < 0 {
        return Err(ComError { code });
    }
    Ok(code)
}

/// Reports whether a result code is a success.
///
/// Part of Ghidra function `FUN_0041d630` at `0x0041D630`.
#[must_use]
pub const fn succeeded(code: HResult) -> bool {
    code >= 0
}

/// The vtable slot one automation command occupies.
///
/// A dual interface's own methods start after `IUnknown`'s three and
/// `IDispatch`'s four, so the first of them sits at `0x38`, the second at
/// `0x40`, and the fifth at `0x58`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AutomationSlot {
    /// The interface's first own method, at `0x38`: go back.
    GoBack,
    /// Its second, at `0x40`: go forward.
    GoForward,
    /// Its fifth, at `0x58`: navigate to an address.
    Navigate,
}

impl AutomationSlot {
    /// The byte offset into the vtable.
    #[must_use]
    pub const fn offset(self) -> usize {
        match self {
            Self::GoBack => 0x38,
            Self::GoForward => 0x40,
            Self::Navigate => 0x58,
        }
    }

    /// How many arguments the call takes.
    ///
    /// Part of Ghidra function `FUN_01bcce90` at `0x01BCCE90`.
    ///
    /// The navigating call takes an address and four more the recovered
    /// caller always leaves empty — flags, a target frame, post data and
    /// headers — so every navigation this code makes is a plain one.
    #[must_use]
    pub const fn argument_count(self) -> usize {
        match self {
            Self::GoBack | Self::GoForward => 0,
            Self::Navigate => 5,
        }
    }

    /// Which of the interface's own methods this is, counting from zero.
    ///
    /// Three `IUnknown` entries and four `IDispatch` ones come first, so the
    /// interface's own methods begin at slot seven.
    #[must_use]
    pub const fn method_index(self) -> usize {
        (self.offset() / 8) - DUAL_INTERFACE_HEADER_METHODS
    }
}

/// How many vtable entries a dual interface inherits before its own.
pub const DUAL_INTERFACE_HEADER_METHODS: usize = 7;

/// An automation object that is created the first time it is wanted.
pub trait AutomationHost {
    /// Whether the interface has been created yet.
    fn created(&mut self) -> bool;

    /// Creates it.
    fn create(&mut self);

    /// Calls one of the interface's own no-argument methods, handing back its
    /// result code.
    fn call(&mut self, slot: AutomationSlot) -> HResult;

    /// Drops the reference taken for one call.
    fn release(&mut self);
}

/// Implements Ghidra functions `FUN_01bccb00` at `0x01BCCB00` and
/// `FUN_01bccc20` at `0x01BCCC20`.
///
/// Makes sure the automation interface exists and takes a reference to it.
///
/// Creating it on first use rather than when the owner is built is what keeps
/// the outboard tool from being started for a session that never asks for it.
/// The check is for the interface being absent, not for a previous attempt
/// having failed, so a creation that does not produce one is retried on the
/// next call rather than remembered as broken.
pub fn acquire(host: &mut impl AutomationHost) {
    if !host.created() {
        host.create();
    }
}

/// Implements Ghidra functions `FUN_01bcccd0` at `0x01BCCCD0` and
/// `FUN_01bccd40` at `0x01BCCD40`.
///
/// Runs one of the automation interface's no-argument commands.
///
/// The two recovered commands differ only in which slot they call, so they
/// are one function here taking the slot. Each acquires the interface,
/// makes the call, checks the result and releases — and the release happens
/// whether or not the call succeeded.
///
/// # Errors
///
/// Returns [`ComError`] when the call reports a negative result code.
pub fn run_command(
    host: &mut impl AutomationHost,
    slot: AutomationSlot,
) -> Result<HResult, ComError> {
    acquire(host);
    let code = host.call(slot);
    host.release();
    ole_check(code)
}

/// Implements Ghidra function `FUN_01bcce90` at `0x01BCCE90`.
///
/// Sends the automation interface to one address.
///
/// The recovered call passes the address and then the same empty value four
/// times over, for the four arguments it never uses — so every navigation
/// made this way is a plain one, with no flags, no target frame, no post data
/// and no headers.
///
/// # Errors
///
/// Returns [`ComError`] when the call reports a negative result code.
pub fn navigate(host: &mut impl NavigatingHost, address: &str) -> Result<HResult, ComError> {
    acquire(host);
    let code = host.navigate_to(address);
    host.release();
    ole_check(code)
}

/// An automation object that can be sent to an address.
pub trait NavigatingHost: AutomationHost {
    /// Calls the navigating slot with the address and four empty arguments.
    fn navigate_to(&mut self, address: &str) -> HResult;
}

#[cfg(test)]
#[path = "com_automation_tests.rs"]
mod com_automation_tests;
