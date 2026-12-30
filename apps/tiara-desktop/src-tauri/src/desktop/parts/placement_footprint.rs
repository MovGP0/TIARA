//! Resolve a temporary browser choice to the physical package stored on one
//! schematic instance. The imported symbol and its preferred footprint stay intact.
use super::{Item, Store, configured_placement, pcb_footprints};
use std::collections::{BTreeMap, BTreeSet};
use tiara_circuit::{
    device_catalogue::{Entry, Symbol},
    pcb::{Board, Component},
};
use tiara_core::pcb_design::Layout;

/// A split component can share a physical owner without declaring any
/// electrical bonds if every drawing assigns each pad to the same single unit.
pub(super) fn disjoint_units(symbol: &tiara_parts::Component) -> BTreeSet<u16> {
    let units: BTreeSet<_> = symbol.pins.iter().map(|pin| pin.unit).collect();
    if units.len() < 2
        || units.contains(&0)
        || !symbol.on_board
        || symbol.power.is_some()
        || !symbol.package_bonds.is_empty()
    {
        return BTreeSet::new();
    }
    let mut pads = BTreeMap::new();
    for pin in &symbol.pins {
        let (owner, styles) = pads
            .entry(&pin.number)
            .or_insert_with(|| (pin.unit, BTreeSet::new()));
        if *owner != pin.unit
            || pin.number.trim().is_empty()
            || usize::from(pin.style) > symbol.body_styles.len()
            || !styles.insert(pin.style)
            || !super::projects_pin(pin)
        {
            return BTreeSet::new();
        }
    }
    if pads.values().all(|(_, styles)| {
        if styles.contains(&0) {
            styles.len() == 1
        } else {
            styles.len() == symbol.body_styles.len()
        }
    }) {
        units
    } else {
        BTreeSet::new()
    }
}

#[derive(serde::Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum PlacementFootprint {
    Unassigned,
    Selected {
        id: usize,
        library: String,
        name: String,
    },
}

impl Store {
    pub(super) fn placement(
        &self,
        id: usize,
        unit: u16,
        style: u16,
        functions: &[(String, u16)],
        choice: Option<&PlacementFootprint>,
    ) -> Result<Entry, String> {
        let item = self.item(id)?;
        let mut entry = configured_placement(&item, unit, style, functions)?;
        let Some(choice) = choice else {
            return Ok(entry);
        };
        let Symbol::Library {
            fields,
            drawing: Some(body),
            on_board,
            ..
        } = &mut entry.symbol
        else {
            return Err("Select an imported schematic symbol.".into());
        };
        fields.retain(|(key, _)| !key.eq_ignore_ascii_case("Footprint"));
        if let PlacementFootprint::Selected { id, library, name } = choice {
            if !*on_board || body.power.is_some() {
                return Err("A schematic-only symbol cannot have a PCB footprint.".into());
            }
            let single = body.package.is_none().then_some(entry.pins.as_slice());
            let reference = self.placement_reference(&item, *id, library, name, single)?;
            fields.push(("Footprint".into(), reference));
        }
        Ok(entry)
    }

    fn placement_reference(
        &self,
        symbol: &Item,
        id: usize,
        library: &str,
        name: &str,
        single: Option<&[String]>,
    ) -> Result<String, String> {
        let reference = format!("{library}:{name}");
        let comparison = {
            let session = self.get()?;
            let item = session.item(id)?;
            if item.library != library || item.name != name {
                return Err("The selected footprint changed. Select it again.".into());
            }
            if item
                .footprint_source
                .as_ref()
                .is_some_and(super::footprint_edit::Source::board)
            {
                return Err("Choose a standalone footprint instead of a board instance.".into());
            }
            let comparison = session.compare_item(symbol, id)?;
            if reference.trim() != reference
                || reference.contains('?')
                || reference.contains("${")
                || reference.chars().any(char::is_control)
                || session.footprint(&reference)? != id
            {
                return Err("The selected footprint needs a unique, valid library name.".into());
            }
            drop(session);
            comparison
        };
        // Filters suggest candidates. Only an exact map across every unit
        // and body style can establish electrical compatibility.
        let mapping = comparison
            .check
            .mapping
            .ok_or_else(|| format!("The pads of {reference} do not match the complete symbol."))?;
        if !comparison.check.external_pins.is_empty() {
            return Err("PCB transfer cannot map off-board contacts.".into());
        }
        // A grouped package can acquire its remaining pads from sibling
        // units. A standalone drawing must project every physical pad itself.
        let pads = single.map_or_else(
            || mapping.into_iter().map(|pad| pad.number).collect(),
            |numbers| {
                let mut pads = numbers.to_vec();
                pads.sort_unstable();
                pads.dedup();
                pads
            },
        );
        let board = Board {
            parts: vec![Component {
                reference: "U1".into(),
                value: String::new(),
                footprint: reference.clone(),
                pads,
            }],
            nets: Vec::new(),
        };
        // Use the same lookup and physical land checks as PCB Design. Only
        // loaded assets may satisfy an explicit browser selection.
        let assignments = pcb_footprints::resolve(&board, std::iter::empty(), self)?;
        let assignment = assignments
            .get(&reference)
            .ok_or("Unknown PCB footprint.")?;
        let model = assignment.footprint().map_err(Clone::clone)?;
        if assignment.source().map(|source| source.record) != comparison.record {
            return Err("The selected footprint resolves to another library record.".into());
        }
        let mut layout = Layout::from_board(&board, 100., 100., |_| Ok(model.clone()))?;
        assignment
            .graphics()
            .clone_into(&mut layout.parts[0].graphics);
        layout.parts[0].fpl = assignment.source().cloned();
        layout.validate()?;
        Ok(reference)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Edit, Editor,
        desktop::parts::{files, tests::fpl},
    };
    use std::{fs, path::Path};
    use tiara_circuit::{library_symbol, pcb, schematic_document::Point};

    type Test<T = ()> = Result<T, Box<dyn std::error::Error>>;

    fn library(root: &Path) -> Test<(Store, usize)> {
        let store = Store::new(root.join("db"));
        let path = root.join("Gates.kicad_sym");
        fs::write(
            &path,
            r#"(kicad_symbol_lib(version 20251024)
            (symbol "Gain" (body_styles "Original" "Alternate")
              (property "Reference" "U") (property "Footprint" "Sockets:Narrow")
              (property "ki_fp_filters" "Sockets:Narrow")
              (symbol "Gain_1_0"
                (pin input line(at -7.62 0 0)(length 2.54)(name "A")(number "1"))
                (pin output line(at 7.62 0 180)(length 2.54)(name "Y")(number "2")))
              (symbol "Gain_1_1"(rectangle(start -5.08 3.81)(end 5.08 -3.81)))
              (symbol "Gain_1_2"(circle(center 0 0)(radius 5.08)))))"#,
        )?;
        let symbol = store.import(&path, None)?;
        let folder = root.join("Sockets.pretty");
        fs::create_dir(&folder)?;
        for (name, width, second, layer) in [
            ("Narrow", 2, "2", "F.Cu"),
            ("Wide", 4, "2", "F.Cu"),
            ("Wrong", 2, "3", "F.Cu"),
            ("Back", 2, "2", "B.Cu"),
        ] {
            fs::write(
                folder.join(format!("{name}.kicad_mod")),
                format!(
                    r#"(footprint "{name}" (layer "{layer}")
                (pad "1" smd rect (at 0 0) (size 1 1) (layers "{layer}"))
                (pad "{second}" smd rect (at {width} 0) (size 1 1) (layers "{layer}")))"#
                ),
            )?;
        }
        store.import(&folder, None)?;
        Ok((store, symbol))
    }

    fn selected(store: &Store, id: usize) -> Test<PlacementFootprint> {
        let item = store.item(id)?;
        Ok(serde_json::from_value(serde_json::json!({
            "kind": "selected", "id": id, "library": item.library, "name": item.name
        }))?)
    }

    #[test]
    fn four_independent_style_and_footprint_choices_reach_the_board() -> Test {
        let dir = tempfile::tempdir()?;
        let root = dir.path().canonicalize()?;
        let (store, symbol) = library(&root)?;
        let mut editor = Editor::default();
        let cases = [(1, "Narrow"), (1, "Wide"), (2, "Narrow"), (2, "Wide")];
        for (i, (style, name)) in cases.iter().enumerate() {
            let id = store.get()?.footprint(&format!("Sockets:{name}"))?;
            let entry = store.placement(symbol, 1, *style, &[], Some(&selected(&store, id)?))?;
            let placed = editor.place_model(&entry, Point::new(30 + 30 * i32::try_from(i)?, 30))?;
            assert_eq!(editor.edit(Edit::Undo {})?.parts.len(), i);
            assert_eq!(editor.edit(Edit::Redo {})?.parts, placed.parts);
            if i > 0 {
                let from = placed.parts[i - 1].pin_places()[1];
                let to = placed.parts[i].pin_places()[0];
                assert_eq!((from.0, to.0), ("2", "1"));
                editor.edit(Edit::Wire {
                    from: from.1,
                    to: to.1,
                })?;
            }
        }
        let path = root.join("selection.tsm");
        editor.save(&path)?;
        let doc = tiara_core::macro_file::read(&path)?.circuit;
        let board = pcb::project(&doc, |_, _| Err("Unexpected native package".into()))?;
        let assignments = pcb_footprints::resolve(&board, std::iter::empty(), &store)?;
        let layout = Layout::from_board(&board, 100., 100., |key| {
            assignments[key].footprint().cloned().map_err(Clone::clone)
        })?;
        assert_eq!(layout.parts.len(), cases.len());
        assert_eq!(board.nets.len(), cases.len() - 1);
        assert!(layout.parts[0].pads[0].net.is_none());
        assert!(layout.parts[3].pads[1].net.is_none());
        for pair in layout.parts.windows(2) {
            let output = &pair[0].pads[1];
            let input = &pair[1].pads[0];
            assert_eq!((output.number.as_str(), input.number.as_str()), ("2", "1"));
            assert!(output.net.is_some());
            assert_eq!(output.net, input.net);
        }
        for (i, (style, name)) in cases.iter().enumerate() {
            let body = library_symbol::embedded(&doc.parts()[i]).ok_or("lost drawing")?;
            assert_eq!(body.style, *style);
            assert_eq!(board.parts[i].pads, ["1", "2"]);
            assert_eq!(layout.parts[i].footprint, format!("Sockets:{name}"));
            let width = if *name == "Wide" { 4. } else { 2. };
            assert_eq!(layout.parts[i].pads[1].at, [width, 0.]);
        }
        let original = store.get()?.footprint("Sockets:Narrow")?;
        assert_eq!(store.detail(symbol)?.footprint_id, Some(original));
        Ok(())
    }

    #[test]
    fn unassigned_clears_only_the_instance_and_omission_preserves_the_default() -> Test {
        let dir = tempfile::tempdir()?;
        let root = dir.path().canonicalize()?;
        let (store, symbol) = library(&root)?;
        let unassigned = serde_json::from_str(r#"{"kind":"unassigned"}"#)?;
        for (choice, expected) in [(Some(&unassigned), None), (None, Some("Sockets:Narrow"))] {
            let entry = store.placement(symbol, 1, 1, &[], choice)?;
            let Symbol::Library { fields, .. } = entry.symbol else {
                return Err("Not a library part".into());
            };
            assert_eq!(
                fields
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case("Footprint"))
                    .map(|(_, v)| v.as_str()),
                expected
            );
        }
        Ok(())
    }

    fn dual(root: &Path) -> Test<(Store, usize, PlacementFootprint)> {
        let store = Store::new(root.join("db"));
        let path = root.join("Gates.kicad_sym");
        fs::write(
            &path,
            r#"(kicad_symbol_lib(version 20251024)
            (symbol "Dual" (body_styles "Original" "Alternate")
              (property "Reference" "U")
              (symbol "Dual_1_0"
                (pin input line(at -7.62 0 0)(length 2.54)(name "A")(number "1"))
                (pin output line(at 7.62 0 180)(length 2.54)(name "Y")(number "2")))
              (symbol "Dual_2_1"
                (pin input line(at -7.62 0 0)(length 2.54)(name "B")(number "3"))
                (pin output line(at 7.62 0 180)(length 2.54)(name "Z")(number "4")))
              (symbol "Dual_2_2"
                (pin input line(at -7.62 0 0)(length 2.54)(name "B")(number "3"))
                (pin output line(at 7.62 0 180)(length 2.54)(name "Z")(number "4")))
              (symbol "Dual_0_1"(rectangle(start -5.08 3.81)(end 5.08 -3.81)))
              (symbol "Dual_0_2"(circle(center 0 0)(radius 5.08)))))"#,
        )?;
        let symbol = store.get()?.add(files::load(&path, None)?)?;
        let folder = root.join("Sockets.pretty");
        fs::create_dir(&folder)?;
        fs::write(
            folder.join("Quad.kicad_mod"),
            r#"(footprint "Quad" (layer "F.Cu")
            (pad "1" smd rect (at 0 0) (size 1 1) (layers "F.Cu"))
            (pad "2" smd rect (at 2 0) (size 1 1) (layers "F.Cu"))
            (pad "3" smd rect (at 2 2) (size 1 1) (layers "F.Cu"))
            (pad "4" smd rect (at 0 2) (size 1 1) (layers "F.Cu")))"#,
        )?;
        let id = store.import(&folder, None)?;
        let choice = selected(&store, id)?;
        Ok((store, symbol, choice))
    }

    #[test]
    fn disjoint_units_share_one_footprint_without_creating_electrical_bonds() -> Test {
        let dir = tempfile::tempdir()?;
        let root = dir.path().canonicalize()?;
        let (store, symbol, choice) = dual(&root)?;
        assert_eq!(store.detail(symbol)?.disjoint_units, BTreeSet::from([1, 2]));
        let first = store.placement(symbol, 1, 1, &[], Some(&choice))?;
        let mut editor = Editor::default();
        let placed = editor.place_model(&first, Point::new(30, 30))?;
        let instance = library_symbol::embedded(&placed.parts[0])
            .and_then(|body| body.package.as_ref())
            .ok_or("lost package")?
            .instance;
        let mut second = store.placement(symbol, 2, 2, &[], None)?;
        super::super::select_package(&mut second, instance)?;
        editor.inherit_footprint(&mut second, instance, false)?;

        // A stale drawing for the same unit can collide with pins placed
        // earlier. Reject it even if its own drawing and pin list agree.
        let mut stale = second.clone();
        let Symbol::Library {
            drawing: Some(body),
            numbers,
            ..
        } = &mut stale.symbol
        else {
            return Err("Missing second drawing".into());
        };
        "1".clone_into(&mut body.pins[0].number);
        "1".clone_into(&mut stale.pins[0]);
        "1".clone_into(&mut numbers[0]);
        let at = Point::new(70, 30);
        assert!(editor.place_model(&stale, at).is_err());
        assert_eq!(editor.place_model(&second, at)?.parts.len(), 2);

        let path = root.join("dual.tsm");
        editor.save(&path)?;
        let doc = tiara_core::macro_file::read(&path)?.circuit;
        assert!(tiara_circuit::netlist::internal_bonds(&doc).is_empty());
        let board = pcb::project(&doc, |_, _| Err("Unexpected native package".into()))?;
        assert_eq!(board.parts.len(), 1);
        assert_eq!(board.parts[0].pads, ["1", "2", "3", "4"]);
        assert_eq!(board.parts[0].footprint, "Sockets:Quad");
        let layout = Layout::from_board(&board, 100., 100., |key| {
            Ok(store.board_footprint(key)?.footprint)
        })?;
        assert_eq!(layout.parts[0].pads.len(), 4);
        Ok(())
    }

    #[test]
    fn grouping_requires_disjoint_and_style_independent_pad_numbers() -> Test {
        let dir = tempfile::tempdir()?;
        let (store, symbol, _) = dual(&dir.path().canonicalize()?)?;
        let super::super::Asset::Symbol(mut part) = store.item(symbol)?.asset else {
            return Err("Missing split part".into());
        };
        for pin in &mut part.pins {
            if pin.number == "3" {
                "1".clone_into(&mut pin.number);
            }
        }
        assert!(disjoint_units(&part).is_empty());
        part.pins.retain(|pin| pin.number != "1" || pin.unit == 1);
        assert_eq!(disjoint_units(&part), BTreeSet::from([1, 2]));
        part.pins.retain(|pin| pin.style != 2);
        assert!(disjoint_units(&part).is_empty());
        Ok(())
    }

    #[test]
    fn rechecks_identity_all_units_and_physical_geometry_before_placement() -> Test {
        let dir = tempfile::tempdir()?;
        let root = dir.path().canonicalize()?;
        let (store, symbol) = library(&root)?;
        let try_place = |choice| store.placement(symbol, 1, 1, &[], Some(&choice));
        let id = store.get()?.footprint("Sockets:Wide")?;
        for (library, name) in [("Other", "Wide"), ("Sockets", "Narrow")] {
            assert!(
                try_place(PlacementFootprint::Selected {
                    id,
                    library: library.into(),
                    name: name.into()
                })
                .is_err()
            );
        }
        for reference in ["Sockets:Wrong", "Sockets:Back"] {
            let bad = store.get()?.footprint(reference)?;
            assert!(try_place(selected(&store, bad)?).is_err());
        }
        let path = root.join("Split.kicad_sym");
        fs::write(
            &path,
            r#"(kicad_symbol_lib(version 20251024)(symbol "Split"
            (symbol "Split_1_1"
              (pin input line(at -7.62 0 0)(length 2.54)(name "A")(number "1"))
              (pin output line(at 7.62 0 180)(length 2.54)(name "Y")(number "2")))
            (symbol "Split_2_1"
              (pin input line(at -7.62 0 0)(length 2.54)(name "B")(number "3")))))"#,
        )?;
        let split = store.get()?.add(files::load(&path, None)?)?;
        store.placement(split, 1, 1, &[], None)?;
        assert!(
            store
                .placement(split, 1, 1, &[], Some(&selected(&store, id)?))
                .is_err()
        );

        let board = root.join("Placement.kicad_pcb");
        fs::write(
            &board,
            include_str!(concat!(
                env!("TIARA_TEST_FIXTURES"),
                "/KiCadEdit/Placement.kicad_pcb"
            )),
        )?;
        let instance = store.import(&board, None)?;
        assert!(try_place(selected(&store, instance)?).is_err());
        let file = root.join("Test.fpl");
        fpl::example(&file)?;
        let first = store.import(&file, None)?;
        assert!(try_place(selected(&store, first)?).is_err()); // Two DIP records.
        assert!(try_place(selected(&store, first + 4)?).is_err()); // Artwork only.
        let pair = store.get()?.footprint("Test.fpl:Pair")?;
        try_place(selected(&store, pair)?)?;
        Ok(())
    }
}
