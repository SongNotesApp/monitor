//! SongNotes monitor, desktop: the monitor window over `monitor_core::desk`.
//!
//! `monitor [--live NAME=LINKFILE:NODE/PORT[:device]]... [--transport LINKFILE] [--register ALLOW] [--align MS] [--out DIR]`.
//! Each `--live` adds a source `NAME` hearing another node's output, found through the link file that node wrote (its peer id
//! and address, and optionally `latency=FRAMES`, the port's reported latency record, as `route_link send` writes). `:device`
//! marks a device output (recorded beside the music, never mixed). `--transport` follows a weirdnet-songnotes transport host
//! (Start, Stop and recording on the bar). `--register` appends this monitor's peer id to a sender's allow file. `--align` is
//! the whole delay every received link is held to (default 80; 0 turns alignment off). `--out` is where takes are written
//! (default `$XDG_DATA_HOME/songnotes/monitor/takes`).
//!
//! Environment: `MONITOR_AUDIO` is `pipewire`, `none` (no device: the router runs on its own clock, silent) or unset (the
//! default device); `MONITOR_LOG` prints each message the window shows; `MONITOR_EXIT_AFTER_MS` quits after that long.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod audio;
mod caret;
mod version;
mod x11_chromeless;

use gpui::{App, Bounds, Focusable, WindowBounds, WindowDecorations, WindowOptions, prelude::*, px, size};
use monitor_core::MonitorSession;
use monitor_core::desk::{Desk, TransportLink};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use weirdnet_audio_record::{LatencyQuality, SourceKind};
use weirdnet_audio_route::{Direction, PortFormat, PortInfo};
use weirdnet_net::{DiscoveryMode, Handler, Keypair, Multiaddr, Node, NodeConfig, PeerId, WEIRDNET};
use weirdnet_service::Client;
use weirdnet_service::net::NetDialer;
use weirdnet_songnotes::transport::service::{control, sync};
use weirdnet_songnotes::transport::{Ready, SYNC_MS, TransportFollower};
use weirdnet_streaming::clock::{ClockFn, monotonic};
use weirdnet_streaming::net::AllowAll;

const USAGE: &str = "usage: monitor [--live NAME=LINKFILE:NODE/PORT[:device]]... [--transport LINKFILE] [--register ALLOW] [--align MS] [--out DIR]";

struct Echo;
impl Handler<String, String> for Echo {
    fn request(&self, _: &PeerId, q: String) -> String {
        q
    }
}

struct Live {
    name: String,
    file: PathBuf,
    port: String,
    kind: SourceKind,
}

struct Args {
    live: Vec<Live>,
    transport: Option<PathBuf>,
    register: Option<PathBuf>,
    align: f64,
    out: PathBuf,
}

fn parse(args: &[String]) -> Result<Args, String> {
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(std::env::temp_dir);
    let mut a = Args { live: Vec::new(), transport: None, register: None, align: 80.0, out: data.join("songnotes/monitor/takes") };
    let mut it = args.iter();
    while let Some(x) = it.next() {
        let mut value = || it.next().cloned().ok_or_else(|| USAGE.to_string());
        match x.as_str() {
            "--live" => {
                let spec = value()?;
                let (name, rest) = spec.split_once('=').ok_or(USAGE)?;
                let (rest, kind) = match rest.strip_suffix(":device") {
                    Some(r) => (r, SourceKind::DeviceOutput),
                    None => (rest, SourceKind::Stem),
                };
                let (file, port) = rest.rsplit_once(':').ok_or(USAGE)?;
                a.live.push(Live { name: name.to_string(), file: PathBuf::from(file), port: port.to_string(), kind });
            }
            "--transport" => a.transport = Some(PathBuf::from(value()?)),
            "--register" => a.register = Some(PathBuf::from(value()?)),
            "--align" => a.align = value()?.parse().map_err(|_| "--align takes milliseconds")?,
            "--out" => a.out = PathBuf::from(value()?),
            "--help" | "-h" => {
                println!("{USAGE}");
                std::process::exit(0);
            }
            "--version" => {
                println!("monitor {}", version::LONG);
                std::process::exit(0);
            }
            _ => return Err(format!("unknown argument {x}\n{USAGE}")),
        }
    }
    Ok(a)
}

/// A link file: peer id, address, and an optional `latency=FRAMES`.
fn link(file: &std::path::Path) -> Result<(PeerId, Multiaddr, u32), String> {
    let line = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let mut parts = line.split_whitespace();
    let peer = parts.next().ok_or("an empty link file")?.parse().map_err(|e| format!("peer id: {e:?}"))?;
    let addr = parts.next().ok_or("no address in the link file")?.parse().map_err(|e| format!("address: {e}"))?;
    let latency = parts.find_map(|p| p.strip_prefix("latency=")).map_or(Ok(0), |v| v.parse().map_err(|e| format!("latency: {e}")))?;
    Ok((peer, addr, latency))
}

/// Follows the transport host in `file`, syncing every 250 ms on `clock`; control requests go out on the runtime.
fn transport(
    node: &Arc<Node<String, String>>,
    rt: &tokio::runtime::Runtime,
    file: &std::path::Path,
    clock: ClockFn,
) -> Result<TransportLink, String> {
    let (peer, addr, _) = link(file)?;
    let dialer = Arc::new(NetDialer::new(node.clone()));
    dialer.hint(peer, vec![addr]);
    let client = Client::new(dialer);
    let follower = Arc::new(Mutex::new(TransportFollower::new()));
    follower.lock().unwrap_or_else(|e| e.into_inner()).set_ready(Ready {
        app: "monitor".into(),
        instance: "monitor".into(),
        output_latency_frames: 0,
        sample_rate: 48_000,
    });
    let host = peer.to_string();
    let (c2, f2, h2) = (client.clone(), follower.clone(), host.clone());
    rt.spawn(async move {
        loop {
            if let Err(e) = sync(&c2, &h2, &f2, &*clock).await {
                eprintln!("transport sync: {e}");
            }
            tokio::time::sleep(Duration::from_millis(SYNC_MS)).await;
        }
    });
    let (f3, handle) = (follower.clone(), rt.handle().clone());
    let send = Box::new(move |c| {
        let (client, host, f) = (client.clone(), host.clone(), f3.clone());
        handle.spawn(async move {
            if let Err(e) = control(&client, &host, &f, c).await {
                eprintln!("transport control: {e}");
            }
        });
    });
    Ok(TransportLink { follower, send })
}

fn main() {
    if let Err(e) = run() {
        eprintln!("monitor: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args = parse(&std::env::args().skip(1).collect::<Vec<_>>())?;
    let log = std::env::var_os("MONITOR_LOG").is_some();
    // the runtime lives as long as the process
    let rt = Box::leak(Box::new(tokio::runtime::Builder::new_multi_thread().enable_all().build().map_err(|e| e.to_string())?));
    let _g = rt.enter();
    let cfg =
        NodeConfig { listen: vec!["/ip4/0.0.0.0/tcp/0".parse().expect("an address")], discovery: DiscoveryMode::Disabled, ..Default::default() };
    let node = Arc::new(Node::start(&WEIRDNET, Keypair::generate_ed25519(), cfg, Arc::new(Echo)).map_err(|e| e.to_string())?);
    if let Some(allow) = &args.register {
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(allow).map_err(|e| format!("{}: {e}", allow.display()))?;
        writeln!(f, "{}", node.peer_id()).map_err(|e| e.to_string())?;
    }
    let (control_audio, audio) = audio::start(audio::Output::parse(std::env::var("MONITOR_AUDIO").ok().as_deref()))?;
    let clock = monotonic();
    let align = (args.align > 0.0).then_some(args.align);
    let mut session = MonitorSession::new(Arc::new(Mutex::new(control_audio)))?;
    session.connect_net(node.clone(), Arc::new(AllowAll), clock.clone(), rt.handle().clone(), align)?;
    let mut problems = Vec::new();
    for l in &args.live {
        let added = (|| {
            let (peer, addr, latency) = link(&l.file)?;
            let (node_id, port_name) = l.port.split_once('/').ok_or("PORT is node/name")?;
            let mut info = PortInfo::audio(node_id, port_name, Direction::Out, PortFormat::STEREO);
            if latency > 0 {
                info = info.with_latency(latency, LatencyQuality::Reported, "the sender's link file");
            }
            session.add_remote(&l.name, info, peer, vec![addr], l.kind)
        })();
        if let Err(e) = added {
            problems.push(format!("{}: {e}", l.name));
        }
    }
    let link = match &args.transport {
        Some(t) => match transport(&node, rt, t, clock.clone()) {
            Ok(l) => Some(l),
            Err(e) => {
                problems.push(format!("transport: {e}"));
                None
            }
        },
        None => None,
    };
    let mut desk = Desk::new(session, link, clock, args.align.max(0.0), args.out.clone());
    if !problems.is_empty() {
        desk.say(problems.join("; "));
    }
    let status = format!(
        "{} Hz · {} · {} · takes in {}",
        audio.sample_rate,
        audio.description,
        align.map_or("not aligned".to_string(), |a| format!("aligned to {a} ms")),
        args.out.display()
    );
    println!("monitor {} · {status}", node.peer_id());
    let exit_after = std::env::var("MONITOR_EXIT_AFTER_MS").ok().and_then(|v| v.parse::<u64>().ok());
    let tiling = app::tiling_detected(|k| std::env::var(k).ok());
    gpui_platform::application().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(980.0), px(560.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: window_titlebar(),
            window_decorations: Some(WindowDecorations::Client),
            window_min_size: Some(size(px(640.0), px(420.0))),
            app_id: Some("org.songnotes.monitor".into()),
            ..Default::default()
        };
        cx.open_window(options, move |window, cx| {
            let view = cx.new(|cx| app::MonitorView::new(desk, audio, status, tiling, log, exit_after, cx));
            window.set_window_title("SongNotes monitor");
            window.focus(&view.focus_handle(cx), cx);
            view.update(cx, |v, cx| v.start(cx));
            view
        })
        .expect("open window");
        cx.activate(true);
        println!("window opened");
    });
    Ok(())
}

/// No system title bar: the app draws its own. On macOS the window keeps its native buttons, so they are moved off screen and the
/// app's buttons (top left, the traditional order) take their place.
fn window_titlebar() -> Option<gpui::TitlebarOptions> {
    #[cfg(target_os = "macos")]
    {
        Some(gpui::TitlebarOptions {
            title: None,
            appears_transparent: true,
            traffic_light_position: Some(gpui::point(gpui::px(-100.0), gpui::px(-100.0))),
        })
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}
