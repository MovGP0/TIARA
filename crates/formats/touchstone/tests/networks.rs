use std::{io, path::Path};
use tiara_format_ports::{Export, ExportMapper, Import};
use tiara_format_touchstone::{Touchstone, decode, encode};

#[test]
fn rf_examples_preserve_networks_and_file_records() -> io::Result<()> {
    for (ports, name) in [
        (1, "s_ba597.s1p"),
        (2, "s_bfp405.s2p"),
        (4, "Directional_coupler/CP20408A-10/CP20408A-10.S4P"),
    ] {
        let adapter = Touchstone { ports };
        let input = std::fs::read(Path::new(env!("TIARA_EXAMPLES")).join("RF").join(name))?;
        let document = decode(&input, ports)?;
        let mut bytes = Vec::new();
        encode(&document, &mut bytes)?;
        assert_eq!(decode(&bytes, ports)?, document);
        let network = adapter.import(&input)?;
        assert_eq!(network.parameters.len(), ports * ports);
        assert!(network.parameters[0].len() > 10);
        bytes.clear();
        adapter.export(&network, &mut bytes)?;
        assert_eq!(adapter.import(&bytes)?, network);
    }
    Ok(())
}

#[test]
fn two_port_order_and_per_port_reference() -> io::Result<()> {
    let adapter = Touchstone { ports: 2 };
    let mut model = adapter.import(b"# MHz S RI R 50\n1 11 0 21 0\n12 0 22 0 ! comment")?;
    assert_eq!(model.parameters[1][0].first.to_bits(), 12.0_f64.to_bits());
    assert_eq!(model.parameters[2][0].first.to_bits(), 21.0_f64.to_bits());
    assert_eq!(
        model.parameters[0][0].frequency.to_bits(),
        1e6_f64.to_bits()
    );
    let mut bytes = Vec::new();
    adapter.export(&model, &mut bytes)?;
    assert_eq!(bytes, b"# Hz S RI R 50\n1000000 11 0 21 0 12 0 22 0\n");
    model.port_references[1] = 75.0;
    let v2=b"[Version] 2.0\n# Hz S RI R 50\n[Number of Ports] 2\n[Two-Port Data Order] 12_21\n[Number of Frequencies] 1\n[Reference] 50\n75\n[Network Data]\n1000000 11\n0 12 0 21 0 22 0\n[End]";
    assert_eq!(adapter.import(v2)?, model);
    bytes.clear();
    adapter.export(&model, &mut bytes)?;
    assert_eq!(adapter.import(&bytes)?, model);
    model.parameters[1][0].frequency = 123.0;
    assert!(adapter.to_record(&model).is_err());
    Ok(())
}

#[test]
fn db_and_default_ma_are_converted() -> io::Result<()> {
    let adapter = Touchstone { ports: 1 };
    for text in ["# S DB\n1 20 90", "#\n1 10 90"] {
        let model = adapter.import(text.as_bytes())?;
        let value = model.parameters[0][0];
        assert_eq!(value.frequency.to_bits(), 1e9_f64.to_bits());
        assert!(value.first.abs() < 1e-12 && (value.second - 10.0).abs() < 1e-12);
    }
    Ok(())
}

#[test]
fn reject_invalid_or_unsupported_measurements() {
    let adapter = Touchstone { ports: 1 };
    for text in [
        "#\n1 2",
        "# S RI\n1 NaN 0",
        "# S DB\n1 99999 0",
        "# Z RI\n1 2 3",
        "#\n1 2 3 4",
        "#\n1 1 1\n1 1 2",
        "# R -20\n1 2 3",
        "[Version] 2.0\n#\n[Number of Ports] 1\n[Number of Frequencies] 2\n[Network Data]\n1 1 1\n[End]",
    ] {
        assert!(adapter.import(text.as_bytes()).is_err(), "{text}");
    }
    assert!(decode(b"#\n1 1 1", usize::MAX).is_err());
}
