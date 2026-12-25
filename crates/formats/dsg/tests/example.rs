use std::fmt::Write as _;
use tiara_format_dsg::Dsg;
use tiara_format_ports::{Export, Import};

#[test]
fn staggered_pulses_keep_channel_order_and_units() -> Result<(), Box<dyn std::error::Error>> {
    let mut definition =
        String::from("@ Digital Signal Generator file\n.# Period\n1m\n.# Length\n20\n");
    for channel in 1..=16 {
        let end = channel + 2;
        writeln!(
            definition,
            "D{channel}\nDefault\nLow\n{channel}m\nHigh\n{end}m\nLow\n.# end of psg"
        )?;
    }
    definition.push_str(".@ end of file\n");
    let adapter = Dsg;
    let model = adapter.import(definition.as_bytes())?;
    assert_eq!(model.length, 20);
    assert_eq!(model.period.to_bits(), 0.001_f64.to_bits());
    assert_eq!(model.channels.len(), 16);
    for (number, channel) in (1..=16).zip(&model.channels) {
        assert_eq!(channel.name, format!("D{number}"));
        assert_eq!(channel.points.len(), 3);
        assert!((channel.points[1].moment - f64::from(number) / 1000.).abs() < 1e-15);
        assert!((channel.points[2].moment - f64::from(number + 2) / 1000.).abs() < 1e-15);
    }
    let mut saved = Vec::new();
    adapter.export(&model, &mut saved)?;
    assert_eq!(adapter.import(&saved)?, model);
    Ok(())
}
