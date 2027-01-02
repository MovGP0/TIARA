use super::*;
mod acdc;
mod acdc_pads;
mod amplifier;
mod ap_regulators;
mod ape8865;
mod bac_barrier;
mod bonds;
mod bridges;
mod bypass_regulators;
mod ce_ldo;
mod cern;
mod cern_analog_switches;
mod cern_anybus;
mod cern_arduino_modules;
mod cern_arithmetic;
mod cern_array_sockets;
mod cern_arrays;
mod cern_async_memory;
mod cern_atmel_flash;
mod cern_axicom_relays;
mod cern_bias;
mod cern_bonding;
mod cern_bpol_connectors;
mod cern_bpol_modules;
mod cern_bus_buffers;
mod cern_cib;
mod cern_cibf;
mod cern_cmos_gates;
mod cern_cmos_timing;
mod cern_coil_formers;
mod cern_coilcraft;
mod cern_common_mode;
mod cern_connectors;
mod cern_contacts;
mod cern_controls;
mod cern_cores_and_fittings;
mod cern_coto_relays;
mod cern_counters;
mod cern_custom_chokes;
mod cern_custom_magnetics;
mod cern_custom_power;
mod cern_cy621_sram;
mod cern_ddr;
mod cern_ddr3;
mod cern_ddr4;
mod cern_decoders;
mod cern_devices;
mod cern_discrete;
mod cern_dividers;
mod cern_drive_transformers;
mod cern_ecl;
mod cern_ecl_logic;
mod cern_ecl_registers;
mod cern_ecl_timing;
mod cern_eda_boards;
mod cern_eda_dc;
mod cern_eeprom;
mod cern_emmc;
mod cern_encapsulated_and_coupled;
mod cern_epc;
mod cern_external;
mod cern_fast_sram;
mod cern_fasteners;
mod cern_feast;
mod cern_ferrite_beads;
mod cern_filters;
mod cern_finder;
mod cern_firefly;
mod cern_flip_flops;
mod cern_graphics;
mod cern_guided_relays;
mod cern_industrial_relays;
mod cern_interface;
mod cern_interface_modules;
mod cern_isolation;
mod cern_issi_ecc;
mod cern_issi_sram;
mod cern_karo;
mod cern_latches;
mod cern_logic_interfaces;
mod cern_magnetics;
mod cern_mb85;
mod cern_mechanical;
mod cern_meder_relays;
mod cern_memory_arrays;
mod cern_memory_modules;
mod cern_memory_sockets;
mod cern_microchip_i2c;
mod cern_monostables;
mod cern_mt25q;
mod cern_multiplexers;
mod cern_myrra_talema;
mod cern_n25q;
mod cern_network_magnetics;
mod cern_octal_transceivers;
mod cern_omron;
mod cern_optical;
mod cern_oscillators;
mod cern_pairs;
mod cern_panasonic;
mod cern_parallel_memory;
mod cern_parallel_nand;
mod cern_parallel_nor;
mod cern_parallel_registers;
mod cern_passives;
mod cern_peripherals;
mod cern_pic32cz;
mod cern_pic_midrange;
mod cern_pic_routing;
mod cern_pic_socket_family;
mod cern_pickering;
mod cern_polarized_relays;
mod cern_power;
mod cern_programmable_memory;
mod cern_pulse_and_delay;
mod cern_quad_flash;
mod cern_rc32312a;
mod cern_reed_relays;
mod cern_relay_examples;
mod cern_relay_sockets;
mod cern_renesas_sram;
mod cern_rf;
mod cern_rf_baluns;
mod cern_rf_transformers;
mod cern_rm48l950;
mod cern_rx610;
mod cern_rza1l;
mod cern_s25;
mod cern_sc18;
mod cern_schrack_relays;
mod cern_sdram;
mod cern_selectors;
mod cern_sensing_and_flyback;
mod cern_sensor_power_modules;
mod cern_serial_memory;
mod cern_serial_ram;
mod cern_shift_registers;
mod cern_si5338;
mod cern_si533xx;
mod cern_si5395;
mod cern_si53xx_jitter;
mod cern_signal_power_relays;
mod cern_single_inductors;
mod cern_sockets;
mod cern_special_sockets;
mod cern_special_windings;
mod cern_specialty_relays;
mod cern_sram;
mod cern_synchronous;
mod cern_test_sockets;
mod cern_timing;
mod cern_transformer_layouts;
mod cern_translators;
mod cern_trenz;
mod cern_triad;
mod cern_wide_bus;
mod cern_windings;
mod cern_wireless_modules;
mod cern_xilinx_prom;
mod common_pad;
mod connector_catalogue;
mod contacts;
mod controlled;
mod cui_bac;
mod db_library;
mod diode_library;
mod diodes;
mod displays;
mod dsub;
mod emitters;
mod enabled_ldo;
mod fixed_ldo_regulators;
mod footprint_filters;
mod footprints;
pub(in crate::desktop) mod fpl;
mod gate_drivers;
mod hahn_ac;
mod hilink_ac;
mod http_library;
mod isolated_converter;
mod isolated_sip4;
mod isolated_special;
mod kicad_isolators;
mod kicad_logic;
mod kicad_valves;
mod legacy_kicad;
mod line;
mod logic;
mod lt_micropower;
mod mcp1804;
mod meanwell_ac;
mod mechanical;
mod mee1;
mod microchip_regulators;
mod models;
mod murata_isolated;
mod negative_power_regulators;
mod negative_regulators;
mod no_connect;
mod onsemi_ldo;
mod packages;
mod passives;
mod persistent;
mod positive_power_regulators;
mod power;
mod recom_ac;
mod reference;
mod rohm_ldo;
mod semiconductor;
mod serial_interfaces;
mod simulation_binding;
mod sot89_regulators;
mod sot_regulators;
mod st_bypass_ldo;
mod stacks;
mod styled_text;
mod subcircuit;
mod suppressors;
mod switches;
mod symbol_roundtrip;
mod three_pin_regulators;
mod tlv_regulators;
mod to92_so8_regulators;
mod traco_ac;
mod traco_industrial;
mod traco_isolated;
mod traco_packages;
mod traco_railway;
mod traco_regulated;
mod traco_remote;
mod traco_sip;
mod traco_tmv;
mod traco_wide;
mod vigortronix_ac;
mod visible;
mod wiring;
mod xp_dual;
mod xp_isolated;
mod xp_regulated;
use std::fs;
use wiring::verify_wired_styles;

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Result<Self, String> {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "tiara-parts-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).map_err(|e| e.to_string())?;
        let root = Self(path.canonicalize().map_err(|e| e.to_string())?);
        root.write("sym-lib-table",r#"(sym_lib_table (lib(name "Logic")(type "KiCad")(uri "${KIPRJMOD}/chips.kicad_sym")))"#)?;
        root.write(
            "chips.kicad_sym",
            r#"(kicad_symbol_lib(version 20241209)(symbol "Gate"
            (property "Footprint" "Sockets:DIP")(property "MPN" "ABC")
            (property "Sim.Library" "test.lib")(property "Sim.Pins" "1=in 2=out")
            (symbol "Gate_1_1" (pin input line (at -5 0 0) (length 2) (name "In") (number "1"))
            (pin output line (at 5 0 180) (length 2) (name "Out") (number "2")))))"#,
        )?;
        root.write("test.lib", ".subckt Gate in out\n.ends Gate")?;
        fs::create_dir(root.0.join("Sockets.pretty")).map_err(|e| e.to_string())?;
        root.write(
            "Sockets.pretty/DIP.kicad_mod",
            r#"(footprint "DIP" (layer "F.Cu")(model "${MODELS}/body.step"))"#,
        )?;
        Ok(root)
    }
    fn write(&self, file: &str, bytes: &str) -> Result<(), String> {
        fs::write(self.0.join(file), bytes).map_err(|e| e.to_string())
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn tables_search_links_and_atomic_duplicate_rejection() -> Result<(), String> {
    let f = Fixture::new()?;
    let mut db = Catalogue::default();
    db.add(files::load(&f.0.join("sym-lib-table"), None)?)?;
    let Asset::Source(src, kind) = &db.item(0)?.asset else {
        return Err("missing table".into());
    };
    let path = files::resolve(&f.0, &src.uri, &db.variables)?;
    db.add(files::load(&path, Some((&src.nickname, *kind)))?)?;
    assert_eq!(db.find("logic abc", 0, false).rows[0].name, "Gate");
    assert_eq!(db.find("", 1, false).rows.len(), 1);
    assert_eq!(db.detail(1)?.links[0].status, "Available");
    assert_eq!(db.detail(1)?.footprint_id, None);
    let folder = f.0.join("Sockets.pretty");
    db.add(files::load(&folder, None)?)?;
    assert_eq!(db.detail(1)?.footprint_id, Some(2));
    assert!(db.detail(2)?.links[0].status.contains("MODELS"));
    db.variables.insert("MODELS".into(), f.0.clone());
    f.write("body.step", "")?;
    assert_eq!(db.detail(2)?.links[0].status, "Available");
    for bad in [
        "../bad.lib",
        "//remote/test",
        "https://example.com",
        "${MODELS}/../test.lib",
    ] {
        assert!(files::resolve(&f.0, bad, &db.variables).is_err());
    }
    assert!(db.add(files::load(&folder, None)?).is_err());
    assert_eq!(db.items.len(), 3);
    f.write("Sockets.pretty/bad.kicad_mod", "(footprint")?;
    assert!(files::load(&folder, None).is_err());
    Ok(())
}

#[test]
fn only_library_symbols_without_art_use_the_automatic_palette() -> Result<(), String> {
    use tiara_circuit::device_catalogue::Symbol;
    let f = Fixture::new()?;
    let items = files::load(&f.0.join("chips.kicad_sym"), None)?;
    let mut entry = placement(&items[0], 1, 1)?;
    let mut editor = crate::Editor::default();
    let imported = editor.preview_model(&entry)?.symbol;
    let rendered = serde_json::to_value(imported).map_err(|why| why.to_string())?;
    assert!(rendered.get("automatic").is_none());
    let Symbol::Library { drawing, .. } = &mut entry.symbol else {
        return Err("expected library symbol".into());
    };
    assert!(drawing.take().is_some());
    let generated = editor.preview_model(&entry)?.symbol;
    let rendered = serde_json::to_value(generated).map_err(|why| why.to_string())?;
    assert_eq!(rendered["automatic"], true);
    Ok(())
}

#[test]
fn draft_library_part_keeps_metadata_and_numbered_pins() -> Result<(), String> {
    use tiara_circuit::device_catalogue::Symbol;
    use tiara_circuit::schematic_document::Point;
    let f = Fixture::new()?;
    let items = files::load(&f.0.join("chips.kicad_sym"), None)?;
    assert!(placement(&items[0], 2, 1).is_err());
    let mut editor = crate::Editor::default();
    let placed = editor.place_model(&placement(&items[0], 1, 1)?, Point::new(4, 5))?;
    assert_eq!(placed.parts[0].pins.len(), 2);
    assert_eq!(placed.parts[0].pins[1].name, "2");
    let path = f.0.join("gate.tsm");
    editor.save(&path)?;
    let saved = crate::Editor::default().open(&path)?;
    assert_eq!(saved.parts, placed.parts);
    let id = saved.parts[0].catalogue.as_ref().ok_or("lost metadata")?;
    let Symbol::Library {
        fields, pin_names, ..
    } = &id.symbol
    else {
        return Err("lost symbol".into());
    };
    assert_eq!(pin_names, &["In", "Out"]);
    assert!(
        fields
            .iter()
            .any(|(k, v)| k == "Sim.Pins" && v == "1=in 2=out")
    );
    assert!(editor.edit(crate::Edit::Undo {})?.parts.is_empty());
    assert_eq!(editor.edit(crate::Edit::Redo {})?.parts, placed.parts);
    Ok(())
}

#[test]
fn unpacked_libraries_keep_the_folder_alias_and_resolve_across_files() -> Result<(), String> {
    let f = Fixture::new()?;
    let folder = f.0.join("Logic.kicad_symdir");
    fs::create_dir(&folder).map_err(|why| why.to_string())?;
    f.write(
        "Logic.kicad_symdir/1.kicad_sym",
        r#"(kicad_symbol_lib(version 20260101)(symbol "Alias"(extends "Gate")))"#,
    )?;
    fs::copy(f.0.join("chips.kicad_sym"), folder.join("2.KICAD_SYM"))
        .map_err(|why| why.to_string())?;
    let items = files::load(&folder, None)?;
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].library, "Logic");
    assert_eq!(placement(&items[0], 1, 1)?.pins, ["1", "2"]);
    let table = files::load(&folder, Some(("NewName", Kind::Symbol)))?;
    assert_eq!(table[1].library, "NewName");
    f.write(
        "Logic.kicad_symdir/conflict.kicad_mod",
        "(footprint P(layer F.Cu))",
    )?;
    assert!(files::load(&folder, None).is_err());
    assert_eq!(
        files::load(&folder, Some(("Logic", Kind::Symbol)))?.len(),
        2
    );
    Ok(())
}

#[test]
fn imported_styles_use_actual_pin_coordinates_and_survive_reopen() -> Result<(), String> {
    use tiara_circuit::{ddb_device::Facing, schematic_document::Point};
    let f = Fixture::new()?;
    f.write(
        "styles.kicad_sym",
        r#"(kicad_symbol_lib(version 20251024)
      (symbol "Gain"(body_styles "Original" "Alternate" "IEC 60617")
        (symbol "Gain_0_0" (pin power_in line(at 0 7.62 270)(length 3.81)(name "V+")(number "3"))
          (pin no_connect line(at 0.000001 0 90)(length 2.54)(hide yes)(name "NC")(number "4")))
        (symbol "Gain_1_0" (pin input line(at -7.62 2.54 0)(length 2.54)(name "+")(number "1"))
          (pin output line(at 7.62 0 180)(length 2.54)(name "out")(number "2")))
        (symbol "Gain_1_1"(polyline (pts(xy -5.08 3.81)(xy 5.08 0)(xy -5.08 -3.81)(xy -5.08 3.81))))
        (symbol "Gain_1_2"(circle(center 0 0)(radius 5.08)))
        (symbol "Gain_1_3"(rectangle(start -5.08 3.81)(end 5.08 -3.81)))))"#,
    )?;
    let path = f.0.join("styles.kicad_sym");
    let items = files::load(&path, None)?;
    let mut editor = crate::Editor::default();
    let at = Point::new(12, 10);
    for bad in [0, 4, u16::MAX] {
        assert!(placement(&items[0], 1, bad).is_err());
    }
    let first = editor.place_model(&placement(&items[0], 1, 1)?, at)?;
    let second = editor.place_model(&placement(&items[0], 1, 3)?, Point::new(40, 20))?;
    assert_eq!(
        first.parts[0].pin_places(),
        [
            ("3", Point::new(12, 4)),
            ("1", Point::new(6, 8)),
            ("2", Point::new(18, 10))
        ]
    );
    assert_eq!(first.parts[0].pins[0].facing, Facing::Up);
    assert_eq!(first.parts[0].pins, second.parts[1].pins);
    assert_ne!(second.symbols[0].primitives, second.symbols[1].primitives);
    assert_eq!(second.symbols[1].primitives.len(), 1);
    let rendered = serde_json::to_value(&second.symbols[1]).map_err(|why| why.to_string())?;
    let drawing = &rendered["primitives"][0]["drawing"];
    assert_eq!(drawing["pins"].as_array().map(Vec::len), Some(3));
    assert_eq!(drawing["style_name"], "IEC 60617");
    assert_eq!(
        drawing["artwork"]["graphics"][0]["geometry"]["kind"],
        "rectangle"
    );
    editor.edit(crate::Edit::Rotate {})?;
    let posed = editor.edit(crate::Edit::Mirror {})?;
    let input = Point::new(42, 26);
    assert_eq!(posed.parts[1].pin_places()[1], ("1", input));
    let wired = editor.edit(crate::Edit::Wire {
        from: input,
        to: Point::new(42, 30),
    })?;
    assert!(!wired.wires.is_empty());
    let saved = f.0.join("pose.tsm");
    editor.save(&saved)?;
    fs::remove_file(path).map_err(|why| why.to_string())?;
    let reopened = crate::Editor::default().open(&saved)?;
    assert_eq!(reopened.parts, wired.parts);
    assert_eq!(reopened.symbols, wired.symbols);
    assert_eq!(reopened.wires, wired.wires);
    let bytes = fs::read(&saved).map_err(|why| why.to_string())?;
    let record: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|why| why.to_string())?;
    assert_eq!(record["version"], 27);
    for (target, value) in [
        ("/version", 26),
        (
            "/circuit/parts/0/catalogue/symbol/Library/drawing/grid_nm",
            0,
        ),
        ("/circuit/parts/0/pins/0/offset/y", 6),
    ] {
        let mut bad = record.clone();
        *bad.pointer_mut(target)
            .ok_or_else(|| format!("Missing {target}"))? = value.into();
        f.write("bad.tsm", &bad.to_string())?;
        assert!(crate::Editor::default().open(&f.0.join("bad.tsm")).is_err());
    }
    Ok(())
}

#[test]
fn cern_buffer_keeps_supplies_and_no_connect_distinct_in_both_styles() -> Result<(), String> {
    use tiara_circuit::{library_symbol, schematic_document::Point};
    let f = Fixture::new()?;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/cern/SchLib/Standard Logic.kicad_sym");
    let items = files::load(&path, None)?;
    let buffer = items
        .iter()
        .find(|p| p.name == "NL17SV16")
        .ok_or("CERN buffer")?;
    let mut original = None;
    for style in [1, 2] {
        let entry = placement(buffer, 1, style)?;
        let mut editor = crate::Editor::default();
        let state = editor.place_model(&entry, Point::new(20, 20))?;
        let path = f.0.join("buffer.tsm");
        editor.save(&path)?;
        let reopened = crate::Editor::default().open(&path)?;
        assert_eq!(state.parts, reopened.parts);
        assert_eq!(state.symbols, reopened.symbols);
        let part = &reopened.parts[0];
        let body = library_symbol::embedded(part).ok_or("lost drawing")?;
        assert_eq!(body.style, style);
        assert_eq!(part.pins.len(), 2);
        assert_eq!(body.supplies.len(), 2);
        assert!(body.terminal("1").is_none());
        for (number, name, hidden) in [
            ("2", "IN", false),
            ("3", "GND", true),
            ("4", "OUT", false),
            ("5", "VCC", true),
        ] {
            let pin = body
                .terminal(number)
                .ok_or("missing active buffer terminal")?;
            assert_eq!(pin.name, name);
            assert_eq!(pin.hidden, hidden);
        }
        assert_eq!(
            &part.pins,
            original.get_or_insert_with(|| part.pins.clone())
        );
    }
    Ok(())
}

#[test]
fn only_hidden_free_and_no_connect_pads_can_be_omitted() -> Result<(), String> {
    let f = Fixture::new()?;
    for (electrical, hidden) in [
        ("no_connect", true),
        ("no_connect", false),
        ("free", true),
        ("free", false),
        ("power_in", true),
        ("passive", true),
    ] {
        let hide = if hidden { "(hide yes)" } else { "" };
        f.write(
            "pads.kicad_sym",
            &format!(r#"(kicad_symbol_lib(version 20251024)
              (symbol "Package"(symbol "Package_1_1"
                (pin input line(at -2.54 0 0)(length 1.27)(name "IN")(number "1"))
                (pin {electrical} line(at 2.54 0 180)(length 1.27){hide}(name "NC")(number "2")))))"#),
        )?;
        let items = files::load(&f.0.join("pads.kicad_sym"), None)?;
        let Asset::Symbol(symbol) = &items[0].asset else {
            return Err("Missing package".into());
        };
        assert_eq!(symbol.pins.len(), 2);
        let result = placement(&items[0], 1, 1);
        if !hidden {
            assert_eq!(result?.pins, ["1", "2"]);
        } else if matches!(electrical, "no_connect" | "free") {
            assert_eq!(result?.pins, ["1"]);
        } else {
            assert!(result.is_err());
        }
    }
    Ok(())
}

#[test]
fn amplifier_supply_pads_follow_one_wire_in_both_body_styles() -> Result<(), String> {
    use tiara_circuit::{netlist, schematic_document::Point};
    let f = Fixture::new()?;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Amplifier_Operational.kicad_sym");
    let items = files::load(&path, None)?;
    for (name, unit, rail, pad) in [
        ("ADA4084-4xCP", 5, "10", "17"),
        ("ADA4610-4xCP", 5, "10", "17"),
        ("LTC6082xDHC", 5, "13", "17"),
        ("LTC6226xDC", 1, "3", "7"),
        ("LTC6228xDC", 1, "3", "7"),
        ("LTC6229xMS8E", 3, "4", "9"),
        ("LTC6269xMS8E", 3, "4", "9"),
        ("MCP6V67xMNY", 3, "4", "9"),
    ] {
        let item = items.iter().find(|item| item.name == name).ok_or(name)?;
        for style in [1, 2] {
            let mut editor = crate::Editor::default();
            let mut state =
                editor.place_model(&placement(item, unit, style)?, Point::new(30, 30))?;
            for step in 0..8 {
                if step != 0 {
                    state = editor.edit(if step == 4 {
                        crate::Edit::Mirror {}
                    } else {
                        crate::Edit::Rotate {}
                    })?;
                }
                let pins = state.parts[0].pin_places();
                let locate = |n: &str| pins.iter().find(|(s, _)| *s == n).map(|p| p.1);
                assert_eq!(
                    locate(rail).ok_or("lost rail")?,
                    locate(pad).ok_or("lost pad")?
                );
            }
            let target = f.0.join(format!("{name}-{style}.tsm"));
            editor.save(&target)?;
            let unwired = tiara_core::macro_file::read(&target)
                .map_err(|why| why.to_string())?
                .circuit;
            let id = state.parts[0].id;
            let loose = netlist::loose_pins(&unwired);
            for n in [rail, pad] {
                assert!(loose.contains(&(id, n.to_owned())));
            }
            let from = state.parts[0]
                .pin_places()
                .into_iter()
                .find(|(n, _)| *n == rail)
                .ok_or("missing endpoint")?
                .1;
            let wired = editor.edit(crate::Edit::Wire {
                from,
                to: Point::new(from.x, from.y + 2),
            })?;
            editor.save(&target)?;
            let reopened = crate::Editor::default().open(&target)?;
            assert_eq!(wired.parts, reopened.parts);
            assert_eq!(wired.symbols, reopened.symbols);
            let circuit = tiara_core::macro_file::read(&target)
                .map_err(|why| why.to_string())?
                .circuit;
            let net = netlist::net_at(&circuit, from).ok_or("missing wire")?;
            assert_eq!(net.parts, [id]);
            assert_eq!(net.pins, [(id, rail.to_owned()), (id, pad.to_owned())]);
        }
    }
    Ok(())
}

#[test]
fn adc_pin_function_edits_keep_wiring_and_restore_the_default() -> Result<(), String> {
    use tiara_circuit::{device_catalogue::Symbol, schematic_document::Point};
    let f = Fixture::new()?;
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/kicad/Analog_ADC.kicad_sym");
    let items = files::load(&path, None)?;
    let adc = items
        .iter()
        .find(|item| item.name == "AD7779")
        .ok_or("missing ADC")?;
    for bad in [
        vec![("13".into(), 99)],
        vec![("13".into(), 1), ("13".into(), 2)],
        vec![("absent".into(), 0)],
    ] {
        assert!(configured_placement(adc, 1, 1, &bad).is_err());
    }
    let entry = configured_placement(adc, 1, 1, &[("13".into(), 1)])?;
    let mut editor = crate::Editor::default();
    let placed = editor.place_model(&entry, Point::new(60, 60))?;
    let part = &placed.parts[0];
    let id = part.id.number();
    let inspect = |state: &crate::Snapshot, expected: &str, role: &str| -> Result<(), String> {
        let identity = state.parts[0]
            .catalogue
            .as_ref()
            .ok_or("missing metadata")?;
        let Symbol::Library {
            drawing: Some(body),
            pin_names,
            ..
        } = &identity.symbol
        else {
            return Err("missing drawing".into());
        };
        let i = body
            .pins
            .iter()
            .position(|pin| pin.number == "13")
            .ok_or("missing pin")?;
        assert_eq!(pin_names[i], expected);
        assert_eq!(body.pins[i].name, expected);
        assert_eq!(body.pins[i].electrical, role);
        assert_eq!(state.parts[0].pins, part.pins);
        Ok(())
    };
    inspect(&placed, "GPIO0", "bidirectional")?;
    let from = part
        .pin_places()
        .into_iter()
        .find(|(n, _)| *n == "13")
        .ok_or("lost pad")?
        .1;
    let wired = editor.edit(crate::Edit::Wire {
        from,
        to: Point::new(from.x - 3, from.y),
    })?;
    let selected = editor.edit(crate::Edit::Select { id: Some(id) })?;
    let change = |previous, choice| crate::Edit::PinFunction {
        owner: selected.interactive_owner.clone(),
        id,
        number: "13".into(),
        previous,
        choice,
    };
    assert!(editor.edit(change(0, 2)).is_err());
    assert!(editor.edit(change(1, 99)).is_err());
    let changed = editor.edit(change(1, 2))?;
    inspect(&changed, "MODE0", "input")?;
    assert_eq!(changed.wires, wired.wires);
    assert_eq!(editor.edit(crate::Edit::Undo {})?.parts, selected.parts);
    assert_eq!(editor.edit(crate::Edit::Redo {})?.parts, changed.parts);
    let path = f.0.join("adc.tsm");
    editor.save(&path)?;
    let mut next = crate::Editor::default();
    let reopened = next.open(&path)?;
    assert_eq!(reopened.parts, changed.parts);
    assert_eq!(reopened.symbols, changed.symbols);
    assert_eq!(reopened.wires, wired.wires);
    let active = next.edit(crate::Edit::Select { id: Some(id) })?;
    let restored = next.edit(crate::Edit::PinFunction {
        owner: active.interactive_owner,
        id,
        number: "13".into(),
        previous: 2,
        choice: 0,
    })?;
    let original =
        crate::Editor::default().place_model(&placement(adc, 1, 1)?, Point::new(60, 60))?;
    assert_eq!(restored.parts[0].catalogue, original.parts[0].catalogue);
    check_adc_function_record(&path)
}

fn check_adc_function_record(path: &Path) -> Result<(), String> {
    let record: serde_json::Value =
        serde_json::from_slice(&fs::read(path).map_err(|why| why.to_string())?)
            .map_err(|why| why.to_string())?;
    assert_eq!(record["version"], 29);
    for (field, val) in [
        ("function", serde_json::json!(99)),
        ("function", serde_json::json!(1)),
        ("electrical", serde_json::json!("output")),
        ("shape", serde_json::json!("clock")),
    ] {
        let mut bad = record.clone();
        let pins = bad
            .pointer_mut("/circuit/parts/0/catalogue/symbol/Library/drawing/pins")
            .and_then(serde_json::Value::as_array_mut)
            .ok_or("missing pins")?;
        pins.iter_mut()
            .find(|p| p["number"] == "13")
            .ok_or("missing pad")?[field] = val;
        assert!(tiara_core::macro_file::decode(bad.to_string().as_bytes()).is_err());
    }
    let mut bad = record;
    bad["version"] = serde_json::json!(28);
    assert!(tiara_core::macro_file::decode(bad.to_string().as_bytes()).is_err());
    Ok(())
}

#[test]
fn esp32_ground_stack_preserves_all_four_pads_on_one_net() -> Result<(), String> {
    use tiara_circuit::{netlist, schematic_document::Point};
    let f = Fixture::new()?;
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/kicad/RF_Module.kicad_sym");
    let items = files::load(&path, None)?;
    let module = items
        .iter()
        .find(|item| item.name == "ESP32-WROOM-32E")
        .ok_or("missing ESP32")?;
    let mut editor = crate::Editor::default();
    let state = editor.place_model(&placement(module, 1, 1)?, Point::new(40, 40))?;
    let id = state.parts[0].id;
    let from = state.parts[0]
        .pin_places()
        .into_iter()
        .find(|(n, _)| *n == "1")
        .ok_or("missing GND")?
        .1;
    let wired = editor.edit(crate::Edit::Wire {
        from,
        to: Point::new(from.x, from.y + 3),
    })?;
    let path = f.0.join("esp32.tsm");
    editor.save(&path)?;
    let reopened = crate::Editor::default().open(&path)?;
    assert_eq!(wired.symbols, reopened.symbols);
    let circuit = tiara_core::macro_file::read(&path)
        .map_err(|why| why.to_string())?
        .circuit;
    let net = netlist::net_at(&circuit, from).ok_or("missing wire")?;
    assert_eq!(
        net.pins,
        ["1", "15", "38", "39"].map(|n| (id, n.to_owned()))
    );
    Ok(())
}

#[test]
fn stacked_pin_validation_survives_draft_storage() -> Result<(), String> {
    use tiara_circuit::schematic_document::Point;
    let f = Fixture::new()?;
    f.write(
        "stack.kicad_sym",
        r#"(kicad_symbol_lib(version 20241209)(symbol "Supply"
        (symbol "Supply_1_1"
          (pin passive line(at 0 -7.62 90)(length 3.81)(hide yes)(name "V-")(number "9"))
          (pin power_in line(at 0 -7.62 90)(length 3.81)(name "V-")(number "4")))))"#,
    )?;
    let items = files::load(&f.0.join("stack.kicad_sym"), None)?;
    let mut editor = crate::Editor::default();
    editor.place_model(&placement(&items[0], 1, 1)?, Point::new(10, 10))?;
    let saved = f.0.join("stack.tsm");
    editor.save(&saved)?;
    let record: serde_json::Value =
        serde_json::from_slice(&fs::read(saved).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    assert_eq!(record["version"], 28);
    for (field, value) in [
        ("/version", serde_json::json!(27)),
        ("/circuit/parts/0/pins/0/name", serde_json::json!("5")),
        (
            "/circuit/parts/0/catalogue/symbol/Library/drawing/pins/0/electrical",
            serde_json::json!("power_in"),
        ),
        (
            "/circuit/parts/0/catalogue/symbol/Library/drawing/pins/0/hidden",
            serde_json::json!(false),
        ),
    ] {
        let mut bad = record.clone();
        *bad.pointer_mut(field).ok_or(field)? = value;
        assert!(tiara_core::macro_file::decode(bad.to_string().as_bytes()).is_err());
    }
    Ok(())
}

#[test]
fn legacy_automatic_library_layout_stays_version_26() -> Result<(), String> {
    use tiara_circuit::{device_catalogue::Symbol, schematic_document::Point};
    let f = Fixture::new()?;
    let items = files::load(&f.0.join("chips.kicad_sym"), None)?;
    let mut entry = placement(&items[0], 1, 1)?;
    let Symbol::Library { drawing, .. } = &mut entry.symbol else {
        return Err("Expected library".into());
    };
    *drawing = None;
    let mut editor = crate::Editor::default();
    let placed = editor.place_model(&entry, Point::default())?;
    let path = f.0.join("legacy.tsm");
    editor.save(&path)?;
    let record: serde_json::Value =
        serde_json::from_slice(&fs::read(&path).map_err(|why| why.to_string())?)
            .map_err(|why| why.to_string())?;
    assert_eq!(record["version"], 26);
    let reopened = crate::Editor::default().open(&path)?;
    assert_eq!(reopened.parts, placed.parts);
    assert_eq!(reopened.symbols, placed.symbols);
    Ok(())
}

#[test]
fn pinless_hardware_never_joins_a_wire_at_its_origin() -> Result<(), String> {
    use tiara_circuit::{netlist, schematic_document::Point};
    let f = Fixture::new()?;
    f.write(
        "hardware.kicad_sym",
        r#"(kicad_symbol_lib(version 20241209)(symbol "Clip"
        (exclude_from_sim yes)(in_bom yes)(on_board yes)
        (symbol "Clip_1_1" (rectangle (start -1.27 1.27)(end 1.27 -1.27)
        (stroke (width 0.254)(type default))(fill (type none))))))"#,
    )?;
    let mut items = files::load(&f.0.join("hardware.kicad_sym"), None)?;
    let item = &mut items[0];
    let entry = placement(item, 1, 1)?;
    let mut editor = crate::Editor::default();
    let at = Point::new(30, 30);
    let placed = editor.place_model(&entry, at)?;
    assert!(placed.parts[0].joins().is_empty());
    assert!(placed.symbols[0].available);
    editor.wire_test_terminals(&[(at, Point::new(40, 30))])?;
    let file = f.0.join("hardware.tsm");
    editor.save(&file)?;
    let opened = crate::Editor::default().open(&file)?;
    assert!(opened.symbols[0].available && !opened.symbols[0].primitives.is_empty());
    assert_eq!(opened.symbols[0].bounds, placed.symbols[0].bounds);
    let doc = tiara_core::macro_file::read(&file)
        .map_err(|why| why.to_string())?
        .circuit;
    let nets = netlist::nets(&doc);
    assert_eq!(nets.len(), 1);
    assert!(nets[0].pins.is_empty() && nets[0].parts.is_empty());
    for (exclude, board, bom) in [
        (false, true, true),
        (true, false, true),
        (true, true, false),
    ] {
        let Asset::Symbol(symbol) = &mut item.asset else {
            return Err("missing clip".into());
        };
        symbol.exclude_from_sim = exclude;
        symbol.on_board = board;
        symbol.include_in_bom = bom;
        assert!(placement(item, 1, 1).is_err());
    }
    let Asset::Symbol(symbol) = &mut item.asset else {
        return Err("missing clip".into());
    };
    symbol.include_in_bom = true;
    symbol.bonds.push(vec!["1".into(), "2".into()]);
    assert!(placement(item, 1, 1).is_err());
    Ok(())
}
