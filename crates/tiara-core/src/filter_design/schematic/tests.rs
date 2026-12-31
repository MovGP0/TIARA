use super::*;
use crate::{
    filter_design::math::calculate,
    filter_report::{Approximation, Selectivity},
};
use tiara_circuit::{spice_commands::parse_number, spice_netlist};
use tiara_format_ports::Export;
use tiara_format_tsm::{Macro, Tsm};

#[test]
fn active_series_and_shunt_coils_survive_draft_export() -> Result<(), String> {
    for series_first in [true, false] {
        let spec = Spec {
            selectivity: if series_first {
                Selectivity::Lowpass
            } else {
                Selectivity::Highpass
            },
            approximation: Approximation::Butterworth,
            realisation: Realisation::Active,
            amplifier: None,
            series_first,
            pass_db: 3.,
            stop_db: 15.,
            pass_db2: None,
            stop_db2: None,
            edges: vec![100., 1000.],
            resistance: 1e6,
            capacitance: 1e-8,
            start_hz: 10.,
            stop_hz: 1e4,
        };
        let design = calculate(&spec)?;
        let [
            Branch {
                elements: Elements::L(coil),
                ..
            },
        ] = design.ladder.as_slice()
        else {
            return Err("The test requires exactly one coil.".into());
        };
        let draft = Macro {
            name: "Filter".into(),
            circuit: build(&spec, &design)?,
            ..Macro::default()
        };
        let mut bytes = Vec::new();
        Tsm.export(&draft, &mut bytes)
            .map_err(|why| why.to_string())?;
        let restored = tiara_format_tsm::decode(&bytes)
            .map_err(|why| why.to_string())?
            .circuit;
        assert!(restored.virtual_connection_errors().is_empty());
        assert!(
            restored
                .parts()
                .iter()
                .all(|part| draft_symbols::for_part(part).is_some())
        );
        let netlist = spice_netlist::of(&restored, "Filter");
        assert_eq!(netlist, spice_netlist::of(&draft.circuit, "Filter"));
        assert!(netlist.wanting.is_empty(), "{:?}", netlist.wanting);
        let rows: Vec<_> = netlist
            .lines
            .iter()
            .map(|line| line.split_whitespace().collect::<Vec<_>>())
            .collect();
        let card = |name| {
            rows.iter()
                .find(|row| row[0] == name)
                .ok_or("Missing filter component")
        };
        let (source, load, store, forward, feedback) = (
            card("R1")?,
            card("R2")?,
            card("C1")?,
            card("G1")?,
            card("G2")?,
        );
        assert_eq!(rows.len(), 6);
        assert_eq!(&card("V1")?[1..], [source[1], "0", "DC", "0", "AC", "2"]);
        assert_eq!(
            &load[1..],
            [
                spice_netlist::output_markers(&restored)?[0].node.as_str(),
                "0",
                "1meg"
            ]
        );
        assert_eq!(source[3], "1meg");
        assert_eq!(&store[2..], ["0", "10n"]);
        let a = source[2];
        let b = if series_first { load[1] } else { "0" };
        assert_ne!(a, b);
        assert_eq!(&forward[1..5], [a, b, store[1], "0"]);
        assert_eq!(&feedback[1..5], ["0", store[1], a, b]);
        assert_eq!(feedback[5], forward[5]);
        let gm = parse_number(forward[5])?;
        assert!((spec.capacitance / gm.powi(2) / coil - 1.).abs() < 1e-9);
    }
    Ok(())
}
