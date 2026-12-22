//! A record with a name, a few text fields and a couple of lists.
//!
//! Two closely related shapes appear in the recovered code and this module
//! carries both. What is worth keeping about them is not what they hold —
//! the symbols name none of the fields — but *how* they are filled: each text
//! field on its own, and each list wholesale in one call.

/// One of the record's text fields.
///
/// Part of Ghidra functions `FUN_012dcb00` at `0x012DCB00`, `FUN_012dcb80` at
/// `0x012DCB80`, `FUN_012dcc00` at `0x012DCC00`, `FUN_012dcc80` at
/// `0x012DCC80` and `FUN_012dcd00` at `0x012DCD00`.
///
/// Five fields, five setters, each a separate function writing one offset —
/// so a caller changes exactly what it means to and never has to restate the
/// others. Naming them by position is all the symbols support.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextField {
    /// The field at the lowest offset.
    First,
    /// The second.
    Second,
    /// The third.
    Third,
    /// The fourth.
    Fourth,
    /// The fifth.
    Fifth,
}

impl TextField {
    /// Every field, in the order the setters cover them.
    pub const ALL: [Self; 5] = [
        Self::First,
        Self::Second,
        Self::Third,
        Self::Fourth,
        Self::Fifth,
    ];

    /// Which slot of the record it is.
    #[must_use]
    pub const fn slot(self) -> usize {
        match self {
            Self::First => 0,
            Self::Second => 1,
            Self::Third => 2,
            Self::Fourth => 3,
            Self::Fifth => 4,
        }
    }
}

/// Which of the record's two lists is meant.
///
/// Part of Ghidra functions `FUN_012dcdb0` at `0x012DCDB0` and `FUN_012dcf40`
/// at `0x012DCF40`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordList {
    /// The first list.
    First,
    /// The second.
    Second,
}

/// A record with a name, five text fields and two lists.
///
/// Built by Ghidra function `FUN_012dc660` at `0x012DC660`, which takes the
/// name and clears everything else — so a record always starts empty but
/// never nameless.
///
/// It also owns a list of [`TripleRecord`] entries, which its destructor
/// `FUN_012dc7e0` at `0x012DC7E0` frees one at a time before freeing the list
/// itself — so the entries belong to the record rather than being shared with
/// whatever built them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NamedRecord {
    name: String,
    text: [String; 5],
    first_list: Vec<String>,
    second_list: Vec<String>,
    entries: Vec<TripleRecord>,
}

impl NamedRecord {
    /// Implements Ghidra function `FUN_012dc660` at `0x012DC660`.
    ///
    /// Starts a record under one name.
    ///
    /// The name is the only thing a new record has; every text field and both
    /// lists begin empty, so nothing is carried over from whatever the memory
    /// held before.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    /// What the record is called.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// One text field's contents.
    #[must_use]
    pub fn text(&self, field: TextField) -> &str {
        &self.text[field.slot()]
    }

    /// Implements Ghidra functions `FUN_012dcb00` at `0x012DCB00` through
    /// `FUN_012dcd00` at `0x012DCD00`.
    ///
    /// Sets one text field, leaving every other alone.
    pub fn set_text(&mut self, field: TextField, value: impl Into<String>) {
        self.text[field.slot()] = value.into();
    }

    /// One list's contents.
    #[must_use]
    pub fn list(&self, which: RecordList) -> &[String] {
        match which {
            RecordList::First => &self.first_list,
            RecordList::Second => &self.second_list,
        }
    }

    /// Implements Ghidra functions `FUN_012dcdb0` at `0x012DCDB0` and
    /// `FUN_012dcf40` at `0x012DCF40`.
    ///
    /// Replaces one list outright.
    ///
    /// The recovered setters take their values as a variadic argument list,
    /// size the array to match and then fill it — so a list is always
    /// replaced whole rather than appended to. A caller that wants to add one
    /// entry has to pass every entry, which is what keeps the two lists from
    /// drifting out of step with whatever built them.
    pub fn set_list(&mut self, which: RecordList, values: Vec<String>) {
        match which {
            RecordList::First => self.first_list = values,
            RecordList::Second => self.second_list = values,
        }
    }
}

/// A record of three texts, three lists and three flags.
///
/// Built by Ghidra function `FUN_012dc4a0` at `0x012DC4A0` and released by
/// `FUN_012dc600` at `0x012DC600`.
///
/// One entry of a [`NamedRecord`]. Its three texts are named nowhere in the
/// class itself — the accessor at `0x012DD160` is the only place they are
/// named at all, and it calls them the parameter, its symbol and its unit.
/// See [`ParameterField`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TripleRecord {
    /// The three text fields.
    pub text: [String; 3],
    /// The three lists.
    pub lists: [Vec<String>; 3],
    /// The three flags.
    pub flags: [bool; 3],
}

impl TripleRecord {
    /// How many of each thing the record holds.
    pub const ARITY: usize = 3;

    /// Implements Ghidra function `FUN_012dc4a0` at `0x012DC4A0`.
    ///
    /// Starts an empty record.
    ///
    /// Every list is allocated at length one and its single entry cleared,
    /// rather than left unallocated — so a caller can write to any of them
    /// without checking first.
    #[must_use]
    pub fn new() -> Self {
        Self {
            text: Default::default(),
            lists: [
                vec![String::new()],
                vec![String::new()],
                vec![String::new()],
            ],
            flags: [false; 3],
        }
    }
}

#[cfg(test)]
#[path = "named_record_tests.rs"]
mod named_record_tests;

impl NamedRecord {
    /// The entries this record owns.
    #[must_use]
    pub fn entries(&self) -> &[TripleRecord] {
        &self.entries
    }

    /// Implements Ghidra function `FUN_012dc8a0` at `0x012DC8A0`.
    ///
    /// Adds one entry, built from everything it needs in a single call.
    ///
    /// Thirteen arguments rather than a built object: two texts, three lists
    /// each with its own length, three flags and a third text. Taking them
    /// together is what makes an entry impossible to add half-filled — there
    /// is no moment at which one exists with some of its lists set.
    ///
    /// The recovered code trims the owning list's capacity to its current
    /// count immediately before appending, which forces a reallocation on
    /// every single add rather than letting the capacity amortise. This port
    /// does not reproduce that — Rust's own growth does the amortising — but
    /// it is recorded because it is a real cost in the original and would
    /// look like an oversight rather than a choice if it were simply dropped.
    ///
    /// Returns the entry's position.
    pub fn add_entry(&mut self, entry: TripleRecord) -> usize {
        self.entries.push(entry);
        self.entries.len() - 1
    }
}

/// Which of an entry's three texts a lookup means.
///
/// Part of Ghidra function `FUN_012dd160` at `0x012DD160`.
///
/// These are the names the recovered accessor matches against, and they are
/// what identify a [`TripleRecord`]'s three texts: an entry describes one
/// parameter, by name, by symbol and by unit. Nothing else in the class says
/// so — the accessor is the only place the fields are named at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParameterField {
    /// The parameter itself.
    Parameter,
    /// The symbol it is written with.
    Symbol,
    /// The unit it is measured in.
    Unit,
}

impl ParameterField {
    /// Every field, in the order the accessor tests them.
    pub const ALL: [Self; 3] = [Self::Parameter, Self::Symbol, Self::Unit];

    /// The name the accessor matches against.
    #[must_use]
    pub const fn lookup_name(self) -> &'static str {
        match self {
            Self::Parameter => "PARAMETER_PARAM",
            Self::Symbol => "PARAMETER_SYMBOL",
            Self::Unit => "PARAMETER_UNIT",
        }
    }

    /// Which of the entry's three texts it is.
    #[must_use]
    pub const fn slot(self) -> usize {
        match self {
            Self::Parameter => 0,
            Self::Symbol => 1,
            Self::Unit => 2,
        }
    }

    /// Which field one name asks for, if any.
    ///
    /// Part of Ghidra function `FUN_012dd160` at `0x012DD160`.
    ///
    /// The comparison is exact — these names are written by the program
    /// rather than by a person, so there is nothing to be lenient about.
    #[must_use]
    pub fn from_lookup_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|field| field.lookup_name() == name)
    }
}

impl TripleRecord {
    /// One of this entry's three texts.
    #[must_use]
    pub fn field(&self, field: ParameterField) -> &str {
        &self.text[field.slot()]
    }
}

impl NamedRecord {
    /// Implements Ghidra function `FUN_012dd160` at `0x012DD160`.
    ///
    /// Looks up one field of one entry, by the entry's position and the
    /// field's name.
    ///
    /// Both ways of asking can fail and both fail the same way: an index past
    /// the end and a name the accessor does not know each yield nothing
    /// rather than an error. The caller's output is cleared before either is
    /// checked, so a failed lookup leaves an empty answer rather than
    /// whatever the caller was holding — which is what makes it safe to call
    /// without checking first.
    #[must_use]
    pub fn parameter_field(&self, index: usize, name: &str) -> String {
        let Some(entry) = self.entries.get(index) else {
            return String::new();
        };
        let Some(field) = ParameterField::from_lookup_name(name) else {
            return String::new();
        };
        entry.field(field).to_owned()
    }
}
