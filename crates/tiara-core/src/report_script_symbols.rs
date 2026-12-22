//! What a report script is allowed to name.
//!
//! The report designer carries a small scripting language, and this is the
//! table that tells it what exists: 20 enumerated types with their members, and
//! 43 names bound to a type. Recovering it is recovering the language's
//! vocabulary — nothing a script writes can be understood without it.
//!
//! Two things in the table are worth knowing before reading a script against
//! it. The names are **not** unique: the same name is registered more than once
//! with different types, because the registration is per class and the same
//! property means different things on different classes. And the two-letter
//! prefix that is supposed to say which type a member belongs to does not: two
//! prefixes each serve two types.

/// One enumerated type and its members, in order.
#[derive(Debug, Clone, Copy)]
pub struct Enumeration {
    /// What the type is called.
    pub name: &'static str,
    /// Its members, in the order they are declared.
    pub members: &'static [&'static str],
}

/// Every enumerated type a script can name.
///
/// Implements Ghidra function `FUN_018f0c90` at `0x018F0C90`.
pub const ENUMERATIONS: [Enumeration; 20] = [
    Enumeration {
        name: "TfrxStretchMode",
        members: &["smDontStretch", "smActualHeight", "smMaxHeight"],
    },
    Enumeration {
        name: "TfrxShiftMode",
        members: &["smDontShift", "smAlways", "smWhenOverlapped"],
    },
    Enumeration {
        name: "TfrxDuplexMode",
        members: &["dmNone", "dmVertical", "dmHorizontal", "dmSimplex"],
    },
    Enumeration {
        name: "TfrxFrameStyle",
        members: &[
            "fsSolid",
            "fsDash",
            "fsDot",
            "fsDashDot",
            "fsDashDotDot",
            "fsDouble",
        ],
    },
    Enumeration {
        name: "TfrxFrameTypes",
        members: &["ftLeft", "ftRight", "ftTop", "ftBottom"],
    },
    Enumeration {
        name: "TfrxAnchors",
        members: &["fraLeft", "fraTop", "fraRight", "fraBottom"],
    },
    Enumeration {
        name: "TfrxHAlign",
        members: &["haLeft", "haRight", "haCenter", "haBlock"],
    },
    Enumeration {
        name: "TfrxVAlign",
        members: &["vaTop", "vaBottom", "vaCenter"],
    },
    Enumeration {
        name: "TfrxZoomMode",
        members: &["zmDefault", "zmWholePage", "zmPageWidth", "zmManyPages"],
    },
    Enumeration {
        name: "TfrxPrintPages",
        members: &["ppAll", "ppOdd", "ppEven"],
    },
    Enumeration {
        name: "TfrxRangeBegin",
        members: &["rbFirst", "rbCurrent"],
    },
    Enumeration {
        name: "TfrxRangeEnd",
        members: &["reLast", "reCurrent", "reCount"],
    },
    Enumeration {
        name: "TfrxFieldType",
        members: &["fftNumeric", "fftString", "fftBoolean"],
    },
    Enumeration {
        name: "TfrxFormatKind",
        members: &["fkText", "fkNumeric", "fkDateTime", "fkBoolean"],
    },
    Enumeration {
        name: "TfrxFillType",
        members: &["ftBrush", "ftGradient", "ftGlass"],
    },
    Enumeration {
        name: "TfrxPrintMode",
        members: &["pmDefault", "pmSplit", "pmJoin", "pmScale"],
    },
    Enumeration {
        name: "TfrxVisibilityTypes",
        members: &["vsPreview", "vsExport", "vsPrint"],
    },
    Enumeration {
        name: "TPDFSignatureKind",
        members: &["skInvisible", "skVisible", "skEmpty"],
    },
    Enumeration {
        name: "TfrxDataLinkProcessing",
        members: &["dpString", "dpExpression"],
    },
    Enumeration {
        name: "TfrxDataLinkLoading",
        members: &["dltOnGetData", "dltOnPreview"],
    },
];

/// Every name bound to a type, in the order they are registered.
///
/// Implements Ghidra function `FUN_018f0c90` at `0x018F0C90`.
///
/// A flat list, but it cannot be read as one: the same name appears against
/// different types because each registration belongs to a class and nothing here
/// records which.
pub const BINDINGS: [(&str, &str); 43] = [
    ("fr01cm", "Extended"),
    ("fr1cm", "Extended"),
    ("fr01in", "Extended"),
    ("fr1in", "Extended"),
    ("fr1CharX", "Extended"),
    ("fr1CharY", "Extended"),
    ("clTransparent", "Integer"),
    ("crHand", "Integer"),
    ("crZoom", "Integer"),
    ("crFormat", "Integer"),
    ("Count", "Integer"),
    ("Objects", "Integer"),
    ("Strings", "Integer"),
    ("Text", "string"),
    ("Objects", "TList"),
    ("AllObjects", "TList"),
    ("Parent", "TfrxComponent"),
    ("Page", "TfrxPage"),
    ("AbsLeft", "Extended"),
    ("AbsTop", "Extended"),
    ("RecNo", "Integer"),
    ("DisplayText", "String"),
    ("DisplayWidth", "String"),
    ("FieldType", "String"),
    ("Value", "String"),
    ("TagStr", "String"),
    ("Text", "String"),
    ("AnsiText", "String"),
    ("Lines", "TWideStrings"),
    ("Value", "Variant"),
    ("Overflow", "Boolean"),
    ("Count", "Integer"),
    ("CurPage", "Integer"),
    ("Page", "Integer"),
    ("ModalResult", "Integer"),
    ("DestroyForms", "Boolean"),
    ("Variables", "String"),
    ("Items", "Integer"),
    ("Variables", "Variant"),
    ("Terminated", "Boolean"),
    ("Variables", "TfrxVariables"),
    ("Styles", "TfrxStyles"),
    ("DrillState", "TStrings"),
];

/// Implements part of Ghidra function `FUN_018f0c90` at `0x018F0C90`.
///
/// The members of one enumerated type.
#[must_use]
pub fn members_of(name: &str) -> Option<&'static [&'static str]> {
    ENUMERATIONS
        .iter()
        .find(|held| held.name == name)
        .map(|held| held.members)
}

/// Implements part of Ghidra function `FUN_018f0c90` at `0x018F0C90`.
///
/// Every type one name is bound to.
#[must_use]
pub fn types_of(name: &str) -> Vec<&'static str> {
    BINDINGS
        .iter()
        .filter(|(held, _)| *held == name)
        .map(|(_, kind)| *kind)
        .collect()
}

/// Implements part of Ghidra function `FUN_018f0c90` at `0x018F0C90`.
///
/// The names bound to more than one type.
///
/// Each of them is a property that different classes spell the same and mean
/// differently. A script naming one of these is understood only once the class
/// is known, which this table does not record.
#[must_use]
pub fn bound_to_several_types() -> Vec<&'static str> {
    let mut found: Vec<&'static str> = BINDINGS
        .iter()
        .map(|(name, _)| *name)
        .filter(|name| {
            let kinds = types_of(name);
            kinds.iter().any(|kind| *kind != kinds[0])
        })
        .collect();
    found.sort_unstable();
    found.dedup();
    found
}

/// Implements part of Ghidra function `FUN_018f0c90` at `0x018F0C90`.
///
/// The two-letter prefix a type's members are written with.
///
/// Taken from the first member, since that is all the table gives. Every type
/// here uses one, which is the convention — but see [`prefixes_serving_two_types`]
/// for where it fails.
#[must_use]
pub fn prefix_of(name: &str) -> Option<&'static str> {
    members_of(name).and_then(|members| members.first().map(|first| &first[..2]))
}

/// Implements part of Ghidra function `FUN_018f0c90` at `0x018F0C90`.
///
/// The prefixes used by more than one type.
///
/// Two of them. Where a prefix is meant to say which type a member belongs to,
/// these two say nothing: a member beginning with either could come from either
/// type, and only what it is being compared against settles it.
#[must_use]
pub fn prefixes_serving_two_types() -> Vec<&'static str> {
    let mut counted: Vec<(&'static str, usize)> = Vec::new();
    for held in ENUMERATIONS {
        if let Some(prefix) = prefix_of(held.name) {
            match counted.iter_mut().find(|(seen, _)| *seen == prefix) {
                Some((_, times)) => *times += 1,
                None => counted.push((prefix, 1)),
            }
        }
    }
    let mut found: Vec<&'static str> = counted
        .into_iter()
        .filter(|(_, times)| *times > 1)
        .map(|(prefix, _)| prefix)
        .collect();
    found.sort_unstable();
    found
}

/// The type name written in lower case where every other is capitalised.
///
/// Part of Ghidra function `FUN_018f0c90` at `0x018F0C90`.
///
/// One registration out of the whole table names its type `string` rather than
/// `String`. Whether the script engine minds is not settled here — what is
/// settled is that the table is not consistent, so anything matching type names
/// exactly will miss it.
pub const LOWER_CASE_TYPE: &str = "string";

/// Implements part of Ghidra function `FUN_018f0c90` at `0x018F0C90`.
///
/// The names bound to that lower-case spelling.
#[must_use]
pub fn bound_to_the_lower_case_type() -> Vec<&'static str> {
    BINDINGS
        .iter()
        .filter(|(_, kind)| *kind == LOWER_CASE_TYPE)
        .map(|(name, _)| *name)
        .collect()
}

#[cfg(test)]
#[path = "report_script_symbols_tests.rs"]
mod report_script_symbols_tests;
