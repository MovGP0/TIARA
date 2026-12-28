use super::*;
use tiara_circuit::{library_symbol, schematic_document::Point};

const SOT: &str = "Package_TO_SOT_SMD:SOT-23-5";
const MSOP: &str = "Package_SO:MSOP-8_3x3mm_P0.65mm";
const DIODES: &str = "https://www.diodes.com/datasheet/download/AP131.pdf";
const MIC5205_PDF: &str = "https://ww1.microchip.com/downloads/en/DeviceDoc/20005785A.pdf";
const MIC5219_PDF: &str = "https://ww1.microchip.com/downloads/en/DeviceDoc/MIC5219-500mA-Peak-Output-LDO-Regulator-DS20006021A.pdf";
const MAXLINEAR: &str = "https://www.maxlinear.com/ds/spx3819.pdf";

// Lookalikes with the wrong lead count, body, pitch or exposed pad.
const CANDIDATES: [(&str, &str); 11] = [
    ("Package_TO_SOT_SMD", "SOT-23-5"),
    ("Package_TO_SOT_SMD", "SOT-23-5_HandSoldering"),
    ("Package_TO_SOT_SMD", "TSOT-23-5"),
    ("Package_TO_SOT_SMD", "SOT-23-6"),
    ("Package_TO_SOT_SMD", "SOT-23-3"),
    ("Package_TO_SOT_SMD", "SOT-23"),
    ("Package_TO_SOT_SMD", "SOT-353_SC-70-5"),
    ("Package_SO", "MSOP-8_3x3mm_P0.65mm"),
    ("Package_SO", "MSOP-8-1EP_3x3mm_P0.65mm_EP1.68x1.88mm"),
    ("Package_SO", "MSOP-10_3x3mm_P0.5mm"),
    ("Package_SO", "TSSOP-8_3x3mm_P0.65mm"),
];

struct Expected {
    name: String,
    datasheet: &'static str,
    description: String,
    keywords: String,
    msop: bool,
    adjustable: bool,
}

fn microchip(
    part: &str,
    datasheet: &'static str,
    rating: &str,
    noise: &str,
    voltages: &[&str],
    msop: bool,
) -> Vec<Expected> {
    let (suffix, package) = if msop {
        ("YMM", "MSOP-8")
    } else {
        ("YM5", "SOT-23-5")
    };
    let fixed = voltages.iter().map(|volts| {
        (
            format!("{part}-{volts}{suffix}"),
            format!("fixed {volts}V output"),
            "fixed",
        )
    });
    let adjustable = std::iter::once((
        format!("{part}{suffix}"),
        "adjustable output".to_owned(),
        "adjustable",
    ));
    fixed
        .chain(adjustable)
        .map(|(name, output, kind)| Expected {
            name,
            datasheet,
            description: format!("{rating} low dropout linear regulator, {output}, {package}"),
            keywords: format!("{rating} {noise} LDO linear voltage regulator {kind} positive"),
            msop,
            adjustable: kind == "adjustable",
        })
        .collect()
}

fn spx3819() -> Vec<Expected> {
    let fixed = ["1-2", "1-5", "1-8", "2-5", "3-0", "3-3", "5-0"].map(|code| {
        let volts = code.replace('-', ".");
        (
            format!("SPX3819M5-L-{code}"),
            format!("Fixed Output {volts}V"),
            format!("{volts}V"),
        )
    });
    let adjustable = (
        "SPX3819M5-L".to_owned(),
        "Adjustable".to_owned(),
        "ADJ".to_owned(),
    );
    fixed
        .into_iter()
        .chain(std::iter::once(adjustable))
        .map(|(name, output, tag)| Expected {
            adjustable: tag == "ADJ",
            name,
            datasheet: MAXLINEAR,
            description: format!("500mA Low drop-out regulator, {output}, SOT-23-5"),
            keywords: format!("REGULATOR LDO {tag}"),
            msop: false,
        })
        .collect()
}

fn reference_bypass() -> Vec<Expected> {
    const LP2985_PDF: &str = "https://www.ti.com/lit/ds/symlink/lp2985.pdf";
    const LP2985_N_PDF: &str = "https://www.ti.com/lit/ds/symlink/lp2985-n.pdf";
    const TC_PDF: &str = "https://ww1.microchip.com/downloads/en/DeviceDoc/21662F.pdf";
    const LP_VOLTS: [&str; 9] = [
        "1.8", "2.5", "2.8", "2.9", "3.0", "3.1", "3.3", "5.0", "10.0",
    ];
    const TC_VOLTS: [&str; 9] = [
        "1.8", "2.5", "2.6", "2.7", "2.8", "2.85", "3.0", "3.3", "5.0",
    ];
    let lp2985 = LP_VOLTS.map(|volts| {
        let (datasheet, note) = match volts {
            "10.0" => (LP2985_PDF, ", legacy silicon (LP2985-10DBVR)"),
            "3.1" => (LP2985_N_PDF, ", LP2985-N (LP2985IM5-3.1/NOPB)"),
            _ => (LP2985_PDF, ""),
        };
        Expected {
            name: format!("LP2985-{volts}"),
            datasheet,
            description: format!(
                "150mA low-noise regulator with shutdown, 16V max input, {volts}V output, SOT-23-5{note}"
            ),
            keywords: "LDO regulator linear SOT-23-5".to_owned(),
            msop: false,
            adjustable: false,
        }
    });
    let tc = [("TC2014", "50mA"), ("TC2015", "100mA"), ("TC2185", "150mA")]
        .into_iter()
        .flat_map(|(part, rating)| {
            TC_VOLTS.map(|volts| Expected {
                name: format!("{part}-{volts}VxCTTR"),
                datasheet: TC_PDF,
                description: format!(
                    "{volts}V {rating} CMOS LDO with Shutdown and Vref Bypass, SOT-23-5"
                ),
                keywords: format!("low dropout {volts}V {rating} LDO shutdown bypass"),
                msop: false,
                adjustable: false,
            })
        });
    lp2985.into_iter().chain(tc).collect()
}

fn expected_items() -> Vec<Expected> {
    let mut all = Vec::with_capacity(86);
    for code in ["15", "18", "20", "25", "28", "29", "30", "33", "35"] {
        let (whole, tenth) = code.split_at(1);
        all.push(Expected {
            name: format!("AP131-{code}"),
            datasheet: DIODES,
            description: format!(
                "300mA low dropout linear regulator, active-high enable, {whole}.{tenth}V fixed positive output, SOT-23-5"
            ),
            keywords: "linear regulator ldo fixed positive".to_owned(),
            msop: false,
            adjustable: false,
        });
    }
    let mic5205 = [
        "2.5", "2.7", "2.8", "2.85", "2.9", "3.0", "3.1", "3.2", "3.3", "3.6", "3.8", "4.0", "5.0",
    ];
    let mic5219 = [
        "2.5", "2.6", "2.7", "2.8", "2.85", "2.9", "3.0", "3.1", "3.3", "3.6", "5.0",
    ];
    let msop = ["2.5", "2.85", "3.0", "3.3", "3.6", "5.0"];
    all.extend(microchip(
        "MIC5205",
        MIC5205_PDF,
        "150mA",
        "low-noise",
        &mic5205,
        false,
    ));
    all.extend(microchip(
        "MIC5219",
        MIC5219_PDF,
        "500mA peak",
        "ultra-low-noise",
        &mic5219,
        false,
    ));
    all.extend(microchip(
        "MIC5219",
        MIC5219_PDF,
        "500mA",
        "ultra-low-noise",
        &msop,
        true,
    ));
    all.extend(spx3819());
    all.extend(reference_bypass());
    all
}

fn check_filters(filters: &FootprintFilters, want: &Expected) -> Result<(), String> {
    for (library, candidate) in CANDIDATES {
        let accepted = if want.msop {
            candidate == "MSOP-8_3x3mm_P0.65mm"
        } else {
            candidate.starts_with("SOT-23-5")
        };
        if filters.matches(library, candidate) != accepted {
            return Err(format!(
                "{}: {library}:{candidate} should be accepted={accepted}",
                want.name
            ));
        }
    }
    Ok(())
}

fn check_metadata(item: &Item, want: &Expected) -> Result<(), String> {
    let name = want.name.as_str();
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(format!("{name} is not a symbol"));
    };
    let footprint = if want.msop { MSOP } else { SOT };
    let fields = [
        ("Reference", "U"),
        ("Value", name),
        ("Footprint", footprint),
        ("Datasheet", want.datasheet),
        ("Description", want.description.as_str()),
        ("ki_keywords", want.keywords.as_str()),
    ];
    for (field, value) in fields {
        let actual = symbol.field(field);
        if actual != value {
            return Err(format!("{name} {field}: {actual:?} != {value:?}"));
        }
    }
    let filters = FootprintFilters::parse(symbol.field("ki_fp_filters"))
        .map_err(|why| format!("{name}: {why}"))?;
    check_filters(&filters, want)
}

fn check_pins(item: &Item, msop: bool, adjustable: bool) -> Result<(), String> {
    type Pin = (&'static str, &'static str, bool);
    const IN: Pin = ("IN", "power_in", false);
    const GND: Pin = ("GND", "power_in", false);
    const STACK: Pin = ("GND", "passive", true);
    const EN: Pin = ("EN", "input", false);
    const OUT: Pin = ("OUT", "power_out", false);
    const BP: Pin = ("BP", "passive", false);
    const VIN: Pin = ("VIN", "power_in", false);
    const ON_OFF: Pin = ("ON/~{OFF}", "input", false);
    const VOUT: Pin = ("VOUT", "power_out", false);
    // Fixed-output SOT-23-5 parts labelled VIN, GND, ON/~{OFF}, BP, VOUT.
    const ALTERNATE: [&str; 4] = ["LP2985-", "TC2014-", "TC2015-", "TC2185-"];
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(format!("{} is not a symbol", item.name));
    };
    let name = &item.name;
    let alternate = ALTERNATE.iter().any(|prefix| name.starts_with(*prefix));
    if alternate && (msop || adjustable) {
        return Err(format!(
            "{name}: alternate SOT-23-5 label order applies to fixed outputs only"
        ));
    }
    // Pin 4 is the ADJ feedback input on adjustable parts, otherwise the bypass
    // capacitor terminal (BP, passive, never logic driven).
    let fourth: Pin = if adjustable {
        ("ADJ", "input", false)
    } else {
        BP
    };
    // MSOP-8 pads 5 to 8 share GND. Pads 6 to 8 are hidden in the stack.
    let labels: &[Pin] = if alternate {
        &[VIN, GND, ON_OFF, BP, VOUT]
    } else if msop {
        &[EN, IN, OUT, fourth, GND, STACK, STACK, STACK]
    } else {
        &[IN, GND, EN, fourth, OUT]
    };
    if symbol.pins.len() != labels.len() {
        return Err(format!(
            "{name}: {} pins, expected {}",
            symbol.pins.len(),
            labels.len()
        ));
    }
    for (number, &(label, kind, hidden)) in (1_u32..).zip(labels) {
        let id = number.to_string();
        let pin = symbol
            .pins
            .iter()
            .find(|pin| pin.number == id)
            .ok_or_else(|| format!("{name} missing pin {id}"))?;
        if pin.name != label || pin.electrical != kind || pin.hidden != hidden {
            return Err(format!(
                "{name} pin {id}: {} {} hidden={}",
                pin.name, pin.electrical, pin.hidden
            ));
        }
    }
    let entry = placement(item, 1, 1)?;
    let mut editor = crate::Editor::default();
    let state = editor.place_model(&entry, Point::new(100, 100))?;
    let part = state.parts.first().ok_or("no part placed")?;
    let body = library_symbol::embedded(part).ok_or("lost symbol")?;
    if body.pins.len() != labels.len() {
        return Err(format!(
            "{name}: placed symbol has {} pins",
            body.pins.len()
        ));
    }
    let places = part.pin_places();
    let at = |number: u32| {
        let id = number.to_string();
        places
            .iter()
            .find(|(pad, _)| *pad == id)
            .map(|p| p.1)
            .ok_or_else(|| format!("{name} pad {id} not placed"))
    };
    let visible = (1..=5).map(&at).collect::<Result<Vec<_>, _>>()?;
    for (index, point) in visible.iter().enumerate() {
        if visible[index + 1..].contains(point) {
            return Err(format!("{name}: pad {} shares an endpoint", index + 1));
        }
    }
    if msop {
        for number in 6..=8 {
            if at(number)? != visible[4] {
                return Err(format!("{name}: GND pad {number} not stacked on pad 5"));
            }
        }
    }
    Ok(())
}

#[test]
fn bypass_regulators_preserve_feedback_and_package_limits() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Regulator_Linear.kicad_sym");
    let items = files::load(&path, None)?;
    let expected = expected_items();
    assert_eq!(expected.len(), 86);
    for want in &expected {
        let mut matches = items.iter().filter(|item| item.name == want.name);
        let item = matches
            .next()
            .ok_or_else(|| format!("{} is missing", want.name))?;
        if matches.next().is_some() {
            return Err(format!("{} appears twice", want.name));
        }
        check_metadata(item, want)?;
        check_pins(item, want.msop, want.adjustable)?;
    }
    Ok(())
}
