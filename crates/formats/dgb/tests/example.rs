use std::path::Path;
use tiara_format_dgb::Dgb;
use tiara_format_ports::{Export, Import};

#[test]
fn fpga_io_example() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = std::fs::read(
        Path::new(env!("TIARA_EXAMPLES")).join("MEAS/Digital/FPGA circuits/IO Test.dsg.dgb"),
    )?;
    let adapter = Dgb;
    let model = adapter.import(&bytes)?;
    assert_eq!(model.words.len(), 512);
    assert!((model.period - 0.0002).abs() < 1e-15);
    assert_eq!(model.words[0], 0);
    assert!(model.words.contains(&0x5555_5551));
    assert_eq!(model.words[511], 4);
    let mut saved = Vec::new();
    adapter.export(&model, &mut saved)?;
    assert_eq!(adapter.import(&saved)?, model);
    Ok(())
}
