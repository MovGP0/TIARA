//! Native generator mode 8. Keep program text inert until a transient or
//! preview requests it, so a broken program doesn't prevent a DC analysis.
use super::super::texts::ansi_char;
use super::signal::{self, GeneratorSignal, GeneratorSignalKind, Signal};

const LAST_WITHOUT_PREVIEW: u16 = 0x22;
const MAX_SOURCE_BYTES: usize = 65_536;
const TOO_LONG: &str = "Signal(t) source exceeds 65536 UTF-8 bytes.";
const NO_PREVIEW: &str = "This native revision has no Signal(t) preview settings.";
const BAD_DURATION: &str = "Signal(t) preview duration must be finite and positive.";
const BAD_COUNT: &str = "Signal(t) preview subdivisions must be a positive 32-bit integer.";

/// Stored source and preview grid. The simulation supplies its own time base.
#[derive(Debug, Clone)]
pub struct SavedProgram {
    pub source: String,
    /// Preview interval in seconds.
    pub duration: f64,
    pub subdivisions: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Record {
    source: String,
    duration: [u8; 8],
    subdivisions: i32,
}

impl Record {
    pub(super) fn editable(&self) -> GeneratorSignal {
        GeneratorSignal {
            kind: GeneratorSignalKind::Program,
            values: vec![
                self.source.clone(),
                f64::from_le_bytes(self.duration).to_string(),
                self.subdivisions.to_string(),
            ],
        }
    }

    pub(super) fn waveform(&self) -> Result<SavedProgram, String> {
        validate_source(&self.source)?;
        let duration = f64::from_le_bytes(self.duration);
        if !duration.is_finite() || duration <= 0.0 {
            return Err(BAD_DURATION.into());
        }
        let subdivisions = u32::try_from(self.subdivisions)
            .ok()
            .filter(|&count| count > 0)
            .ok_or(BAD_COUNT)?;
        Ok(SavedProgram {
            source: self.source.clone(),
            duration,
            subdivisions,
        })
    }
}

fn validate_source(source: &str) -> Result<(), &'static str> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err(TOO_LONG);
    }
    if source.trim().is_empty() {
        return Err("The Signal(t) program is empty.");
    }
    if source.contains(['\0', '\r']) {
        return Err("Signal(t) source contains a NUL or an isolated carriage return.");
    }
    Ok(())
}

pub(super) fn read(version: u16, data: &[u8]) -> Option<(Signal, &[u8])> {
    let (rows, mut tail) = signal::count(data)?;
    let mut source = String::new();
    let mut error = None;
    for index in 0..rows {
        let (raw, rest) = signal::ansi(tail)?;
        tail = rest.get(4..)?; // opaque object index
        if error.is_some() {
            continue; // still locate the end of the record without allocating more text
        }
        let row = raw.strip_suffix(&[0]).unwrap_or(raw);
        if row.iter().any(|b| matches!(b, b'\0' | b'\r' | b'\n')) {
            error = Some("A Signal(t) source row contains a NUL or line break.");
            continue;
        }
        if index != 0 {
            source.push('\n');
        }
        source.extend(row.iter().copied().map(ansi_char));
        if source.len() > MAX_SOURCE_BYTES {
            error = Some(TOO_LONG);
        }
    }
    if version <= LAST_WITHOUT_PREVIEW {
        return Some((Signal::Program(Err(NO_PREVIEW)), tail));
    }
    let (settings, tail) = tail.split_at_checked(16)?;
    let record = Record {
        source,
        duration: settings[..8].try_into().ok()?,
        subdivisions: i32::from_le_bytes(settings[8..12].try_into().ok()?),
    };
    Some((Signal::Program(error.map_or(Ok(record), Err)), tail))
}

pub(super) fn write(version: u16, original: &[u8], values: &[String]) -> Result<Vec<u8>, String> {
    if version <= LAST_WITHOUT_PREVIEW {
        return Err(NO_PREVIEW.into());
    }
    let [source, duration, subdivisions] = values else {
        return Err("Signal(t) requires source, preview duration and subdivisions.".into());
    };
    let source = source.replace("\r\n", "\n");
    validate_source(&source)?;
    let duration = super::numeric_value(duration)
        .filter(|&value| value > 0.0)
        .ok_or(BAD_DURATION)?;
    let subdivisions = subdivisions
        .trim()
        .parse::<i32>()
        .ok()
        .filter(|&value| value > 0)
        .ok_or(BAD_COUNT)?;

    let mode = GeneratorSignalKind::Program as u8;
    let original = original.strip_prefix(&[mode]);
    let mut bytes = vec![mode];
    signal::write_line_table(&mut bytes, "Signal(t)", source.split('\n'), original)?;
    bytes.extend(duration.to_le_bytes());
    bytes.extend(subdivisions.to_le_bytes());
    // The final word varies independently of the preview grid. Preserve it
    // verbatim on edits and leave it zero for a newly created mode 8 signal.
    let opaque = original
        .and_then(<[u8]>::last_chunk::<4>)
        .unwrap_or(&[0; 4]);
    bytes.extend_from_slice(opaque);
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    const VERSION: u16 = 0x47;

    fn sample() -> Vec<u8> {
        let mut bytes = vec![8, 3, 0, 0, 0];
        // Duplicate rows carry distinct indices, and one lacks a terminator.
        bytes.extend(b"\x03A\x80\0\x01\x02\x03\x04");
        bytes.extend(b"\x02A\x80\x05\x06\x07\x08");
        bytes.extend(b"\x01\0\x09\x0a\x0b\x0c");
        bytes.extend(0.125_f64.to_le_bytes());
        bytes.extend(77_i32.to_le_bytes());
        bytes.extend([0xfa, 0xce, 0xca, 0xfe]);
        bytes
    }

    #[test]
    fn native_program_keeps_counted_rows_indices_and_preview_metadata() {
        let original = sample();
        let followed = [original.as_slice(), &[91, 92]].concat();
        let (signal, tail) = signal::read_signal(VERSION, &followed).unwrap();
        assert_eq!(tail, &[91, 92]);
        let mut edit = signal.editable().unwrap();
        assert_eq!(edit.kind, GeneratorSignalKind::Program);
        assert_eq!(edit.values, ["A€\nA€\n", "0.125", "77"]);
        assert_eq!(write(VERSION, &original, &edit.values).unwrap(), original);

        edit.values[0].insert_str(0, "X\r\n");
        edit.values[1] = "2m".into();
        edit.values[2] = "234".into();
        let changed = write(VERSION, &original, &edit.values).unwrap();
        assert_eq!(&changed[..12], b"\x08\x04\0\0\0\x02X\0\0\0\0\0");
        assert_eq!(
            &changed[12..changed.len() - 16],
            &original[5..original.len() - 16]
        );
        assert_eq!(changed.last_chunk::<4>(), original.last_chunk::<4>());
        let (Signal::Program(Ok(record)), []) = signal::read_signal(VERSION, &changed).unwrap()
        else {
            panic!("expected exactly one program");
        };
        let saved = record.waveform().unwrap();
        assert_eq!(saved.source, "X\nA€\nA€\n");
        assert_eq!(saved.duration.to_bits(), 0.002_f64.to_bits());
        assert_eq!(saved.subdivisions, 234);
    }

    #[test]
    fn native_program_bounds_the_line_table_and_respects_the_revision() {
        let original = sample();
        for end in 0..original.len() {
            assert!(signal::read_signal(VERSION, &original[..end]).is_err());
        }
        for count in [i32::MAX, -1] {
            let mut invalid = original.clone();
            invalid[1..5].copy_from_slice(&count.to_le_bytes());
            assert!(signal::read_signal(VERSION, &invalid).is_err());
        }
        let (old, tail) = signal::read_signal(LAST_WITHOUT_PREVIEW, &original).unwrap();
        assert_eq!(tail, &original[original.len() - 16..]);
        assert!(!old.is_editable());
        assert_eq!(old, Signal::Program(Err(NO_PREVIEW)));
        assert!(
            write(
                LAST_WITHOUT_PREVIEW,
                &[],
                &["x".into(), "1".into(), "1".into()]
            )
            .is_err()
        );
    }

    #[test]
    fn native_program_rejects_bad_preview_values_and_unrepresentable_text() {
        let values = ["x".repeat(254), "1".into(), "1".into()];
        let bytes = write(VERSION, &[4], &values).unwrap();
        assert_eq!(bytes.last_chunk::<4>(), Some(&[0; 4]));
        for (index, bad) in [
            (0, "x".repeat(255)),
            (0, " ".into()),
            (0, "x\0y".into()),
            (0, "x\ry".into()),
            (0, "λ".into()),
            (0, "x\n".repeat(MAX_SOURCE_BYTES)),
            (1, "NaN".into()),
            (1, "-1".into()),
            (2, "0".into()),
            (2, "1.5".into()),
            (2, "2147483648".into()),
        ] {
            let mut fields = values.clone();
            fields[index] = bad;
            assert!(write(VERSION, &bytes, &fields).is_err());
        }
    }

    #[test]
    fn malformed_program_does_not_hide_the_next_record() {
        let mut bytes = sample();
        bytes[6] = 0;
        bytes.push(99);
        let (signal, tail) = signal::read_signal(VERSION, &bytes).unwrap();
        assert_eq!(tail, &[99]);
        assert!(!signal.is_editable());
        assert!(matches!(signal, Signal::Program(Err(why)) if why.contains("NUL")));

        let mut bad = sample();
        let settings = bad.len() - 16;
        bad[settings..settings + 8].copy_from_slice(&f64::NAN.to_le_bytes());
        let (Signal::Program(Ok(record)), []) = signal::read_signal(VERSION, &bad).unwrap() else {
            panic!("expected a repairable preview setting");
        };
        assert_eq!(record.waveform().unwrap_err(), BAD_DURATION);
    }
}
