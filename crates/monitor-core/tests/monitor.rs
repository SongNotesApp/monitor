use monitor_core::*;
use weirdnet_audio_record::{LatencyQuality, LatencyRecord, SourceKind};
use weirdnet_audio_stream::{Frame, StreamInfo};

fn lat(frames: u32) -> LatencyRecord {
    LatencyRecord { frames, quality: LatencyQuality::Reported, how: "test".into() }
}

#[test]
fn the_meter_reads_peak_rms_hold_and_clip() {
    let mut m = Meter::new(1000, 1);
    m.feed(&[0.5, -0.5, 0.5, -0.5]);
    let l = m.level();
    assert_eq!((l.peak, l.rms, l.hold, l.clipped), (0.5, 0.5, 0.5, false));
    // one second of silence: the hold falls 20 dB (to a tenth)
    m.feed(&[0.0; 1000]);
    assert!((m.level().hold - 0.05).abs() < 1e-4, "{}", m.level().hold);
    assert_eq!(m.level().peak, 0.0);
    m.feed(&[1.0]);
    assert!(m.level().clipped);
    m.feed(&[0.1]);
    assert!(m.level().clipped, "the clip light stays until reset");
    m.reset();
    assert_eq!(m.level(), Level::default());
    assert!((Level::dbfs(0.1) + 20.0).abs() < 1e-4);
}

#[test]
fn a_take_records_armed_sources_with_equal_aligned_lengths_and_their_mix() {
    let mut mon = Monitor::new(48_000);
    mon.add_source(StreamInfo::pcm_f32("dm1", "Drums 1", 48_000, 1), SourceKind::Stem, lat(0));
    mon.add_source(StreamInfo::pcm_f32("dm2", "Drums 2", 48_000, 1), SourceKind::Stem, lat(4));
    mon.add_source(StreamInfo::pcm_f32("off", "Not armed", 48_000, 1), SourceKind::Stem, lat(0));
    mon.arm("off", false);
    // audio before the take is metered but not recorded
    mon.feed("dm1", &Frame::pcm_f32(0, 0, 1, &[0.9; 8]));
    assert!(mon.sources()["dm1"].meter.level().peak > 0.8);
    mon.start("take-1");
    for seq in 1..5u64 {
        mon.feed("dm1", &Frame::pcm_f32(seq, seq * 8, 1, &[0.25; 8]));
        mon.feed("dm2", &Frame::pcm_f32(seq, seq * 8 + 4, 1, &[0.5; 8])); // 4 frames late, as its latency says
        mon.feed("off", &Frame::pcm_f32(seq, seq * 8, 1, &[1.0; 8]));
    }
    let take = mon.stop().unwrap().unwrap();
    assert!(!mon.is_recording());
    let ids: Vec<_> = take.manifest().sources.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["dm1", "dm2"]);
    let a = take.aligned("dm1").unwrap();
    let b = take.aligned("dm2").unwrap();
    assert_eq!(a.len(), b.len());
    assert_eq!(a.len(), 32, "the latency put dm2 back in line with dm1");
    let mix = take.render_mix().unwrap();
    assert!(mix.iter().all(|x| (*x - 0.75).abs() < 1e-6));
    assert!(mon.stop().unwrap().is_none());
}
