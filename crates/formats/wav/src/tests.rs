use super::*;
use codec::WaveFile;

// Independent RIFF fixture. 8000 frames/second, 8-bit mono, 3 samples.
// Includes an odd unknown chunk with nonzero padding and an unpadded final chunk.
const SOURCE: &[u8] = b"RIFF\x31\0\0\0WAVEJUNK\x01\0\0\0x\x77fmt \x10\0\0\0\
    \x01\0\x01\0\x40\x1f\0\0\x40\x1f\0\0\x01\0\x08\0data\x03\0\0\0\0\x80\xff";

#[test]
fn raw_chunks_preserve_unknown_data_and_alignment() -> io::Result<()> {
    let record = WaveFile::read(SOURCE).map_err(io::Error::other)?;
    assert_eq!(record.chunks[0].padding, Some(0x77));
    assert_eq!(record.chunks[2].padding, None);
    let mut encoded = Vec::new();
    record.write(&mut encoded)?;
    assert_eq!(encoded, SOURCE);
    Ok(())
}

#[test]
fn port_owns_pcm_and_exports_canonical_frames() -> io::Result<()> {
    let wave = Wave.import(SOURCE)?;
    assert_eq!(wave.sample_rate(), 8000);
    assert_eq!(wave.frame_count(), 3);
    assert_eq!(
        wave.samples(1)
            .ok_or_else(|| io::Error::other("missing channel"))?
            .collect::<Vec<_>>(),
        [-1., 0., 127. / 128.]
    );
    let mut encoded = Vec::new();
    Wave.export(&wave, &mut encoded)?;
    assert_eq!(encoded, b"RIFF\x28\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x40\x1f\0\0\x01\0\x08\0data\x03\0\0\0\0\x80\xff\0");
    Ok(())
}

#[test]
fn malformed_or_ambiguous_audio_is_rejected() -> io::Result<()> {
    for end in 0..SOURCE.len() {
        assert!(Wave.import(&SOURCE[..end]).is_err());
    }
    let mut record = WaveFile::read(SOURCE).map_err(io::Error::other)?;
    record.chunks.push(record.chunks[2]);
    assert!(PcmWave::from_record(&record).is_err());
    let mut output = Vec::new();
    assert!(record.write(&mut output).is_err());
    assert!(output.is_empty());
    let mut invalid = SOURCE.to_vec();
    invalid[38] = 0;
    assert!(Wave.import(&invalid).is_err());
    Ok(())
}
