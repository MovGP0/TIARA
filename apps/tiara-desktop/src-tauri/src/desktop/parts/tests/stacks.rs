use super::{Asset, Fixture, files, placement};
use std::path::Path;
use tiara_circuit::{library_symbol, netlist, schematic_document::Point};

// Reviewed KiCad legacy stacks, including derivatives and split units.
const PARTS: &[(&str, &str)] = &[
    ("Amplifier_Audio", "MAX9744 MAX98396EWB+"),
    ("Amplifier_Difference", "AD8475ACPZ ADA4940-2"),
    (
        "Analog_ADC",
        "LTC2282xUP LTC2284xUP LTC2290xUP LTC2291xUP LTC2292xUP LTC2293xUP LTC2294xUP LTC2295xUP LTC2296xUP LTC2297xUP LTC2298xUP LTC2299xUP",
    ),
    (
        "Battery_Management",
        "ADP5063 APW7261 BQ24004 BQ24005 BQ24006 BQ51050BYFP BQ51051BYFP BQ51052BYFP",
    ),
    ("Converter_DCDC", "LTM4637xV LTM4637xY"),
    (
        "Converter_DCDC_Isolated",
        "TRI1-0522SM TRI1-0523SM TRI1-1222SM TRI1-1223SM TRI1-2422SM TRI1-2423SM",
    ),
    ("Driver_LED", "AL8860MP HV9925SG-G"),
    ("Driver_Motor", "DRV8662 MP6536DU"),
    (
        "Filter",
        "B39162B8813P810 SAFFA1G58KA0F0A SAFFA1G96FN0F0A SAFFA2G14FA0F0A SAFFA881MFL0F0A SAFFA942MFM0F0A SAFFB1G58KA0F0A SAFFB1G96FN0F0A SAFFB2G14FA0F0A SAFFB881MFL0F0A SAFFB942MFM0F0A SF14-1575F5UUA1 SF14-1575F5UUC1",
    ),
    (
        "Interface_USB",
        "FUSB302B01MPX FUSB302B10MPX FUSB302B11MPX FUSB302BMPX",
    ),
    ("MCU_Texas_MSP430", "MSP430F2618-EP"),
    (
        "Power_Management",
        "BQ24230RGT BTN8982TA CAP002DG CAP003DG CAP004DG CAP005DG CAP006DG CAP007DG CAP008DG CAP009DG CAP012DG CAP013DG CAP014DG CAP015DG CAP016DG CAP017DG CAP018DG CAP019DG CAP200DG CAP300DG LMG3410 TPS2116DRL",
    ),
    ("RF_Amplifier", "CMX901"),
    ("Reference_Current", "LM334M LT3092xDD LT3092xTS8"),
    ("Regulator_Linear", "ICL7664 MAX664 TPS7A4701xRGW"),
    (
        "Regulator_Switching",
        "FSBH0170 FSBH0170A FSBH0170W FSBH0270 FSBH0270A FSBH0270W FSBH0370 FSBH0F70A FSBH0F70WA TPS65130RGE TPS65131RGE",
    ),
    (
        "Relay",
        "DIPxx-1Axx-11x DIPxx-1Axx-12x DIPxx-1Axx-12xD DIPxx-1Cxx-51x G5V-1 RAYEX-L90 RAYEX-L90A RAYEX-L90B Y14x-1C-xxDS",
    ),
    (
        "Relay_SolidState",
        "AQH0213 AQH0213A AQH0223 AQH0223A AQH1213 AQH1213A AQH1223 AQH1223A AQH2213 AQH2213A AQH2223 AQH2223A AQH3213 AQH3213A AQH3223 AQH3223A BC2213A",
    ),
    ("Sensor", "ADE7953xCP"),
    (
        "Sensor_Current",
        "MCA1101-20-3 MCA1101-20-5 MCA1101-5-3 MCA1101-5-5 MCA1101-50-3 MCA1101-50-5 MCA1101-65-5",
    ),
    ("Sensor_Gas", "3SP-H2S-50_110-304"),
    ("Sensor_Optical", "KPS-3227"),
    ("Sensor_Pressure", "MS5607-02BA MS5611-01BA"),
    ("Transformer", "ADT1.5-122 Wuerth_760871131"),
    ("Transistor_BJT", "320S14-U"),
    (
        "Transistor_FET",
        "CSD25402Q3A DMG9926UDM IGO60R070D1 IGOT60R070D1",
    ),
];

#[test]
fn legacy_stacks_keep_every_pad_and_role_on_reload() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("stacks.tsm");
    let libs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/kicad");
    for &(lib, names) in PARTS {
        let items = files::load(&libs.join(format!("{lib}.kicad_sym")), None)?;
        for name in names.split_whitespace() {
            let item = items
                .iter()
                .find(|it| it.name == name)
                .ok_or_else(|| format!("{lib}/{name} missing"))?;
            let Asset::Symbol(symbol) = &item.asset else {
                return Err(name.into());
            };
            let units = match name {
                "ADA4940-2" => 3..=4,
                "320S14-U" => 1..=4,
                _ => 1..=1,
            };
            for unit in units {
                let mut editor = crate::Editor::default();
                let entry =
                    placement(item, unit, 1).map_err(|why| format!("{name} unit {unit} {why}"))?;
                let state = editor.place_model(&entry, Point::new(100, 100))?;
                editor.save(&path)?;
                let saved = crate::Editor::default().open(&path)?;
                assert_eq!(saved.parts, state.parts, "{name}");
                let part = &saved.parts[0];
                let body = library_symbol::embedded(part).ok_or("lost symbol")?;
                let expected: Vec<_> = symbol
                    .pins
                    .iter()
                    .filter(|p| {
                        (p.unit == 0 || p.unit == unit)
                            && p.style <= 1
                            && !(p.hidden && p.electrical == "no_connect")
                    })
                    .collect();
                assert_eq!(expected, body.pins.iter().collect::<Vec<_>>(), "{name}");
                let labels: &[&str] = match name {
                    // NexFET footprint pad 5 covers the shared source.
                    "CSD25402Q3A" => &["D", "D", "D", "G", "S"],
                    "DMG9926UDM" => &["S1", "D1/D2", "S2", "G2", "D1/D2", "G1"],
                    _ => &[],
                };
                for (index, label) in labels.iter().enumerate() {
                    let number = (index + 1).to_string();
                    let pad = body
                        .pins
                        .iter()
                        .find(|p| p.number == number)
                        .ok_or("lost FET pad")?;
                    assert_eq!(pad.name, *label, "{name} pad {number}");
                }
                let places = part.pin_places();
                let mut shared = false;
                for pad in expected.iter().filter(|p| p.hidden) {
                    let anchor = expected
                        .iter()
                        .find(|p| !p.hidden && p.position_nm == pad.position_nm)
                        .ok_or("missing anchor")?;
                    let at = |number: &str| {
                        places
                            .iter()
                            .find(|(id, _)| *id == number)
                            .map(|p| p.1)
                            .ok_or("missing pad")
                    };
                    assert_eq!(at(&pad.number)?, at(&anchor.number)?, "{name}");
                    shared = true;
                }
                assert!(shared, "{name} unit {unit}");
            }
        }
    }
    Ok(())
}

#[test]
fn one_output_stack_is_one_driver_but_both_pads_are_wired() -> Result<(), String> {
    let f = Fixture::new()?;
    f.write(
        "stack.kicad_sym",
        r#"(kicad_symbol_lib(version 20241209)(symbol "Pair"
      (symbol "Pair_1_1"
        (pin output line(at 0 0 0)(length 2.54)(hide yes)(name "OUT")(number "8"))
        (pin output line(at 0 0 0)(length 2.54)(name "OUT")(number "7")))))"#,
    )?;
    let items = files::load(&f.0.join("stack.kicad_sym"), None)?;
    let mut editor = crate::Editor::default();
    let from = Point::new(10, 10);
    let entry = placement(&items[0], 1, 1)?;
    let id = editor.place_model(&entry, from)?.parts[0].id;
    let to = Point::new(10, 15);
    editor.edit(crate::Edit::Wire { from, to })?;
    let path = f.0.join("stack.tsm");
    for drivers in 1..=2 {
        if drivers == 2 {
            editor.place_model(&entry, to)?;
        }
        editor.save(&path)?;
        let doc = tiara_core::macro_file::read(&path)
            .map_err(|e| e.to_string())?
            .circuit;
        let net = netlist::net_at(&doc, from).ok_or("missing net")?;
        assert_eq!(net.pins.len(), 2 * drivers);
        for n in ["7", "8"] {
            assert!(net.pins.contains(&(id, n.to_owned())));
        }
        let erc = tiara_core::rules_check::schematic_of(&doc);
        let node = &erc.connectivity_source[0];
        assert_eq!(node.pins.len(), drivers);
        assert_eq!(node.floating, drivers == 1);
        assert!(node.pins.iter().all(|p| p.name.ends_with(".7")));
    }
    Ok(())
}
