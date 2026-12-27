use super::Fixture;
use super::cern::{check, find, library};
use super::wiring::{probe_unit, verify_wired_styles};
use tiara_parts::drawing::Geometry;

#[test]
fn panasonic_socket_overlays_have_only_the_two_oriented_coil_terminals() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("socket.tsm");
    let items = library("Relays")?;
    for (name, positive_left) in [("SFS3_a", true), ("SFS3_a [alt]", false)] {
        let item = find(&items, &format!("REL_PANASONIC_{name}"))?;
        let coil = verify_wired_styles(item, 1, &path)?;
        assert_eq!(coil.pins.len(), 2);
        check(&coil, "1", "COIL+", "passive")?;
        check(&coil, "2", "COIL-", "passive")?;
        let positive = coil.terminal("1").ok_or("positive")?.position_nm[0];
        let negative = coil.terminal("2").ok_or("negative")?.position_nm[0];
        assert_eq!(positive < negative, positive_left);
    }
    Ok(())
}

#[test]
fn tq_bridging_contacts_are_distinguished_in_both_styles() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("tq.tsm");
    let items = library("Relays")?;
    for (model, bridging, latching) in [
        ("TQ2", false, false),
        ("TQ2-2M", true, false),
        ("TQ2-L2", false, true),
    ] {
        let item = find(&items, &format!("REL_PANASONIC_{model}"))?;
        let coil = verify_wired_styles(item, 1, &path)?;
        if latching {
            check(&coil, "1", "SET+", "passive")?;
            check(&coil, "5", "SET-", "passive")?;
            let reset = verify_wired_styles(item, 2, &path)?;
            check(&reset, "10", "RESET+", "passive")?;
            check(&reset, "6", "RESET-", "passive")?;
        } else {
            check(&coil, "1", "COIL+", "passive")?;
            check(&coil, "10", "COIL-", "passive")?;
            for pad in ["5", "6"] {
                check(&coil, pad, "NU", "no_connect")?;
            }
        }
        let first = if latching { 3 } else { 2 };
        for (unit, pads) in (first..).zip([["3", "2", "4"], ["8", "9", "7"]]) {
            let pole = verify_wired_styles(item, unit, &path)?;
            for (pad, label) in pads.into_iter().zip(["C", "NC", "NO"]) {
                check(&pole, pad, label, "passive")?;
            }
            let (_, standard) = probe_unit(item, unit, 1, &[], &path)?;
            let marked = standard
                .artwork
                .graphics
                .iter()
                .any(|g| matches!(&g.geometry,Geometry::Text{label} if label.value=="MBB"));
            assert_eq!(marked, bridging);
            // IEC 60617-7, 07-02-06 has a transverse bar at the blade tip.
            let bar=pole.artwork.graphics.iter().any(|g|matches!(&g.geometry,
                Geometry::Polyline{points} if points.as_slice()==[[10_430_000,2_190_000],[10_730_000,1_210_000]]));
            assert_eq!(bar, bridging);
        }
    }
    Ok(())
}

#[test]
fn panasonic_coils_distinguish_set_reset_and_unused_pins() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("coils.tsm");
    let items = library("Relays")?;
    for (models, left, right, labels) in [
        ("AGN200|AGQ200A", "1", "8", ["COIL+", "COIL-"]),
        ("DK1A", "6", "1", ["COIL+", "COIL-"]),
        ("NC4D-JP", "5", "4", ["COIL+", "COIL-"]),
        ("SP2-P|SP4-P|SF4D|SFS3", "1", "2", ["COIL+", "COIL-"]),
        ("DK2A", "8", "1", ["COIL+", "COIL-"]),
        ("DS1E", "1", "6", ["COIL+", "COIL-"]),
        ("DS2E 1 Coil|DSP1", "1", "16", ["COIL+", "COIL-"]),
        ("DSP2A-L2", "1", "16", ["SET+", "SET-"]),
        ("JS1", "2", "5", ["COIL", "COIL"]),
        ("ST1", "4", "1", ["COIL+", "COIL-"]),
        ("S2|S4EB|TX2|TX2-TH|TXS2SS", "1", "12", ["COIL+", "COIL-"]),
        ("TXS2-L", "1", "12", ["SET+/RESET-", "SET-/RESET+"]),
    ] {
        for model in models.split('|') {
            let item = find(&items, &format!("REL_PANASONIC_{model}"))?;
            let coil = verify_wired_styles(item, 1, &path)?;
            check(&coil, left, labels[0], "passive")?;
            check(&coil, right, labels[1], "passive")?;
            let extra = matches!(model, "S2" | "S4EB");
            assert_eq!(coil.pins.len(), if extra { 4 } else { 2 });
            if extra {
                for pad in ["6", "7"] {
                    check(&coil, pad, "NU", "no_connect")?;
                }
            } else if model == "DSP2A-L2" {
                let reset = verify_wired_styles(item, 2, &path)?;
                assert_eq!(reset.pins.len(), 2);
                check(&reset, "2", "RESET+", "passive")?;
                check(&reset, "15", "RESET-", "passive")?;
            }
        }
    }
    Ok(())
}

#[test]
fn panasonic_transfer_contacts_keep_common_break_make_order() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("transfer.tsm");
    let items = library("Relays")?;
    for (models, poles) in [
        ("AGN200|AGQ200A", &[[3, 2, 4], [6, 7, 5]][..]),
        ("DS1E", &[[7, 10, 12]]),
        ("DS2E 1 Coil", &[[4, 6, 8], [13, 11, 9]]),
        ("JS1", &[[1, 4, 3]]),
        (
            "NC4D-JP",
            &[[1, 15, 16], [2, 14, 13], [7, 11, 12], [8, 10, 9]],
        ),
        ("SP2-P", &[[6, 5, 7], [9, 10, 8]]),
        (
            "SP4-P",
            &[[6, 5, 7], [9, 10, 8], [12, 11, 13], [15, 16, 14]],
        ),
        ("TX2|TX2-TH|TXS2-L|TXS2SS", &[[4, 3, 5], [9, 10, 8]]),
    ] {
        for model in models.split('|') {
            let item = find(&items, &format!("REL_PANASONIC_{model}"))?;
            for (unit, pads) in (2..).zip(poles) {
                let pole = verify_wired_styles(item, unit, &path)?;
                assert_eq!(pole.pins.len(), 3);
                for (pad, label) in pads.iter().zip(["C", "NC", "NO"]) {
                    check(&pole, &pad.to_string(), label, "passive")?;
                }
            }
        }
    }
    Ok(())
}

#[test]
fn panasonic_make_and_break_poles_keep_their_resting_states() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("poles.tsm");
    let items = library("Relays")?;
    for (model, first, poles) in [
        ("DK1A", 2, &[(3, 4, "NO")][..]),
        ("DK2A", 2, &[(3, 4, "NO"), (6, 5, "NO")]),
        (
            "SFS3",
            2,
            &[(4, 3, "NC"), (5, 6, "NO"), (7, 8, "NO"), (9, 10, "NO")],
        ),
        (
            "SF4D",
            2,
            &[
                (6, 5, "NC"),
                (7, 8, "NO"),
                (10, 9, "NO"),
                (11, 12, "NC"),
                (14, 13, "NO"),
                (15, 16, "NC"),
                (18, 17, "NC"),
                (19, 20, "NO"),
            ],
        ),
        ("DSP1", 2, &[(5, 8, "NO"), (12, 9, "NC")]),
        ("DSP2A-L2", 3, &[(5, 8, "NO"), (12, 9, "NO")]),
        ("ST1", 2, &[(8, 7, "NO"), (5, 6, "NC")]),
        (
            "S2",
            2,
            &[(3, 2, "NC"), (4, 5, "NO"), (9, 8, "NC"), (10, 11, "NO")],
        ),
        (
            "S4EB",
            2,
            &[(3, 2, "NO"), (4, 5, "NO"), (9, 8, "NO"), (10, 11, "NO")],
        ),
    ] {
        let item = find(&items, &format!("REL_PANASONIC_{model}"))?;
        for (unit, (common, pad, state)) in (first..).zip(poles) {
            let pole = verify_wired_styles(item, unit, &path)?;
            assert_eq!(pole.pins.len(), 2);
            check(&pole, &common.to_string(), "C", "passive")?;
            check(&pole, &pad.to_string(), state, "passive")?;
        }
    }
    Ok(())
}
