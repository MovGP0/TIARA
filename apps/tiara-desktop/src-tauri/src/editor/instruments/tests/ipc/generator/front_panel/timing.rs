//! Trigger live outputs through the desktop command and observe the solved
//! circuit and generator status at the same simulation time.
use super::*;

struct Bench {
    client: Client,
    status: Value,
    probe: Value,
    id: Value,
}

impl Bench {
    fn new(mode: &str, a: Value, b: Value) -> Result<Self, String> {
        let (client, start, channels) = placed()?;
        let mut settings = json!(Settings::default());
        for (i, ohms, patch) in [(0, 50., a), (1, 100., b)] {
            let wave = &mut settings["channels"][i];
            wave["mode"] = json!(mode);
            wave["frequencyHz"] = json!(1000.);
            wave["loadOhms"] = json!(ohms);
            wave["amplitudeVpp"] = json!(2.);
            if mode == "sweep" {
                wave["stopHz"] = json!(4000.);
                wave["sweepSeconds"] = json!(0.002);
            } else {
                wave["burstCycles"] = json!(2);
            }
            for (key, value) in patch.as_object().ok_or("Expected timing controls")? {
                wave[mode][key] = value.clone();
            }
        }
        let added = client.send(&json!({"type":"addGenerator","target":target(&start),
            "settings":settings,"channels":channels}))?;
        let id = added["added"].clone();
        let status =
            client.send(&json!({"type":"add","target":target(&added),"channels":channels}))?;
        let probe = status["added"].clone();
        Ok(Self {
            client,
            status,
            probe,
            id,
        })
    }

    fn send(&mut self, command: &Value) -> Result<(), String> {
        self.status = control(&self.client, &self.status, &self.id, command)?;
        Ok(())
    }

    fn timing(&self, index: usize) -> &Value {
        &generator(&self.status)["timing"][index]
    }

    fn read(&mut self, ticks: &[u64]) -> Result<Vec<[f64; 2]>, String> {
        let reply = self
            .client
            .send(&json!({"type":"read","target":target(&self.status),"ticks":ticks}))?;
        self.status = self
            .client
            .send(&json!({"type":"status", "owner":self.status["status"]["owner"]}))?;
        samples(&reply, &self.probe, ticks)
    }
}

fn check(row: [f64; 2], expected: [f64; 2]) {
    for (value, target) in row.into_iter().zip(expected) {
        assert!((value - target).abs() < 1e-8, "{row:?} vs {expected:?}");
    }
}

#[test]
fn ipc_generator_sweep_tracks_frequency_and_marker_on_the_solver_clock() -> Result<(), String> {
    let mut bench = Bench::new(
        "sweep",
        json!({"kind":"log","trigger":"manual","markerHz":2000.,"startHoldSeconds":0.001,
               "stopHoldSeconds":0.001,"returnSeconds":0.002}),
        json!({"kind":"step","points":4,"trigger":"external","falling":true,"markerHz":3000.}),
    )?;
    let trigger = json!({"trigger":{"channel":1}});
    assert!(bench.send(&trigger).is_err());
    bench.send(&enable(1))?;
    bench.send(&enable(2))?;
    for channel in [0, 2, 3] {
        assert!(bench.send(&json!({"trigger":{"channel":channel}})).is_err());
    }
    bench.send(&json!({"external":{"channel":2,"high":true}}))?;
    assert_eq!(bench.timing(1)["externalHigh"], true);
    assert_eq!(bench.timing(1)["state"], "waiting");
    bench.send(&trigger)?;
    bench.send(&json!({"external":{"channel":2,"high":false}}))?;
    near(&bench.timing(0)["markerSeconds"], 0.002)?;
    near(&bench.timing(1)["markerSeconds"], 0.001)?;
    assert_eq!(bench.timing(0)["markerHigh"], true);
    let initial = bench.read(&[250_000_000, 500_000_000])?;
    check(initial[0], [1., 1.]);
    near(&bench.timing(1)["frequencyHz"], 2000.)?;
    assert_eq!(bench.timing(1)["markerHigh"], true);
    bench.read(&[1_000_000_000])?;
    near(&bench.timing(1)["frequencyHz"], 3000.)?;
    assert_eq!(bench.timing(1)["markerHigh"], false);
    let midpoint = bench.read(&[2_000_000_000])?;
    // One whole cycle in the hold, then the integral of 1000 * 2^(t / 1ms).
    let phase = std::f64::consts::TAU / std::f64::consts::LN_2;
    check(midpoint[0], [phase.sin(), 0.]);
    assert_eq!(bench.timing(1)["state"], "waiting");
    near(&bench.timing(0)["frequencyHz"], 2000.)?;
    assert_eq!(bench.timing(0)["markerHigh"], false);
    bench.read(&[3_500_000_000])?;
    near(&bench.timing(0)["frequencyHz"], 4000.)?;
    bench.read(&[5_000_000_000])?;
    near(&bench.timing(0)["frequencyHz"], 2500.)?;
    bench.read(&[6_000_000_000])?;
    assert_eq!(bench.timing(0)["state"], "waiting");
    bench.send(&trigger)?;
    assert_eq!(bench.timing(0)["state"], "running");
    assert_eq!(bench.timing(1)["state"], "waiting");
    Ok(())
}

#[test]
fn ipc_generator_delayed_burst_counts_cycles_and_resets_a_live_infinite_train() -> Result<(), String>
{
    let mut bench = Bench::new(
        "burst",
        json!({"trigger":"manual","delaySeconds":0.0005,"idle":"bottom"}),
        json!({"kind":"infinite","trigger":"external","idle":"top"}),
    )?;
    bench.send(&enable(1))?;
    bench.send(&enable(2))?;
    check(bench.read(&[1_000_000_000])?[0], [-1., 1.]);
    bench.send(&json!({"trigger":{"channel":1}}))?;
    assert_eq!(bench.timing(0)["state"], "delay");
    assert_eq!(bench.timing(1)["state"], "waiting");
    bench.send(&json!({"external":{"channel":2,"high":true}}))?;
    let rows = bench.read(&[
        1_250_000_000,
        1_750_000_000,
        2_750_000_000,
        3_500_000_000,
        4_750_000_000,
    ])?;
    for (row, expected) in
        rows.into_iter()
            .zip([[-1., 1.], [1., -1.], [1., -1.], [-1., 0.], [-1., -1.]])
    {
        check(row, expected);
    }
    assert_eq!(bench.timing(0)["state"], "waiting");
    assert_eq!(bench.timing(1)["state"], "running");
    bench.send(&json!("reset"))?;
    assert_eq!(bench.timing(1)["state"], "off");
    assert_eq!(bench.timing(1)["externalHigh"], false);
    check(bench.read(&[5_250_000_000])?[0], [0., 0.]);
    Ok(())
}

#[test]
fn ipc_generator_gate_release_completes_only_the_current_period() -> Result<(), String> {
    let mut bench = Bench::new(
        "burst",
        json!({"kind":"gated","trigger":"external"}),
        json!({"kind":"gated","trigger":"external","falling":true}),
    )?;
    bench.send(&enable(1))?;
    bench.send(&enable(2))?;
    check(bench.read(&[250_000_000])?[0], [0., 1.]);
    for channel in [1, 2] {
        bench.send(&json!({"external":{"channel":channel,"high":true}}))?;
    }
    assert_eq!(bench.timing(1)["state"], "finishing");
    let rows = bench.read(&[
        500_000_000,
        750_000_000,
        1_000_000_000,
        1_250_000_000,
        1_500_000_000,
    ])?;
    for (row, expected) in
        rows.into_iter()
            .zip([[1., 0.], [0., -1.], [-1., 0.], [0., 0.], [1., 0.]])
    {
        check(row, expected);
    }
    assert_eq!(bench.timing(0)["state"], "running");
    assert_eq!(bench.timing(1)["state"], "waiting");
    Ok(())
}
