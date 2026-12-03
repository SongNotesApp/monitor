//! The monitor window's rules without a window: arming, trims, takes written to folders, re-aligned export, and the session
//! transport (Start and Stop go to the host; Record waits for the next bar while rolling).
use monitor_core::MonitorSession;
use monitor_core::desk::{Action, Desk, TransportLink};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use weirdnet_audio_engine::SinkConfig;
use weirdnet_audio_engine::router::{RouterAudio, router};
use weirdnet_audio_record::{LatencyQuality, LatencyRecord, SourceKind, Take};
use weirdnet_songnotes::transport::{Control, TransportFollower, TransportHost};

const S: u64 = 1_000_000_000;

fn click_source(period: u64) -> weirdnet_audio_engine::RenderFn {
    let mut f = 0u64;
    Box::new(move |out: &mut [f32]| {
        for x in out.as_chunks_mut::<2>().0 {
            let v = if f % period < 48 { 0.5 } else { 0.0 };
            *x = [v, v];
            f += 1;
        }
    })
}

fn render(audio: &mut RouterAudio, desk: &mut Desk<String, String>, blocks: usize) {
    let mut buf = vec![0.0f32; 512];
    for _ in 0..blocks {
        audio.render(&mut buf);
        desk.tick();
    }
}

fn desk(transport: Option<TransportLink>, clock: Arc<AtomicU64>) -> (Desk<String, String>, RouterAudio, std::path::PathBuf) {
    let (control, audio) = router(SinkConfig::new(48_000, 2));
    let mut s = MonitorSession::new(Arc::new(Mutex::new(control))).unwrap();
    s.add_local("dm", click_source(4800), SourceKind::Stem, LatencyRecord::default()).unwrap();
    let dev = LatencyRecord { frames: 480, quality: LatencyQuality::Reported, how: "test".into() };
    s.add_local("dev", click_source(4800), SourceKind::DeviceOutput, dev).unwrap();
    let out = std::env::temp_dir().join(format!("monitor-desk-{}-{}", std::process::id(), transport.is_some()));
    let _ = std::fs::remove_dir_all(&out);
    let c = clock.clone();
    (Desk::new(s, transport, Arc::new(move || c.load(Ordering::Relaxed)), 0.0, out.clone()), audio, out)
}

#[test]
fn arm_trim_record_and_export() {
    let (mut d, mut audio, out) = desk(None, Arc::new(AtomicU64::new(0)));
    render(&mut audio, &mut d, 20);
    let v = d.view();
    assert_eq!(v.sources.len(), 2);
    let dev = v.sources.iter().find(|s| s.id == "dev").unwrap();
    assert_eq!((dev.kind, dev.latency_ms, dev.latency_quality), ("device output", 10.0, "reported"));
    assert!(v.sources.iter().find(|s| s.id == "dm").unwrap().level > 0.4, "the meter moves");
    assert!(v.mix_level > 0.4, "the stem is in the mix");
    assert_eq!(v.transport, None);

    d.act(Action::Arm("dm".into()));
    assert!(!d.view().sources.iter().find(|s| s.id == "dm").unwrap().armed);
    d.act(Action::Arm("dm".into()));
    d.act(Action::Trim("dev".into(), 1.0));
    d.act(Action::Trim("dev".into(), 1.0));
    assert_eq!(d.view().sources.iter().find(|s| s.id == "dev").unwrap().trim_ms, 2.0);
    assert_eq!(d.view().message.as_deref(), Some("dev trim +2.00 ms"));

    d.act(Action::Export);
    assert_eq!(d.view().message.as_deref(), Some("no take yet"));
    d.act(Action::Record);
    assert_eq!(d.view().message.as_deref(), Some("recording"));
    render(&mut audio, &mut d, 200);
    let r = d.view().recording.unwrap();
    assert!(!r.waiting && r.seconds > 1.0, "{r:?}");
    d.act(Action::Record);
    let v = d.view();
    assert_eq!(v.recording, None);
    let dir = v.last_take.clone().unwrap();
    assert_eq!(dir, out.join("take-1"));
    assert!(v.message.unwrap().starts_with("take-1: 3 sources"));
    for f in ["dm.wav", "dev.wav", "heard.wav", "mix.wav", "manifest.json", "aligned/dev.wav"] {
        assert!(dir.join(f).exists(), "{f}");
    }
    assert_eq!(Take::load(&dir).unwrap().manifest().sources.iter().find(|e| e.id == "dev").unwrap().trim, 96);

    // a trim after the take re-aligns its export
    d.act(Action::ResetTrim("dev".into()));
    d.act(Action::Export);
    assert!(d.view().message.unwrap().starts_with("re-aligned"));
    assert_eq!(Take::load(&dir).unwrap().manifest().sources.iter().find(|e| e.id == "dev").unwrap().trim, 0);

    // nothing armed, no take
    d.act(Action::Arm("dm".into()));
    d.act(Action::Arm("dev".into()));
    d.act(Action::Record);
    assert_eq!(d.view().message.as_deref(), Some("nothing is armed"));
    d.act(Action::Start);
    assert!(d.view().message.unwrap().starts_with("no session transport"));
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn start_and_stop_go_to_the_host_and_record_waits_for_the_next_bar() {
    // the host's clock is 2 s ahead of ours; 120 bpm, a bar is 2 s
    let clock = Arc::new(AtomicU64::new(10 * S));
    let host = Arc::new(Mutex::new(TransportHost::new(120.0, 4)));
    let follower = Arc::new(Mutex::new(TransportFollower::new()));
    let sync = |host: &Mutex<TransportHost>, f: &Mutex<TransportFollower>, local: u64| {
        let mut f = f.lock().unwrap();
        let req = f.sync_request(local);
        let resp = host.lock().unwrap().handle("mon", req, local + 2 * S, true).unwrap();
        f.on_answer(resp, local);
    };
    let sent = Arc::new(Mutex::new(Vec::new()));
    let (s2, h2, c2) = (sent.clone(), host.clone(), clock.clone());
    let link = TransportLink {
        follower: follower.clone(),
        send: Box::new(move |c: Control| {
            s2.lock().unwrap().push(c.clone());
            h2.lock().unwrap().control(&c, c2.load(Ordering::Relaxed) + 2 * S);
        }),
    };
    let (mut d, mut audio, out) = desk(Some(link), clock.clone());
    sync(&host, &follower, 10 * S);
    assert_eq!(d.view().transport.unwrap().rolling, false);
    d.act(Action::Start);
    assert_eq!(*sent.lock().unwrap(), [Control::Start]);
    sync(&host, &follower, 10 * S);
    let t = d.view().transport.unwrap();
    assert!(t.rolling && t.bpm == 120.0 && t.position.is_none(), "about to start, a lead ahead: {t:?}");

    // half a second into bar 1 (the start was session 13 s, local 11 s)
    clock.store(11 * S + S / 2, Ordering::Relaxed);
    render(&mut audio, &mut d, 10);
    assert_eq!(d.view().transport.unwrap().position, Some((1, 2)));
    let frame = d.session.frames();
    d.act(Action::Record);
    assert_eq!(d.view().message.as_deref(), Some("recording from the next bar (1.50 s)"));
    assert_eq!(d.session.recording(), Some(frame + 72_000));
    assert!(d.view().recording.unwrap().waiting);
    d.act(Action::Stop);
    assert_eq!(*sent.lock().unwrap(), [Control::Start, Control::Stop]);
    let _ = std::fs::remove_dir_all(&out);
}
