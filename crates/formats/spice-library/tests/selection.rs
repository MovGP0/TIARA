use std::io;
use tiara_format_spice_library::selection::select;

#[test]
fn shared_dependencies_are_emitted_once_in_source_order() -> io::Result<()> {
    let source = ".MODEL base D(IS=1p\n+ N=1) ; tail\n\
                  .model derived AKO:base D\n\
                  .subckt outer a b\nXstage a b inner PARAMS: g=3\n.ends\n\
                  .subckt broken x y\nXbad x y missing\n.ends\n";
    let second = ".SUBCKT INNER p n PARAMS: g=1\nD1 p n Derived\n.ENDS inner\n.end\n";
    let cards = select([source, second], ["Outer", "inner", "BASE"])?;
    assert_eq!(
        cards.unwrap_or_default(),
        [
            ".MODEL base D(IS=1p  N=1)",
            ".model derived AKO:base D",
            ".subckt outer a b",
            "Xstage a b inner PARAMS: g=3",
            ".ends",
            ".SUBCKT INNER p n PARAMS: g=1",
            "D1 p n Derived",
            ".ENDS inner",
        ]
    );
    Ok(())
}

#[test]
fn repository_examples_select_one_model_from_each_library() -> io::Result<()> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../../TIARA2/TIARA/examples/Spice");
    for (file, name) in [
        ("diodes.lib", "BA582_X"),
        ("transist.lib", "BC237BP_X"),
        ("spicetst.lib", "xMAX4200"),
    ] {
        let bytes = std::fs::read(dir.join(file))?;
        let source = String::from_utf8_lossy(&bytes);
        let cards = select([source.as_ref()], [name])?.unwrap_or_default();
        assert!(
            cards
                .first()
                .is_some_and(|card| card.split_whitespace().nth(1) == Some(name)),
            "{file}"
        );
        assert!(
            cards
                .iter()
                .filter(|card| card.to_ascii_uppercase().starts_with(".SUBCKT"))
                .count()
                <= 1
        );
    }
    Ok(())
}

#[test]
fn invalid_dependencies_only_block_their_callers() {
    for (body, detail) in [
        ("X1 a b absent", "ABSENT"),
        ("X1 a b LOOP", "LOOP"),
        ("X1 a b child PARAMS:", "X1"),
        ("D1 a b dup", "DUP"),
    ] {
        let source = format!(
            ".model good D\n.model dup D\n.model DUP D\n\
                              .subckt loop a b\n{body}\n.ends\n"
        );
        assert!(matches!(select([source.as_str()], ["good"]), Ok(Some(_))));
        let result = select([source.as_str()], ["loop"]);
        assert!(
            matches!(&result, Err(error) if error.to_string().contains(detail)),
            "{result:?}"
        );
    }
}

#[test]
fn keep_include_context_for_relative_paths_global_settings_and_unknown_devices() -> io::Result<()> {
    for source in [
        ".param tempco=1\n.model part D",
        ".subckt part a b\n.include \"other.lib\"\n.ends",
        ".subckt part a b\nUvendor a b extra\n.ends",
    ] {
        assert_eq!(select([source], ["part"])?, None);
    }
    assert!(select(["<Encrypted Library>\n.model part D"], ["part"]).is_err());
    Ok(())
}

#[test]
fn required_vendor_parameters_survive_but_unrelated_dialects_do_not() -> io::Result<()> {
    let source = ".model FET NJF(VTO=-2 VENDOR_OPTION=7)\n\
                  .subckt ignored p n\nUvendor p n extra\n.ends";
    assert_eq!(
        select([source], ["fet"])?.unwrap_or_default(),
        [".model FET NJF(VTO=-2 VENDOR_OPTION=7)"]
    );
    Ok(())
}
