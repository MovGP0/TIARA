use super::{Asset, Fixture, Path, Point, check_amplifier_wires, files, placement};

// DS14359 and DS14360, figure 12. The graphics pinout uses K3 for
// digital ground. Keep the regulator, analog and USB returns separate.
const GROUND: &[&str] = &[
    "A1", "A15", "C8", "D11", "D12", "D2", "D5", "D6", "D8", "E1", "E12", "E3", "E4", "F10", "F4",
    "F7", "F8", "F9", "G12", "G6", "G8", "H12", "H13", "H4", "H6", "H7", "H9", "J4", "J6", "J8",
    "K12", "K3", "K6", "K8", "L1", "L3", "M11", "M7", "M9", "N10", "R1", "R15",
];

#[test]
fn kicad_stm32h7_graphics_k3_joins_vss_after_reload() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/MCU_ST_STM32H7.kicad_sym");
    let items = files::load(&path, None)?;
    for name in ["STM32H7R7I8Kx", "STM32H7S7I8Kx"] {
        let item = items.iter().find(|i| i.name == name).ok_or(name)?;
        let Asset::Symbol(component) = &item.asset else {
            return Err(name.into());
        };
        let pins: Vec<_> = component.pins.iter().filter(|p| p.style <= 1).collect();
        assert_eq!(pins.len(), 201, "{name}");
        for p in &pins {
            assert_eq!(
                p.name == "VSS",
                GROUND.contains(&p.number.as_str()),
                "{name} {}",
                p.number
            );
        }
        for (number, signal) in [
            ("G1", "VSSSMPS"),
            ("J10", "VSSUSB"),
            ("L4", "VSSA"),
            ("N3", "VREFM"),
        ] {
            assert!(
                pins.iter().any(|p| p.number == number && p.name == signal),
                "{name} {number}"
            );
        }
        let entry = placement(item, 1, 1)?;
        let mut editor = crate::Editor::default();
        let state = editor.place_model(&entry, Point::new(100, 100))?;
        check_amplifier_wires(&fixture, &mut editor, &state.parts[0], &[GROUND], 0)?;
    }
    Ok(())
}
