//! Reading a value cell as the width you want.
//!
//! The other half of the unit: the setters put one kind in, and these take any
//! kind out. Each reader is one long decision on the type code, and what comes
//! out of assembling them is a conversion matrix — which kinds can be read as
//! which width, which round, which raise, and which quietly answer zero.
//!
//! The reader recovered here in full is the thirty-two bit one, because it is
//! the most complete: every other reader falls back to it or to its wider twin
//! for anything it does not handle itself.

/// How a cell of one kind is read as a narrower whole number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conversion {
    /// Taken as it stands.
    AsItStands,
    /// Widened, keeping its sign.
    SignExtended,
    /// Widened, filling with zeros.
    ZeroExtended,
    /// Rounded from a floating value, half to even.
    Rounded,
    /// Rounded by the routine money uses, which is not the same one.
    RoundedAsMoney,
    /// Parsed out of text.
    Parsed,
    /// Asked of an interface.
    AskedOfAnInterface,
    /// Read from the cell it points at, by calling the reader again.
    Followed,
    /// Answered as zero, and nothing is said.
    SilentlyZero,
    /// Answered as zero, or raised, depending on a global.
    ZeroOrRaised,
    /// Refused where the value will not fit.
    RefusedWhenTooLarge,
}

/// One row of the conversion matrix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row {
    /// The type code held in the cell.
    pub code: u16,
    /// How it is read.
    pub conversion: Conversion,
    /// Whether the result is checked against the width it has to fit.
    pub range_checked: bool,
}

/// How every kind is read as a thirty-two bit whole number.
///
/// Implements Ghidra function `FUN_00462650` at `0x00462650`.
///
/// Read in full because it is the reader the rest of the family leans on, and
/// because the rows say more together than apart. Four of them are worth
/// noticing:
///
/// * An empty cell answers zero and says nothing. A null cell answers zero as
///   well, unless a global is set, in which case it raises — so the difference
///   between the two is not what they mean but whether anyone is told.
/// * A boolean is widened keeping its sign, so a cell holding true reads as
///   minus one. That is the same conclusion the setter reaches from the other
///   side, arrived at independently.
/// * An unsigned thirty-two bit value above the signed limit is refused
///   outright — while the flattening in the same unit turns the same value into
///   a floating one instead. Two answers to one situation, a few hundred bytes
///   apart.
/// * Money is rounded by a different routine from the one floating values and
///   dates use, so the rounding of a money value need not match.
pub const READ_AS_INTEGER: [Row; 18] = [
    Row {
        code: 0x0,
        conversion: Conversion::SilentlyZero,
        range_checked: false,
    },
    Row {
        code: 0x1,
        conversion: Conversion::ZeroOrRaised,
        range_checked: false,
    },
    Row {
        code: 0x2,
        conversion: Conversion::SignExtended,
        range_checked: false,
    },
    Row {
        code: 0x3,
        conversion: Conversion::AsItStands,
        range_checked: false,
    },
    Row {
        code: 0x4,
        conversion: Conversion::Rounded,
        range_checked: true,
    },
    Row {
        code: 0x5,
        conversion: Conversion::Rounded,
        range_checked: true,
    },
    Row {
        code: 0x6,
        conversion: Conversion::RoundedAsMoney,
        range_checked: true,
    },
    Row {
        code: 0x7,
        conversion: Conversion::Rounded,
        range_checked: true,
    },
    Row {
        code: 0x8,
        conversion: Conversion::Parsed,
        range_checked: false,
    },
    Row {
        code: 0x9,
        conversion: Conversion::AskedOfAnInterface,
        range_checked: false,
    },
    Row {
        code: 0xB,
        conversion: Conversion::SignExtended,
        range_checked: false,
    },
    Row {
        code: 0xC,
        conversion: Conversion::Followed,
        range_checked: false,
    },
    Row {
        code: 0xD,
        conversion: Conversion::AskedOfAnInterface,
        range_checked: false,
    },
    Row {
        code: 0x10,
        conversion: Conversion::SignExtended,
        range_checked: false,
    },
    Row {
        code: 0x11,
        conversion: Conversion::ZeroExtended,
        range_checked: false,
    },
    Row {
        code: 0x12,
        conversion: Conversion::ZeroExtended,
        range_checked: false,
    },
    Row {
        code: 0x13,
        conversion: Conversion::RefusedWhenTooLarge,
        range_checked: true,
    },
    Row {
        code: 0x14,
        conversion: Conversion::AsItStands,
        range_checked: true,
    },
];

/// The further kinds the reader handles past the matrix above.
///
/// Part of Ghidra function `FUN_00462650` at `0x00462650`.
///
/// The unsigned sixty-four bit value and the three kinds of string. All three
/// strings are parsed, and two of them by the very same routine — so the
/// narrower and the wider string are read identically and only the third kind
/// has a path of its own.
pub const ALSO_READ: [Row; 4] = [
    Row {
        code: 0x15,
        conversion: Conversion::RefusedWhenTooLarge,
        range_checked: true,
    },
    Row {
        code: 0x100,
        conversion: Conversion::Parsed,
        range_checked: false,
    },
    Row {
        code: 0x101,
        conversion: Conversion::Parsed,
        range_checked: false,
    },
    Row {
        code: 0x102,
        conversion: Conversion::Parsed,
        range_checked: false,
    },
];

/// Implements part of Ghidra function `FUN_00462650` at `0x00462650`.
///
/// How one kind is read, if the reader knows it.
#[must_use]
pub fn conversion_for(code: u16) -> Option<Conversion> {
    READ_AS_INTEGER
        .iter()
        .chain(ALSO_READ.iter())
        .find(|row| row.code == code)
        .map(|row| row.conversion)
}

/// The bit that says the cell points at its value.
///
/// Part of Ghidra function `FUN_00462650` at `0x00462650`.
pub const BY_REFERENCE: u16 = 0x4000;

/// What is left of a code once the pointing bit is taken off.
///
/// Part of Ghidra function `FUN_00462650` at `0x00462650`.
///
/// Only that one bit is cleared, so a cell holding many values by reference
/// keeps the bit that says so and then matches nothing.
pub const WITHOUT_THE_POINTING_BIT: u16 = 0xBFFF;

/// The kinds the reader handles when the cell points at its value.
///
/// Part of Ghidra function `FUN_00462650` at `0x00462650`.
///
/// The same decision written a second time with one more dereference in every
/// branch — and it is shorter. An empty cell, a null one, either interface and
/// any of the three strings are all missing, so the same value read directly
/// and read through a pointer takes different routes and can end differently.
pub const READ_BY_REFERENCE: [u16; 15] = [
    0x2, 0x3, 0x4, 0x5, 0x6, 0x7, 0x8, 0xB, 0xC, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15,
];

/// Implements part of Ghidra function `FUN_00462650` at `0x00462650`.
///
/// The kinds handled directly but not through a pointer.
#[must_use]
pub fn missing_from_the_pointing_half() -> Vec<u16> {
    READ_AS_INTEGER
        .iter()
        .chain(ALSO_READ.iter())
        .map(|row| row.code)
        .filter(|code| !READ_BY_REFERENCE.contains(code))
        .collect()
}

/// Implements part of Ghidra function `FUN_00462650` at `0x00462650`.
///
/// Whether a kind the reader does not know is offered to a custom handler
/// first.
///
/// It is, but only when the cell holds its value outright. A pointing cell
/// whose kind is not in the shorter list goes straight to being asked of an
/// interface, and the custom handler never gets a chance — the second
/// asymmetry between the two halves.
#[must_use]
pub const fn tries_a_custom_handler(points_at_its_value: bool) -> bool {
    !points_at_its_value
}

/// Implements Ghidra function `FUN_00463a50` at `0x00463A50`.
///
/// The kinds the unsigned sixty-four bit reader handles itself.
///
/// Seven, and everything else is read as a **signed** sixty-four bit value and
/// then refused if it came out negative. That has a consequence the routine
/// does not acknowledge: a value in the top half of the unsigned range is
/// rejected by the signed reader before this one ever sees it, so the unsigned
/// reader cannot reach the upper half of its own range for any kind it does not
/// handle directly. A floating value of ten to the nineteenth is refused even
/// though it fits.
pub const UNSIGNED_WIDE_READS_ITSELF: [u16; 7] = [0x0, 0x1, 0xB, 0x11, 0x12, 0x13, 0x15];

/// Implements part of Ghidra function `FUN_00463a50` at `0x00463A50`.
///
/// Whether the unsigned wide reader can reach the top half of its own range for
/// one kind.
#[must_use]
pub fn reaches_its_whole_range(code: u16) -> bool {
    UNSIGNED_WIDE_READS_ITSELF.contains(&code) || code == (BY_REFERENCE | 0x15)
}

/// What each reader says it was converting to when a null cell is refused.
///
/// Part of Ghidra functions `FUN_00462650` at `0x00462650`, `FUN_004634b0` at
/// `0x004634B0`, `FUN_00463a50` at `0x00463A50`, `FUN_00464710` at
/// `0x00464710`, `FUN_004651a0` at `0x004651A0` and `FUN_00465930` at
/// `0x00465930`.
///
/// Five of the six name the width they actually answer. The unsigned wide one
/// names the unsigned **narrow** width instead, so its message is wrong about
/// what it was asked for. That is only visible by laying the six side by side,
/// which is the reason to read a family rather than a routine.
pub const REPORTED_TARGETS: [(u32, u16, u16); 6] = [
    (0x0046_2650, 0x3, 0x3),
    (0x0046_34B0, 0x14, 0x14),
    (0x0046_3A50, 0x13, 0x15),
    (0x0046_4710, 0x5, 0x5),
    (0x0046_51A0, 0x7, 0x7),
    (0x0046_5930, 0x6, 0x6),
];

/// Implements part of Ghidra function `FUN_00463a50` at `0x00463A50`.
///
/// The readers whose refusal names a width they do not answer.
#[must_use]
pub fn misreport_their_target() -> Vec<u32> {
    REPORTED_TARGETS
        .iter()
        .filter(|(_, said, answers)| said != answers)
        .map(|(routine, _, _)| *routine)
        .collect()
}

/// The code that stands for nothing at all.
///
/// Part of Ghidra function `FUN_00460110` at `0x00460110`.
pub const NULL_CODE: u16 = 1;

/// Implements Ghidra function `FUN_00460110` at `0x00460110`.
///
/// Whether refusing to read a null cell says anything.
///
/// A global decides. With it clear, every reader answers zero for a null cell
/// and nothing is raised — so a null reaching arithmetic is indistinguishable
/// from a zero, and a calculation over a column with gaps in it comes out as
/// though the gaps were zeroes.
#[must_use]
pub const fn null_is_reported(strict: bool) -> bool {
    strict
}

/// Implements Ghidra function `FUN_004607e0` at `0x004607E0`.
///
/// Whether a returned status means something went wrong.
///
/// Anything but zero. The simple conversions answer a code rather than raising,
/// and this one call is what turns a code into a raise — so a caller that
/// forgets it carries on with a value that was never converted.
#[must_use]
pub const fn status_means_failure(status: i32) -> bool {
    status != 0
}

/// The two ways the unit gives up.
///
/// Implements Ghidra functions `FUN_00460210` at `0x00460210` and
/// `FUN_004600a0` at `0x004600A0`.
///
/// Both build a message from a stored text and raise, and they differ only in
/// the text and the class. One is raised by the arithmetic when it is asked for
/// an operation it has no code for; the other by the flattening when no handler
/// is registered for a kind. Separate classes, so a caller can tell an
/// impossible operation from an unknown kind — which is the only reason to have
/// two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// No such operation for this width.
    OperationNotPossible,
    /// Nothing registered that understands this kind.
    NoHandlerForTheKind,
}

/// Implements part of Ghidra functions `FUN_00460210` at `0x00460210` and
/// `FUN_004600a0` at `0x004600A0`.
///
/// Where each failure is raised from.
#[must_use]
pub const fn raised_at(failure: Failure) -> u32 {
    match failure {
        Failure::OperationNotPossible => 0x0046_0210,
        Failure::NoHandlerForTheKind => 0x0046_00A0,
    }
}

/// The lowest kind a custom handler can be registered for.
///
/// Part of Ghidra function `FUN_0046eed0` at `0x0046EED0`.
pub const FIRST_CUSTOM_KIND: u16 = 0x100;

/// The highest.
///
/// Part of Ghidra function `FUN_0046eed0` at `0x0046EED0`.
pub const LAST_CUSTOM_KIND: u16 = 0x7FF;

/// How the registry answers when it has nothing.
///
/// Part of Ghidra function `FUN_0046eed0` at `0x0046EED0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lookup {
    /// Refused before the lock is taken, for a kind outside the range.
    RefusedOutright,
    /// Looked for under the lock and not found.
    LookedForAndMissing,
    /// Found.
    Found,
}

/// Implements Ghidra function `FUN_0046eed0` at `0x0046EED0`.
///
/// Finds the handler registered for one kind.
///
/// Three things are recovered here beyond the obvious. The range is tested
/// before the lock is taken, so a kind outside it costs nothing while a kind
/// inside it that is simply not registered costs a lock — the registry says no
/// in two ways at very different prices. The table length is read from the word
/// in front of the table, the same convention the rest of the run time uses. And
/// a slot counts as empty when it is nothing **or** when it holds one particular
/// value, so there is a registered-but-unusable state distinct from unregistered.
#[must_use]
pub fn find_handler(
    kind: u16,
    registered: &[Option<u32>],
    unusable: u32,
    table_ready: bool,
) -> Lookup {
    if !table_ready || !(FIRST_CUSTOM_KIND..=LAST_CUSTOM_KIND).contains(&kind) {
        return Lookup::RefusedOutright;
    }
    let at = usize::from(kind - FIRST_CUSTOM_KIND);
    match registered.get(at) {
        Some(Some(handler)) if *handler != unusable => Lookup::Found,
        _ => Lookup::LookedForAndMissing,
    }
}

/// Implements Ghidra function `FUN_00468ad0` at `0x00468AD0`.
///
/// Whether storing the narrower kind of string goes through a temporary.
///
/// It does: a temporary is made, the text converted into it, the cell set from
/// the temporary, and the temporary released. So a cell never comes to hold the
/// narrower kind by being assigned one — it holds the platform's kind instead,
/// which agrees with what the flattening does to the same kind.
#[must_use]
pub const fn narrow_text_goes_through_a_temporary() -> bool {
    true
}

/// Implements Ghidra function `FUN_00468bb0` at `0x00468BB0`.
///
/// How many cell operations storing the third kind of text costs.
///
/// Four: a temporary is prepared, copied into, handed to a routine installed at
/// run time, copied back out, and the temporary emptied. Two full cell copies
/// for one conversion, which is what handing the work to something installed
/// elsewhere costs when it can only be reached through a cell.
pub const FOREIGN_TEXT_CELL_OPERATIONS: usize = 4;

/// The locale every conversion through the platform is done in.
///
/// Part of Ghidra functions `FUN_00462530` at `0x00462530` and `FUN_00462400`
/// at `0x00462400`.
///
/// The user's own, not a fixed one — so reading a text as a number depends on
/// the regional settings of whoever is running the program, and the same file
/// read on two machines need not give the same numbers.
pub const CONVERSION_LOCALE: u32 = 0x400;

/// The one failure the text parse tries to recover from.
///
/// Part of Ghidra function `FUN_00462400` at `0x00462400`.
///
/// Anything else raises at once. This one means the platform did not recognise
/// the text as a number at all, and that is where the program takes over.
pub const TEXT_NOT_A_NUMBER: i32 = -0x7FFD_FFFB;

/// What the text parse tries, in order.
///
/// Implements Ghidra function `FUN_00462400` at `0x00462400`.
///
/// Three attempts, and the third is the surprising one: a text the platform
/// cannot read as a number is tried as a whole number by the program itself,
/// and failing that as a **boolean**. So the word for truth, written out, reads
/// as a number.
///
/// Which number it reads as is the interesting part. A boolean cell holds every
/// bit set and reads as minus one; a boolean parsed out of text is taken as a
/// single byte and reads as one. The same truth therefore has two numeric values
/// depending only on whether it was ever written down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAttempt {
    /// The platform's own conversion, in the user's locale.
    ThePlatform,
    /// The program's own whole-number parse.
    ItsOwnNumberParse,
    /// The program's own boolean parse.
    ItsOwnBooleanParse,
}

/// Implements part of Ghidra function `FUN_00462400` at `0x00462400`.
///
/// The attempts a text gets, in order.
#[must_use]
pub fn text_attempts(platform_status: i32) -> Vec<TextAttempt> {
    if platform_status == 0 {
        return vec![TextAttempt::ThePlatform];
    }
    if platform_status == TEXT_NOT_A_NUMBER {
        return vec![
            TextAttempt::ThePlatform,
            TextAttempt::ItsOwnNumberParse,
            TextAttempt::ItsOwnBooleanParse,
        ];
    }
    vec![TextAttempt::ThePlatform]
}

/// What a boolean read out of text comes to.
///
/// Part of Ghidra function `FUN_00462400` at `0x00462400`.
///
/// One, because it is taken as a single byte. Set against
/// [`crate::variant_value::TRUE_AS_STORED`], which is every bit set and reads as
/// minus one.
pub const TRUE_FROM_TEXT: u32 = 1;

/// Implements Ghidra function `FUN_00410a90` at `0x00410A90`.
///
/// The error a value too large to fit is refused with.
///
/// Raised at the address of whoever asked rather than here, so the failure is
/// reported against the conversion the caller wrote and not against the reader —
/// the same convention the rest of the run time uses.
pub const RANGE_ERROR: i32 = 4;

/// Implements part of Ghidra function `FUN_00410a90` at `0x00410A90`.
///
/// Whether the refusal names the caller rather than the reader.
#[must_use]
pub const fn refused_at_the_callers_address() -> bool {
    true
}

/// How a money value is rounded.
///
/// Part of Ghidra function `FUN_0040c780` at `0x0040C780`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoundingMode {
    /// To the nearest, and to the even one on a tie.
    Nearest,
    /// Always downward.
    TowardNegative,
    /// Always upward.
    TowardPositive,
    /// Toward zero.
    ///
    /// Not tested for by the routine at all. It falls through every branch and
    /// the truncating division that opened the routine is left standing — which
    /// happens to be the right answer, so the omission cannot be seen from
    /// outside.
    TowardZero,
}

/// What money is scaled by where it is rounded.
///
/// Part of Ghidra function `FUN_0040c780` at `0x0040C780`.
pub const MONEY_SCALE: i64 = 10_000;

/// Implements Ghidra function `FUN_0040c780` at `0x0040C780`.
///
/// Rounds a scaled money value to a whole number.
///
/// Not the same routine floating values and dates are rounded by, and not the
/// same result either: this one divides first and then decides on the
/// remainder, and it asks the processor which way it is currently set to round.
/// So the rounding of a money value depends on state the caller did not pass in.
///
/// It also has a boundary wrong. The test that picks the downward branch asks
/// whether the whole part is **less than one** rather than whether it is
/// negative, so a value whose whole part is zero always takes the downward
/// branch. Downward is right for a negative remainder and wrong for a positive
/// one, and the consequence is exact: a money value above a half and below one
/// rounds to zero, while its negative counterpart rounds correctly to minus one.
/// The upward mode is unreachable there for the same reason. See
/// [`rounds_the_wrong_way`].
#[must_use]
pub fn round_money(scaled: i64, mode: RoundingMode) -> i64 {
    let mut whole = scaled / MONEY_SCALE;
    let rest = scaled % MONEY_SCALE;
    let half = MONEY_SCALE / 2;

    // The recovered test: less than one, not less than zero.
    if whole < 1 {
        match mode {
            RoundingMode::Nearest => {
                if rest < -half || (rest == -half && whole & 1 != 0) {
                    whole -= 1;
                }
            }
            RoundingMode::TowardNegative => {
                if rest < 0 {
                    whole -= 1;
                }
            }
            RoundingMode::TowardPositive | RoundingMode::TowardZero => {}
        }
    } else if mode == RoundingMode::Nearest {
        if rest > half || (rest == half && whole & 1 != 0) {
            whole += 1;
        }
    } else if mode == RoundingMode::TowardPositive && rest > 0 {
        whole += 1;
    }
    whole
}

/// Implements part of Ghidra function `FUN_0040c780` at `0x0040C780`.
///
/// Whether one scaled value is rounded the wrong way.
///
/// Only where the whole part is zero and the remainder should have carried —
/// which is to say, only for a value above a half and below one. It is not a
/// rounding that is merely imprecise: the answer is a whole unit out.
#[must_use]
pub fn rounds_the_wrong_way(scaled: i64) -> bool {
    round_money(scaled, RoundingMode::Nearest) != rounded_properly(scaled)
}

/// What rounding to the nearest, ties to the even, would have given.
///
/// Here to isolate the boundary in [`round_money`] from the tie rule, which is
/// correct: comparing against rounding half away from zero would flag every
/// exact tie and hide the one thing that is actually wrong.
#[must_use]
pub const fn rounded_properly(scaled: i64) -> i64 {
    let whole = scaled / MONEY_SCALE;
    let rest = scaled % MONEY_SCALE;
    let half = MONEY_SCALE / 2;

    if rest > half || (rest == half && whole & 1 != 0) {
        whole + 1
    } else if rest < -half || (rest == -half && whole & 1 != 0) {
        whole - 1
    } else {
        whole
    }
}

/// How a cell is asked of an interface, or of an installed routine.
///
/// Implements Ghidra functions `FUN_00462530` at `0x00462530`, `FUN_00462580`
/// at `0x00462580` and `FUN_004625f0` at `0x004625F0`.
///
/// All three have the same shape — prepare a cell, hand it to something that was
/// not compiled in, take the answer out — and they differ only in what they hand
/// it to. That is what makes a kind the reader has never heard of readable at
/// all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AskedOf {
    /// The platform's own conversion service, in the user's locale.
    ThePlatform,
    /// A routine installed at run time, reached through a stored pointer.
    AnInstalledRoutine,
    /// The handler registered for the kind, through a slot of its own.
    ARegisteredHandler,
}

/// Implements part of Ghidra functions `FUN_00462530` at `0x00462530`,
/// `FUN_00462580` at `0x00462580` and `FUN_004625f0` at `0x004625F0`.
///
/// Which of the three is used for one kind.
#[must_use]
pub const fn asked_of(code: u16) -> Option<AskedOf> {
    match code {
        0x9 | 0xD => Some(AskedOf::ThePlatform),
        0x101 => Some(AskedOf::AnInstalledRoutine),
        FIRST_CUSTOM_KIND..=LAST_CUSTOM_KIND => Some(AskedOf::ARegisteredHandler),
        _ => None,
    }
}

/// Implements part of Ghidra function `FUN_00462580` at `0x00462580`.
///
/// Whether reading the third kind of text ends by reading a cell again.
///
/// It does: the installed routine leaves an ordinary cell behind, and that cell
/// is then read by the very reader that was called in the first place. So the
/// recursion is real but bounded — the installed routine has to leave something
/// simpler than it was given, and nothing here enforces that.
#[must_use]
pub const fn reads_the_result_again() -> bool {
    true
}

/// A width a cell can be read as.
///
/// Implements Ghidra functions `FUN_00462650` at `0x00462650`, `FUN_004634b0`
/// at `0x004634B0`, `FUN_00463a50` at `0x00463A50`, `FUN_00464710` at
/// `0x00464710`, `FUN_004651a0` at `0x004651A0` and `FUN_00465930` at
/// `0x00465930`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Target {
    /// Thirty-two bits, signed.
    Integer32,
    /// Sixty-four bits, signed.
    Integer64,
    /// Sixty-four bits, unsigned.
    Unsigned64,
    /// Floating.
    Floating,
    /// A date.
    Date,
    /// A scaled amount of money.
    Money,
    /// True or false.
    Boolean,
    /// Floating, but narrower.
    Single,
    /// Sixteen bits, signed.
    SmallInt,
}

/// What one reader does with one source kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    /// Answered as nothing, silently.
    Zero,
    /// Answered as nothing, or refused, depending on a global.
    ZeroOrRaised,
    /// Widened, with or without its sign as the source kind requires.
    Widened,
    /// Taken as the bytes stand.
    AsItStands,
    /// Multiplied up into the money scale.
    ScaledUp,
    /// Divided back out of it.
    ScaledDown,
    /// Rounded, half to even.
    Rounded,
    /// Rounded by the money routine, which is not the same one.
    RoundedAsMoney,
    /// Converted by way of a floating value, losing exactness past
    /// fifty-three bits.
    ThroughADouble,
    /// Corrected for the sign a wide unsigned value appears to have.
    CorrectedForSign,
    /// Taken as the bytes stand, **without** that correction.
    Reinterpreted,
    /// Parsed, by the routine the other two string kinds share.
    Parsed,
    /// Parsed, by a routine of its own.
    ParsedApart,
    /// Handed to something that was not compiled in.
    Asked,
    /// Read again from the cell this one points at.
    Followed,
    /// Answered as whether the value is anything but zero.
    NotZero,
}

/// One cell of the conversion matrix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Treatment {
    /// The width being read as.
    pub target: Target,
    /// The kind held in the cell.
    pub code: u16,
    /// What is done.
    pub how: How,
    /// Whether the result is checked against the width before it is answered.
    pub range_checked: bool,
}

/// The whole conversion matrix.
///
/// Implements the six readers named on [`Target`].
///
/// Five of the six handle an identical set of twenty-two kinds, which is what
/// one template instantiated five times looks like. The sixth — the unsigned
/// wide one — handles seven and delegates the rest, and is the only one that
/// was not written from the template.
///
/// Read across a row and the family's one decision stands out: the narrow
/// signed reader checks every value it rounds or narrows against the width it
/// has to fit, and the wide signed reader checks nothing at all. The same
/// split appears independently in the arithmetic, where only the narrow routine
/// notices an overflow — so it is a decision taken twice rather than an
/// oversight taken once.
pub const CONVERSIONS: [Treatment; 117] = [
    Treatment {
        target: Target::Integer32,
        code: 0x000,
        how: How::Zero,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer32,
        code: 0x001,
        how: How::ZeroOrRaised,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer32,
        code: 0x002,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer32,
        code: 0x003,
        how: How::AsItStands,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer32,
        code: 0x004,
        how: How::Rounded,
        range_checked: true,
    },
    Treatment {
        target: Target::Integer32,
        code: 0x005,
        how: How::Rounded,
        range_checked: true,
    },
    Treatment {
        target: Target::Integer32,
        code: 0x006,
        how: How::RoundedAsMoney,
        range_checked: true,
    },
    Treatment {
        target: Target::Integer32,
        code: 0x007,
        how: How::Rounded,
        range_checked: true,
    },
    Treatment {
        target: Target::Integer32,
        code: 0x008,
        how: How::Parsed,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer32,
        code: 0x009,
        how: How::Asked,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer32,
        code: 0x00b,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer32,
        code: 0x00c,
        how: How::Followed,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer32,
        code: 0x00d,
        how: How::Asked,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer32,
        code: 0x010,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer32,
        code: 0x011,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer32,
        code: 0x012,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer32,
        code: 0x013,
        how: How::AsItStands,
        range_checked: true,
    },
    Treatment {
        target: Target::Integer32,
        code: 0x014,
        how: How::AsItStands,
        range_checked: true,
    },
    Treatment {
        target: Target::Integer32,
        code: 0x015,
        how: How::AsItStands,
        range_checked: true,
    },
    Treatment {
        target: Target::Integer32,
        code: 0x100,
        how: How::Parsed,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer32,
        code: 0x101,
        how: How::ParsedApart,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer32,
        code: 0x102,
        how: How::Parsed,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer64,
        code: 0x000,
        how: How::Zero,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer64,
        code: 0x001,
        how: How::ZeroOrRaised,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer64,
        code: 0x002,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer64,
        code: 0x003,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer64,
        code: 0x004,
        how: How::Rounded,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer64,
        code: 0x005,
        how: How::Rounded,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer64,
        code: 0x006,
        how: How::RoundedAsMoney,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer64,
        code: 0x007,
        how: How::Rounded,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer64,
        code: 0x008,
        how: How::Parsed,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer64,
        code: 0x009,
        how: How::Asked,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer64,
        code: 0x00b,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer64,
        code: 0x00c,
        how: How::Followed,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer64,
        code: 0x00d,
        how: How::Asked,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer64,
        code: 0x010,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer64,
        code: 0x011,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer64,
        code: 0x012,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer64,
        code: 0x013,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer64,
        code: 0x014,
        how: How::AsItStands,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer64,
        code: 0x015,
        how: How::Reinterpreted,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer64,
        code: 0x100,
        how: How::Parsed,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer64,
        code: 0x101,
        how: How::ParsedApart,
        range_checked: false,
    },
    Treatment {
        target: Target::Integer64,
        code: 0x102,
        how: How::Parsed,
        range_checked: false,
    },
    Treatment {
        target: Target::Floating,
        code: 0x000,
        how: How::Zero,
        range_checked: false,
    },
    Treatment {
        target: Target::Floating,
        code: 0x001,
        how: How::ZeroOrRaised,
        range_checked: false,
    },
    Treatment {
        target: Target::Floating,
        code: 0x002,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Floating,
        code: 0x003,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Floating,
        code: 0x004,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Floating,
        code: 0x005,
        how: How::AsItStands,
        range_checked: false,
    },
    Treatment {
        target: Target::Floating,
        code: 0x006,
        how: How::ScaledDown,
        range_checked: false,
    },
    Treatment {
        target: Target::Floating,
        code: 0x007,
        how: How::AsItStands,
        range_checked: false,
    },
    Treatment {
        target: Target::Floating,
        code: 0x008,
        how: How::Parsed,
        range_checked: false,
    },
    Treatment {
        target: Target::Floating,
        code: 0x009,
        how: How::Asked,
        range_checked: false,
    },
    Treatment {
        target: Target::Floating,
        code: 0x00b,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Floating,
        code: 0x00c,
        how: How::Followed,
        range_checked: false,
    },
    Treatment {
        target: Target::Floating,
        code: 0x00d,
        how: How::Asked,
        range_checked: false,
    },
    Treatment {
        target: Target::Floating,
        code: 0x010,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Floating,
        code: 0x011,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Floating,
        code: 0x012,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Floating,
        code: 0x013,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Floating,
        code: 0x014,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Floating,
        code: 0x015,
        how: How::CorrectedForSign,
        range_checked: false,
    },
    Treatment {
        target: Target::Floating,
        code: 0x100,
        how: How::Parsed,
        range_checked: false,
    },
    Treatment {
        target: Target::Floating,
        code: 0x101,
        how: How::ParsedApart,
        range_checked: false,
    },
    Treatment {
        target: Target::Floating,
        code: 0x102,
        how: How::Parsed,
        range_checked: false,
    },
    Treatment {
        target: Target::Date,
        code: 0x000,
        how: How::Zero,
        range_checked: false,
    },
    Treatment {
        target: Target::Date,
        code: 0x001,
        how: How::ZeroOrRaised,
        range_checked: false,
    },
    Treatment {
        target: Target::Date,
        code: 0x002,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Date,
        code: 0x003,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Date,
        code: 0x004,
        how: How::Asked,
        range_checked: false,
    },
    Treatment {
        target: Target::Date,
        code: 0x005,
        how: How::Asked,
        range_checked: false,
    },
    Treatment {
        target: Target::Date,
        code: 0x006,
        how: How::Asked,
        range_checked: false,
    },
    Treatment {
        target: Target::Date,
        code: 0x007,
        how: How::AsItStands,
        range_checked: false,
    },
    Treatment {
        target: Target::Date,
        code: 0x008,
        how: How::Parsed,
        range_checked: false,
    },
    Treatment {
        target: Target::Date,
        code: 0x009,
        how: How::Asked,
        range_checked: false,
    },
    Treatment {
        target: Target::Date,
        code: 0x00b,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Date,
        code: 0x00c,
        how: How::Followed,
        range_checked: false,
    },
    Treatment {
        target: Target::Date,
        code: 0x00d,
        how: How::Asked,
        range_checked: false,
    },
    Treatment {
        target: Target::Date,
        code: 0x010,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Date,
        code: 0x011,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Date,
        code: 0x012,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Date,
        code: 0x013,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Date,
        code: 0x014,
        how: How::ThroughADouble,
        range_checked: false,
    },
    Treatment {
        target: Target::Date,
        code: 0x015,
        how: How::CorrectedForSign,
        range_checked: false,
    },
    Treatment {
        target: Target::Date,
        code: 0x100,
        how: How::Parsed,
        range_checked: false,
    },
    Treatment {
        target: Target::Date,
        code: 0x101,
        how: How::ParsedApart,
        range_checked: false,
    },
    Treatment {
        target: Target::Date,
        code: 0x102,
        how: How::Parsed,
        range_checked: false,
    },
    Treatment {
        target: Target::Money,
        code: 0x000,
        how: How::Zero,
        range_checked: false,
    },
    Treatment {
        target: Target::Money,
        code: 0x001,
        how: How::ZeroOrRaised,
        range_checked: false,
    },
    Treatment {
        target: Target::Money,
        code: 0x002,
        how: How::ScaledUp,
        range_checked: false,
    },
    Treatment {
        target: Target::Money,
        code: 0x003,
        how: How::ScaledUp,
        range_checked: false,
    },
    Treatment {
        target: Target::Money,
        code: 0x004,
        how: How::Asked,
        range_checked: false,
    },
    Treatment {
        target: Target::Money,
        code: 0x005,
        how: How::Asked,
        range_checked: false,
    },
    Treatment {
        target: Target::Money,
        code: 0x006,
        how: How::AsItStands,
        range_checked: false,
    },
    Treatment {
        target: Target::Money,
        code: 0x007,
        how: How::Asked,
        range_checked: false,
    },
    Treatment {
        target: Target::Money,
        code: 0x008,
        how: How::Parsed,
        range_checked: false,
    },
    Treatment {
        target: Target::Money,
        code: 0x009,
        how: How::Asked,
        range_checked: false,
    },
    Treatment {
        target: Target::Money,
        code: 0x00b,
        how: How::ScaledUp,
        range_checked: false,
    },
    Treatment {
        target: Target::Money,
        code: 0x00c,
        how: How::Followed,
        range_checked: false,
    },
    Treatment {
        target: Target::Money,
        code: 0x00d,
        how: How::Asked,
        range_checked: false,
    },
    Treatment {
        target: Target::Money,
        code: 0x010,
        how: How::ScaledUp,
        range_checked: false,
    },
    Treatment {
        target: Target::Money,
        code: 0x011,
        how: How::ScaledUp,
        range_checked: false,
    },
    Treatment {
        target: Target::Money,
        code: 0x012,
        how: How::ScaledUp,
        range_checked: false,
    },
    Treatment {
        target: Target::Money,
        code: 0x013,
        how: How::ScaledUp,
        range_checked: false,
    },
    Treatment {
        target: Target::Money,
        code: 0x014,
        how: How::ThroughADouble,
        range_checked: false,
    },
    Treatment {
        target: Target::Money,
        code: 0x015,
        how: How::CorrectedForSign,
        range_checked: false,
    },
    Treatment {
        target: Target::Money,
        code: 0x100,
        how: How::Parsed,
        range_checked: false,
    },
    Treatment {
        target: Target::Money,
        code: 0x101,
        how: How::ParsedApart,
        range_checked: false,
    },
    Treatment {
        target: Target::Money,
        code: 0x102,
        how: How::Parsed,
        range_checked: false,
    },
    Treatment {
        target: Target::Unsigned64,
        code: 0x000,
        how: How::Zero,
        range_checked: false,
    },
    Treatment {
        target: Target::Unsigned64,
        code: 0x001,
        how: How::ZeroOrRaised,
        range_checked: false,
    },
    Treatment {
        target: Target::Unsigned64,
        code: 0x00b,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Unsigned64,
        code: 0x011,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Unsigned64,
        code: 0x012,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Unsigned64,
        code: 0x013,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Unsigned64,
        code: 0x015,
        how: How::AsItStands,
        range_checked: false,
    },
];

/// Implements part of the reader family.
///
/// What one reader does with one kind, if it handles it.
#[must_use]
pub fn treatment(target: Target, code: u16) -> Option<Treatment> {
    CONVERSIONS
        .iter()
        .find(|held| held.target == target && held.code == code)
        .copied()
}

/// Implements part of the reader family.
///
/// Every kind one reader handles itself.
#[must_use]
pub fn kinds_handled(target: Target) -> Vec<u16> {
    CONVERSIONS
        .iter()
        .filter(|held| held.target == target)
        .map(|held| held.code)
        .collect()
}

/// Implements part of the reader family.
///
/// The readers that check what they answer against the width.
///
/// One. Which is the finding: everything the narrow signed reader refuses for
/// not fitting, the wide signed reader answers anyway.
#[must_use]
pub fn readers_that_check() -> Vec<Target> {
    let mut found: Vec<Target> = CONVERSIONS
        .iter()
        .filter(|held| held.range_checked)
        .map(|held| held.target)
        .collect();
    found.sort_unstable();
    found.dedup();
    found
}

/// Implements part of Ghidra function `FUN_004634b0` at `0x004634B0`.
///
/// Whether reading a wide unsigned value as this width corrects for its sign.
///
/// Three of the four readers that can hold the whole range add the correction;
/// the wide signed one does not, and has no range check either — so a wide
/// unsigned value above the signed limit read as a signed one comes back
/// negative, and nothing anywhere says so.
#[must_use]
pub fn corrects_a_wide_unsigned_value(target: Target) -> bool {
    treatment(target, 0x15).is_some_and(|held| held.how == How::CorrectedForSign)
}

/// Implements part of the reader family.
///
/// Whether the three kinds of string are read by one routine or three.
///
/// Two routines, always: the platform string and both of the program's own wide
/// strings share one, and the third kind has its own. That holds in all six
/// readers, so it is structural and not incidental.
#[must_use]
pub fn strings_share_a_route(target: Target) -> bool {
    let shared = [0x8u16, 0x100, 0x102];
    shared
        .iter()
        .all(|code| treatment(target, *code).is_some_and(|held| held.how == How::Parsed))
        && treatment(target, 0x101).is_some_and(|held| held.how == How::ParsedApart)
}

/// How a kind the reader cannot read is got at.
///
/// Part of the helper family below.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// One call to the platform, naming the width wanted.
    OnePlatformCall,
    /// Three tries, because the platform has no code for the width wanted.
    ThreeTries,
    /// Copied into a temporary, handed to an installed routine, and the cell it
    /// leaves read again.
    ThroughAnInstalledRoutine,
    /// Put into a temporary as a floating value first, then converted from
    /// there.
    ByWayOfAFloatingValue,
}

/// One helper, and what it is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Helper {
    /// Where it sits.
    pub routine: u32,
    /// The width it produces.
    pub target: Target,
    /// How it gets there.
    pub route: Route,
    /// The width it names when it asks the platform, where it asks at all.
    pub asks_for: Option<u16>,
}

/// Every helper the readers reach for a kind they cannot read themselves.
///
/// Implements Ghidra functions `FUN_004645d0` at `0x004645D0`, `FUN_004631b0`
/// at `0x004631B0`, `FUN_00465060` at `0x00465060`, `FUN_00465800` at
/// `0x00465800`, `FUN_00464630` at `0x00464630`, `FUN_004633d0` at
/// `0x004633D0`, `FUN_004650c0` at `0x004650C0`, `FUN_00465850` at
/// `0x00465850`, `FUN_00464ff0` at `0x00464FF0`, `FUN_00465790` at
/// `0x00465790`, `FUN_00463e30` at `0x00463E30` and `FUN_00463e90` at
/// `0x00463E90`, alongside the two already given functions of their own.
///
/// Three groups, and every member of a group is the same routine with one thing
/// changed. What makes the table worth having is the one member that is not:
/// see [`Route::ThreeTries`].
pub const HELPERS: [Helper; 14] = [
    Helper {
        routine: 0x0046_2530,
        target: Target::Integer32,
        route: Route::OnePlatformCall,
        asks_for: Some(0x03),
    },
    Helper {
        routine: 0x0046_45D0,
        target: Target::Floating,
        route: Route::OnePlatformCall,
        asks_for: Some(0x05),
    },
    Helper {
        routine: 0x0046_5800,
        target: Target::Money,
        route: Route::OnePlatformCall,
        asks_for: Some(0x06),
    },
    Helper {
        routine: 0x0046_5060,
        target: Target::Date,
        route: Route::OnePlatformCall,
        asks_for: Some(0x07),
    },
    Helper {
        routine: 0x0046_31B0,
        target: Target::Integer64,
        route: Route::ThreeTries,
        asks_for: Some(0x03),
    },
    Helper {
        routine: 0x0046_2580,
        target: Target::Integer32,
        route: Route::ThroughAnInstalledRoutine,
        asks_for: None,
    },
    Helper {
        routine: 0x0046_33D0,
        target: Target::Integer64,
        route: Route::ThroughAnInstalledRoutine,
        asks_for: None,
    },
    Helper {
        routine: 0x0046_4630,
        target: Target::Floating,
        route: Route::ThroughAnInstalledRoutine,
        asks_for: None,
    },
    Helper {
        routine: 0x0046_50C0,
        target: Target::Date,
        route: Route::ThroughAnInstalledRoutine,
        asks_for: None,
    },
    Helper {
        routine: 0x0046_5850,
        target: Target::Money,
        route: Route::ThroughAnInstalledRoutine,
        asks_for: None,
    },
    Helper {
        routine: 0x0046_3E30,
        target: Target::Boolean,
        route: Route::OnePlatformCall,
        asks_for: Some(0xb),
    },
    Helper {
        routine: 0x0046_3E90,
        target: Target::Boolean,
        route: Route::ThroughAnInstalledRoutine,
        asks_for: None,
    },
    Helper {
        routine: 0x0046_4FF0,
        target: Target::Date,
        route: Route::ByWayOfAFloatingValue,
        asks_for: Some(0x07),
    },
    Helper {
        routine: 0x0046_5790,
        target: Target::Money,
        route: Route::ByWayOfAFloatingValue,
        asks_for: Some(0x06),
    },
];

/// Implements part of the helper family.
///
/// Every helper that produces one width.
#[must_use]
pub fn helpers_for(target: Target) -> Vec<&'static Helper> {
    HELPERS
        .iter()
        .filter(|helper| helper.target == target)
        .collect()
}

/// Implements part of the helper family.
///
/// The helpers that take one route.
#[must_use]
pub fn helpers_taking(route: Route) -> Vec<&'static Helper> {
    HELPERS
        .iter()
        .filter(|helper| helper.route == route)
        .collect()
}

/// Implements Ghidra function `FUN_004631b0` at `0x004631B0`.
///
/// Why the wide signed reader needs three tries where the others need one.
///
/// The platform's conversion service is asked for a width by number, and there
/// is no number for a signed sixty-four bit one. So the wide reader asks for a
/// thirty-two bit result, and failing that for a floating one which it rounds,
/// and failing that — on the one failure that means the value was not a number
/// at all — parses it as a boolean.
///
/// The consequence is that a value between the thirty-two and sixty-four bit
/// limits reaches the wide reader through a floating value and is rounded, so it
/// arrives inexact past fifty-three bits. The reader that most needs the range
/// is the one that cannot ask for it.
#[must_use]
pub fn has_a_platform_code(width: u16) -> bool {
    PLATFORM_WIDTHS.contains(&width)
}

/// The widths the platform's conversion service can be asked for.
///
/// Part of the helper family.
///
/// Five, and they are exactly the widths that have a one-call helper. The two
/// that do not appear — the wide signed and wide unsigned ones — are the two
/// with no helper of that shape, and the reason the wide signed reader has to
/// take three tries.
pub const PLATFORM_WIDTHS: [u16; 5] = [0x3, 0x5, 0x6, 0x7, 0xB];

/// What one status from the platform means.
///
/// Implements Ghidra function `FUN_00460800` at `0x00460800`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// It worked.
    Converted,
    /// The value was not of a kind that converts to the width asked for.
    NotThatKind,
    /// It was, and it did not fit.
    DidNotFit,
    /// Something else, reported without saying what was being converted.
    SomethingElse,
}

/// The status that means the value was not of a convertible kind.
///
/// Part of Ghidra function `FUN_00460800` at `0x00460800`.
pub const NOT_THAT_KIND: i32 = -0x7FFD_FFFB;

/// The status that means it did not fit.
///
/// Part of Ghidra function `FUN_00460800` at `0x00460800`.
pub const DID_NOT_FIT: i32 = -0x7FFD_FFF6;

/// Implements Ghidra function `FUN_00460800` at `0x00460800`.
///
/// What is done with one status from the platform.
///
/// Two statuses are recognised and each is raised with both the kind held and
/// the width wanted, so the message can say what was being converted. Anything
/// else is raised generically and **both type codes are dropped** — so an
/// unusual failure produces a message that names neither end of the conversion
/// it was doing.
#[must_use]
pub const fn outcome_of(status: i32) -> Outcome {
    match status {
        0 => Outcome::Converted,
        NOT_THAT_KIND => Outcome::NotThatKind,
        DID_NOT_FIT => Outcome::DidNotFit,
        _ => Outcome::SomethingElse,
    }
}

/// Implements part of Ghidra function `FUN_00460800` at `0x00460800`.
///
/// Whether the refusal for one status says what was being converted.
#[must_use]
pub const fn names_what_it_was_converting(status: i32) -> bool {
    matches!(
        outcome_of(status),
        Outcome::NotThatKind | Outcome::DidNotFit
    )
}

/// One step of a text parser.
///
/// Part of the parser family below.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Ask the platform, through the entry point for this width.
    ThePlatform,
    /// Ask it for a thirty-two bit number instead.
    ThePlatformNarrower,
    /// Ask it for a floating value and round.
    ThePlatformFloatingThenRound,
    /// The program's own whole-number parse.
    ItsOwnNumber,
    /// The program's own floating parse.
    ItsOwnFloating,
    /// The program's own date parse.
    ItsOwnDate,
    /// The program's own money parse.
    ItsOwnMoney,
    /// The program's own boolean parse.
    ItsOwnBoolean,
}

/// How one width parses a text.
#[derive(Debug, Clone, Copy)]
pub struct TextParser {
    /// Where the routine sits.
    pub routine: u32,
    /// The width it produces.
    pub target: Target,
    /// What it tries, in order.
    pub steps: &'static [Step],
}

/// Every text parser, one per width.
///
/// Implements Ghidra functions `FUN_00462400` at `0x00462400`, `FUN_00463250`
/// at `0x00463250`, `FUN_004644c0` at `0x004644C0`, `FUN_00464ea0` at
/// `0x00464EA0` and `FUN_00465680` at `0x00465680`.
///
/// Three things come out of having all five:
///
/// * Each asks a **different** entry point of the platform, so what looks like
///   one conversion service is four, and a text can be acceptable to one and
///   not to another.
/// * The chains differ in length and in what they end with, so the same text is
///   a number for one width and an error for another. A spelled-out boolean is
///   the clearest case: two of the five accept it and three do not.
/// * The wide signed one tries its own parse **first**, because the platform has
///   no entry point for that width — the same structural cause that gives it a
///   three-step interface helper, showing up a second time.
pub const TEXT_PARSERS: [TextParser; 5] = [
    TextParser {
        routine: 0x0046_2400,
        target: Target::Integer32,
        steps: &[Step::ThePlatform, Step::ItsOwnNumber, Step::ItsOwnBoolean],
    },
    TextParser {
        routine: 0x0046_3250,
        target: Target::Integer64,
        steps: &[
            Step::ItsOwnNumber,
            Step::ThePlatformNarrower,
            Step::ThePlatformFloatingThenRound,
            Step::ItsOwnBoolean,
        ],
    },
    TextParser {
        routine: 0x0046_44C0,
        target: Target::Floating,
        steps: &[Step::ThePlatform, Step::ItsOwnFloating],
    },
    TextParser {
        routine: 0x0046_4EA0,
        target: Target::Date,
        steps: &[Step::ThePlatform, Step::ItsOwnDate, Step::ItsOwnFloating],
    },
    TextParser {
        routine: 0x0046_5680,
        target: Target::Money,
        steps: &[Step::ThePlatform, Step::ItsOwnMoney],
    },
];

/// Implements part of the parser family.
///
/// How one width parses a text, if it parses one at all.
#[must_use]
pub fn text_parser(target: Target) -> Option<&'static TextParser> {
    TEXT_PARSERS.iter().find(|parser| parser.target == target)
}

/// Implements part of the parser family.
///
/// The widths that accept a boolean spelled out in words.
#[must_use]
pub fn accept_a_spelled_out_boolean() -> Vec<Target> {
    TEXT_PARSERS
        .iter()
        .filter(|parser| parser.steps.contains(&Step::ItsOwnBoolean))
        .map(|parser| parser.target)
        .collect()
}

/// Implements part of the parser family.
///
/// Whether a width asks the platform before trying anything of its own.
#[must_use]
pub fn asks_the_platform_first(target: Target) -> bool {
    text_parser(target).is_some_and(|parser| {
        matches!(
            parser.steps.first(),
            Some(Step::ThePlatform | Step::ThePlatformNarrower)
        )
    })
}

/// The settings the program's own parses are given.
///
/// Part of the parser family.
///
/// The program's own format settings, not the platform's locale — so a text
/// that falls through to a fallback is read under different conventions from
/// one the platform accepted. Both are locale-dependent, and they are two
/// different locales.
#[must_use]
pub const fn uses_its_own_settings(step: Step) -> bool {
    matches!(
        step,
        Step::ItsOwnNumber
            | Step::ItsOwnFloating
            | Step::ItsOwnDate
            | Step::ItsOwnMoney
            | Step::ItsOwnBoolean
    )
}

/// Implements part of the parser family.
///
/// The status every parser reports when its last fallback fails.
///
/// Always the one that means the value was not of a convertible kind,
/// whatever actually went wrong — so a text that failed for some other reason
/// is still reported as not being that kind of thing.
pub const REPORTED_WHEN_ALL_ELSE_FAILS: i32 = NOT_THAT_KIND;

/// Implements Ghidra function `FUN_004602f0` at `0x004602F0`.
///
/// The refusal for a value that would not fit.
///
/// Built the same way as the refusal for a value of the wrong kind — the same
/// steps, the same shape, a different message and a different class. So the two
/// can be told apart by a caller, which is the only reason to have written it
/// twice.
#[must_use]
pub const fn overflow_is_its_own_class() -> bool {
    true
}

/// The three further widths a cell can be read as.
///
/// Implements Ghidra functions `FUN_00463f70` at `0x00463F70`, `FUN_00464c70`
/// at `0x00464C70` and `FUN_00462e80` at `0x00462E80`.
///
/// They are in a table of their own because they are not part of the template:
/// two of them handle far fewer kinds than the five that are, and one handles
/// as many but by doing something no other reader does.
pub const FURTHER_CONVERSIONS: [Treatment; 40] = [
    Treatment {
        target: Target::Boolean,
        code: 0x000,
        how: How::Zero,
        range_checked: false,
    },
    Treatment {
        target: Target::Boolean,
        code: 0x001,
        how: How::ZeroOrRaised,
        range_checked: false,
    },
    Treatment {
        target: Target::Boolean,
        code: 0x002,
        how: How::NotZero,
        range_checked: false,
    },
    Treatment {
        target: Target::Boolean,
        code: 0x003,
        how: How::NotZero,
        range_checked: false,
    },
    Treatment {
        target: Target::Boolean,
        code: 0x004,
        how: How::NotZero,
        range_checked: false,
    },
    Treatment {
        target: Target::Boolean,
        code: 0x005,
        how: How::NotZero,
        range_checked: false,
    },
    Treatment {
        target: Target::Boolean,
        code: 0x006,
        how: How::NotZero,
        range_checked: false,
    },
    Treatment {
        target: Target::Boolean,
        code: 0x007,
        how: How::NotZero,
        range_checked: false,
    },
    Treatment {
        target: Target::Boolean,
        code: 0x008,
        how: How::Parsed,
        range_checked: false,
    },
    Treatment {
        target: Target::Boolean,
        code: 0x009,
        how: How::Asked,
        range_checked: false,
    },
    Treatment {
        target: Target::Boolean,
        code: 0x00b,
        how: How::NotZero,
        range_checked: false,
    },
    Treatment {
        target: Target::Boolean,
        code: 0x00c,
        how: How::Followed,
        range_checked: false,
    },
    Treatment {
        target: Target::Boolean,
        code: 0x00d,
        how: How::Asked,
        range_checked: false,
    },
    Treatment {
        target: Target::Boolean,
        code: 0x010,
        how: How::NotZero,
        range_checked: false,
    },
    Treatment {
        target: Target::Boolean,
        code: 0x011,
        how: How::NotZero,
        range_checked: false,
    },
    Treatment {
        target: Target::Boolean,
        code: 0x012,
        how: How::NotZero,
        range_checked: false,
    },
    Treatment {
        target: Target::Boolean,
        code: 0x013,
        how: How::NotZero,
        range_checked: false,
    },
    Treatment {
        target: Target::Boolean,
        code: 0x014,
        how: How::NotZero,
        range_checked: false,
    },
    Treatment {
        target: Target::Boolean,
        code: 0x015,
        how: How::NotZero,
        range_checked: false,
    },
    Treatment {
        target: Target::Boolean,
        code: 0x100,
        how: How::Parsed,
        range_checked: false,
    },
    Treatment {
        target: Target::Boolean,
        code: 0x101,
        how: How::ParsedApart,
        range_checked: false,
    },
    Treatment {
        target: Target::Boolean,
        code: 0x102,
        how: How::Parsed,
        range_checked: false,
    },
    Treatment {
        target: Target::Single,
        code: 0x000,
        how: How::Zero,
        range_checked: false,
    },
    Treatment {
        target: Target::Single,
        code: 0x001,
        how: How::ZeroOrRaised,
        range_checked: false,
    },
    Treatment {
        target: Target::Single,
        code: 0x002,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Single,
        code: 0x003,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Single,
        code: 0x004,
        how: How::AsItStands,
        range_checked: false,
    },
    Treatment {
        target: Target::Single,
        code: 0x00b,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Single,
        code: 0x010,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Single,
        code: 0x011,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Single,
        code: 0x012,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Single,
        code: 0x013,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Single,
        code: 0x014,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::Single,
        code: 0x015,
        how: How::CorrectedForSign,
        range_checked: false,
    },
    Treatment {
        target: Target::SmallInt,
        code: 0x000,
        how: How::Zero,
        range_checked: false,
    },
    Treatment {
        target: Target::SmallInt,
        code: 0x001,
        how: How::ZeroOrRaised,
        range_checked: false,
    },
    Treatment {
        target: Target::SmallInt,
        code: 0x002,
        how: How::AsItStands,
        range_checked: false,
    },
    Treatment {
        target: Target::SmallInt,
        code: 0x00b,
        how: How::AsItStands,
        range_checked: false,
    },
    Treatment {
        target: Target::SmallInt,
        code: 0x010,
        how: How::Widened,
        range_checked: false,
    },
    Treatment {
        target: Target::SmallInt,
        code: 0x011,
        how: How::Widened,
        range_checked: false,
    },
];

/// Implements part of the reader family.
///
/// How one of the further widths reads one kind.
#[must_use]
pub fn further_treatment(target: Target, code: u16) -> Option<Treatment> {
    FURTHER_CONVERSIONS
        .iter()
        .find(|held| held.target == target && held.code == code)
        .copied()
}

/// Implements part of the reader family.
///
/// How many kinds each reader handles itself.
///
/// The numbers say something the widths alone do not. Coverage does not follow
/// how wide a target is — it follows whether the conversion into it can fail.
/// The boolean reader is as narrow as a target gets and handles every kind,
/// because asking whether something is zero cannot overflow, cannot round and
/// cannot be refused. The single-precision and small whole-number readers are
/// the ones that would have to refuse things, and they handle a third of what
/// the others do and hand the rest on.
pub const KINDS_EACH_READER_HANDLES: [(Target, usize); 9] = [
    (Target::Integer32, 22),
    (Target::Integer64, 22),
    (Target::Floating, 22),
    (Target::Date, 22),
    (Target::Money, 22),
    (Target::Boolean, 22),
    (Target::Single, 12),
    (Target::Unsigned64, 7),
    (Target::SmallInt, 6),
];

/// Implements part of Ghidra function `FUN_00463f70` at `0x00463F70`.
///
/// Whether reading a kind as this width can fail on a value that is not text.
///
/// Only the boolean reader cannot, which is why it is the one the text parsers
/// fall back to and the one that covers every kind.
#[must_use]
pub const fn reading_can_fail(target: Target) -> bool {
    !matches!(target, Target::Boolean)
}

/// Implements Ghidra function `FUN_00460950` at `0x00460950`.
///
/// Setting a cell to nothing-known.
///
/// Empty it first, then write the code — the same order every reference-taking
/// setter uses, and the reason a half-done cell is never a null pointing at
/// something released.
#[must_use]
pub const fn null_is_set_after_emptying() -> bool {
    true
}

/// Implements Ghidra function `FUN_004620f0` at `0x004620F0`.
///
/// Converting a cell to a named width, which is the readers and the setters
/// joined up.
///
/// For each of the twenty-one widths it reads the source with that width's
/// reader and stores the answer with that width's setter. Three things fall out
/// of it:
///
/// * A source already of the width asked for is copied rather than converted,
///   so converting a cell to what it already is costs one copy.
/// * Converting **to** nothing-at-all is the one target that can refuse: a null
///   source with the strict global set raises, and the kind it names in the
///   message is a made-up one rather than any code a cell can hold.
/// * It uses the setters that write the value before the code — every one of
///   them. The style sheet uses the other half of each duplicate pair. So the
///   two orders are not an accident of history: each has a caller, and this is
///   the one that chose value first.
pub const CONVERSION_SETTERS: [(u16, u32); 11] = [
    (0x2, 0x0046_86D0),
    (0x3, 0x0046_8580),
    (0x4, 0x0046_8730),
    (0x5, 0x0046_8770),
    (0x6, 0x0046_87B0),
    (0x7, 0x0046_87E0),
    (0xB, 0x0046_8820),
    (0x10, 0x0046_86A0),
    (0x11, 0x0046_85E0),
    (0x12, 0x0046_8610),
    (0x13, 0x0046_8640),
];

/// Implements part of Ghidra function `FUN_004620f0` at `0x004620F0`.
///
/// Whether the conversion picks the value-first routine wherever there are two.
///
/// It does, for every width whose two routines actually differ in order. The
/// one remaining pair — the two routines for a plain whole number — are the same
/// instruction for instruction, so there is nothing there to pick between. So
/// the duplicate setters are not leftovers: each order has a caller, and the
/// two callers disagree.
#[must_use]
pub fn picks_the_value_first_twin() -> bool {
    let disagreeing = crate::variant_value::disagree_about_order();
    CONVERSION_SETTERS
        .iter()
        .filter(|(code, _)| disagreeing.contains(code))
        .all(|(code, routine)| {
            crate::variant_value::setters_for(*code)
                .iter()
                .any(|setter| setter.routine == *routine && !setter.code_first)
        })
}

/// The kind named when converting a null to nothing-at-all is refused.
///
/// Part of Ghidra function `FUN_004620f0` at `0x004620F0`.
///
/// Not a code any cell can hold. Somebody wanted the message to say something
/// other than null, and reached for a number rather than a name.
pub const MADE_UP_SOURCE_KIND: u32 = 0xFFFF_0001;

/// The status an array routine refuses a cell that is not an array with.
///
/// Part of Ghidra functions `FUN_004609c0` at `0x004609C0` and `FUN_00461520`
/// at `0x00461520`.
pub const NOT_AN_ARRAY: i32 = -0x7FF8_FFA9;

/// Implements Ghidra function `FUN_004609c0` at `0x004609C0`.
///
/// Whether the elements of an array are released one at a time.
///
/// Only when they are themselves cells. An array of anything else is handed to
/// the platform whole, and only an array of cells is walked — each element
/// emptied in turn, a cell's width apart. The count comes from multiplying the
/// extent of every dimension, so an array of no dimensions is walked not at
/// all rather than walked wrongly.
#[must_use]
pub const fn releases_each_element(element_code: u16) -> bool {
    element_code == 0xC
}

/// What an array made by mapping one holds.
///
/// Part of Ghidra function `FUN_00461520` at `0x00461520`.
///
/// Always cells, whatever the source held — so mapping an array of whole
/// numbers gives an array of cells, and the element kind of the answer says
/// nothing about the element kind of the source.
pub const MAPPED_ARRAYS_HOLD_CELLS: u16 = 0x200C;

/// Implements Ghidra function `FUN_00461520` at `0x00461520`.
///
/// Whether the destination survives a failure to make the new array.
///
/// It does: the new array is allocated first and the destination emptied only
/// once there is something to put in it. Failing the other way round would
/// destroy what the caller had in exchange for nothing.
#[must_use]
pub const fn destination_survives_a_failed_allocation() -> bool {
    true
}

/// One of the wrappers that reads a cell as a kind and stores it.
///
/// Implements Ghidra functions `FUN_00461d80` at `0x00461D80`, `FUN_00461df0`
/// at `0x00461DF0`, `FUN_00461e60` at `0x00461E60`, `FUN_00461ed0` at
/// `0x00461ED0` and `FUN_00461f40` at `0x00461F40`.
///
/// Five routines, all the same three steps: read the source as one kind into
/// something of its own, hand that to the setter for the kind, then let it go.
/// What makes them worth listing together is the third step — each uses the
/// release that matches what it read, and the two interface ones use the same
/// release as each other, which is one more sign that the two interface kinds
/// are held identically and differ only in their code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoreWrapper {
    /// Where the wrapper sits.
    pub routine: u32,
    /// The kind it reads the source as.
    pub kind: u16,
    /// The setter it hands the result to.
    pub setter: u32,
    /// The release it finishes with.
    pub release: u32,
}

/// Every read-and-store wrapper.
pub const STORE_WRAPPERS: [StoreWrapper; 5] = [
    StoreWrapper {
        routine: 0x0046_1D80,
        kind: 0x8,
        setter: 0x0046_89D0,
        release: 0x0041_4520,
    },
    StoreWrapper {
        routine: 0x0046_1DF0,
        kind: 0x100,
        setter: 0x0046_8910,
        release: 0x0041_44D0,
    },
    StoreWrapper {
        routine: 0x0046_1E60,
        kind: 0x102,
        setter: 0x0046_8A10,
        release: 0x0041_4480,
    },
    StoreWrapper {
        routine: 0x0046_1ED0,
        kind: 0x9,
        setter: 0x0046_8A90,
        release: 0x0041_B800,
    },
    StoreWrapper {
        routine: 0x0046_1F40,
        kind: 0xD,
        setter: 0x0046_8A50,
        release: 0x0041_B800,
    },
];

/// Implements part of the wrapper family.
///
/// The kinds whose wrappers finish with the same release.
#[must_use]
pub fn share_a_release() -> Vec<u16> {
    STORE_WRAPPERS
        .iter()
        .filter(|wrapper| {
            STORE_WRAPPERS
                .iter()
                .any(|other| other.routine != wrapper.routine && other.release == wrapper.release)
        })
        .map(|wrapper| wrapper.kind)
        .collect()
}

/// Which slot of a registered handler is used, and for what.
///
/// Implements Ghidra function `FUN_00462050` at `0x00462050`.
///
/// A custom conversion is offered twice and to two different handlers. First the
/// handler registered for the **source** kind is asked, through one slot, to
/// turn itself into the width wanted. If there is none, the handler registered
/// for the **target** kind is asked, through a different slot, to make itself
/// out of the source. Only if neither exists does the ordinary conversion run.
///
/// So a custom kind can be converted by whichever end of the conversion knows
/// how, and the order is fixed: the source is asked first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandlerSlot {
    /// Turn yourself into that width.
    IntoThatWidth,
    /// Make yourself out of that value.
    OutOfThatValue,
}

/// Implements part of Ghidra function `FUN_00462050` at `0x00462050`.
///
/// Which slot each end of a custom conversion is asked through.
pub const HANDLER_SLOTS: [(HandlerSlot, usize); 2] = [
    (HandlerSlot::IntoThatWidth, 0x38),
    (HandlerSlot::OutOfThatValue, 0x30),
];

/// Implements part of Ghidra function `FUN_00462050` at `0x00462050`.
///
/// Which end of a custom conversion is asked first.
#[must_use]
pub const fn asked_first() -> HandlerSlot {
    HandlerSlot::IntoThatWidth
}

/// Implements Ghidra function `FUN_00460970` at `0x00460970`.
///
/// How many elements one dimension of an array holds.
///
/// Two calls to the platform, one for each bound, each checked — and then the
/// span between them counted inclusively. A dimension whose upper bound is one
/// below its lower bound therefore counts as none, which is how an empty array
/// is written.
#[must_use]
pub const fn extent_of(lower: i32, upper: i32) -> i32 {
    upper - lower + 1
}

/// The refusals the unit can raise, each its own class.
///
/// Implements Ghidra functions `FUN_00460110` at `0x00460110`, `FUN_004602f0`
/// at `0x004602F0`, `FUN_004603e0` at `0x004603E0`, `FUN_00460210` at
/// `0x00460210` and `FUN_004600a0` at `0x004600A0`.
///
/// Five, built the same way and distinguished only by their message and their
/// class. Having five rather than one is what lets a caller tell an impossible
/// operation from an unknown kind from a value that would not fit — a
/// distinction that is otherwise unrecoverable from a failure.
pub const REFUSALS: [(u32, &str); 5] = [
    (
        0x0046_0110,
        "the value is not of a kind that converts to that width",
    ),
    (0x0046_02F0, "it is, and it would not fit"),
    (0x0046_03E0, "there was no room to make what was asked for"),
    (0x0046_0210, "there is no such operation for that width"),
    (0x0046_00A0, "nothing registered understands that kind"),
];

#[cfg(test)]
#[path = "variant_reading_tests.rs"]
mod variant_reading_tests;
