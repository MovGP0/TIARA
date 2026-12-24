use super::{divider, tests::Picker};
use crate::Workspace;
use serde_json::{Value, json};
use std::{fs, path::Path, sync::Mutex};

pub(super) fn verify(
    state: &Mutex<Workspace>,
    picker: &Picker,
    dir: &Path,
    invoke: impl Fn(&str, &Value) -> Result<Value, String>,
) -> Result<(), Box<dyn std::error::Error>> {
    verify_bias(state, picker, dir, &invoke)?;
    verify_transistor(state, picker, dir, &invoke)?;
    let path = dir.join("diode.pdsprj");
    let bytes = divider::diode(false)?;
    fs::write(&path, &bytes)?;
    let owner = state
        .lock()
        .map_err(|_| "lock")?
        .active_mut()
        .interactive_owner();
    let pick = |file: Option<&Path>| -> Result<(), String> {
        picker
            .0
            .lock()
            .map_err(|_| "picker")?
            .push(file.map(Path::to_owned));
        Ok(())
    };
    pick(Some(&path))?;
    let report = invoke("open_proteus", &json!({"owner":owner}))?;
    assert_eq!(report["requirements"][0]["name"], "1N4001");
    let session = &report["session"];
    let command = "preview_proteus_model";
    let args = json!({"session":session,"group":0});
    assert!(invoke(command, &json!({"session":"stale","group":0})).is_err());
    assert!(invoke(command, &json!({"session":session,"group":1})).is_err());
    pick(None)?;
    assert!(invoke(command, &args)?.is_null());
    let file = dir.join("Other.LIB");
    let choose = |data: &str| -> Result<Value, String> {
        fs::write(&file, data).map_err(|e| e.to_string())?;
        pick(Some(&file))?;
        invoke(command, &args)
    };
    for bad in [
        ".model 1N4001 PNP",
        ".model 1N4001 D\n.model 1n4001 D",
        "<Encrypted Library>",
        ".subckt outer 1 2\n.model 1N4001 D\n.ends",
    ] {
        assert!(choose(bad).is_err());
    }
    let source = "* internal example\n.model 1n4001 D(IS=12345p)";
    let first = choose(source)?;
    assert_eq!(first["family"], "D");
    assert_eq!(first["terminals"], json!([["A", "A"], ["K", "K"]]));
    assert_eq!(first["file"], "Other.LIB");
    assert_eq!(first["line"], 2);
    assert_eq!(first["differentLibrary"], true);
    assert!(!first.to_string().contains("12345"));
    assert!(!first.to_string().contains("internal example"));
    let apply = |p: &Value, action: &str| {
        invoke(
            "set_proteus_model",
            &json!({"session":session,"token":p["token"],"group":0,"action":action}),
        )
    };
    fs::write(&file, ".model 1N4001 D")?;
    assert!(apply(&first, "confirm").is_err_and(|e| e.contains("changed")));
    let second = choose(source)?;
    assert!(apply(&first, "confirm").is_err());
    apply(&second, "discard")?;
    assert!(apply(&second, "confirm").is_err());
    let third = choose(source)?;
    apply(&third, "confirm")?;
    assert!(apply(&third, "confirm").is_err());
    assert!(invoke("convert_proteus", &json!({"session":session})).is_err());
    pick(None)?;
    assert!(invoke(command, &args)?.is_null());
    let fourth = choose(source)?;
    apply(&fourth, "discard")?;
    apply(&third, "remove")?;
    assert!(apply(&third, "remove").is_err());
    let last = choose(source)?;
    invoke("close_proteus", &json!({"session":session}))?;
    assert!(apply(&last, "confirm").is_err());
    assert_eq!(fs::read(path)?, bytes);
    assert_eq!(
        state
            .lock()
            .map_err(|_| "lock")?
            .active_mut()
            .interactive_owner(),
        owner
    );
    Ok(())
}

fn verify_bias(
    state: &Mutex<Workspace>,
    picker: &Picker,
    dir: &Path,
    invoke: impl Fn(&str, &Value) -> Result<Value, String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let owner = state
        .lock()
        .map_err(|_| "lock")?
        .active_mut()
        .interactive_owner();
    let path = dir.join("bias.pdsprj");
    let file = dir.join("DIODESINC.lib");
    let pick = |p: &Path| -> Result<(), String> {
        picker
            .0
            .lock()
            .map_err(|_| "picker")?
            .push(Some(p.to_owned()));
        Ok(())
    };
    for reverse in [false, true] {
        let bytes = divider::diode(reverse)?;
        fs::write(&path, &bytes)?;
        pick(&path)?;
        let report = invoke("open_proteus", &json!({"owner":owner}))?;
        let session = &report["session"];
        let choose = |data: &str| -> Result<Value, String> {
            fs::write(&file, data).map_err(|e| e.to_string())?;
            pick(&file)?;
            invoke(
                "preview_proteus_model",
                &json!({"session":session,"group":0}),
            )
        };
        let apply = |p: &Value, action: &str| {
            invoke(
                "set_proteus_model",
                &json!({"session":session,"group":0,"token":p["token"],"action":action}),
            )
        };
        let solve = |p: &Value| {
            invoke(
                "proteus_operating_point",
                &json!({"session":session,"models":[p["token"]],"dcSources":[],"wipers":[]}),
            )
        };
        let good = choose(".model unused D(UNSUPPORTED=1)\n.model 1N4001 D(IS=10n N=1.5 RS=3)")?;
        assert!(solve(&good).is_err());
        apply(&good, "confirm")?;
        let bad = choose(".model 1N4001 D(UNSUPPORTED=1)")?;
        assert!(solve(&bad).is_err());
        let v = solve(&good)?;
        assert_eq!(v.as_array().map(Vec::len), Some(3));
        assert_eq!(v[2], 0.0);
        let supply = v[0].as_f64().ok_or("Missing supply")?;
        let mid = v[1].as_f64().ok_or("Missing midpoint")?;
        assert!((supply - 9.).abs() < 1e-9);
        let current = (supply - mid) / 1000.;
        if reverse {
            assert!((current - 10e-9).abs() < 1e-11);
        } else {
            assert!((0.5..0.6).contains(&mid));
        }
        apply(&bad, "confirm")?;
        assert!(solve(&good).is_err());
        assert!(solve(&bad).is_err_and(|e| e.contains("Unsupported diode parameter")));
        apply(&bad, "remove")?;
        assert!(solve(&bad).is_err());
        invoke("close_proteus", &json!({"session":session}))?;
        assert!(solve(&good).is_err());
        assert_eq!(fs::read(&path)?, bytes);
    }
    Ok(())
}

fn verify_transistor(
    state: &Mutex<Workspace>,
    picker: &Picker,
    dir: &Path,
    invoke: impl Fn(&str, &Value) -> Result<Value, String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let owner = state
        .lock()
        .map_err(|_| "lock")?
        .active_mut()
        .interactive_owner();
    let path = dir.join("transistor.pdsprj");
    let bytes = divider::transistor()?;
    fs::write(&path, &bytes)?;
    let pick = |p: &Path| -> Result<(), String> {
        picker
            .0
            .lock()
            .map_err(|_| "picker")?
            .push(Some(p.to_owned()));
        Ok(())
    };
    pick(&path)?;
    let report = invoke("open_proteus", &json!({"owner":owner}))?;
    let session = &report["session"];
    let file = dir.join("Mixed.lib");
    fs::write(
        &file,
        ".model 2n2222 NPN(IS=2f BF=125 BR=3)\n.model 1N4001 D(IS=10n)",
    )?;
    let mut tokens = Vec::new();
    for group in 0..2 {
        pick(&file)?;
        let preview = invoke(
            "preview_proteus_model",
            &json!({"session":session,"group":group}),
        )?;
        if group == 0 {
            assert_eq!(
                preview["terminals"],
                json!([["C", "C"], ["B", "B"], ["E", "E"]])
            );
        } else {
            assert_eq!(preview["family"], "D");
        }
        let token = &preview["token"];
        invoke(
            "set_proteus_model",
            &json!({"session":session,"group":group,"token":token,"action":"confirm"}),
        )?;
        tokens.push(token.clone());
    }
    let solve = |models: &[Value]| {
        invoke(
            "proteus_operating_point",
            &json!({"session":session,"models":models,"dcSources":[],"wipers":[]}),
        )
    };
    assert!(solve(&tokens[..1]).is_err());
    let readings = solve(&tokens)?;
    tokens.reverse();
    assert!(solve(&tokens).is_err());
    check_transistor_bias(&readings, false)?;
    let series = dir.join("Series.lib");
    fs::write(
        &series,
        ".model 2n2222 NPN(IS=2f BF=125 BR=3 RC=12 RE=1.5 RB=100 RBM=10 IRB=20u CJE=12p CJC=8p XCJC=0.6 VJE=0.8 VJC=0.72 MJE=0.4 MJC=0.35 FC=0.45 TF=4n TR=20n PTF=35 XTF=1.2 VTF=1.5 ITF=100u CCS=9p PS=0.8 MS=0.45)",
    )?;
    pick(&series)?;
    let preview = invoke(
        "preview_proteus_model",
        &json!({"session":session,"group":0}),
    )?;
    let token = &preview["token"];
    invoke(
        "set_proteus_model",
        &json!({"session":session,"group":0,"token":token,"action":"confirm"}),
    )?;
    tokens.reverse();
    assert!(solve(&tokens).is_err());
    verify_ac_replacement(&invoke, session, &tokens, token)?;
    verify_time_replacement(&invoke, session, &tokens, token)?;
    tokens[0] = token.clone();
    check_transistor_bias(&solve(&tokens)?, true)?;
    assert!(invoke("convert_proteus", &json!({"session":session})).is_err());
    invoke("close_proteus", &json!({"session":session}))?;
    assert_eq!(fs::read(path)?, bytes);
    Ok(())
}

fn verify_time_replacement(
    invoke: impl Fn(&str, &Value) -> Result<Value, String>,
    session: &Value,
    old: &[Value],
    token: &Value,
) -> Result<(), String> {
    let mut args = json!({"session":session,"models":old,"dcSources":[],"wipers":[],
        "timing":{"source":0,"output":1,"stop":1e-6,"intervals":100,"zeroStorage":false,
        "method":"trapezoidal","waveform":{"kind":"sine","offset":9.,"peak":0.1,"frequency":1e6}}});
    assert!(invoke("proteus_transient", &args).is_err());
    args["models"][0] = token.clone();
    let rows = invoke("proteus_transient", &args)?;
    let op = invoke("proteus_operating_point", &args)?;
    assert_eq!(rows.as_array().ok_or("time rows")?.len(), 101);
    let dc = op[1].as_f64().ok_or("collector bias")?;
    assert!((rows[0][2].as_f64().ok_or("initial point")? - dc).abs() < 1e-9);
    assert!((rows[25][1].as_f64().ok_or("peak")? - 9.1).abs() < 1e-9);
    // Junction charge causes a phase shift at the next source zero crossing.
    assert!((rows[50][2].as_f64().ok_or("collector")? - dc).abs() > 1e-5);
    Ok(())
}

fn verify_ac_replacement(
    invoke: impl Fn(&str, &Value) -> Result<Value, String>,
    session: &Value,
    old: &[Value],
    token: &Value,
) -> Result<(), String> {
    let mut args = json!({"session":session,"models":old,"dcSources":[],"wipers":[],
        "sweep":{"source":0,"output":1,"start":10.0,"stop":1e7,"points":7,"logarithmic":true}});
    assert!(invoke("proteus_ac_sweep", &args).is_err());
    args["models"][0] = token.clone();
    let rows = invoke("proteus_ac_sweep", &args)?;
    assert_eq!(rows.as_array().ok_or("AC rows")?.len(), 7);
    // At low frequency Q1 sinks about BF times the base current.
    // The collector follows the supply with gain near 1 - BF * RC / RB.
    let low = rows[0][1].as_f64().ok_or("gain")?;
    assert!((low - (1. - 125. * 1000. / 220_000.)).abs() < 0.01);
    assert!(rows[6][2].as_f64().ok_or("reactive part")?.abs() > 1e-4);
    Ok(())
}

fn check_transistor_bias(readings: &Value, series: bool) -> Result<(), Box<dyn std::error::Error>> {
    let voltage = |i: usize| readings[i].as_f64().ok_or("Missing voltage");
    let (rail, collector, ground, base) = (voltage(0)?, voltage(1)?, voltage(2)?, voltage(3)?);
    assert!((rail - 9.).abs() < 1e-10 && ground.abs() < 1e-12);
    assert!(base > 0.6 && base < 0.8 && collector > base);
    // Recover terminal currents from the two load resistors and D1's reverse leakage.
    let ic = (rail - collector) / 1000. - 1e-12_f64.mul_add(collector, 1e-8);
    let ib = (rail - base) / 220_000.;
    let (c, b, e) = if series {
        let c = (-12_f64).mul_add(ic, collector);
        let e = 1.5 * (ic + ib);
        // RB carries the entire terminal current. Only carrier current sets
        // its value, so refine the intrinsic base voltage after each drop.
        let mut b = base;
        for _ in 0..3 {
            let ratio = (-1e-12_f64).mul_add(b - e + b - c, ib) / 20e-6;
            let z = (14.590_25_f64.mul_add(ratio, 1.).sqrt() - 1.) / (2.4317 * ratio.sqrt());
            let rb = 270_f64.mul_add((z.tan() - z) / (z * z.tan().powi(2)), 10.);
            b = (-rb).mul_add(ib, base);
        }
        (c, b, e)
    } else {
        (collector, base, 0.)
    };
    let thermal = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;
    let forward = 2e-15 * ((b - e) / thermal).exp_m1();
    let reverse = 2e-15 * ((b - c) / thermal).exp_m1();
    let base_carriers = (-1e-12_f64).mul_add(b - e + b - c, ib);
    let collector_carriers = 1e-12_f64.mul_add(b - c, ic);
    assert!((base_carriers - forward / 125. - reverse / 3.).abs() < 1e-13);
    assert!((collector_carriers - forward + reverse + reverse / 3.).abs() < 1e-12);
    Ok(())
}
