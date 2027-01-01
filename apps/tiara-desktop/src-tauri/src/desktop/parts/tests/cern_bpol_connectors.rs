use super::cern::{find, library};
use super::cern_bpol_modules::{labels, signal};
use super::wiring::probe_unit;
use super::{Asset, Fixture};

#[test]
fn bpol_connectors_keep_each_physical_pad_and_omit_nonexistent_exposed_pads() -> Result<(), String>
{
    let items = library("Connectors")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("carrier.tsm");
    for (name, count) in [
        ("JAE_SM3ZS067U215AB", 69_u16),
        ("JAE_SM3ZS067U215AB_bPOL48toXX_V2.0", 69),
        ("SAMTEC_FTSH-111-04-F-DV_bPOL12V_CPL", 22),
        ("SAMTEC_FTSH-111-04-F-DV_bPOL12V_CPL [alt]", 22),
        ("SAMTEC_SFM-106-01-L-D-A_bPOL12V_MP", 12),
        ("SAMTEC_SFM-106-01-L-D-A_bPOL2V5", 12),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.to_owned());
        };
        assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"]);
        let mut seen = 0;
        for unit in 1..=if count == 69 { 2 } else { 1 } {
            let (ends, a) = probe_unit(item, unit, 1, &[], &saved)?;
            let (other, b) = probe_unit(item, unit, 2, &[], &saved)?;
            assert_eq!(ends, other);
            assert_eq!(a.pins, b.pins);
            let legends = labels(&b);
            assert_eq!(labels(&a), legends);
            let generic = name == "JAE_SM3ZS067U215AB";
            let paired = name.ends_with("[alt]");
            let table = if count == 69 {
                if unit == 1 { 34 } else { 33 }
            } else {
                usize::from(count)
            };
            let mut expected = 0;
            for pad in 1..=if count == 69 { 77 } else { count } {
                if count == 69 && ((12..=19).contains(&pad) || pad % 2 != unit % 2) {
                    continue;
                }
                let id = pad.to_string();
                let pin = b
                    .terminal(&id)
                    .ok_or_else(|| format!("{name} lost {pad}"))?;
                assert_eq!(pin.name, id);
                assert_eq!(pin.electrical, "passive");
                assert_eq!(pin.shape, "line");
                assert_eq!(pin.length_nm, 5_080_000);
                let right = paired && pad % 2 == 0;
                let row = match pad {
                    76 | 77 => 38,
                    _ if paired => pad.div_ceil(2),
                    _ if count == 69 && pad >= 20 => pad.div_ceil(2) - 2,
                    _ if count == 69 => pad.div_ceil(2),
                    _ => pad,
                };
                assert_eq!(pin.angle, if right { 180 } else { 0 });
                assert_eq!(
                    pin.position_nm,
                    [
                        if right { 12_700_000 } else { -5_080_000 },
                        -i32::from(row) * 2_540_000
                    ]
                );
                if !generic && !paired && pad <= 75 {
                    assert_eq!(legends[expected], signal(table, pad), "{name} {pad}");
                }
                expected += 1;
            }
            let end = if generic || paired { 0 } else { table };
            assert_eq!(legends[end], if count == 69 { "HOLD" } else { "1" });
            if count == 69 {
                assert_eq!(
                    &legends[end + 1..end + 11],
                    ["1", "11", "21", "75", "2", "10", "20", "74", "76", "77"]
                );
            } else {
                for (i, label) in legends[end..end + table].iter().enumerate() {
                    assert_eq!(*label, (i + 1).to_string());
                }
            }
            assert_eq!(b.pins.len(), expected);
            seen += expected;
        }
        assert_eq!(seen, usize::from(count));
    }
    Ok(())
}
