//! Hi-Link HLK AC-DC modules checked against the manufacturer series pages,
//! including generic AC inputs and the swapped line and neutral of the 30W C parts.

use std::collections::BTreeSet;

use super::acdc::{DOWN, Lead, UP, ac, check_module, dc};
use super::*;

const LIBRARY: &str = "Converter_ACDC";
const COUNT: usize = 45;
const REACH: i32 = 4;
const WIDE: &str = "85-265VAC or 120-350VDC";

/// Family prefixes and the number of symbols in each.
const SCOPE: &[(&str, usize)] = &[
    ("HLK-PM", 6),
    ("HLK-2M", 6),
    ("HLK-5M", 6),
    ("HLK-10M", 6),
    ("HLK-12M", 6),
    ("HLK-20M", 5),
    ("HLK-30M", 10),
];

/// Order code, output rating and any status note closing the description.
type Out = (&'static str, &'static str, &'static str);

/// Generic AC on pads 1 and 2, negative output on pad 3 and positive on pad 4.
const PM_LEADS: &[Lead] = &[
    ac("1", "AC", UP),
    ac("2", "AC", DOWN),
    dc("3", "-Vout", DOWN),
    dc("4", "+Vout", UP),
];
/// The 12W A modules put the positive output on pad 3.
const A_LEADS: &[Lead] = &[
    ac("1", "AC", UP),
    ac("2", "AC", DOWN),
    dc("3", "+Vout", UP),
    dc("4", "-Vout", DOWN),
];
/// The 30W modules take line on pad 1 and neutral on pad 2, outputs on 3 and 6.
const THIRTY_LEADS: &[Lead] = &[
    ac("1", "AC/L", UP),
    ac("2", "AC/N", DOWN),
    dc("3", "-Vout", DOWN),
    dc("6", "+Vout", UP),
];
/// The 30W C modules swap line onto pad 2 and neutral onto pad 1.
const C_LEADS: &[Lead] = &[
    ac("2", "AC/L", UP),
    ac("1", "AC/N", DOWN),
    dc("3", "-Vout", DOWN),
    dc("6", "+Vout", UP),
];

const PM_OUT: &[Out] = &[
    ("01", "5V 600mA", ""),
    ("03", "3.3V 1000mA", ""),
    ("09", "9V 330mA", ""),
    ("12", "12V 250mA", ""),
    ("15", "15V 200mA", ""),
    ("24", "24V 125mA", ""),
];
const TWO_OUT: &[Out] = &[
    ("03", "3.3V 600mA", ""),
    ("05", "5V 400mA", ""),
    ("09", "9V 230mA", ""),
    ("12", "12V 170mA", ""),
    ("15", "15V 130mA", ""),
    ("24", "24V 83mA", ""),
];
const FIVE_OUT: &[Out] = &[
    ("03", "3.3V 1500mA", ""),
    ("05", "5V 1000mA", ""),
    ("09", "9V 560mA", ""),
    ("12", "12V 420mA", ""),
    ("15", "15V 333mA", ""),
    ("24", "24V 208mA", ""),
];
const TEN_OUT: &[Out] = &[
    ("03", "3.3V 3000mA", ""),
    ("05", "5V 2000mA", ""),
    ("09", "9V 1100mA", ""),
    ("12", "12V 830mA", ""),
    ("15", "15V 660mA", ""),
    ("24", "24V 420mA", ""),
];
const TWELVE_OUT: &[Out] = &[
    ("03", "3.3V 3000mA", ""),
    ("05", "5V 2400mA", ""),
    ("09", "9V 1333mA", ""),
    ("12", "12V 1000mA", ""),
    ("15", "15V 800mA", ""),
    ("24", "24V 500mA", ""),
];
const TWENTY_OUT: &[Out] = &[
    ("05", "5V 4000mA", ""),
    ("09", "9V 2200mA", ""),
    ("12", "12V 1600mA", ""),
    ("15", "15V 1300mA", ""),
    ("24", "24V 830mA", ""),
];
const THIRTY_OUT: &[Out] = &[
    ("05", "5V 6000mA", ", provisional"),
    ("09", "9V 3300mA", ""),
    ("12", "12V 2500mA", ""),
    ("15", "15V 2000mA", ""),
    ("24", "24V 1250mA", ""),
];
const C_OUT: &[Out] = &[
    ("05", "5V 5000mA", ", in development"),
    ("09", "9V 3100mA", ""),
    ("12", "12V 2500mA", ""),
    ("15", "15V 2000mA", ""),
    ("24", "24V 1250mA", ""),
];

/// A family; `part` names its members with `xx` standing for the order code.
struct Series {
    part: &'static str,
    footprint: &'static str,
    watts: u8,
    mains: &'static str,
    sheet: &'static str,
    leads: &'static [Lead],
    outputs: &'static [Out],
}

const SERIES: &[Series] = &[
    Series {
        part: "HLK-PMxx",
        footprint: "HLK-PMxx",
        watts: 3,
        mains: WIDE,
        sheet: "https://www.hlktech.com/en/Goods-12.html",
        leads: PM_LEADS,
        outputs: PM_OUT,
    },
    Series {
        part: "HLK-2Mxx",
        footprint: "HLK-2Mxx",
        watts: 2,
        mains: "90-245VAC",
        sheet: "https://www.hlktech.com/en/Goods-39.html",
        leads: PM_LEADS,
        outputs: TWO_OUT,
    },
    Series {
        part: "HLK-5Mxx",
        footprint: "HLK-5Mxx",
        watts: 5,
        mains: WIDE,
        sheet: "https://www.hlktech.com/en/Goods-16.html",
        leads: PM_LEADS,
        outputs: FIVE_OUT,
    },
    Series {
        part: "HLK-10Mxx",
        footprint: "HLK-10Mxx",
        watts: 10,
        mains: WIDE,
        sheet: "https://www.hlktech.com/en/Product/Details/29",
        leads: PM_LEADS,
        outputs: TEN_OUT,
    },
    Series {
        part: "HLK-12MxxA",
        footprint: "HLK-12MxxA",
        watts: 12,
        mains: "85-264VAC or 70-350VDC",
        sheet: "https://hilinkpower.com/Uploads/ProductClass/yg1ykzrxqhytj.pdf",
        leads: A_LEADS,
        outputs: TWELVE_OUT,
    },
    Series {
        part: "HLK-20Mxx",
        footprint: "HLK-20Mxx",
        watts: 20,
        mains: WIDE,
        sheet: "https://www.hlktech.com/en/Goods-49.html",
        leads: PM_LEADS,
        outputs: TWENTY_OUT,
    },
    Series {
        part: "HLK-30Mxx",
        footprint: "HLK-30Mxx",
        watts: 30,
        mains: WIDE,
        sheet: "https://www.hlktech.com/en/Goods-332.html",
        leads: THIRTY_LEADS,
        outputs: THIRTY_OUT,
    },
    Series {
        part: "HLK-30MxxC",
        footprint: "HLK-30Mxx",
        watts: 30,
        mains: WIDE,
        sheet: "https://www.hlktech.com/en/Goods-331.html",
        leads: C_LEADS,
        outputs: C_OUT,
    },
];

fn expected(series: &Series, name: &str, (_, rating, note): Out) -> [(&'static str, String); 6] {
    let &Series {
        part,
        footprint,
        watts,
        mains,
        sheet,
        ..
    } = series;
    let stem = part
        .split("xx")
        .next()
        .unwrap_or(part)
        .replacen('-', "?", 1);
    [
        ("Value", name.to_owned()),
        (
            "Footprint",
            format!("{LIBRARY}:{LIBRARY}_Hi-Link_{footprint}"),
        ),
        ("Datasheet", sheet.to_owned()),
        (
            "Description",
            format!("Hi-Link {watts}W series AC-DC module, {rating} continuous, {mains}{note}"),
        ),
        (
            "ki_keywords",
            format!("Hi-Link {part} AC-DC isolated power supply {watts}W {rating}"),
        ),
        ("ki_fp_filters", format!("Converter*ACDC*Hi?Link*{stem}*")),
    ]
}

fn check_matrix(names: &BTreeSet<String>) {
    assert_eq!(names.len(), COUNT, "Hi-Link AC-DC rows");
    for &(prefix, count) in SCOPE {
        let found = names.iter().filter(|name| name.starts_with(prefix)).count();
        assert_eq!(found, count, "{prefix} rows");
    }
    let variants = names
        .iter()
        .filter(|name| name.starts_with("HLK-30M") && name.ends_with('C'));
    assert_eq!(variants.count(), 5, "HLK-30MxxC rows");
}

fn check_owned(items: &[Item], names: &BTreeSet<String>) {
    let owned: BTreeSet<String> = items
        .iter()
        .filter(|item| item.name.starts_with("HLK-"))
        .map(|item| item.name.clone())
        .collect();
    assert_eq!(&owned, names, "Hi-Link AC-DC records");
}

#[test]
fn hilink_ac_matrix_is_complete() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Converter_ACDC.kicad_sym");
    let items = files::load(&path, None)?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("hilink_ac.tsm");
    let mut names = BTreeSet::new();
    for series in SERIES {
        for &out in series.outputs {
            let name = series.part.replace("xx", out.0);
            check_module(
                &items,
                &name,
                &saved,
                series.leads,
                REACH,
                expected(series, &name, out),
            )?;
            assert!(names.insert(name), "duplicate Hi-Link rows");
        }
    }
    check_matrix(&names);
    check_owned(&items, &names);
    Ok(())
}
