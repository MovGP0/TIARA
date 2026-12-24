use super::*;
type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn three_pin_divider_uses_pin_names_instead_of_cache_order() -> TestResult {
    let bytes = divider::potentiometer("")?;
    let project = Proteus.import(&bytes)?;
    assert_eq!(project.manifest()?.file_version, 830);
    let source = project.schematic()?;
    let report = inspect(&source)?;
    assert!(report.issues.is_empty(), "{:?}", report.issues);
    assert_eq!(report.devices[1].pins[0].name, "3");
    let wiper = report.wipers.get(&1).ok_or("Missing RV1")?;
    assert_eq!(wiper.state, "5");
    assert_eq!(wiper.nets, [2, 1, 0]);
    assert_eq!(
        wiper.arms.each_ref().map(Option::as_deref),
        [Some("RV1_12"), Some("RV1_23")]
    );
    Ok(())
}

use crate::Workspace;
use serde_json::{Value, json};

pub(super) fn verify(
    state: &Mutex<Workspace>,
    picker: &super::tests::Picker,
    dir: &Path,
    invoke: impl Fn(&str, &Value) -> Result<Value, String>,
) -> TestResult {
    for (bps, load) in [(2500, ""), (7500, ""), (3333, "10k"), (1, ""), (9999, "")] {
        let path = dir.join(format!("pot-{bps}.pdsprj"));
        let original = divider::potentiometer(load)?;
        std::fs::write(&path, &original)?;
        picker
            .0
            .lock()
            .map_err(|_| "picker")?
            .push(Some(path.clone()));
        let owner = state
            .lock()
            .map_err(|_| "lock")?
            .active_mut()
            .interactive_owner();
        let report = invoke("open_proteus", &json!({"owner":owner}))?;
        let token = &report["session"];
        assert_eq!(
            report["wipers"],
            json!([{"device":1,"state":"5","ohms":10000.0,"nets":[2,1,0],"arms":["RV1_12","RV1_23"]}])
        );
        assert!(invoke("convert_proteus", &json!({"session":token})).is_err());
        for invalid in [
            json!({"device":1,"basisPoints":0}),
            json!({"device":1,"basisPoints":10000}),
            json!({"device":0,"basisPoints":5000}),
            json!({"device":1,"basisPoints":5000,"ohms":12}),
            json!({"device":1,"basisPoints":2.5}),
        ] {
            assert!(
                invoke(
                    "convert_proteus",
                    &json!({"session":token,"wipers":[invalid]})
                )
                .is_err()
            );
        }
        let args = json!({"session":token,"wipers":[{"device":1,"basisPoints":bps}]});
        let native = invoke("convert_proteus", &args)?;
        assert!(invoke("convert_proteus", &args).is_err());
        assert_eq!(
            native["parts"].as_array().ok_or("parts")?.len(),
            5 + usize::from(!load.is_empty())
        );
        let target = path.with_extension("tsc");
        {
            let mut guard = state.lock().map_err(|_| "lock")?;
            let editor = guard.active_mut();
            editor.save(&target)?;
            editor.open(&target)?;
            drop(guard);
        }
        let result = invoke(
            "analysis_run",
            &json!({"request":{"type":"operatingPoint"}}),
        )?;
        let actual = super::meter_tests::reading(&target, &result["table"])?;
        // The 10 k track gives 1 ohm per basis point.
        let lower = f64::from(bps);
        let upper = 10_000.0 - lower;
        let measured_leg = if load.is_empty() {
            lower
        } else {
            (lower.recip() + 1.0 / 10_000.0).recip()
        };
        let expected = 9.0 * measured_leg / (upper + measured_leg);
        assert!(
            (actual - expected).abs() < 1e-8,
            "{bps} {actual} vs {expected}"
        );
        assert_eq!(std::fs::read(path)?, original);
    }
    Ok(())
}
