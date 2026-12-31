// A synthetic v0x34 MCU body, from the first source row count up to
// (but excluding) the enclosing component property tail.
pub fn payload(chart: &[u8]) -> Vec<u8> {
    fn word(out: &mut Vec<u8>, value: usize) {
        out.extend(u32::try_from(value).unwrap_or_default().to_le_bytes());
    }
    fn lines(out: &mut Vec<u8>, data: &[&str]) {
        word(out, data.len());
        for line in data {
            word(out, line.len());
            out.extend(line.as_bytes());
            word(out, 0);
        }
    }
    let mut body = Vec::new();
    lines(
        &mut body,
        &[
            "-- Device: PIC16F73;",
            "entity PIC16F73 is",
            "end PIC16F73;",
        ],
    );
    body.extend([0; 8]);
    body.extend([1, 0, 1, 0]);
    word(&mut body, 2);
    lines(
        &mut body,
        &[
            "#include <P16F73.inc>",
            "        ORG 0",
            "        NOP",
            "        END",
        ],
    );
    body.extend(b"\x0btiming.tfc\0");
    word(&mut body, 0);
    word(&mut body, 1);
    body.extend(b"\x06PORTC\0");
    word(&mut body, 0);
    word(&mut body, 0);
    body.extend(4_000_000_f64.to_le_bytes());
    word(&mut body, 3);
    body.extend([0; 8]);
    body.extend([1, 0, 1, 0]);
    word(&mut body, chart.len());
    body.extend(chart);
    body.extend([0; 8]);
    body.extend([1, 0, 1, 0]);
    body
}

pub fn modern_payload(chart: &[u8]) -> Vec<u8> {
    let mut body = payload(chart);
    body.truncate(body.len() - 12);
    body.extend(0_u32.to_le_bytes());
    body.extend(b"\x07timing\0");
    body.extend([0; 38]);
    body
}
