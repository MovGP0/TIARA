use super::*;

#[test]
fn pcm_wave_reads_unsigned_frames_and_ignores_padded_chunks() {
    let mut bytes = pcm_wave_header(0, 8_000, ChannelCount::Mono).to_vec();
    bytes[28..32].copy_from_slice(&8_000_u32.to_le_bytes());
    bytes[32..34].copy_from_slice(&1_u16.to_le_bytes());
    bytes[34..36].copy_from_slice(&8_u16.to_le_bytes());
    bytes[40..44].copy_from_slice(&3_u32.to_le_bytes());
    bytes.splice(12..12, *b"JUNK\x01\x00\x00\x00x\x00");
    bytes.extend([0, 128, 255]);
    let size = u32::try_from(bytes.len() - 8).unwrap();
    bytes[4..8].copy_from_slice(&size.to_le_bytes());
    let wave = PcmWave::read(&bytes).unwrap();
    assert_eq!((wave.sample_rate(), wave.frame_count()), (8_000, 3));
    assert_eq!(
        wave.samples(0).unwrap().collect::<Vec<_>>(),
        [-1.0, 0.0, 127.0 / 128.0]
    );
    assert!(wave.samples(2).is_none());
    assert!(PcmWave::read(&bytes[..bytes.len() - 1]).is_err());
}

#[test]
fn pcm_wave_preserves_signed_depths_and_rejects_non_pcm() {
    for (width, payload) in [
        (2_u16, vec![0, 0x80, 0, 0x40]),
        (3, vec![0, 0, 0x80, 0, 0, 0x40]),
        (4, vec![0, 0, 0, 0x80, 0, 0, 0, 0x40]),
    ] {
        let mut bytes = pcm_wave_header(2, 8_000, ChannelCount::Stereo).to_vec();
        let block = width * 2;
        bytes[4..8].copy_from_slice(&(36 + u32::from(block)).to_le_bytes());
        bytes[28..32].copy_from_slice(&(8_000 * u32::from(block)).to_le_bytes());
        bytes[32..34].copy_from_slice(&block.to_le_bytes());
        bytes[34..36].copy_from_slice(&(width * 8).to_le_bytes());
        bytes[40..44].copy_from_slice(&u32::from(block).to_le_bytes());
        bytes.extend(payload);
        let wave = PcmWave::read(&bytes).unwrap();
        for (channel, level) in [(0, -0.25), (1, -1.0), (2, 0.5)] {
            assert_eq!(wave.samples(channel).unwrap().collect::<Vec<_>>(), [level]);
        }
        bytes[20] = 3;
        assert!(PcmWave::read(&bytes).unwrap_err().contains("integer PCM"));
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum BackendCall {
    Open(PathBuf),
    Play(PlaybackRequest),
    Position(PlaybackDeviceId),
    Stop(PlaybackDeviceId),
    Close(PlaybackDeviceId),
}

struct FakeBackend {
    open_result: Option<PlaybackDeviceId>,
    play_succeeds: bool,
    position: i32,
    calls: Vec<BackendCall>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum LiveCall {
    Configure(PcmFormat, u32),
    Stop,
    Drain,
    Release,
}

#[derive(Default)]
struct FakeLiveSink(Vec<LiveCall>);

impl LivePcmSink for FakeLiveSink {
    type Error = std::convert::Infallible;

    fn configure(
        &mut self,
        format: PcmFormat,
        buffer_sample_capacity: u32,
    ) -> Result<(), Self::Error> {
        self.0
            .push(LiveCall::Configure(format, buffer_sample_capacity));
        Ok(())
    }

    fn stop(&mut self) -> Result<(), Self::Error> {
        self.0.push(LiveCall::Stop);
        Ok(())
    }

    fn wait_until_drained(&mut self) -> Result<(), Self::Error> {
        self.0.push(LiveCall::Drain);
        Ok(())
    }

    fn release(&mut self) {
        self.0.push(LiveCall::Release);
    }
}

impl WavePlaybackBackend for FakeBackend {
    fn open_wave_audio(&mut self, path: &Path) -> Option<PlaybackDeviceId> {
        self.calls.push(BackendCall::Open(path.to_path_buf()));
        self.open_result
    }

    fn play(&mut self, request: PlaybackRequest) -> bool {
        self.calls.push(BackendCall::Play(request));
        self.play_succeeds
    }

    fn position_milliseconds(&mut self, device: PlaybackDeviceId) -> i32 {
        self.calls.push(BackendCall::Position(device));
        self.position
    }

    fn stop(&mut self, device: PlaybackDeviceId) {
        self.calls.push(BackendCall::Stop(device));
    }

    fn close(&mut self, device: PlaybackDeviceId) {
        self.calls.push(BackendCall::Close(device));
    }
}

#[derive(Default)]
struct FakeTimer(Vec<Duration>);

impl PlaybackTimer for FakeTimer {
    fn register_position_timer(&mut self, period: Duration) {
        self.0.push(period);
    }
}

fn backend(open_result: Option<PlaybackDeviceId>, play_succeeds: bool) -> FakeBackend {
    FakeBackend {
        open_result,
        play_succeeds,
        position: 375,
        calls: Vec::new(),
    }
}

#[test]
fn header_contains_standard_pcm_fields_and_exact_sizes() {
    let header = pcm_wave_header(6, 48_000, ChannelCount::Stereo);
    assert_eq!(&header[0..4], b"RIFF");
    assert_eq!(
        u32::from_le_bytes(header[4..8].try_into().unwrap_or_default()),
        48
    );
    assert_eq!(&header[8..12], b"WAVE");
    assert_eq!(&header[12..16], b"fmt ");
    assert_eq!(
        u16::from_le_bytes(header[20..22].try_into().unwrap_or_default()),
        1
    );
    assert_eq!(
        u16::from_le_bytes(header[22..24].try_into().unwrap_or_default()),
        2
    );
    assert_eq!(
        u32::from_le_bytes(header[24..28].try_into().unwrap_or_default()),
        48_000
    );
    assert_eq!(
        u32::from_le_bytes(header[28..32].try_into().unwrap_or_default()),
        192_000
    );
    assert_eq!(
        u16::from_le_bytes(header[32..34].try_into().unwrap_or_default()),
        4
    );
    assert_eq!(
        u16::from_le_bytes(header[34..36].try_into().unwrap_or_default()),
        16
    );
    assert_eq!(&header[36..40], b"data");
    assert_eq!(
        u32::from_le_bytes(header[40..44].try_into().unwrap_or_default()),
        12
    );
}

#[test]
fn initializer_clamps_channels_and_applies_recovered_buffer_minimums() {
    let mono = PcmAccumulator::new(0, 1_000, 0.5, AccumulatorMode::Offline);
    assert_eq!(mono.format().channels, ChannelCount::Mono);
    assert_eq!(mono.buffer_threshold_frames(), MINIMUM_BUFFER_FRAMES);
    assert_eq!(
        mono.ring_buffer_sample_capacity(),
        MINIMUM_RING_BUFFER_FRAMES + 2
    );

    let stereo = PcmAccumulator::new(3, 48_000, 0.5, AccumulatorMode::Live);
    assert_eq!(stereo.format().channels, ChannelCount::Stereo);
    assert_eq!(stereo.buffer_threshold_frames(), 24_000);
    assert_eq!(
        stereo.ring_buffer_sample_capacity(),
        MINIMUM_RING_BUFFER_FRAMES * 2 + 2
    );
}

#[test]
fn live_adapter_receives_format_then_stops_drains_and_releases() {
    let mut accumulator = PcmAccumulator::new(2, 48_000, 0.5, AccumulatorMode::Live);
    accumulator.append_frame(0.25, -0.25);
    let mut sink = FakeLiveSink::default();
    assert!(accumulator.configure_live(&mut sink).is_ok());
    assert!(accumulator.finish_live(&mut sink).is_ok());
    assert_eq!(
        sink.0,
        vec![
            LiveCall::Configure(accumulator.format(), 65_538),
            LiveCall::Stop,
            LiveCall::Drain,
            LiveCall::Release
        ]
    );
    assert!(accumulator.samples().is_empty());
}

#[test]
fn appender_rounds_clips_and_interleaves_pcm_values() {
    let mut accumulator = PcmAccumulator::new(2, 8_000, 1.0, AccumulatorMode::Offline);
    accumulator.append_frame(-2.0, -1.0);
    accumulator.append_frame(0.5, 1.0);
    accumulator.append_frame(2.0, -0.5);
    assert_eq!(
        accumulator.samples(),
        &[i16::MIN, i16::MIN, 16_384, i16::MAX, i16::MAX, -16_384]
    );
}

#[test]
fn resampler_emits_uniform_grid_and_keeps_recovered_second_channel_ratio() {
    let mut accumulator = PcmAccumulator::new(2, 4, 1.0, AccumulatorMode::Offline);
    accumulator.resample_point(0.5, 0.5, 0.25);
    accumulator.resample_point(1.0, 1.0, 1.0);
    assert_eq!(
        accumulator.samples(),
        &[
            8_192,
            4_096,
            16_384,
            8_192,
            24_576,
            24_576,
            i16::MAX,
            i16::MAX
        ]
    );
}

#[test]
fn writer_emits_header_and_little_endian_samples_then_releases_buffer() {
    let mut accumulator = PcmAccumulator::new(1, 8_000, 1.0, AccumulatorMode::Offline);
    accumulator.append_frame(-1.0, 0.0);
    accumulator.append_frame(0.5, 0.0);
    let mut output = Vec::new();
    let result = accumulator.finish_to_writer(&mut output);
    assert!(result.is_ok());
    assert_eq!(output.len(), 48);
    assert_eq!(&output[44..], &[0x00, 0x80, 0x00, 0x40]);
    assert!(accumulator.samples().is_empty());
}

#[test]
fn file_writer_returns_the_requested_path() {
    let path = std::env::temp_dir().join(format!("tiara-wave-{}.wav", std::process::id()));
    let mut accumulator = PcmAccumulator::new(1, 8_000, 1.0, AccumulatorMode::Offline);
    accumulator.append_frame(0.25, 0.0);

    let result = accumulator.finish_to_path(Some(&path));

    assert!(matches!(result.as_deref(), Ok(result_path) if result_path == path));
    assert!(path.is_file());
    assert!(std::fs::remove_file(path).is_ok());
}

#[test]
fn open_failure_is_silent_and_does_not_register_the_timer() {
    let mut backend = backend(None, true);
    let mut timer = FakeTimer::default();
    let mut state = WavePlaybackState::default();
    let outcome = state.start(
        Path::new("temporary"),
        0.0,
        1.0,
        PlaybackNotification(9),
        &mut backend,
        &mut timer,
    );
    assert_eq!(outcome, PlaybackStartOutcome::OpenFailed);
    assert_eq!(
        backend.calls,
        vec![BackendCall::Open(PathBuf::from("temporary/temp.wav"))]
    );
    assert!(timer.0.is_empty());
}

#[test]
fn play_failure_closes_device_but_keeps_recovered_timer_state() {
    let device = PlaybackDeviceId(7);
    let mut backend = backend(Some(device), false);
    let mut timer = FakeTimer::default();
    let mut state = WavePlaybackState::default();
    let outcome = state.start(
        Path::new("temporary"),
        0.125,
        1.875,
        PlaybackNotification(9),
        &mut backend,
        &mut timer,
    );
    assert_eq!(outcome, PlaybackStartOutcome::PlayFailed);
    assert!(!state.device_open());
    assert!(state.position_timer_registered());
    assert_eq!(timer.0, vec![POSITION_TIMER_PERIOD]);
    assert!(matches!(backend.calls.last(), Some(BackendCall::Close(id)) if *id == device));
}

#[test]
fn playback_state_rounds_bounds_queries_position_and_repeats_stop_close() {
    let device = PlaybackDeviceId(11);
    let mut backend = backend(Some(device), true);
    let mut timer = FakeTimer::default();
    let mut state = WavePlaybackState::default();
    let outcome = state.start(
        Path::new("temporary"),
        0.125_5,
        1.875_5,
        PlaybackNotification(42),
        &mut backend,
        &mut timer,
    );
    assert_eq!(outcome, PlaybackStartOutcome::Playing);
    assert_eq!(
        state.last_interval(),
        Some(PlaybackInterval {
            from_milliseconds: 126,
            to_milliseconds: 1_876
        })
    );
    assert_eq!(state.position_milliseconds(&mut backend), Some(375));
    assert!(state.stop_and_close(&mut backend));
    assert!(state.stop_and_close(&mut backend));
    assert_eq!(
        backend
            .calls
            .iter()
            .filter(|call| matches!(call, BackendCall::Stop(id) if *id == device))
            .count(),
        2
    );
    assert_eq!(
        backend
            .calls
            .iter()
            .filter(|call| matches!(call, BackendCall::Close(id) if *id == device))
            .count(),
        2
    );
}
