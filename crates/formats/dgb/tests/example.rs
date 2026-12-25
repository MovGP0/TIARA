use std::fmt::Write as _;
use tiara_format_dgb::Dgb;
use tiara_format_ports::{Export, Import};

#[test]
fn walking_zero_samples_keep_two_bits_per_channel() -> Result<(), Box<dyn std::error::Error>> {
    let mut input =
        String::from("@ Digital Signal Generator file\n.# Period\n125u\n.# Length\n512\n.# Data\n");
    for _ in 0..32 {
        for channel in 0..16 {
            write!(input, "{:04x},", !(1_u16 << channel))?;
        }
        input.push('\n');
    }
    input.push_str(".@ end of file\n");
    let adapter = Dgb;
    let model = adapter.import(input.as_bytes())?;
    assert_eq!(model.words.len(), 512);
    assert!((model.period - 125e-6).abs() < 1e-15);
    for (i, &word) in model.words.iter().enumerate() {
        assert_eq!(word, 0x5555_5555 ^ (1 << (2 * (i % 16))));
    }
    let mut saved = Vec::new();
    adapter.export(&model, &mut saved)?;
    assert_eq!(adapter.import(&saved)?, model);
    Ok(())
}
