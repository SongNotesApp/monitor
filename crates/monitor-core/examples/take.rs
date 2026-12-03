//! The S1b check, headless: the monitor hears stage apps over the network, starts the session's transport, records a take
//! from the next bar (stems, device outputs and the mix as heard, with latency records), writes it, and checks it.
//!
//! ```sh
//! cargo run --release -p monitor-core --example take -- --transport /tmp/tl --start \
//!   --live dm1=/tmp/dm1-link:dm1/out --live dm2=/tmp/dm2-link:dm2/out:device \
//!   --register /tmp/dm-allow --bars 8 --out /tmp/mon-take --pair dm2:dm1 --trim dm2=48
//! ```
//!
//! * `--live NAME=LINKFILE:PORT[:device]`: a source. A link file is the sender's peer id and address, and may carry
//!   `latency=FRAMES`, the port's reported latency record. `:device` marks a device output (recorded, never mixed).
//! * `--transport LINKFILE`: follow a weirdnet-songnotes transport host; `--start` asks it to start. With a transport the take
//!   starts on the next bar and lasts `--bars N`; without, it starts at once and lasts `--seconds S`.
//! * `--align MS` (default 80; 0 is off), `--out DIR` (the raw take, `manifest.json` and `mix.wav`; `aligned/` beside it).
//! * `--pair DEV:STEM`: measures DEV's offset against STEM from the audio and compares it with DEV's latency record, then
//!   checks they line up once aligned. `--trim NAME=FRAMES` then sets a trim and writes `trimmed/`, re-aligned.
//!
//! Exits 4 when the re-rendered mix differs from the mix as heard, a pair is more than 2 ms apart once aligned, or (with a
//! transport) the stem's hits sit more than 3 ms off the 16th-note grid counted from the take's start.
use monitor_core::MonitorSession;
use monitor_core::clock::{bars_frames, next_bar_frame};
use monitor_core::session::HEARD;
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use weirdnet_audio_engine::SinkConfig;
use weirdnet_audio_engine::router::{RouterAudio, router};
use weirdnet_audio_record::{LatencyQuality, SourceKind, Take, estimate_offset};
use weirdnet_audio_route::{Direction, PortFormat, PortInfo};
use weirdnet_audio_stream::clock::{ClockFn, monotonic};
use weirdnet_audio_stream::net::AllowAll;
use weirdnet_audio_stream::remote::LinkState;
use weirdnet_net::{DiscoveryMode, Handler, Keypair, Multiaddr, Node, NodeConfig, PeerId, WEIRDNET};
use weirdnet_service::Client;
use weirdnet_service::net::NetDialer;
use weirdnet_songnotes::transport::service::{control, sync};
use weirdnet_songnotes::transport::{Control, Ready, SYNC_MS, TransportFollower};

struct H;
impl Handler<String, String> for H {
    fn request(&self, _: &PeerId, q: String) -> String {
        q
    }
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

fn all(args: &[String], name: &str) -> Vec<String> {
    args.iter().enumerate().filter(|(_, a)| *a == name).filter_map(|(i, _)| args.get(i + 1).cloned()).collect()
}

fn device(mut audio: RouterAudio, rate: u32, block: usize, stop: Arc<AtomicBool>) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut buf = vec![0.0f32; block * 2];
        let start = Instant::now();
        let mut done = 0u64;
        while !stop.load(Ordering::Relaxed) {
            audio.render(&mut buf);
            done += block as u64;
            if let Some(wait) = Duration::from_secs_f64(done as f64 / f64::from(rate)).checked_sub(start.elapsed()) {
                std::thread::sleep(wait);
            }
        }
    })
}

/// A link file: peer id, address, and an optional `latency=FRAMES`.
fn link(file: &str) -> Result<(PeerId, Multiaddr, u32), String> {
    let line = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
    let mut parts = line.split_whitespace();
    let peer = parts.next().ok_or("an empty link file")?.parse().map_err(|e| format!("peer: {e:?}"))?;
    let addr = parts.next().ok_or("no address")?.parse().map_err(|e| format!("address: {e}"))?;
    let latency = parts.find_map(|p| p.strip_prefix("latency=")).map_or(Ok(0), |v| v.parse().map_err(|e| format!("latency: {e}")))?;
    Ok((peer, addr, latency))
}

fn left(x: &[f32]) -> Vec<f32> {
    x.chunks(2).map(|c| c[0]).collect()
}

/// Onsets: where the peak of a 1 ms window jumps above four times the peak of the 20 ms before it, at least 50 ms apart.
fn onsets(stereo: &[f32], rate: u32) -> Vec<usize> {
    let w = (rate / 1000) as usize;
    let env: Vec<f32> = stereo.chunks(2).collect::<Vec<_>>().chunks(w).map(|c| c.iter().fold(0.0f32, |m, f| m.max(f[0].abs()))).collect();
    let mut v: Vec<usize> = Vec::new();
    for k in 20..env.len() {
        let before = env[k - 20..k].iter().fold(0.0f32, |m, x| m.max(*x));
        if env[k] > 0.05 && env[k] > 4.0 * before && v.last().is_none_or(|&l| k * w - l > 50 * w) {
            v.push((k * w..(k + 1) * w).find(|&i| stereo[i * 2].abs() >= env[k] * 0.5).unwrap_or(k * w));
        }
    }
    v
}

fn follow(
    node: &Arc<Node<String, String>>,
    rt: &tokio::runtime::Runtime,
    file: &str,
    clock: ClockFn,
) -> Result<(Client, String, Arc<Mutex<TransportFollower>>), String> {
    let line = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e} (start the transport host first)"))?;
    let (peer, addr) = line.trim().split_once(' ').ok_or("a bad transport link file")?;
    let dialer = Arc::new(NetDialer::new(node.clone()));
    dialer.hint(peer.parse().map_err(|e| format!("{e:?}"))?, vec![addr.parse().map_err(|e| format!("{e}"))?]);
    let client = Client::new(dialer);
    let f = Arc::new(Mutex::new(TransportFollower::new()));
    f.lock().unwrap_or_else(|e| e.into_inner()).set_ready(Ready {
        app: "monitor".into(),
        instance: "take".into(),
        output_latency_frames: 0,
        sample_rate: 48_000,
    });
    let (c2, f2, host) = (client.clone(), f.clone(), peer.to_string());
    rt.spawn(async move {
        loop {
            if let Err(e) = sync(&c2, &host, &f2, &*clock).await {
                eprintln!("transport sync: {e}");
            }
            tokio::time::sleep(Duration::from_millis(SYNC_MS)).await;
        }
    });
    Ok((client, peer.to_string(), f))
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rate = 48_000;
    let align: f64 = arg(&args, "--align").and_then(|v| v.parse().ok()).unwrap_or(80.0);
    let out = arg(&args, "--out").unwrap_or_else(|| "/tmp/mon-take".into());
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().map_err(|e| e.to_string())?;
    let _g = rt.enter();
    let cfg =
        NodeConfig { listen: vec!["/ip4/127.0.0.1/tcp/0".parse().expect("an address")], discovery: DiscoveryMode::Disabled, ..Default::default() };
    let node = Arc::new(Node::start(&WEIRDNET, Keypair::generate_ed25519(), cfg, Arc::new(H)).map_err(|e| e.to_string())?);
    if let Some(allow) = arg(&args, "--register") {
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&allow).map_err(|e| e.to_string())?;
        writeln!(f, "{}", node.peer_id()).map_err(|e| e.to_string())?;
    }
    let clock = monotonic();
    let (control_audio, audio) = router(SinkConfig::new(rate, 2));
    let mut mon = MonitorSession::new(Arc::new(Mutex::new(control_audio)))?;
    mon.connect_net(node.clone(), Arc::new(AllowAll), clock.clone(), rt.handle().clone(), (align > 0.0).then_some(align))?;
    let stop = Arc::new(AtomicBool::new(false));
    let _dev = device(audio, rate, 256, stop.clone());
    for spec in all(&args, "--live") {
        let usage = "--live NAME=LINKFILE:NODE/PORT[:device]";
        let (name, rest) = spec.split_once('=').ok_or(usage)?;
        let (rest, kind) = match rest.strip_suffix(":device") {
            Some(r) => (r, SourceKind::DeviceOutput),
            None => (rest, SourceKind::Stem),
        };
        let (file, port) = rest.rsplit_once(':').ok_or(usage)?;
        let (peer, addr, latency) = link(file)?;
        let (node_id, port_name) = port.split_once('/').ok_or(usage)?;
        let mut info = PortInfo::audio(node_id, port_name, Direction::Out, PortFormat::STEREO);
        if latency > 0 {
            info = info.with_latency(latency, LatencyQuality::Reported, "the sender's link file");
        }
        mon.add_remote(name, info, peer, vec![addr], kind)?;
        println!("{port} -> {name} ({kind:?}, latency record {latency} frames)");
    }
    let transport = arg(&args, "--transport").map(|t| follow(&node, &rt, &t, clock.clone())).transpose()?;
    println!("monitor {} at {rate} Hz, {}", node.peer_id(), if align > 0.0 { format!("aligned to {align} ms") } else { "not aligned".into() });
    let t0 = Instant::now();
    while !mon.links().iter().all(|l| l.state == LinkState::Live) {
        if t0.elapsed() > Duration::from_secs(20) {
            return Err(format!("links not live: {:?}", mon.links().iter().map(|l| (l.from.to_string(), l.state.clone())).collect::<Vec<_>>()));
        }
        mon.pump();
        std::thread::sleep(Duration::from_millis(50));
    }
    for _ in 0..40 {
        mon.pump();
        std::thread::sleep(Duration::from_millis(50));
    }
    let mut grid_bpm = None;
    let (from, frames) = if let Some((client, host, f)) = &transport {
        if args.iter().any(|a| a == "--start") {
            let plan = rt.block_on(control(client, host, f, Control::Start)).map_err(|e| e.to_string())?;
            println!("asked the host to start: rolling {}, start at session {:.3} s", plan.rolling, plan.start_ns().unwrap_or(0) as f64 / 1e9);
        }
        let t1 = Instant::now();
        let (plan, offset) = loop {
            {
                let g = f.lock().unwrap_or_else(|e| e.into_inner());
                if let (Some(p), Some(o)) = (g.plan(), g.offset_ns())
                    && p.rolling
                {
                    break (p.clone(), o);
                }
            }
            if t1.elapsed() > Duration::from_secs(30) {
                return Err("the transport did not start (use --start, or start the host)".into());
            }
            mon.pump();
            std::thread::sleep(Duration::from_millis(20));
        };
        mon.pump();
        let (local, frame) = (clock(), mon.frames());
        let delay = (align.max(0.0) * 1e6) as u64;
        let from = next_bar_frame(&plan, offset, local, frame, rate, delay).ok_or("no next bar")?;
        let bars: f64 = arg(&args, "--bars").and_then(|v| v.parse().ok()).unwrap_or(8.0);
        let frames = bars_frames(bars, plan.bpm, plan.beats_per_bar, rate);
        grid_bpm = Some(plan.bpm);
        println!(
            "recording {bars} bars at {} bpm from the next bar: mix frame {from} ({:.3} s ahead)",
            plan.bpm,
            (from - frame) as f64 / f64::from(rate)
        );
        (from, frames)
    } else {
        let seconds: f64 = arg(&args, "--seconds").and_then(|v| v.parse().ok()).unwrap_or(10.0);
        mon.pump();
        (mon.frames(), (seconds * f64::from(rate)) as u64)
    };
    mon.record_from("take", from);
    while mon.frames() < from + frames {
        mon.pump();
        std::thread::sleep(Duration::from_millis(50));
    }
    let take = mon.stop().map_err(|e| e.to_string())?.ok_or("no take")?;
    stop.store(true, Ordering::Relaxed);
    let dir = Path::new(&out);
    take.write(dir).map_err(|e| e.to_string())?;
    take.export_aligned(&dir.join("aligned")).map_err(|e| e.to_string())?;
    for e in &take.manifest().sources {
        println!(
            "{}: {:?}, start {}, {:.2} s, latency record {} frames, {} gaps",
            e.id,
            e.kind,
            e.start,
            e.frames as f64 / f64::from(rate),
            e.latency.frames,
            e.gaps.len()
        );
    }
    println!("wrote {} and {}", dir.display(), dir.join("aligned").display());
    let mut bad = false;
    let (rendered, heard) = (take.render_mix().map_err(|e| e.to_string())?, take.aligned(HEARD).map_err(|e| e.to_string())?);
    let n = rendered.len().min(heard.len()).saturating_sub(512);
    let worst = rendered[..n].iter().zip(&heard[..n]).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
    let peak = heard.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    println!("the mix re-rendered from the stems against the mix as heard: off by at most {worst:.2e} (heard peak {peak:.3})");
    bad |= worst > 1e-3;
    if let Some(bpm) = grid_bpm
        && let Some(stem) = take.manifest().sources.iter().find(|e| e.kind == SourceKind::Stem)
    {
        // a take started on the bar has every hit on the 16th-note grid counted from its first frame
        let g = f64::from(rate) * 60.0 / bpm / 4.0;
        let mut off: Vec<f64> = onsets(&take.raw(&stem.id).map(|s| s.samples.clone()).unwrap_or_default(), rate)
            .iter()
            .map(|&o| ((o as f64 + g / 2.0).rem_euclid(g) - g / 2.0) / 48.0)
            .collect();
        off.sort_by(f64::total_cmp);
        if !off.is_empty() {
            let q = |p: f64| off[((off.len() - 1) as f64 * p).round() as usize];
            println!(
                "{} onsets in {} against the 16th-note grid from the take's start: median {:+.2} ms, 10th to 90th percentile {:+.2} to {:+.2} ms",
                off.len(),
                stem.id,
                q(0.5),
                q(0.1),
                q(0.9)
            );
            bad |= q(0.5).abs() > 3.0;
        }
    }
    let pairs = all(&args, "--pair");
    let check = |t: &Take, label: &str| -> Result<bool, String> {
        let mut bad = false;
        for p in &pairs {
            let (d, s) = p.split_once(':').ok_or("--pair DEV:STEM")?;
            let e = t.manifest().sources.iter().find(|e| e.id == d).ok_or("no such source")?;
            let (rs, rd) = (left(&t.raw(s).ok_or("no such source")?.samples), left(&t.raw(d).ok_or("no such source")?.samples));
            let n = rs.len().min(rd.len()).min(48_000);
            let measured = estimate_offset(&rs[..n], &rd[..n], 4096);
            let (a_s, a_d) = (left(&t.aligned(s).map_err(|e| e.to_string())?), left(&t.aligned(d).map_err(|e| e.to_string())?));
            let skip = (e.offset().unsigned_abs() as usize).min(a_s.len());
            let m = a_s.len().min(a_d.len()).min(skip + 48_000);
            let left_over = estimate_offset(&a_s[skip..m], &a_d[skip..m], 4096);
            println!(
                "{label}{d} against {s}: measured {measured} frames late, latency record {} + trim {}; aligned, {left_over} frames ({:.2} ms) apart",
                e.latency.frames,
                e.trim,
                left_over as f64 / 48.0
            );
            bad |= (left_over as f64 / 48.0).abs() > 2.0;
        }
        Ok(bad)
    };
    bad |= check(&take, "")?;
    // the trimmed check only shows the trim moving the source; it is not a failure
    let trims = all(&args, "--trim");
    if !trims.is_empty() {
        for t in &trims {
            let (id, v) = t.split_once('=').ok_or("--trim NAME=FRAMES")?;
            mon.set_trim(id, v.parse().map_err(|e| format!("trim: {e}"))?)?;
        }
        let t = mon.last_take().ok_or("no take")?;
        t.export_aligned(&dir.join("trimmed")).map_err(|e| e.to_string())?;
        println!("trimmed and re-aligned: {}", dir.join("trimmed").display());
        check(t, "trimmed: ")?;
    }
    if bad {
        std::process::exit(4);
    }
    Ok(())
}
