use std::f64::consts::TAU;
use std::path::Path;
use tiara_circuit::{
    schematic_file,
    spice_netlist::{self, Analysis, Sweep},
    symbol_library::SymbolLibrary,
};
use tiara_instrument_lcr_meter::{Frequency, Function, Measurement, Meter, Settings, Value};
use tiara_simulation::instrument::{ChannelId, CircuitId, InstrumentId, Port};

#[test]
fn native_series_lc_changes_identification_above_resonance() -> Result<(), String> {
    let Some(installation) = std::env::var_os("TIARA_TINA_HOME") else {
        return Ok(());
    };
    let mut symbols = SymbolLibrary::at(Some(installation.into()));
    let file = Path::new(env!("TIARA_EXAMPLES")).join("IMPPLOT.TSC");
    let document =
        schematic_file::read_with_symbols(&file, &mut symbols).map_err(|why| why.to_string())?;
    let original = document.clone();
    let ports = spice_netlist::impedance_ports(&document);
    let [(id, port)] = ports.as_slice() else {
        return Err("Expected one native impedance meter".into());
    };
    let circuit = CircuitId(1);
    let channel = ChannelId {
        instrument: InstrumentId {
            circuit,
            instance: u64::from(id.number()),
        },
        channel: 0,
    };
    let mut meter = Meter::new(circuit.connect(channel, Port::Terminals(port.terminals.clone()))?)?;
    for frequency in Frequency::ALL {
        meter.configure(Settings {
            frequency,
            ..Settings::default()
        });
        let request = meter.request();
        let results = circuit
            .test_impedances(std::slice::from_ref(&request), |hz| {
                let at = hz.ok_or("Expected AC test")?.to_string();
                spice_netlist::native_ac(
                    &document,
                    "LCR fixture",
                    Analysis::Ac {
                        sweep: Sweep::Linear,
                        points: 1,
                        from: at.clone(),
                        to: at,
                    },
                )
            })
            .map_err(|why| format!("{why:?}"))?;
        let omega = TAU * frequency.hertz();
        let reactance = omega.mul_add(0.0082, -1.0 / (omega * 1e-8));
        let Measurement::Ac(params) = meter.measurement(&request, &results)? else {
            return Err("Missing AC result".into());
        };
        let measured = params.magnitude_ohms * params.phase_degrees.to_radians().sin();
        assert!((measured - reactance).abs() < reactance.abs() * 1e-9);
        let (function, expected) = if reactance > 0.0 {
            (Function::Inductance, reactance / omega)
        } else {
            (Function::Capacitance, -1.0 / (omega * reactance))
        };
        let display = meter.update(&request, &results)?;
        assert_eq!(display.function, function);
        let Value::Number(value) = display.primary else {
            return Err(format!("Missing {frequency:?} result: {display:?}"));
        };
        assert!((value - expected).abs() < expected.abs() * 1e-9);
    }
    assert!(document.same_contents(&original));
    Ok(())
}
