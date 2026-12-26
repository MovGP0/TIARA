use super::*;
const HALF: &str = "Half adder\nUab STIM(2,11) $G_DPWR $G_DGND a b IO_STM TIMESTEP=1ns\n+ 0c 00 +5c 01 +5c 10 +5c 11\nUs XOR $G_DPWR $G_DGND A b sum delays IO_STD\nUc AND(2) $G_DPWR $G_DGND a b carry delays IO_STD\n.model delays UGATE (TPLHTY=2ns TPHLTY=1ns)\n.tran 1n 20n\n.end";
fn lane(diagram: &Diagram, i: usize) -> Vec<(u64, PulseLevel)> {
    diagram.lanes[i]
        .1
        .iter()
        .map(|e| (e.at_ps, e.level))
        .collect()
}
#[test]
fn simultaneous_inputs_and_asymmetric_gate_delays() -> Result<(), Diagnostic> {
    use PulseLevel::{High, Low};
    let d = transient(HALF, None, false)?;
    assert_eq!(d.end_ps, 20_000);
    assert_eq!(lane(&d, 2), [(0, Low), (7000, High), (16000, Low)]);
    assert_eq!(lane(&d, 3), [(0, Low), (17000, High)]);
    let d = transient(HALF, Some("12n"), true)?;
    assert_eq!(lane(&d, 2), [(0, Low), (5000, High)]);
    assert_eq!(lane(&d, 3), [(0, Low)]);
    Ok(())
}
#[test]
fn repeated_narrow_pulses_cancel_and_start_keeps_history() -> Result<(), Diagnostic> {
    let source = "Clock\nU1 STIM(1,1) $G_DPWR $G_DGND clk IO_STM 0 0 REPEAT FOREVER\n+ +5ns 1 +1ns 0 ENDREPEAT\nU2 BUF $G_DPWR $G_DGND clk y tm IO_STD\n.model tm UGATE TPLHTY=2n TPHLTY=3n\n.tran 1n 13n 5.5n\n.end";
    let d = transient(source, None, false)?;
    assert_eq!(
        lane(&d, 0),
        [
            (5500, PulseLevel::High),
            (6000, PulseLevel::Low),
            (11000, PulseLevel::High),
            (12000, PulseLevel::Low)
        ]
    );
    assert_eq!(lane(&d, 1), [(5500, PulseLevel::Low)]);
    Ok(())
}
#[test]
fn invalid_cards_point_to_original_tokens() {
    for (before, after, blame) in [
        ("+5c 10", "+5c 1?", "1?"),
        ("AND(2)", "AND(1)", "1"),
        ("sum delays", "sum missing", "missing"),
        ("2ns", "-1n", "-1n"),
        (".end", "R1 a 0 1k\n.end", "R1"),
    ] {
        let text = HALF.replace(before, after);
        let err = transient(&text, None, false).unwrap_err();
        assert_eq!(&text[err.bytes], blame);
    }
}
