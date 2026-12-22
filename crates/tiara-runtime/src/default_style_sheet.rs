//! The style sheet the help viewer starts from.
//!
//! Every element the viewer knows how to draw gets its appearance from here,
//! built one rule at a time. What makes this worth recovering in full is not
//! the values — those are ordinary — but the shape: each new selector is made
//! by **copying** an existing rule rather than pointing at it, so the order
//! the rules are built in is the order they inherit in, and a later change
//! cannot reach back into an earlier selector.
//!
//! A rule is sixty-seven value cells in a row, each one able to hold a text, a
//! number or a colour ([`crate::variant_value`]). That is why one property can
//! be given a colour in one rule and a length in the next without anything
//! objecting, and it is why only some of the properties can be named at all:
//! a property used with three kinds of value in three rules does not say what
//! it is.

use crate::variant_value::CELL_SIZE;

/// How many value cells one rule holds.
///
/// Part of Ghidra function `FUN_00a529a0` at `0x00A529A0`, whose copy loop runs
/// exactly this many times — which is what makes the count certain rather than
/// inferred from the properties that happen to be used.
pub const PROPERTY_COUNT: u8 = 0x43;

/// Where the first value cell sits in a rule.
///
/// Part of Ghidra function `FUN_00a529a0` at `0x00A529A0`.
///
/// Everything before it is not a property: the owner, a name, and a flag byte
/// at `0x6c` that the style sheet sets directly.
pub const FIRST_PROPERTY_OFFSET: usize = 0x78;

/// Where the flag byte sits.
///
/// Part of Ghidra function `FUN_00a5d410` at `0x00A5D410`.
///
/// Twelve bytes before the first property, so it is not one of them and is not
/// carried by the copy that duplicates a rule — a derived selector loses it.
pub const RULE_FLAG_OFFSET: usize = 0x6C;

/// One property of a rule, by its place in the row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Property(pub u8);

impl Property {
    /// Which family the text is set in.
    pub const FONT_FAMILY: Self = Self(0);
    /// How large it is.
    pub const FONT_SIZE: Self = Self(1);
    /// Whether it leans.
    pub const FONT_STYLE: Self = Self(2);
    /// How heavy it is.
    pub const FONT_WEIGHT: Self = Self(3);
    /// Which edge it is aligned to.
    pub const TEXT_ALIGN: Self = Self(4);
    /// What line is drawn through or under it.
    pub const TEXT_DECORATION: Self = Self(5);
    /// What colour it is.
    pub const COLOUR: Self = Self(7);
    /// How it sits against the line.
    pub const VERTICAL_ALIGN: Self = Self(48);

    /// Where this property's cell sits in a rule.
    #[must_use]
    pub const fn offset(self) -> usize {
        FIRST_PROPERTY_OFFSET + (self.0 as usize) * CELL_SIZE
    }

    /// Whether this property exists at all.
    #[must_use]
    pub const fn is_real(self) -> bool {
        self.0 < PROPERTY_COUNT
    }
}

/// The properties that can be named from the values they are given.
///
/// Part of Ghidra function `FUN_00a5d410` at `0x00A5D410`.
///
/// These eight are named because every value any rule gives them is of one
/// kind and says the same thing — a family, a size, a weight. The rest are
/// left as numbers on purpose: a property given a colour in one rule, a count
/// in another and an em length in a third cannot be identified from its uses,
/// and guessing at it would be the one thing a recovered name must not do.
pub const NAMED_PROPERTIES: [(u8, &str); 8] = [
    (0, "font-family"),
    (1, "font-size"),
    (2, "font-style"),
    (3, "font-weight"),
    (4, "text-align"),
    (5, "text-decoration"),
    (7, "colour"),
    (48, "vertical-align"),
];

/// Implements part of Ghidra function `FUN_00a5d410` at `0x00A5D410`.
///
/// What one property is called, where it can be called anything.
#[must_use]
pub fn property_name(property: Property) -> Option<&'static str> {
    NAMED_PROPERTIES
        .iter()
        .find(|(at, _)| *at == property.0)
        .map(|(_, name)| *name)
}

/// The two pairs of properties the sheet keeps together.
///
/// Part of Ghidra function `FUN_00a5d410` at `0x00A5D410`.
///
/// Each pair is set from one caller value in the first rule, and the first pair
/// is set by copying one cell into the other in the headings — so they are not
/// merely given equal values, they are made equal. [`PAIRS_BROKEN_AT`] is the
/// one rule where that stops being true.
pub const PROPERTY_PAIRS: [(u8, u8); 2] = [(18, 20), (19, 21)];

/// The one rule that gives a pair two different values.
///
/// Part of Ghidra function `FUN_00a5d410` at `0x00A5D410`.
///
/// The last of the seven marker rules. It gives the first pair a colour and a
/// small number — so the pair differs there not only in value but in kind,
/// which is the strongest evidence in the routine that the two cells are
/// genuinely separate properties and not one value stored twice.
pub const PAIRS_BROKEN_AT: u8 = 6;

/// A selector, as far as it survived.
///
/// Part of Ghidra function `FUN_00a5d410` at `0x00A5D410`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selector {
    /// One that survived as a typed string.
    Named(&'static str),
    /// One that did not, recorded by where its text sits.
    Unrecovered(u32),
    /// One read from a table of pointers, recorded by the table and the place
    /// in it.
    FromTable {
        /// Where the table sits.
        table: u32,
        /// Which entry.
        at: u8,
    },
}

/// A value as a rule is given it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Declared {
    /// A text that survived.
    Text(&'static str),
    /// A text that did not, recorded by where it sits.
    Unrecovered(u32),
    /// A thirty-two bit value stored under a kind.
    ///
    /// The kind is passed straight through to the cell, negative values and
    /// all — see [`crate::variant_value::code_for_kind`].
    Value(u32, i8),
}

/// The kind the sheet uses for nearly every value it stores.
///
/// Part of Ghidra function `FUN_00a5d410` at `0x00A5D410`.
///
/// Negative, and nothing between here and the cell checks it, so it reads in
/// front of the table of type codes. Whatever is there is what the whole
/// default style sheet is stored as.
pub const USUAL_KIND: i8 = -4;

/// The kind used for plain counts.
///
/// Part of Ghidra function `FUN_00a5d410` at `0x00A5D410`.
pub const COUNT_KIND: i8 = 1;

/// The kind used once, for one property of one rule.
///
/// Part of Ghidra function `FUN_00a5d410` at `0x00A5D410`.
pub const THIRD_KIND: i8 = 2;

/// How many headings the sheet defines.
///
/// Part of Ghidra function `FUN_00a5d410` at `0x00A5D410`.
pub const HEADING_LEVELS: u8 = 6;

/// How many marker rules it defines.
///
/// Part of Ghidra function `FUN_00a5d410` at `0x00A5D410`.
pub const MARKER_RULES: u8 = 7;

/// Implements part of Ghidra function `FUN_00a5d410` at `0x00A5D410`.
///
/// How large one heading is set.
///
/// Three of the six levels are named outright and the other three share one
/// value — so headings four, five and six are all the same size, and only the
/// spacing tells them apart.
#[must_use]
pub const fn heading_font_size(level: u8) -> Declared {
    match level {
        1 => Declared::Unrecovered(0x00A5_E994),
        2 => Declared::Text("1.5em"),
        3 => Declared::Text("1.17em"),
        _ => Declared::Unrecovered(0x00A5_E9C0),
    }
}

/// Implements part of Ghidra function `FUN_00a5d410` at `0x00A5D410`.
///
/// How much room one heading is given above it.
///
/// The complement of the sizes: the three levels that share a size are given
/// distinct spacings, and the three with distinct sizes share one spacing —
/// which is a plain number rather than a length, so the two halves of the six
/// are not even measured in the same thing.
#[must_use]
pub const fn heading_spacing(level: u8) -> Declared {
    match level {
        4 => Declared::Text("1.67em"),
        5 => Declared::Text("1.5em"),
        6 => Declared::Text("1.12em"),
        _ => Declared::Value(0x13, COUNT_KIND),
    }
}

/// What the sheet is given to start from.
///
/// Part of Ghidra function `FUN_00a5d410` at `0x00A5D410`.
#[derive(Debug, Clone)]
pub struct PageDefaults {
    /// The family ordinary text is set in.
    pub proportional_family: String,
    /// The family fixed-width text is set in.
    pub fixed_family: String,
    /// How large ordinary text is, in points.
    pub point_size: i32,
    /// What colour text is.
    pub text_colour: u32,
    /// What colour a link is.
    pub link_colour: u32,
    /// What colour a link already followed is.
    pub visited_colour: u32,
    /// What colour a link under the pointer is.
    pub hover_colour: u32,
    /// Whether links are underlined.
    pub underline_links: bool,
    /// The caller's value for the first property pair.
    pub paired_18_20: u32,
    /// The caller's value for the second.
    pub paired_19_21: u32,
    /// The bits every link colour is given whether the caller wants them or
    /// not.
    ///
    /// Read from a global and combined into all three link colours, so a
    /// caller choosing those colours does not fully choose them.
    pub colour_floor: u32,
    /// Whether the viewer is in its forgiving mode.
    pub quirks: bool,
    /// Whether text entry boxes are forced to the wide-coverage family.
    ///
    /// Read from a global, not from the caller.
    pub wide_font_fallback: bool,
    /// A further value handed to a routine of its own.
    pub extra: u32,
    /// The flag byte written directly into the first rule.
    pub flag: u8,
}

/// What building the sheet needs.
///
/// Part of Ghidra function `FUN_00a5d410` at `0x00A5D410`.
pub trait StyleSheetHost {
    /// How a rule is referred to while it is being built.
    type Rule: Copy;

    /// A new rule, told which mode the viewer is in.
    fn new_rule(&mut self, quirks: bool) -> Self::Rule;

    /// A new rule by the other constructor, which is not told the mode.
    ///
    /// Used twice, for the two rules whose appearance does not depend on it.
    fn new_rule_without_the_mode(&mut self) -> Self::Rule;

    /// Gives one property a text.
    fn set_text(&mut self, rule: Self::Rule, property: Property, text: &str);

    /// Gives one property a value under a kind.
    fn set_value(&mut self, rule: Self::Rule, property: Property, value: u32, kind: i8);

    /// Gives one property a size as a floating value.
    fn set_size(&mut self, rule: Self::Rule, property: Property, points: f64);

    /// Copies one property of a rule into another of the same rule.
    fn copy_property(&mut self, rule: Self::Rule, to: Property, from: Property);

    /// Writes the sheet's own name into the first rule.
    fn set_sheet_name(&mut self, rule: Self::Rule, name: &str);

    /// Hands the first rule the caller's further value.
    fn apply_extra(&mut self, rule: Self::Rule, extra: u32);

    /// Writes the flag byte, which sits outside the properties.
    fn set_rule_flag(&mut self, rule: Self::Rule, flag: u8);

    /// Registers a rule under a selector.
    fn register(&mut self, selector: Selector, rule: Self::Rule);

    /// Registers a **copy** of a rule under another selector, and answers the
    /// copy.
    ///
    /// Implements Ghidra function `FUN_00a5d220` at `0x00A5D220`, which makes a
    /// new rule, copies the given one into it, and registers that. The copy is
    /// what every further change then lands on, so deriving twice from one
    /// rule gives two rules that cannot affect each other.
    fn derive(&mut self, selector: Selector, from: Self::Rule) -> Self::Rule;

    /// Clears whatever the sheet held before.
    fn reset(&mut self);

    /// Remembers the size ordinary text is set at.
    fn remember_point_size(&mut self, points: f64);

    /// Remembers which rule is the default one.
    fn remember_default(&mut self, rule: Self::Rule);
}

/// Implements Ghidra function `FUN_00a5d410` at `0x00A5D410`.
///
/// Builds the whole default style sheet.
///
/// The rules go in in a fixed order and nothing is conditional on what came
/// before except the viewer's mode, which forks the sheet twice — once to add
/// three rules that only the forgiving mode has, and once over where table
/// headings get their weight from. Both branches end with table headings bold,
/// but by different routes and carrying different other properties, so the two
/// modes do not differ only in the rules they add.
///
/// Answers how many selectors were registered.
#[allow(clippy::too_many_lines)] // The sheet is this long; splitting it would
// only hide the order, which is the part worth having.
pub fn build_default_style_sheet<Host: StyleSheetHost>(
    host: &mut Host,
    page: &PageDefaults,
) -> usize {
    let mut registered = 0usize;
    host.reset();
    host.remember_point_size(f64::from(page.point_size));

    // The rule everything else is measured against.
    let base = host.new_rule(page.quirks);
    host.set_sheet_name(base, &page.proportional_family);
    host.set_text(base, Property::FONT_FAMILY, &page.proportional_family);
    host.set_value(
        base,
        Property::FONT_SIZE,
        u32::try_from(page.point_size).unwrap_or(0),
        USUAL_KIND,
    );
    host.set_text(base, Property::FONT_STYLE, "none");
    host.set_text(base, Property::FONT_WEIGHT, "normal");
    host.set_text(base, Property::TEXT_ALIGN, "left");
    host.set_text(base, Property::TEXT_DECORATION, "none");
    host.set_value(base, Property(59), 0, COUNT_KIND);
    host.set_text(base, Property(60), "normal");
    // Out of order, and the last property of the rule: appended to the class
    // after the others, and put here because this is where it belongs by
    // meaning rather than by layout.
    host.set_text(base, Property(66), "normal");
    host.set_text(base, Property(61), "normal");
    host.set_value(base, Property::COLOUR, page.text_colour, USUAL_KIND);
    host.set_value(base, Property(18), page.paired_18_20, USUAL_KIND);
    host.set_value(base, Property(20), page.paired_18_20, USUAL_KIND);
    host.set_value(base, Property(21), page.paired_19_21, USUAL_KIND);
    host.set_value(base, Property(19), page.paired_19_21, USUAL_KIND);
    host.set_value(base, Property(46), 2, COUNT_KIND);
    host.set_value(base, Property(6), 0, COUNT_KIND);
    host.set_value(base, Property(17), 0, COUNT_KIND);
    host.apply_extra(base, page.extra);
    host.set_rule_flag(base, page.flag);
    host.register(Selector::Named("default"), base);
    registered += 1;
    host.remember_default(base);

    registered += register_quirks_table_rules(host, page);

    // The three link states. Each colour is combined with a global before
    // being stored, so none of them is only what the caller asked for.
    let link = host.new_rule(page.quirks);
    host.set_value(
        link,
        Property::COLOUR,
        page.link_colour | page.colour_floor,
        USUAL_KIND,
    );
    host.set_text(link, Property::TEXT_DECORATION, link_decoration(page));
    host.register(Selector::Named("::link"), link);

    let visited = host.new_rule(page.quirks);
    host.set_value(
        visited,
        Property::COLOUR,
        page.visited_colour | page.colour_floor,
        USUAL_KIND,
    );
    host.register(Selector::Named("::visited"), visited);

    let hover = host.new_rule(page.quirks);
    host.set_value(
        hover,
        Property::COLOUR,
        page.hover_colour | page.colour_floor,
        USUAL_KIND,
    );
    host.register(Selector::Named("::hover"), hover);

    // Registered with nothing set on it at all, so it inherits everything.
    let nothing = host.new_rule(page.quirks);
    host.register(Selector::Named("null"), nothing);
    registered += 4;

    // Fixed-width text, at five sixths of the ordinary size.
    let fixed = host.new_rule(page.quirks);
    host.set_text(fixed, Property::FONT_FAMILY, &page.fixed_family);
    host.set_size(
        fixed,
        Property::FONT_SIZE,
        f64::from(page.point_size) * 10.0 / 12.0,
    );
    host.set_text(fixed, Property::FONT_STYLE, "none");
    host.set_text(fixed, Property::FONT_WEIGHT, "normal");
    host.set_text(fixed, Property::TEXT_DECORATION, "none");
    host.set_text(fixed, Property(66), "");
    host.register(Selector::Unrecovered(0x00A5_E5F8), fixed);

    let tinted = host.new_rule(page.quirks);
    host.set_value(tinted, Property(18), 0xFF43_92A2, USUAL_KIND);
    host.set_value(tinted, Property(20), 0xFF43_92A2, USUAL_KIND);
    host.register(Selector::Unrecovered(0x00A5_E60C), tinted);

    let plain = host.new_rule(page.quirks);
    host.set_value(plain, Property(18), 0, COUNT_KIND);
    host.register(Selector::Named("p 11pre"), plain);
    registered += 3;

    // Seven marker rules, whose selectors come from a table of pointers. The
    // first four share one appearance and the last three each have their own.
    registered += register_marker_rules(host, page);

    // Fixed-width inline text, and three more selectors copied from it.
    let code = host.new_rule(page.quirks);
    host.set_text(code, Property::FONT_FAMILY, &page.fixed_family);
    host.set_text(code, Property::FONT_SIZE, "0.83em");
    host.register(Selector::Named("code"), code);
    host.derive(Selector::Unrecovered(0x00A5_E684), code);
    host.derive(Selector::Unrecovered(0x00A5_E698), code);
    host.derive(Selector::Named("samp"), code);
    registered += 4;

    // Bold, and what is copied from it.
    let bold = host.new_rule(page.quirks);
    host.set_text(bold, Property::FONT_WEIGHT, "bold");
    host.register(Selector::Unrecovered(0x00A5_E6C4), bold);
    host.derive(Selector::Named("strong"), bold);
    registered += 2;

    registered += register_strict_table_rules(host, page, bold);

    // Raised and lowered text: the same size, opposite alignments.
    let raised = host.new_rule(page.quirks);
    host.set_text(raised, Property::FONT_SIZE, "0.83em");
    host.set_text(raised, Property::VERTICAL_ALIGN, "super");
    host.register(Selector::Unrecovered(0x00A5_E708), raised);

    let lowered = host.new_rule(page.quirks);
    host.set_text(lowered, Property::FONT_SIZE, "0.83em");
    host.set_text(lowered, Property::VERTICAL_ALIGN, "");
    host.register(Selector::Unrecovered(0x00A5_E71C), lowered);

    let larger = host.new_rule(page.quirks);
    host.set_text(larger, Property::FONT_SIZE, "1.17em");
    host.register(Selector::Unrecovered(0x00A5_E74C), larger);

    let smaller = host.new_rule(page.quirks);
    host.set_text(smaller, Property::FONT_SIZE, "0.83em");
    host.register(Selector::Named("small"), smaller);
    registered += 4;

    // Leaning text, and the five selectors copied from it.
    let leaning = host.new_rule(page.quirks);
    host.set_text(leaning, Property::FONT_STYLE, "italic");
    host.register(Selector::Unrecovered(0x00A5_E794), leaning);
    host.derive(Selector::Unrecovered(0x00A5_E7A4), leaning);
    host.derive(Selector::Named("cite"), leaning);
    host.derive(Selector::Unrecovered(0x00A5_E7D0), leaning);
    host.derive(Selector::Unrecovered(0x00A5_E7E4), leaning);
    host.derive(Selector::Named("address"), leaning);
    registered += 6;

    let underlined = host.new_rule(page.quirks);
    host.set_text(underlined, Property::TEXT_DECORATION, "underline");
    host.register(Selector::Unrecovered(0x00A5_E814), underlined);
    host.derive(Selector::Unrecovered(0x00A5_E824), underlined);
    registered += 2;

    let struck = host.new_rule(page.quirks);
    host.set_text(struck, Property::TEXT_DECORATION, "line-through");
    host.register(Selector::Unrecovered(0x00A5_E860), struck);
    host.derive(Selector::Named("strike"), struck);
    host.derive(Selector::Unrecovered(0x00A5_E88C), struck);
    registered += 3;

    let centred = host.new_rule(page.quirks);
    host.set_text(centred, Property::TEXT_ALIGN, "center");
    host.register(Selector::Named("center"), centred);
    host.derive(Selector::Named("caption"), centred);
    registered += 2;

    // Form controls, which are given a fixed family and a fixed size rather
    // than the caller's — so they do not follow the page.
    let control = host.new_rule(page.quirks);
    host.set_text(control, Property::FONT_FAMILY, "Arial Unicode MS, Arial");
    host.set_text(control, Property::FONT_SIZE, "10pt");
    host.set_text(control, Property::FONT_STYLE, "none");
    host.set_text(control, Property::FONT_WEIGHT, "normal");
    host.set_text(control, Property::TEXT_ALIGN, "left");
    host.set_text(control, Property::TEXT_DECORATION, "none");
    host.set_value(control, Property::COLOUR, page.text_colour, USUAL_KIND);
    host.register(Selector::Named("input"), control);
    host.derive(Selector::Named("select"), control);
    let text_box = host.derive(Selector::Named("textarea"), control);
    // And then the last of the three has its family put back, either to the
    // page's or to the wide one, depending on a global — so of the three
    // controls only this one can follow the page at all.
    host.set_text(text_box, Property::FONT_FAMILY, text_box_family(page));
    registered += 3;

    let rule_off = host.new_rule(page.quirks);
    host.set_value(rule_off, Property(21), 0, COUNT_KIND);
    host.set_value(rule_off, Property(19), 0, COUNT_KIND);
    host.set_value(rule_off, Property(18), 10, COUNT_KIND);
    host.set_value(rule_off, Property(20), 10, COUNT_KIND);
    host.register(Selector::Unrecovered(0x00A5_E980), rule_off);
    registered += 1;

    // The six headings.
    registered += register_heading_rules(host, page);

    // The second rule built without regard to the mode.
    let marked = host.new_rule_without_the_mode();
    host.set_text(marked, Property::FONT_STYLE, "none");
    host.set_value(marked, Property(8), 0xFFFF, THIRD_KIND);
    host.set_value(marked, Property::COLOUR, 0, COUNT_KIND);
    host.register(Selector::Named("mark"), marked);

    let abbreviated = host.new_rule(page.quirks);
    host.set_text(abbreviated, Property(36), "dotted");
    host.set_text(abbreviated, Property(28), "");
    host.register(Selector::Named("abbr"), abbreviated);
    host.derive(Selector::Named("acronym"), abbreviated);
    registered += 3;

    registered
}

fn register_quirks_table_rules<Host: StyleSheetHost>(
    host: &mut Host,
    page: &PageDefaults,
) -> usize {
    if !page.quirks {
        return 0;
    }

    let loose = host.new_rule(page.quirks);
    host.set_size(loose, Property::FONT_SIZE, f64::from(page.point_size));
    host.set_text(loose, Property::FONT_STYLE, "none");
    host.set_text(loose, Property::FONT_WEIGHT, "normal");
    host.set_value(loose, Property::COLOUR, page.text_colour, USUAL_KIND);
    host.register(Selector::Unrecovered(0x00A5_E510), loose);
    let table = host.derive(Selector::Named("table"), loose);
    let heading = host.derive(Selector::Unrecovered(0x00A5_E53C), table);
    host.set_text(heading, Property::FONT_WEIGHT, "bold");
    3
}

const fn link_decoration(page: &PageDefaults) -> &'static str {
    if page.underline_links {
        "underline"
    } else {
        "none"
    }
}

fn register_marker_rules<Host: StyleSheetHost>(host: &mut Host, page: &PageDefaults) -> usize {
    for at in 0..MARKER_RULES {
        let marker = host.new_rule(page.quirks);
        set_marker_properties(host, marker, at);
        host.register(
            Selector::FromTable {
                table: 0x01E7_5998,
                at,
            },
            marker,
        );
    }
    usize::from(MARKER_RULES)
}

fn set_marker_properties<Host: StyleSheetHost>(host: &mut Host, marker: Host::Rule, at: u8) {
    match at {
        0..=3 => {
            host.set_text(marker, Property(51), "blank");
            host.set_value(marker, Property(18), 0xFF43_92A2, USUAL_KIND);
            host.set_value(marker, Property(20), 0xFF43_92A2, USUAL_KIND);
            host.set_value(marker, Property(21), 0xFF43_9EB2, USUAL_KIND);
            host.set_value(marker, Property(25), 0x28, COUNT_KIND);
        }
        4 => {
            host.set_text(marker, Property(51), "none");
            host.set_value(marker, Property(21), 0, COUNT_KIND);
            host.set_value(marker, Property(18), 0, COUNT_KIND);
            host.set_value(marker, Property(20), 0, COUNT_KIND);
            host.set_value(marker, Property(21), 0, COUNT_KIND);
        }
        5 => {
            host.set_value(marker, Property(18), 0, COUNT_KIND);
            host.set_value(marker, Property(20), 0, COUNT_KIND);
            host.set_value(marker, Property(21), 0x28, COUNT_KIND);
        }
        _ => {
            host.set_value(marker, Property(18), 0xFF43_92A2, USUAL_KIND);
            host.set_value(marker, Property(20), 0xE, COUNT_KIND);
            host.set_value(marker, Property(21), 0x28, COUNT_KIND);
        }
    }
}

fn register_strict_table_rules<Host: StyleSheetHost>(
    host: &mut Host,
    page: &PageDefaults,
    bold: Host::Rule,
) -> usize {
    if page.quirks {
        return 0;
    }

    host.derive(Selector::Unrecovered(0x00A5_E53C), bold);
    let table = host.new_rule_without_the_mode();
    host.set_text(table, Property::TEXT_ALIGN, "none");
    host.register(Selector::Named("table"), table);
    2
}

fn text_box_family(page: &PageDefaults) -> &str {
    if page.wide_font_fallback {
        "Arial Unicode MS, Arial"
    } else {
        &page.fixed_family
    }
}

fn register_heading_rules<Host: StyleSheetHost>(host: &mut Host, page: &PageDefaults) -> usize {
    for level in 1..=HEADING_LEVELS {
        let heading = host.new_rule(page.quirks);
        set_declared_property(host, heading, Property::FONT_SIZE, heading_font_size(level));
        set_declared_property(host, heading, Property(18), heading_spacing(level));
        host.copy_property(heading, Property(20), Property(18));
        host.set_text(heading, Property::FONT_WEIGHT, "bolder");
        host.register(Selector::Named("h"), heading);
    }
    usize::from(HEADING_LEVELS)
}

fn set_declared_property<Host: StyleSheetHost>(
    host: &mut Host,
    rule: Host::Rule,
    property: Property,
    declaration: Declared,
) {
    match declaration {
        Declared::Text(text) => host.set_text(rule, property, text),
        Declared::Unrecovered(_) => host.set_text(rule, property, ""),
        Declared::Value(value, kind) => host.set_value(rule, property, value, kind),
    }
}

#[cfg(test)]
#[path = "default_style_sheet_tests.rs"]
mod default_style_sheet_tests;
