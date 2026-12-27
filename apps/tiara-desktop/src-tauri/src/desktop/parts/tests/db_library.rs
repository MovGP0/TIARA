use super::database;
use super::{Asset, Catalogue, Fixture, Kind, files, placement};
use serde_json::json;
use tiara_circuit::device_catalogue::Symbol;
use tiara_parts::database::Row;

fn profile() -> serde_json::Value {
    json!({
        "meta":{"version":1},"name":"Inventory",
        "source":{"type":"odbc","dsn":"sample","username":"private_user","password":"private_password"},
        "libraries":[{
            "name":"Logic","table":"Parts.csv","key":"SKU","symbols":"Base","footprints":"Package",
            "fields":[{"column":"Vendor","name":"Manufacturer","visible_in_chooser":true},
                {"column":"Product","name":"MPN","inherit_properties":true},
                {"column":"Model","name":"Sim.Name"}],
            "properties":{"exclude_from_bom":"NoBom","description":"Summary"}
        }]
    })
}

#[test]
fn database_profile_is_offline_and_binding_is_atomic() -> Result<(), String> {
    let f = Fixture::new()?;
    f.write("parts.kicad_dbl", &profile().to_string())?;
    let mut db = Catalogue::default();
    f.write("sym-lib-table",r#"(sym_lib_table (lib(name "Stock")(type "Database")(uri "${KIPRJMOD}/parts.kicad_dbl")))"#)?;
    let mut sources = Catalogue::default();
    sources.add(files::load(&f.0.join("sym-lib-table"), None)?)?;
    let super::Load::File(path, alias, Kind::Symbol) = sources.source(0)? else {
        return Err("table".into());
    };
    db.add(files::load(&path, Some((&alias, Kind::Symbol)))?)?;
    assert!(matches!(db.source(0)?, super::Load::Database(_, _)));
    assert_eq!(db.find("private", 0, false).total, 0);
    let detail = db.detail(0)?;
    let wire = serde_json::to_string(&detail).map_err(|why| why.to_string())?;
    assert!(!wire.contains("private") && !wire.contains("sample") && !wire.contains("connection"));
    let Asset::Database(config) = detail.asset else {
        return Err("profile".into());
    };
    let table = &config.profile.tables[0];
    let row:Row=serde_json::from_value(json!({"SKU":"A1","Base":"chips:Gate","Package":"Sockets:DIP",
            "Vendor":"Logic Inc","Product":"L01","Model":"Model01","Summary":"Logic gate","NoBom":"1"})).map_err(|e|e.to_string())?;
    let bind = || table.bind(&row, false);
    assert!(db.add_parts("Stock", vec![bind()?]).is_err());
    db.add(files::load(&f.0.join("chips.kicad_sym"), None)?)?;
    db.add(files::load(&f.0.join("Sockets.pretty"), None)?)?;
    let before = db.items.len();
    let mut missing = bind()?;
    missing.symbol = "Absent".into();
    assert!(db.add_parts("Stock", vec![bind()?, missing]).is_err());
    assert!(db.add_parts("Stock", vec![bind()?, bind()?]).is_err());
    assert_eq!(db.items.len(), before);
    let first = db.add_parts("Stock", vec![bind()?])?;
    assert_eq!(db.find("logic/a1 l01", 0, false).total, 1);
    let details = db.detail(first)?;
    assert_eq!(details.footprint_id, Some(2));
    let Asset::Symbol(bound) = details.asset else {
        return Err("symbol".into());
    };
    let Asset::Symbol(original) = &db.item(1)?.asset else {
        return Err("base".into());
    };
    assert_eq!(bound.pins, original.pins);
    assert_eq!(bound.artwork, original.artwork);
    assert_eq!(original.field("MPN"), "ABC");
    assert_eq!(bound.field("Description"), "Logic gate");
    assert_eq!(
        bound.simulation.as_ref().map(|s| s.model.as_str()),
        Some("Model01")
    );
    assert_eq!(bound.field("Sim.Library"), "test.lib");
    let entry = placement(db.item(first)?, 1, 1)?;
    assert_eq!(entry.name, "Logic/A1");
    assert_eq!(entry.category, "Stock");
    assert_eq!(entry.maker, "Logic Inc");
    let Symbol::Library {
        fields,
        include_in_bom,
        on_board,
        ..
    } = entry.symbol
    else {
        return Err("placement".into());
    };
    assert!(!include_in_bom && on_board);
    assert!(
        fields
            .iter()
            .any(|(name, value)| name == "MPN" && value == "L01")
    );
    Ok(())
}

#[cfg(windows)]
#[test]
fn database_reads_local_text_driver_when_enabled() -> Result<(), String> {
    if std::env::var_os("TIARA_TEST_ODBC_TEXT").is_none() {
        return Ok(());
    }
    let f = Fixture::new()?;
    f.write("Parts.csv","SKU,Base,Package,Vendor,Product,Model,Summary,NoBom\r\nA1,chips:Gate,Sockets:DIP,Logic Inc,L01,Gate,Logic gate,1\r\n")?;
    let mut config = profile();
    let location = f.0.to_string_lossy();
    let root = location.strip_prefix(r"\\?\").unwrap_or(&location);
    config["source"] = json!({"type":"odbc","connection_string":format!("Driver={{Microsoft Access Text Driver (*.txt, *.csv)}};DBQ={root};Extensions=csv;ReadOnly=1;")});
    check_inventory(&f, &config)
}

/// Opt in with an installed `SQLite3` ODBC driver. No DSN or inventory
/// credentials are needed. Both connections use the temporary fixture.
#[test]
fn sqlite_inventory_binds_local_rows_when_enabled() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var_os("TIARA_TEST_ODBC_SQLITE").is_none() {
        return Ok(());
    }
    let f = Fixture::new()?;
    let location = f.0.join("inventory.sqlite");
    let location = location.to_str().ok_or("Non-UTF8 database path")?;
    let path = location.strip_prefix(r"\\?\").unwrap_or(location);
    if path.contains(';') {
        return Err("ODBC fixture path contains a separator".into());
    }
    let connection = format!("Driver={{SQLite3 ODBC Driver}};Database={path};");
    {
        let db = odbc_api::environment()?
            .connect_with_connection_string(&connection, odbc_api::ConnectionOptions::default())?;
        db.execute(
            "CREATE TABLE Parts (SKU TEXT PRIMARY KEY, Base TEXT, Package TEXT, Vendor TEXT, Product TEXT, Model TEXT, Summary TEXT, NoBom INTEGER)",
            (), None,
        )?;
        db.execute(
            "INSERT INTO Parts VALUES ('A1','chips:Gate','Sockets:DIP','Logic Inc','L01','Gate','Logic gate',1)",
            (), None,
        )?;
    }
    let mut config = profile();
    config["source"] = json!({"type":"odbc","connection_string":connection});
    config["libraries"][0]["table"] = json!("Parts");
    check_inventory(&f, &config)?;
    Ok(())
}

fn check_inventory(f: &Fixture, config: &serde_json::Value) -> Result<(), String> {
    f.write("stock.kicad_dbl", &config.to_string())?;
    let mut db = Catalogue::default();
    db.add(files::load(&f.0.join("stock.kicad_dbl"), None)?)?;
    let Asset::Database(config) = db.detail(0)?.asset else {
        return Err("profile".into());
    };
    let rows = database::read(&config.profile)?;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].key, "Logic/A1");
    db.add(files::load(&f.0.join("chips.kicad_sym"), None)?)?;
    let id = db.add_parts("Stock", rows)?;
    let Asset::Symbol(item) = db.detail(id)?.asset else {
        return Err("bound".into());
    };
    assert_eq!(item.field("Manufacturer"), "Logic Inc");
    assert_eq!(item.field("MPN"), "L01");
    assert_eq!(item.field("Description"), "Logic gate");
    assert!(!item.include_in_bom);
    Ok(())
}
