use super::cern::{check, find};
use super::wiring::{probe_groups, probe_unit};
use super::{Fixture, files};
use std::path::Path;

#[test]
fn valve_cathodes_and_heater_taps_keep_their_own_nets() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("tube.tsm");
    let items = files::load(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/kicad/Valve.kicad_sym"),
        None,
    )?;
    for model in ["EF80", "EF85"] {
        let item = find(&items, model)?;
        let (_, body) = probe_groups(item, 1, 1, &[], &path, &[&["1", "3"]])?;
        for pad in ["1", "3"] {
            check(&body, pad, "K", "passive")?;
        }
        let (_, heater) = probe_unit(item, 2, 1, &[], &path)?;
        check(&heater, "4", "F1", "power_in")?;
        check(&heater, "5", "F2", "power_in")?;
    }
    let item = find(&items, "EL34")?;
    let (_, body) = probe_unit(item, 1, 1, &[], &path)?;
    check(&body, "8", "K", "passive")?;
    let (_, heater) = probe_unit(item, 2, 1, &[], &path)?;
    check(&heater, "2", "F1", "power_in")?;
    check(&heater, "7", "F2", "power_in")?;
    for model in ["ECC81", "ECC83"] {
        let (_, heater) = probe_unit(find(&items, model)?, 3, 1, &[], &path)?;
        check(&heater, "4", "F1", "power_in")?;
        check(&heater, "5", "F2", "power_in")?;
        check(&heater, "9", "CT", "power_in")?;
    }
    Ok(())
}
