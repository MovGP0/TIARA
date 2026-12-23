use std::path::Path;
use tiara_format_dsg::Dsg;
use tiara_format_ports::{Export, Import};

#[test]
fn fpga_io_example() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = std::fs::read(
        Path::new(env!("TIARA_EXAMPLES")).join("MEAS/Digital/FPGA circuits/IO Test.dsg"),
    )?;
    let adapter = Dsg;
    let model = adapter.import(&bytes)?;
    assert_eq!(model.length, 5);
    assert_eq!(model.period.to_bits(), 0.02_f64.to_bits());
    assert_eq!(model.channels.len(), 16);
    assert_eq!(model.channels[0].name, "#01");
    assert_eq!(model.channels[0].points.len(), 3);
    let mut saved = Vec::new();
    adapter.export(&model, &mut saved)?;
    assert_eq!(adapter.import(&saved)?, model);
    Ok(())
}
