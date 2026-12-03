//! S1b acceptance on a router rendered by hand: two stems, a device output with a reported latency, and the mix as heard.
//! Every source computes its signal from the same absolute frame, so where each sample should land is known exactly.
use monitor_core::MonitorSession;
use monitor_core::session::HEARD;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use weirdnet_audio_engine::SinkConfig;
use weirdnet_audio_engine::router::{RouterAudio, router};
use weirdnet_audio_record::{LatencyQuality, LatencyRecord, SourceKind, Take, estimate_offset};

const BLOCK: usize = 256;
const PERIOD: u64 = 4800;
const LATENCY: u64 = 1000;

/// A click of 48 frames at 0.5 every PERIOD frames.
fn click(f: u64) -> f32 {
    if f % PERIOD < 48 { 0.5 } else { 0.0 }
}

fn sine(f: u64) -> f32 {
    0.25 * (f as f32 * 440.0 * std::f32::consts::TAU / 48_000.0).sin()
}

/// A source that plays `signal` of the absolute frame `at` holds when the block starts.
fn source(at: &Arc<AtomicU64>, signal: impl Fn(u64) -> f32 + Send + 'static) -> weirdnet_audio_engine::RenderFn {
    let at = at.clone();
    Box::new(move |out: &mut [f32]| {
        let start = at.load(Ordering::Relaxed);
        for (i, f) in out.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let v = signal(start + i as u64);
            *f = [v, v];
        }
    })
}

fn render(audio: &mut RouterAudio, at: &AtomicU64, s: &mut MonitorSession<String, String>, blocks: usize) {
    let mut buf = vec![0.0f32; BLOCK * 2];
    for i in 0..blocks {
        audio.render(&mut buf);
        at.fetch_add(BLOCK as u64, Ordering::Relaxed);
        if i % 3 == 0 {
            s.pump();
        }
    }
}

fn left(x: &[f32]) -> Vec<f32> {
    x.chunks(2).map(|c| c[0]).collect()
}

fn first_click(x: &[f32]) -> usize {
    x.chunks(2).position(|c| c[0] > 0.25).expect("a click")
}

#[test]
fn stems_device_outputs_and_the_mix_line_up_and_a_trim_realigns() {
    let (control, mut audio) = router(SinkConfig::new(48_000, 2));
    let mut s = MonitorSession::<String, String>::new(Arc::new(Mutex::new(control))).unwrap();
    let at = Arc::new(AtomicU64::new(0));
    s.add_local("a", source(&at, click), SourceKind::Stem, LatencyRecord::default()).unwrap();
    render(&mut audio, &at, &mut s, 7);
    // added later: their taps start later than the mix's
    s.add_local("b", source(&at, sine), SourceKind::Stem, LatencyRecord::default()).unwrap();
    render(&mut audio, &at, &mut s, 5);
    let dev = LatencyRecord { frames: LATENCY as u32, quality: LatencyQuality::Reported, how: "simulated device".into() };
    s.add_local("dev", source(&at, |f| click(f.saturating_sub(LATENCY))), SourceKind::DeviceOutput, dev).unwrap();
    render(&mut audio, &at, &mut s, 4);
    s.add_local("voice", source(&at, sine), SourceKind::Talkback, LatencyRecord::default()).unwrap();
    render(&mut audio, &at, &mut s, 4);
    assert!(!s.sources().iter().find(|v| v.id == "voice").unwrap().armed, "talkback starts disarmed");

    // record from a frame ahead (a bar), for two seconds
    let from = s.frames() + 1000;
    s.record_from("t1", from);
    render(&mut audio, &at, &mut s, 400);
    let take = s.stop().unwrap().unwrap();
    let m = take.manifest();
    let ids: Vec<&str> = m.sources.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(ids, ["a", "b", "dev", HEARD], "armed sources and the mix as heard");
    for e in &m.sources {
        assert_eq!(e.start, from, "{} starts at the take's frame", e.id);
        assert!(e.frames > 90_000, "{}: {} frames", e.id, e.frames);
    }

    // every raw source holds its signal at the right frame (the mix frame is the absolute frame here)
    for (id, f) in [("a", click as fn(u64) -> f32), ("b", sine), ("dev", |f: u64| click(f.saturating_sub(LATENCY)))] {
        let raw = take.raw(id).unwrap();
        let worst = raw.samples.chunks(2).enumerate().map(|(i, c)| (c[0] - f(from + i as u64)).abs()).fold(0.0f32, f32::max);
        assert!(worst < 1e-6, "{id} is placed exactly: off by {worst}");
    }

    // the mix rendered from the stems matches the mix as heard
    let rendered = take.render_mix().unwrap();
    let heard = take.aligned(HEARD).unwrap();
    let n = rendered.len().min(heard.len()) - BLOCK * 2;
    let worst = rendered[..n].iter().zip(&heard[..n]).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
    assert!(worst < 1e-5, "re-rendered mix against the recorded one: off by {worst}");

    // the device output's offset, measured, is its latency record; aligned, it lands on the stem
    let (ra, rd) = (left(&take.raw("a").unwrap().samples), left(&take.raw("dev").unwrap().samples));
    assert_eq!(estimate_offset(&ra[..24_000], &rd[..24_000], 2000), LATENCY as i64);
    let (aa, ad) = (take.aligned("a").unwrap(), take.aligned("dev").unwrap());
    assert_eq!(first_click(&ad), first_click(&aa), "aligned by its latency record");

    // a trim moves it earlier and the export re-aligns
    s.set_trim("dev", 100).unwrap();
    let t = s.last_take().unwrap();
    assert_eq!(first_click(&t.aligned("dev").unwrap()) + 100, first_click(&t.aligned("a").unwrap()));
    let dir = std::env::temp_dir().join(format!("monitor-take-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    t.write(&dir).unwrap();
    t.export_aligned(&dir.join("aligned")).unwrap();
    let back = Take::load(&dir).unwrap();
    assert_eq!(back.manifest().sources.iter().find(|e| e.id == "dev").unwrap().trim, 100);
    for f in ["a.wav", "b.wav", "dev.wav", "heard.wav", "mix.wav", "manifest.json", "aligned/dev.wav", "aligned/mix.wav"] {
        assert!(dir.join(f).exists(), "{f} written");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
