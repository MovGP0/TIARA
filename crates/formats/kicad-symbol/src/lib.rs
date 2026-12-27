//! Import schematic library definitions without consulting external paths.
#![forbid(unsafe_code)]
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Error, Result},
};
use tiara_format_ports::{Import, ImportMapper};
use tiara_kicad_sexpr::{Node, invalid, parse};
use tiara_parts::{Component, Field, PinFunction, Simulation, Terminal};

mod bonds;
pub mod codec;
pub mod dcm;
mod drawing;
mod edit;
mod fields;
mod footprint_filters;
pub use footprint_filters::FootprintFilters;
pub mod legacy;
pub mod simulation;
mod stream;
use codec::{Definition, SymbolLibrary};
pub struct Symbols;
pub struct SymbolMapper;

const EXPANSION_LIMIT: usize = 128 * 1024 * 1024;

impl Import<Vec<Component>> for Symbols {
    type Error = Error;
    fn import(&self, bytes: &[u8]) -> Result<Vec<Component>> {
        let root = parse(bytes, "kicad_symbol_lib")?;
        let record = SymbolLibrary::read(&root)?;
        SymbolMapper.to_model(&record)
    }
}

impl Symbols {
    /// Import the contents of one unpacked library in file order.
    /// # Errors
    /// All definitions must be unique and resolve within the selected folder.
    pub fn import_folder(files: &[Vec<u8>]) -> Result<Vec<Component>> {
        let mut components = Vec::new();
        Self::visit_folder_definitions(files, &mut |component, _, _| {
            components.push(component);
            Ok(())
        })
        .map_err(invalid)?;
        Ok(components)
    }
}
impl ImportMapper<SymbolLibrary<'_>, Vec<Component>> for SymbolMapper {
    type Error = Error;
    fn to_model(&self, record: &SymbolLibrary<'_>) -> Result<Vec<Component>> {
        self.to_model(std::slice::from_ref(record))
    }
}
impl ImportMapper<[SymbolLibrary<'_>], Vec<Component>> for SymbolMapper {
    type Error = Error;
    fn to_model(&self, records: &[SymbolLibrary<'_>]) -> Result<Vec<Component>> {
        let entries = || records.iter().flat_map(|record| &record.symbols);
        let mut definitions = BTreeMap::new();
        for entry in entries() {
            let name = entry.name;
            if name.is_empty() || definitions.insert(name, entry).is_some() {
                return Err(invalid(format!("Missing or duplicate symbol name {name}")));
            }
        }
        let mut budget = EXPANSION_LIMIT;
        entries()
            .map(|entry| resolve(entry, &definitions, &mut budget))
            .collect()
    }
}

// Both the file index and the in-memory mapper resolve forward references
// base-first. Each index has exactly one record per name.
fn base_first<'a, T>(
    mut current: &'a T,
    links: impl Fn(&'a T) -> (&'a str, Option<&'a str>),
    find: impl Fn(&str) -> Option<&'a T>,
) -> Result<impl Iterator<Item = &'a T>> {
    let mut chain: Vec<&T> = Vec::new();
    loop {
        let (name, base) = links(current);
        if chain.len() >= 64 || chain.iter().any(|&r| std::ptr::eq(r, current)) {
            return Err(invalid(format!("Circular or deep inheritance for {name}")));
        }
        chain.push(current);
        let Some(base) = base else {
            return Ok(chain.into_iter().rev());
        };
        current = find(base).ok_or_else(|| invalid(format!("Unknown base symbol {base}")))?;
    }
}

fn resolve<'a, 'r>(
    entry: &'a Definition<'r>,
    definitions: &BTreeMap<&str, &'a Definition<'r>>,
    budget: &mut usize,
) -> Result<Component> {
    let chain = base_first(
        entry,
        |d| (d.name, d.extends),
        |base| definitions.get(base).copied(),
    )?;
    let mut component = empty_symbol(entry.name);
    for node in chain {
        apply_definition(&mut component, node, budget)?;
    }
    finish(component, budget)
}

fn empty_symbol(name: &str) -> Component {
    Component {
        name: name.into(),
        power: None,
        bonds: Vec::new(),
        package_bonds: Vec::new(),
        fields: vec![],
        pins: vec![],
        body_styles: vec![],
        artwork: tiara_parts::drawing::Artwork::default(),
        simulation: None,
        include_in_bom: true,
        on_board: true,
        exclude_from_sim: false,
    }
}

fn apply_definition(
    component: &mut Component,
    node: &Definition<'_>,
    budget: &mut usize,
) -> Result<()> {
    if let Some(power) = node.raw.child("power") {
        component.power = Some(codec::power_scope(power)?);
    }
    component.include_in_bom = node.raw.flag("in_bom", component.include_in_bom)?;
    component.on_board = node.raw.flag("on_board", component.on_board)?;
    component.exclude_from_sim = node
        .raw
        .flag("exclude_from_sim", component.exclude_from_sim)?;
    for p in &node.properties {
        let (key, value) = (p.key, p.value);
        charge(budget, 64 + key.len() + value.len())?;
        if let Some(field) = component.fields.iter_mut().find(|f| f.name == key) {
            field.value = value.into();
        } else {
            if component.fields.len() >= 4096 {
                return Err(invalid("Too many symbol properties"));
            }
            component.fields.push(Field {
                name: key.into(),
                value: value.into(),
            });
        }
    }
    if let Some(styles) = &node.body_styles {
        component.body_styles = match styles {
            codec::BodyStyles::DeMorgan => vec!["Standard".into(), "Alternate".into()],
            codec::BodyStyles::Named(names) => {
                charge(budget, names.iter().map(|name| name.len() + 32).sum())?;
                names.iter().map(|s| (*s).to_owned()).collect()
            }
        };
    }
    drawing::settings(node.raw, &mut component.artwork)?;
    for unit in &node.units {
        drawing::graphics(unit, &mut component.artwork, budget)?;
        for pin in unit.raw.children("pin") {
            add_terminals(&mut component.pins, pin, unit.number, unit.style, budget)?;
        }
    }
    for pin in node.raw.children("pin") {
        add_terminals(&mut component.pins, pin, 0, 0, budget)?;
    }
    Ok(())
}

fn finish(mut component: Component, budget: &mut usize) -> Result<Component> {
    let highest = component
        .pins
        .iter()
        .map(|p| p.style)
        .chain(component.artwork.graphics.iter().map(|g| g.style))
        .max()
        .unwrap_or_default();
    if component.body_styles.is_empty() {
        // KiCad 9 and earlier signal an alternate by its numeric suffix.
        component.body_styles.push("Standard".into());
        if highest == 2 {
            component.body_styles.push("Alternate".into());
        }
    }
    if usize::from(highest) > component.body_styles.len() {
        return Err(invalid("Undeclared symbol body style"));
    }
    fields::expand(&mut component, budget)?;
    component.bonds = bonds::map(&component, budget)?;
    component.package_bonds = bonds::package(&component, budget)?;
    component.simulation = simulation(&component);
    Ok(component)
}

fn charge(budget: &mut usize, n: usize) -> Result<()> {
    *budget = budget
        .checked_sub(n)
        .ok_or_else(|| invalid("Expanded symbol library too large"))?;
    Ok(())
}
fn pin_functions(pin: &Node, budget: &mut usize) -> Result<Vec<PinFunction>> {
    let mut choices = Vec::new();
    for raw in pin.children("alternate") {
        let alt = codec::Alternate::read(raw)?;
        if choices.is_empty() {
            let name = pin.need("name")?.require(1)?;
            let electrical = pin.require(1)?;
            let shape = pin.require(2)?;
            charge(budget, 96 + name.len() + electrical.len() + shape.len())?;
            choices.push(PinFunction {
                name: name.into(),
                electrical: electrical.into(),
                shape: shape.into(),
            });
        }
        if choices.len() > 256 || alt.name.trim().is_empty() {
            return Err(invalid("Invalid or excessive alternate pin functions"));
        }
        charge(
            budget,
            96 + alt.name.len() + alt.electrical.len() + alt.shape.len(),
        )?;
        choices.push(PinFunction {
            name: alt.name.into(),
            electrical: alt.electrical.into(),
            shape: alt.shape.into(),
        });
    }
    if !choices.iter().all(PinFunction::valid) {
        return Err(invalid(
            "Invalid pin function name, electrical type or shape",
        ));
    }
    Ok(choices)
}

fn add_terminals(
    pins: &mut Vec<Terminal>,
    pin: &Node,
    unit: u16,
    style: u16,
    budget: &mut usize,
) -> Result<()> {
    let at = pin.need("at")?;
    let number = pin.need("number")?.require(1)?;
    let name = pin.need("name")?.require(1)?;
    let electrical = pin.require(1)?;
    let shape = pin.require(2)?;
    charge(
        budget,
        192 + number.len() + name.len() + electrical.len() + shape.len(),
    )?;
    let length_mm = pin.need("length")?.number(1)?;
    if length_mm < 0.0 {
        return Err(invalid("Negative pin length"));
    }
    let mut primary = Terminal {
        number: number.into(),
        show_stack_numbers: false,
        functions: pin_functions(pin, budget)?,
        function: 0,
        name: name.into(),
        electrical: electrical.into(),
        shape: shape.into(),
        hidden: pin.flag("hide", false)?,
        position_nm: drawing::point(at)?,
        angle: match at.require(3)? {
            "0" | "0.0" => 0,
            "90" | "90.0" => 90,
            "180" | "180.0" => 180,
            "270" | "270.0" => 270,
            _ => return Err(invalid("Expected a cardinal pin direction")),
        },
        length_nm: drawing::nm(length_mm)?,
        name_size_nm: drawing::pin_size(pin.need("name")?)?,
        number_size_nm: drawing::pin_size(pin.need("number")?)?,
        unit,
        style,
    };
    let Some(numbers) = codec::stack_numbers(number)? else {
        pins.push(primary);
        return Ok(());
    };
    let mut numbers = numbers.into_iter();
    primary.number = numbers.next().ok_or_else(|| invalid("Empty pin stack"))?;
    // A hidden power input names a rail on every pad. It has no visible
    // anchor and must never acquire a passive pin at its source coordinates.
    let implicit_supply = primary.hidden && electrical == "power_in";
    primary.show_stack_numbers = !implicit_supply && numbers.len() > 0;
    pins.push(primary.clone());
    // Normalize to the same representation as an exploded stack. A group of
    // unconnected pads must stay electrically independent, even when hidden.
    primary.show_stack_numbers = false;
    primary.functions = Vec::new();
    if electrical != "no_connect" && !implicit_supply {
        primary.hidden = true;
        "passive".clone_into(&mut primary.electrical);
    }
    for pad in numbers {
        charge(
            budget,
            192 + pad.len() + name.len() + primary.electrical.len() + shape.len(),
        )?;
        let mut alias = primary.clone();
        alias.number = pad;
        pins.push(alias);
    }
    Ok(())
}

/// Resolve the current field values, including overrides from a parts database.
#[must_use]
pub fn simulation(c: &Component) -> Option<Simulation> {
    let field = |modern, legacy| {
        let value = c.field(modern);
        if value.is_empty() {
            c.field(legacy).to_owned()
        } else {
            value.to_owned()
        }
    };
    let sim = Simulation {
        device: if c.field("Sim.Device").is_empty()
            && c.field("Spice_Primitive").trim().eq_ignore_ascii_case("X")
        {
            "SUBCKT".into()
        } else {
            field("Sim.Device", "Spice_Primitive")
        },
        kind: c.field("Sim.Type").into(),
        library: field("Sim.Library", "Spice_Lib_File"),
        model: field("Sim.Name", "Spice_Model"),
        parameters: c.field("Sim.Params").into(),
        pins: field("Sim.Pins", "Spice_Node_Sequence"),
    };
    (sim != Simulation::default()).then_some(sim)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resolves_aliases_and_rejects_conflicts_across_folder_members() -> Result<()> {
        let derived = br#"(kicad_symbol_lib(version 20260101)(symbol "A"(extends "B")))"#.to_vec();
        let base =
            br#"(kicad_symbol_lib(version 20240501)(symbol "B"(property "MPN" "part")))"#.to_vec();
        let cycle = br#"(kicad_symbol_lib(version 20260101)(symbol "B"(extends "A")))"#.to_vec();
        let symbols = Symbols::import_folder(&[derived.clone(), base.clone()])?;
        assert_eq!(symbols[0].name, "A");
        assert_eq!(symbols[0].field("MPN"), "part");
        assert!(Symbols::import_folder(&[derived, cycle]).is_err());
        assert!(Symbols::import_folder(&[base.clone(), base]).is_err());
        Ok(())
    }

    #[test]
    fn resolves_forward_derivation_and_preserves_simulation_and_units() -> Result<()> {
        let parts=Symbols.import(br#"(kicad_symbol_lib (version 20241209)
          (symbol "Variant" (extends "Base") (property "Value" "Derived") (property "MPN" "ABC")
            (property "Sim.Library" "models.lib") (property "Sim.Pins" "1=D 2=G 3=S"))
          (symbol "Base" (in_bom no) (property "Value" "Original") (property "Sim.Device" "M")
            (symbol "Base_0_1" (pin power_in line (at 0 1.27 90) (length 2.54) hide (name "V") (number "A1")))
            (symbol "Base_2_1" (pin input line (at -5 0 0) (length 1) (name "In") (number "2")))))"#)?;
        let c = &parts[0];
        assert_eq!(c.field("Value"), "Derived");
        assert_eq!(parts[1].field("Value"), "Original");
        assert_eq!(c.field("MPN"), "ABC");
        assert!(!c.include_in_bom && c.pins[0].hidden);
        assert_eq!(c.pins[0].number, "A1");
        assert_eq!((c.pins[1].unit, c.pins[1].style), (2, 1));
        let sim = c
            .simulation
            .as_ref()
            .ok_or_else(|| invalid("missing model"))?;
        assert_eq!((&*sim.device, &*sim.pins), ("M", "1=D 2=G 3=S"));
        Ok(())
    }
    #[test]
    fn inherited_stack_expands_without_connecting_unused_pads() -> Result<()> {
        let parts = Symbols.import(br#"(kicad_symbol_lib(version 20251024)
            (symbol "Variant"(extends "Supply"))
            (symbol "Supply"(symbol "Supply_2_1"
                (pin power_in line(at 0 2.54 270)(length 2.54)(name "VDD")(number "[A1-A3,5,07]"))
                (pin no_connect line(at 0 0 0)(length 0)(hide yes)(name "NC")(number "[9,10]")))))"#)?;
        let pins = &parts[0].pins;
        assert_eq!(*pins, parts[1].pins);
        assert_eq!(
            pins.iter().map(|p| p.number.as_str()).collect::<Vec<_>>(),
            ["A1", "A2", "A3", "5", "07", "9", "10"]
        );
        assert!(pins[0].show_stack_numbers && !pins[0].hidden);
        assert_eq!(pins[0].electrical, "power_in");
        assert!(pins[1..5].iter().all(|p| p.hidden
            && !p.show_stack_numbers
            && p.electrical == "passive"
            && p.name == "VDD"
            && p.position_nm == pins[0].position_nm));
        assert!(
            pins[5..]
                .iter()
                .all(|p| p.hidden && p.electrical == "no_connect")
        );
        assert!(pins.iter().all(|p| (p.unit, p.style) == (2, 1)));
        Ok(())
    }

    #[test]
    fn pin_choices_keep_type_and_shape_across_inheritance_and_stacks() -> Result<()> {
        let parts = Symbols.import(
            br#"(kicad_symbol_lib(version 20251024)
            (symbol "Variant"(extends "Mux"))
            (symbol "Mux"(symbol "Mux_1_1"
                (pin input line(at 0 0 0)(length 2.54)(name "IO")(number "[A1,A2]")
                (alternate "IO" output inverted)(alternate "CLK" input clock)
                (alternate "NC" no_connect line)))))"#,
        )?;
        let mut pins = parts[0].pins.clone();
        assert_eq!(pins, parts[1].pins);
        assert!(pins[1].functions.is_empty());
        assert_eq!(pins[0].functions.len(), 4);
        for (index, name, kind, shape) in [
            (1, "IO", "output", "inverted"),
            (2, "CLK", "input", "clock"),
            (0, "IO", "input", "line"),
        ] {
            tiara_parts::select_function(&mut pins, "A1", index).map_err(invalid)?;
            let p = &pins[0];
            assert_eq!(
                (p.name.as_str(), p.electrical.as_str(), p.shape.as_str()),
                (name, kind, shape)
            );
            assert_eq!(pins[1].name, name);
            assert_eq!(pins[1].electrical, "passive");
            assert!(tiara_parts::drawing::grid_nm(&pins).is_some());
        }
        for (number, choice) in [("A1", 3), ("A1", 4), ("A2", 1)] {
            assert!(tiara_parts::select_function(&mut pins, number, choice).is_err());
        }
        assert_eq!(pins, parts[0].pins);
        Ok(())
    }

    #[test]
    fn refuses_malformed_or_oversized_alternate_lists() {
        for alternate in [
            r#"(alternate "" input line)"#.into(),
            "(alternate A bad line)".into(),
            "(alternate A output invalid)".into(),
            "(alternate A input)".into(),
            "(alternate A input line)".repeat(257),
        ] {
            let library = format!(
                r#"(kicad_symbol_lib(version 20251024)(symbol "Mux"
                (pin input line(at 0 0 0)(length 1)(name "D")(number "1"){alternate})))"#
            );
            assert!(Symbols.import(library.as_bytes()).is_err());
        }
    }

    #[test]
    fn named_styles_are_inherited_and_legacy_alternates_are_inferred() -> Result<()> {
        let parts = Symbols.import(
            br#"(kicad_symbol_lib(version 20251024)
        (symbol "Variant"(extends "A"))
        (symbol "A"(body_styles "Original" "Inverted" "IEC 60617")
          (symbol "A_1_3"(rectangle(start 0 0)(end 2 2))))
        (symbol "B"(body_styles demorgan))
        (symbol "C"(symbol "C_1_2"(rectangle(start 0 0)(end 1 1)))))"#,
        )?;
        assert_eq!(parts[0].body_styles, ["Original", "Inverted", "IEC 60617"]);
        assert_eq!(parts[0].artwork.graphics[0].style, 3);
        assert_eq!(parts[2].body_styles, ["Standard", "Alternate"]);
        assert_eq!(parts[3].body_styles, parts[2].body_styles);
        Ok(())
    }

    #[test]
    fn private_fields_keep_their_keys_and_values() -> Result<()> {
        let data = br#"(kicad_symbol_lib (version 20251024)
            (symbol "Dual" (property private "KLC_S4.1" "No output label" (hide yes))
              (property private "KLC_S6.2" "Generic")
              (property "private" "literal key" (at 0 0 0))))"#;
        let parts = Symbols.import(data)?;
        assert_eq!(parts[0].field("KLC_S4.1"), "No output label");
        assert_eq!(parts[0].field("KLC_S6.2"), "Generic");
        assert_eq!(parts[0].field("private"), "literal key");
        Ok(())
    }

    #[test]
    fn invalid_relations_and_coordinates_fail_the_whole_library() {
        for fields in [
            r#"(extends "A")"#,
            r#"(extends "B")"#,
            r#"(pin input line (at NaN 0 0) (length 1) (name "P") (number "1"))"#,
        ] {
            let file = format!("(kicad_symbol_lib (version 20231120) (symbol A {fields}))");
            assert!(Symbols.import(file.as_bytes()).is_err());
        }
    }
}
