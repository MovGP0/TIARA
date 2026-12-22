//! What the regular-expression engine calls its errors and its instructions.
//!
//! Two tables from the same engine, and between them they say how it is built:
//! a pattern is compiled into a program of numbered instructions, and the
//! things that can go wrong are numbered in bands that say whether they went
//! wrong while compiling the pattern or while running it.

/// The code that means nothing went wrong.
///
/// Part of Ghidra function `FUN_00bc3d20` at `0x00BC3D20`.
pub const NO_ERROR: i32 = 0;

/// Where the codes for faults in a pattern begin.
///
/// Part of Ghidra function `FUN_00bc3d20` at `0x00BC3D20`.
pub const COMPILE_ERROR_BASE: i32 = 100;

/// Where the codes for faults while matching begin.
///
/// Part of Ghidra function `FUN_00bc3d20` at `0x00BC3D20`.
pub const RUNTIME_ERROR_BASE: i32 = 1000;

/// Every error the engine can report, by its code.
///
/// Part of Ghidra function `FUN_00bc3d20` at `0x00BC3D20`.
///
/// The codes are not contiguous — there are gaps in both bands — which is what
/// a table looks like after errors have been removed over time rather than
/// renumbered. Every message names the engine and says which half of it
/// complained, so a message reaching a user is recognisable as coming from
/// here and not from the program around it.
pub const REGEX_ERRORS: [(i32, &str); 36] = [
    (0, "No errors"),
    (100, "TRegExpr(comp): Null Argument"),
    (101, "TRegExpr(comp): Regexp Too Big"),
    (102, "TRegExpr(comp): ParseReg Too Many ()"),
    (103, "TRegExpr(comp): ParseReg Unmatched ()"),
    (104, "TRegExpr(comp): ParseReg Unmatched ()"),
    (105, "TRegExpr(comp): ParseReg Junk On End"),
    (106, "TRegExpr(comp): *+ Operand Could Be Empty"),
    (107, "TRegExpr(comp): Nested *?+"),
    (108, "TRegExpr(comp): Bad Hex Digit"),
    (109, "TRegExpr(comp): Invalid [] Range"),
    (110, "TRegExpr(comp): Parse Atom Trailing \\"),
    (111, "TRegExpr(comp): No Hex Code After \\x"),
    (112, "TRegExpr(comp): Hex Code After \\x Is Too Big"),
    (113, "TRegExpr(comp): Unmatched []"),
    (114, "TRegExpr(comp): Internal Urp"),
    (115, "TRegExpr(comp): ?+*{ Follows Nothing"),
    (116, "TRegExpr(comp): Trailing \\"),
    (119, "TRegExpr(comp): RarseAtom Internal Disaster"),
    (122, "TRegExpr(comp): BRACES Argument Too Big"),
    (124, "TRegExpr(comp): BRACE Min Param Greater then Max"),
    (125, "TRegExpr(comp): Unclosed (?#Comment)"),
    (127, "TRegExpr(comp): Urecognized Modifier"),
    (1000, "TRegExpr(exec): RegRepeat Called Inappropriately"),
    (1001, "TRegExpr(exec): MatchPrim Memory Corruption"),
    (1002, "TRegExpr(exec): MatchPrim Corrupted Pointers"),
    (1003, "TRegExpr(exec): Not Assigned Expression Property"),
    (1004, "TRegExpr(exec): Corrupted Program"),
    (1005, "TRegExpr(exec): No Input String Specified"),
    (1006, "TRegExpr(exec): Offset Must Be Greater Then 0"),
    (1007, "TRegExpr(exec): ExecNext Without Exec[Pos]"),
    (1008, "TRegExpr(exec): GetInputString Without InputString"),
    (1011, "TRegExpr(dump): Corrupted Opcode"),
    (1014, "TRegExpr(exec): Loop Stack Exceeded"),
    (1015, "TRegExpr(exec): Loop Without LoopEntry !"),
    (2000, "TRegExpr(misc): Bad p-code imported"),
];

/// Every instruction the engine compiles a pattern into, by its code.
///
/// Part of Ghidra function `FUN_00bcab00` at `0x00BCAB00`.
///
/// The numbering starts at four, so three codes below it are used for
/// something the naming does not cover — an end marker and the like. One code
/// inside the range is missing as well.
///
/// Several instructions come in pairs whose second is marked `/CI`: the same
/// operation done without regard to case. That the distinction is in the
/// instruction rather than in a flag consulted at match time is what makes a
/// case-insensitive pattern cost nothing extra to run.
pub const REGEX_OPCODES: [(u16, &str); 34] = [
    (4, "ANYOF"),
    (5, "ANYBUT"),
    (6, "BRANCH"),
    (7, "BACK"),
    (8, "EXACTLY"),
    (9, "NOTHING"),
    (10, "STAR"),
    (11, "PLUS"),
    (12, "ANYDIGIT"),
    (13, "NOTDIGIT"),
    (14, "ANYLETTER"),
    (15, "NOTLETTER"),
    (16, "ANYSPACE"),
    (17, "NOTSPACE"),
    (18, "BRACES"),
    (19, "COMMENT"),
    (20, "EXACTLY/CI"),
    (21, "ANYOF/CI"),
    (22, "ANYBUT/CI"),
    (23, "LOOPENTRY"),
    (24, "LOOP"),
    (25, "ANYOFTINYSET"),
    (26, "ANYBUTTINYSET"),
    (28, "BSUBEXP"),
    (29, "BSUBEXP/CI"),
    (30, "STARNG"),
    (31, "PLUSNG"),
    (32, "BRACESNG"),
    (33, "LOOPNG"),
    (34, "BOLML"),
    (35, "EOLML"),
    (36, "ANYML"),
    (37, "BOUND"),
    (38, "NOTBOUND"),
];

/// Implements Ghidra function `FUN_00bc3d20` at `0x00BC3D20`.
///
/// What one error code says.
///
/// A code the table does not know answers nothing. The recovered routine
/// leaves its out-parameter as it found it in that case, which a caller
/// observes as an empty message — the same thing seen from outside.
#[must_use]
pub fn error_text(code: i32) -> Option<&'static str> {
    REGEX_ERRORS
        .iter()
        .find(|(held, _)| *held == code)
        .map(|(_, text)| *text)
}

/// Implements Ghidra function `FUN_00bcab00` at `0x00BCAB00`.
///
/// What one instruction is called.
///
/// The code is taken from the low sixteen bits of whatever it is given, so an
/// instruction word carrying anything above them is named by its instruction
/// alone.
#[must_use]
pub fn opcode_name(word: u32) -> Option<&'static str> {
    let code = u16::try_from(word & 0xFFFF).unwrap_or(0);
    REGEX_OPCODES
        .iter()
        .find(|(held, _)| *held == code)
        .map(|(_, name)| *name)
}

/// Implements part of Ghidra function `FUN_00bc3d20` at `0x00BC3D20`.
///
/// Whether one code means a fault in the pattern rather than in the matching.
#[must_use]
pub const fn is_compile_error(code: i32) -> bool {
    code >= COMPILE_ERROR_BASE && code < RUNTIME_ERROR_BASE
}

/// Implements part of Ghidra function `FUN_00bcab00` at `0x00BCAB00`.
///
/// Whether one instruction is the case-insensitive twin of another.
#[must_use]
pub fn is_case_insensitive(name: &str) -> bool {
    name.ends_with("/CI")
}

#[cfg(test)]
#[path = "regex_engine_tests.rs"]
mod regex_engine_tests;
