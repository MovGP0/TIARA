//! Non-catalogue registry devices. Only verified linear handlers use the
//! ordinary two-terminal SPICE models. Never cast user labels to device types.
use super::{BTreeMap, BTreeSet, Net, Part, native, nodes_of};
use crate::component_registry::{Identity, LinearModel};
use crate::global_parameters::Bindings;

pub(super) fn ground(part: &Part) -> bool {
    part.catalogue.is_none()
        && part.pins.len() == 1
        && part.registry.as_ref().and_then(Identity::linear_model) == Some(LinearModel::Ground)
}

pub(super) fn numbered_pair(part: &Part) -> bool {
    matches!(&part.pins[..], [a, b] if matches!(
        (a.name.as_str(), b.name.as_str()), ("1","2") | ("2","1")
    ))
}

pub(super) fn card(
    part: &Part,
    identity: &Identity,
    nets: &[Net],
    numbers: &BTreeMap<u32, String>,
    bindings: &Bindings,
    names: &mut BTreeSet<String>,
) -> Result<Option<String>, String> {
    let model = identity.linear_model().ok_or_else(|| format!(
        "unresolved registry component {} (handler {}, code {}), no verified simulation model or terminal mapping",
        identity.id, identity.handler, identity.code,
    ))?;
    if part
        .pin_places()
        .iter()
        .any(|(_, at)| nets.iter().any(|net| net.is_a_bus && net.holds(*at)))
    {
        return Err("a registry terminal connects to a bus".into());
    }
    let kind = match model {
        LinearModel::Ground => {
            return if ground(part) {
                Ok(None)
            } else {
                Err("registry Ground needs one terminal".into())
            };
        }
        LinearModel::Resistor => 'R',
        LinearModel::Capacitor => 'C',
        LinearModel::Inductor => 'L',
    };
    if !numbered_pair(part) {
        return Err("registry component needs distinct numbered terminals 1 and 2".into());
    }
    let (nodes, loose) = nodes_of(part, nets, numbers);
    let [first, second] = nodes.as_slice() else {
        return Err(format!(
            "unconnected registry terminal(s) {}",
            loose.join(", ")
        ));
    };
    let (one, two) = if part.pins[0].name == "1" {
        (first, second)
    } else {
        (second, first)
    };
    let text = part.value.trim();
    let value = tiara_formats::numeric_format::parse_engineering_number(text)
        .or_else(|_| bindings.evaluate(text))
        .map_err(|why| format!("cannot resolve registry value '{text}': {why}"))?;
    if !value.is_finite() || value <= 0.0 {
        return Err("registry component requires a finite positive value".into());
    }
    let name = native::reference(part, kind);
    if !names.insert(name.to_ascii_uppercase()) {
        return Err(format!("duplicate registry element name {name}"));
    }
    Ok(Some(format!("{name} {one} {two} {value:e}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device_catalogue::Symbol;
    use crate::schematic_document::{Pin, Point, Sheet, WireKind};
    use crate::spice_netlist::{of, resistive_sweep_targets};

    fn registry(id: &str, code: i32, handler: &str, designator: &str) -> Identity {
        Identity {
            id: format!("id_component_{id}"),
            name: "Translated caption".into(),
            code,
            handler: handler.into(),
            library: "components/ANACOMPS.DLL".into(),
            symbol: Symbol::Default(code.to_string()),
            designator: designator.into(),
        }
    }

    fn wired() -> Sheet {
        let mut sheet = Sheet::default();
        for y in [0, 8, 16] {
            for x in [0, 4, 8, 12, 16] {
                sheet.draw_wire(Point::new(x, y), Point::new(x + 4, y), WireKind::Wire);
            }
        }
        sheet.place_registry(
            registry("ground", 2, "TGnd", "G"),
            Point::new(0, 16),
            vec![Pin::new("1", Point::new(0, 0))],
        );
        sheet
    }

    fn reversed() -> Vec<Pin> {
        vec![
            Pin::new("2", Point::new(0, 8)),
            Pin::new("1", Point::new(0, 0)),
        ]
    }

    #[test]
    fn registry_linear_models_follow_numbered_terminals_not_caption_label_or_storage_order() {
        let mut sheet = wired();
        let resistor = sheet.place_registry(
            registry("resistor", 9, "TResistor", "R"),
            Point::new(4, 0),
            reversed(),
        );
        sheet.rename(resistor, "C47");
        sheet.set_value(resistor, "4.7k");
        let capacitor = sheet.place_registry(
            registry("capacitor", 10, "TCapacitor", "C"),
            Point::new(8, 8),
            reversed(),
        );
        sheet.set_value(capacitor, "220n");
        sheet.place_registry(
            registry("inductor", 11, "TInductor", "L"),
            Point::new(12, 0),
            reversed(),
        );
        let deck = of(sheet.document(), "Independent registry fixture");
        assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
        assert_eq!(
            deck.lines,
            ["R_C47 1 2 4.7e3", "C48 2 0 2.2e-7", "L1 1 2 1e-3"]
        );
        assert_eq!(resistive_sweep_targets(sheet.document()), ["R_C47"]);
    }

    #[test]
    fn registry_refuses_unidentified_devices_ambiguous_pins_values_and_collisions_by_reference() {
        let valid = registry("resistor", 9, "TResistor", "R");
        for bad in [
            Identity {
                library: "Other.dll".into(),
                ..valid.clone()
            },
            Identity {
                handler: "TCapacitor".into(),
                ..valid.clone()
            },
            Identity {
                code: 10,
                ..valid.clone()
            },
            Identity {
                id: "id_component_inductor".into(),
                ..valid.clone()
            },
            Identity {
                symbol: Symbol::Default("10".into()),
                ..valid.clone()
            },
        ] {
            let mut sheet = wired();
            sheet.place_registry(bad, Point::new(4, 0), reversed());
            let deck = of(sheet.document(), "Wrong identity");
            assert!(deck.lines.is_empty());
            assert!(deck.wanting[0].contains("R1: unresolved registry component"));
            assert!(resistive_sweep_targets(sheet.document()).is_empty());
        }
        let mut sheet = wired();
        let mut pins = reversed();
        pins[0].name = "1".into();
        sheet.place_registry(valid.clone(), Point::new(4, 0), pins);
        let invalid = sheet.place_registry(valid.clone(), Point::new(8, 0), reversed());
        sheet.set_value(invalid, "missingModel");
        let clash = sheet.place_registry(valid, Point::new(12, 0), reversed());
        sheet.rename(clash, "Load");
        let ordinary = sheet.place_pinned_with_value("R", Point::new(16, 0), reversed(), "5k");
        sheet.rename(ordinary, "R_Load");
        let errors = of(sheet.document(), "Invalid bindings").wanting.join("\n");
        for text in [
            "R1: registry component needs",
            "R2: cannot resolve registry value",
            "Load: duplicate registry element name",
        ] {
            assert!(errors.contains(text), "{errors}");
        }
    }
}
