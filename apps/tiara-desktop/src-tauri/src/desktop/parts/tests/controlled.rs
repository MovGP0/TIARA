use super::*;
use tiara_circuit::{
    device_catalogue::{Entry, Symbol},
    schematic_document::Point,
    spice_netlist::{self, LocalSubcircuit, Netlist},
};
use tiara_core::dc_solver;

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/kicad")
}

fn load(name: &str) -> Result<Item, String> {
    files::load(&folder().join("Simulation_SPICE.kicad_sym"), None)?
        .into_iter()
        .find(|i| i.name == name)
        .ok_or_else(|| format!("Missing {name}"))
}

fn saved(entry: &Entry) -> Result<(Netlist, BTreeMap<String, String>), String> {
    let f = Fixture::new()?;
    let mut editor = crate::Editor::default();
    let state = editor.place_model(entry, Point::new(40, 40))?;
    let pins = state.parts[0].pin_places();
    for &(_, from) in &pins {
        let to = Point::new(from.x, from.y + if from.y < 40 { -2 } else { 2 });
        editor.edit(crate::Edit::Wire { from, to })?;
    }
    let doc = power::load(&mut editor, &f.0.join("sources.tsm"))?;
    let mut nodes = BTreeMap::new();
    for (number, at) in pins {
        nodes.insert(
            number.to_string(),
            spice_netlist::node_at(&doc, at).ok_or("lost node")?,
        );
    }
    Ok((spice_netlist::of(&doc, "controlled"), nodes))
}

#[test]
fn raw_sources_use_output_pair_then_control_pair() -> Result<(), String> {
    for (name, prefix) in [("ESOURCE", "E"), ("GSOURCE", "G")] {
        let mut entry = placement(&load(name)?, 1, 1)?;
        let (mut deck, n) = saved(&entry)?;
        assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
        assert_eq!(deck.lines.len(), 1);
        let line: Vec<_> = deck.lines[0].split_whitespace().collect();
        assert!(line[0].starts_with(prefix));
        assert_eq!(line[1..], [&n["1"], &n["2"], &n["3"], &n["4"], "1e0"]);
        deck.lines.extend([
            format!("Vref {} 0 2", n["2"]),
            format!("Vp {} 0 3", n["3"]),
            format!("Vn {} 0 1", n["4"]),
            format!("Rload {} {} 4", n["1"], n["2"]),
        ]);
        let bias = dc_solver::operating_point(&deck).map_err(|why| why.to_string())?;
        let actual = bias.column(&format!("V({})", n["1"])).ok_or("output")?[0];
        let difference = 3. - 1.;
        let expected = if prefix == "E" {
            2. + difference
        } else {
            (-4.0_f64).mul_add(difference, 2.)
        };
        assert!((actual - expected).abs() < 1e-10, "{name} {actual}");
        let Symbol::Library { fields, .. } = &mut entry.symbol else {
            return Err("symbol".into());
        };
        let (_, params) = fields
            .iter_mut()
            .find(|(k, _)| k == "Sim.Params")
            .ok_or("parameters")?;
        *params = format!("type={prefix} model=\"1 .include bad\"");
        let (invalid, _) = saved(&entry)?;
        assert!(invalid.lines.is_empty() && !invalid.wanting.is_empty());
    }
    Ok(())
}

#[test]
fn selected_differential_probe_senses_signed_input_after_reload() -> Result<(), String> {
    let item = load("VOLTMETER_DIFF")?;
    let Asset::Symbol(component) = &item.asset else {
        return Err("missing probe".into());
    };
    let bytes = fs::read(folder().join("Simulation_SPICE.sp")).map_err(|why| why.to_string())?;
    let mapping = simulation::check(component, &bytes)?;
    let wire = serde_json::to_value(mapping).map_err(|why| why.to_string())?;
    assert_eq!(
        wire["terminals"],
        serde_json::json!([["in+", "1"], ["in-", "2"], ["out", "3"]])
    );
    let mut entry = placement(&item, 1, 1)?;
    let (unbound, _) = saved(&entry)?;
    assert!(!unbound.wanting.is_empty() && unbound.lines.is_empty());
    LocalSubcircuit::select(&entry.symbol, &bytes, "kicad_builtin_vdiff")?
        .bind(&mut entry.symbol)?;
    let (mut deck, n) = saved(&entry)?;
    assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
    assert_eq!(deck.lines.len(), 1);
    deck.lines
        .extend([format!("Vp {} 0 -2", n["1"]), format!("Vn {} 0 3", n["2"])]);
    let bias = dc_solver::operating_point(&deck).map_err(|why| why.to_string())?;
    let actual = bias.column(&format!("V({})", n["3"])).ok_or("reading")?[0];
    let expected = -2. - 3.;
    assert!((actual - expected).abs() < 1e-10);
    Ok(())
}

fn amplifier(params: Option<&str>, drive: f64) -> Result<(Netlist, String), String> {
    let mut entry = placement(&load("OPAMP")?, 1, 1)?;
    let bytes = fs::read(folder().join("Simulation_SPICE.sp")).map_err(|why| why.to_string())?;
    if let Some(params) = params {
        let Symbol::Library { fields, .. } = &mut entry.symbol else {
            return Err("symbol".into());
        };
        fields.push(("Sim.Params".into(), params.into()));
    }
    LocalSubcircuit::select(&entry.symbol, &bytes, "kicad_builtin_opamp")?
        .bind(&mut entry.symbol)?;
    let (mut deck, n) = saved(&entry)?;
    assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
    deck.lines.extend([
        format!("Vdrive {} 0 DC {drive:e} AC 1", n["1"]),
        format!("Vminus {} 0 DC 0 AC 0", n["2"]),
        format!("Vhi {} 0 DC 12 AC 0", n["3"]),
        format!("Vlo {} 0 DC -9 AC 0", n["4"]),
        format!("Rload {} 0 1k", n["5"]),
    ]);
    Ok((deck, n["5"].clone()))
}

#[test]
fn single_pole_opamp_respects_offset_load_and_pole_after_reload() -> Result<(), String> {
    for (params, gain, pole, offset, rout) in [
        (None, 20_000.0, 20.0, 0.010, 10.0),
        (
            Some("gain=1000 pole=75 voff=2m rout=50"),
            1000.0,
            75.0,
            0.002,
            50.0,
        ),
    ] {
        let (deck, node) = amplifier(params, offset + 0.0001)?;
        let out = format!("V({node})");
        let bias = dc_solver::operating_point(&deck).map_err(|why| why.to_string())?;
        let actual = bias.column(&out).ok_or("output")?[0];
        // Each reverse-biased clamp adds a 1 pS shunt to its rail.
        // Equal saturation currents cancel. Solve KCL at the gain node.
        let shunt_ratio = (gain / 100e-6) * 1e-12;
        let damping = 2.0_f64.mul_add(shunt_ratio, 1.0);
        let load = 1000.0 / (1000.0 + rout);
        let expected = (12.0_f64 - 9.0).mul_add(shunt_ratio, 0.0001 * gain) * load / damping;
        assert!((actual - expected).abs() < 1e-8, "{actual} {expected}");
        let loaded = gain * load / damping;
        // The bundled capacitor uses 6.28 in place of tau.
        let corner = (628. / 100.) * pole * damping / std::f64::consts::TAU;
        let ac =
            tiara_core::ac_solver::ac_sweep_at(&deck, &[corner]).map_err(|why| why.to_string())?;
        let amplitude = ac.column(&out).ok_or("AC output")?[0];
        let phase = ac.column(&format!("P({node})")).ok_or("AC phase")?[0];
        assert!(
            (amplitude / loaded - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-5,
            "{amplitude} {loaded}"
        );
        assert!((phase + 45.0).abs() < 1e-4, "{phase}");
    }
    Ok(())
}

#[test]
fn single_pole_opamp_clips_at_both_wired_rails() -> Result<(), String> {
    for (drive, rail) in [(0.011, 12.), (0.009, -9.)] {
        let (deck, node) = amplifier(None, drive)?;
        let bias = dc_solver::operating_point(&deck).map_err(|why| why.to_string())?;
        let output = bias.column(&format!("V({node})")).ok_or("output")?[0];
        let internal = output * 1010. / 1000.;
        let drop = (internal - rail) * f64::signum(rail);
        assert!((0.0..0.02).contains(&drop), "{internal} {rail}");
    }
    Ok(())
}
