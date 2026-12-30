use tiara_spice::{Error, ParameterValue, Parameters};

#[test]
fn principal_and_aliases_share_an_assignment_even_at_the_default() -> Result<(), Error> {
    let mut model = Parameters::default();
    assert_eq!(model.principal(), None);
    model.declare("Resistance", 1000.)?;
    model.alias("resistance", "r")?;
    model.set_principal("R")?;
    assert_eq!(model.principal(), Some("Resistance"));
    assert!(!model.given("r")?);
    model.set("R", 1000.)?;
    assert!(model.given("resistance")?);

    let mut instance = model.clone();
    instance.alias("R", "ohms")?;
    instance.set("ohms", 470.)?;
    assert_eq!(instance.canonical("OHMS")?, "Resistance");
    assert_eq!(instance.get("R")?, &ParameterValue::Real(470.));
    instance.reset("resistance")?;
    assert!(!instance.given("ohms")?);
    assert_eq!(instance.real("r")?.to_bits(), 1000_f64.to_bits());
    assert!(model.given("R")?);
    assert_eq!(model.get("ohms"), Err(Error::Unknown("ohms".into())));
    Ok(())
}

#[test]
fn typed_overrides_are_isolated_and_never_coerced() -> Result<(), Error> {
    let mut model = Parameters::default();
    model.declare("level", 1)?;
    model.declare("enabled", true)?;
    model.declare("family", "NPN")?;
    let mut instance = model.clone();
    instance.set("level", 3_i64)?;
    instance.set("enabled", false)?;
    instance.set("family", String::from("Pnp"))?;
    assert_eq!(instance.integer("level")?, 3);
    assert!(!instance.flag("enabled")?);
    assert_eq!(instance.text("family")?, "Pnp");
    assert_eq!(model.integer("level")?, 1);
    assert!(model.flag("enabled")?);
    assert_eq!(model.text("family")?, "NPN");
    assert_eq!(
        instance.real("level"),
        Err(Error::InvalidValue("level".into()))
    );
    assert_eq!(
        instance.set("level", 2.),
        Err(Error::InvalidValue("level".into()))
    );
    assert_eq!(instance.integer("level")?, 3);
    assert!(instance.given("level")?);
    assert!(instance.set("enabled", 1).is_err());
    assert!(!instance.flag("enabled")?);
    assert!(instance.text("enabled").is_err());
    assert!(instance.integer("family").is_err());
    assert!(instance.flag("level").is_err());
    Ok(())
}

#[test]
fn invalid_names_aliases_and_values_leave_the_schema_and_value_intact() -> Result<(), Error> {
    let mut p = Parameters::default();
    assert_eq!(p.declare("  ", 0.), Err(Error::EmptyName));
    assert_eq!(p.alias("cjo", "cj0"), Err(Error::Unknown("cjo".into())));
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            p.declare("cjo", bad),
            Err(Error::InvalidValue("cjo".into()))
        );
    }
    p.declare("cjo", 0.)?;
    p.alias("cjo", "cj0")?;
    p.declare("tt", 0.)?;
    assert_eq!(p.alias("tt", ""), Err(Error::EmptyName));
    assert_eq!(p.alias("tt", "CJO"), Err(Error::Duplicate("CJO".into())));
    assert_eq!(p.declare("CJ0", 1.), Err(Error::Duplicate("CJ0".into())));
    assert_eq!(p.set("missing", 1.), Err(Error::Unknown("missing".into())));
    assert!(p.reset("missing").is_err());
    assert!(p.set_principal("missing").is_err());
    assert_eq!(p.principal(), None);
    assert!(p.set("cj0", "1p").is_err());
    assert!(!p.given("cjo")?);
    p.set("CJ0", 1e-12)?;
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(p.set("cjo", bad), Err(Error::InvalidValue("cjo".into())));
    }
    assert_eq!(p.get("cjo")?, &ParameterValue::Real(1e-12));
    assert_eq!(p.get("tt")?, &ParameterValue::Real(0.));
    Ok(())
}
