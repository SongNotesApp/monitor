//! The monitor on a router (S1b): sources from stage apps (remote links, or local renders), a meter per source, a mix to
//! listen to, and takes with stems, device outputs and the mix as heard, each with its latency record.
//!
//! Every source is a router bus `mon/<id>` (its graph input port) feeding a tap, and stems feed the mix bus `mon/mix`, which
//! goes to the device (limited at full scale) and to its own tap (not limited, so the mix as heard is the true sum). Device outputs and talkback are recorded beside the music but never mixed. Remote
//! links come through weirdnet-audio-stream's remote executor, aligned to one whole delay, so sources from different machines
//! land in the router together.
//!
//! Positions are frames of the mix tap (the session's frame clock here). A source's tap starts later than the mix's; the
//! difference is learned when the taps are drained (the mix first, so a source is never ahead of it). Call [`MonitorSession::pump`]
//! at least every second from the thread that owns the session.
use crate::meter::{Level, Meter};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};
use weirdnet_audio_engine::RenderFn;
use weirdnet_audio_engine::router::{DEVICE, Route, RouterControl, RouterTap};
use weirdnet_audio_record::{LatencyRecord, RecordError, SourceKind, StemRecorder, Take};
use weirdnet_audio_route::{ConnectOptions, Direction, Executor, Graph, NodeId, PortFormat, PortId, PortInfo};
use weirdnet_audio_stream::clock::ClockFn;
use weirdnet_audio_stream::net::StreamAuth;
use weirdnet_audio_stream::remote::{LinkReport, Peers, RemoteExecutor, RemoteOptions};
use weirdnet_net::{Message, Multiaddr, Node, PeerId};

/// The monitor's node in the graph.
pub const NODE: &str = "mon";
/// The mix bus input.
pub const MIX: &str = "mon/mix";
/// The mix bus output.
pub const MIX_OUT: &str = "mon/mix>out";
const MIX_TAP: &str = "mon/mix>rec";
/// The id of the mix as heard, in a take.
pub const HEARD: &str = "heard";
const TAP_SECONDS: usize = 4;

/// The graph port of source `id`.
pub fn input_port(id: &str) -> PortId {
    PortId::new(&format!("{NODE}/{id}"))
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Where the session's other nodes are.
#[derive(Default)]
pub struct PeerTable(Mutex<BTreeMap<NodeId, (PeerId, Vec<Multiaddr>)>>);

impl PeerTable {
    /// Learns or updates where `node` is.
    pub fn set(&self, node: NodeId, peer: PeerId, addrs: Vec<Multiaddr>) {
        lock(&self.0).insert(node, (peer, addrs));
    }
}

impl Peers for PeerTable {
    fn locate(&self, node: &NodeId) -> Option<(PeerId, Vec<Multiaddr>)> {
        lock(&self.0).get(node).cloned()
    }
}

/// One source as a UI shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct SourceView {
    /// Its id (the port is `mon/<id>`).
    pub id: String,
    /// Stem, device output or talkback.
    pub kind: SourceKind,
    /// The output it hears, for a remote source.
    pub from: Option<PortId>,
    /// What its owner says it adds to the path.
    pub latency: LatencyRecord,
    /// Its meter.
    pub level: Level,
    /// Whether the next take records it.
    pub armed: bool,
    /// A manual correction, frames; positive moves it earlier.
    pub trim: i64,
}

struct Tapped {
    tap: RouterTap,
    /// Frames read since the tap was made.
    total: u64,
    /// The mix frame of this tap's first frame.
    behind: u64,
    meter: Meter,
}

impl Tapped {
    /// Reads everything the tap holds into `buf` (cleared first).
    fn read(&mut self, scratch: &mut [f32], buf: &mut Vec<f32>) {
        buf.clear();
        loop {
            let n = self.tap.read(scratch);
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&scratch[..n]);
        }
        self.meter.feed(buf);
    }
}

struct Source {
    kind: SourceKind,
    from: Option<PortId>,
    latency: LatencyRecord,
    armed: bool,
    trim: i64,
    tapped: Tapped,
}

struct Run {
    name: String,
    from: u64,
    recs: BTreeMap<String, StemRecorder>,
}

/// Feeds `samples` (stereo, starting at mix frame `at`) to `rec`, from frame `from` on.
fn record(rec: &mut StemRecorder, at: u64, samples: &[f32], from: u64) {
    let skip = from.saturating_sub(at) as usize;
    if skip * 2 < samples.len() {
        rec.push(at + skip as u64, &samples[skip * 2..]);
    }
}

/// The monitor.
pub struct MonitorSession<Q: Message, R: Message> {
    router: Arc<Mutex<RouterControl>>,
    rate: u32,
    graph: Graph,
    remote: Option<RemoteExecutor<Q, R>>,
    peers: Arc<PeerTable>,
    mix: Tapped,
    sources: BTreeMap<String, Source>,
    run: Option<Run>,
    take: Option<Take>,
    scratch: Vec<f32>,
    buf: Vec<f32>,
}

impl<Q: Message, R: Message> MonitorSession<Q, R> {
    /// A monitor on `router` (stereo) with local sources only.
    pub fn new(router: Arc<Mutex<RouterControl>>) -> Result<Self, String> {
        let (rate, tap) = {
            let mut r = lock(&router);
            let config = r.config();
            if config.channels != 2 {
                return Err("the monitor is stereo".into());
            }
            r.add_bus(MIX, MIX_OUT).map_err(err)?;
            // what you hear is limited at full scale; what is recorded is the true sum (float files hold it)
            r.set_limit(DEVICE, Some(0.0)).map_err(err)?;
            let tap = r.add_tap(MIX_TAP, config.sample_rate as usize * TAP_SECONDS).map_err(err)?;
            r.connect(Route::new(MIX_OUT, DEVICE)).map_err(err)?;
            r.connect(Route::new(MIX_OUT, MIX_TAP)).map_err(err)?;
            (config.sample_rate, tap)
        };
        Ok(MonitorSession {
            router,
            rate,
            graph: Graph::new(),
            remote: None,
            peers: Arc::new(PeerTable::default()),
            mix: Tapped { tap, total: 0, behind: 0, meter: Meter::new(rate, 2) },
            sources: BTreeMap::new(),
            run: None,
            take: None,
            scratch: vec![0.0; rate as usize * 2],
            buf: Vec::new(),
        })
    }

    /// Also receives remote links on `node`: aligned to `align_ms` when given, else each link keeps its own buffer. `auth`
    /// decides who may listen to the monitor's own outputs (none are published yet).
    pub fn connect_net(
        &mut self,
        node: Arc<Node<Q, R>>,
        auth: Arc<dyn StreamAuth>,
        clock: ClockFn,
        rt: tokio::runtime::Handle,
        align_ms: Option<f64>,
    ) -> Result<(), String> {
        let opts = RemoteOptions { align_ms, ..Default::default() };
        self.remote = Some(RemoteExecutor::start(node, self.router.clone(), self.peers.clone(), auth, clock, rt, opts).map_err(err)?);
        Ok(())
    }

    /// The router's sample rate.
    pub fn sample_rate(&self) -> u32 {
        self.rate
    }

    /// The router (for a device to render).
    pub fn router(&self) -> &Arc<Mutex<RouterControl>> {
        &self.router
    }

    fn add_bus(&mut self, id: &str, kind: SourceKind, from: Option<PortId>, latency: LatencyRecord) -> Result<(), String> {
        if id.is_empty() || id.contains(['/', '>', '<']) || id == "mix" || id == HEARD {
            return Err(format!("{id:?} is not a source name (no slashes or angle brackets, not mix or {HEARD})"));
        }
        if self.sources.contains_key(id) {
            return Err(format!("a source {id} exists"));
        }
        let port = input_port(id);
        let (out, rec) = (format!("{port}>out"), format!("{port}>rec"));
        {
            let mut r = lock(&self.router);
            r.add_bus(port.as_str(), &out).map_err(err)?;
            let tap = r.add_tap(&rec, self.rate as usize * TAP_SECONDS);
            let routed = tap.as_ref().map_err(err).and_then(|_| {
                r.connect(Route::new(&out, &rec)).map_err(err)?;
                if kind == SourceKind::Stem { r.connect(Route::new(&out, MIX)).map_err(err) } else { Ok(()) }
            });
            if let Err(e) = routed {
                let _ = r.remove(&out);
                let _ = r.remove(&rec);
                return Err(e);
            }
            let tap = tap.map_err(err)?;
            drop(r);
            self.pump();
            let tapped = Tapped { tap, total: 0, behind: self.mix.total, meter: Meter::new(self.rate, 2) };
            let armed = kind != SourceKind::Talkback;
            self.sources.insert(id.to_string(), Source { kind, from, latency, armed, trim: 0, tapped });
        }
        Ok(())
    }

    /// A source rendered here (a test signal, or a local app): `render` fills stereo blocks at the router's rate.
    pub fn add_local(&mut self, id: &str, render: RenderFn, kind: SourceKind, latency: LatencyRecord) -> Result<(), String> {
        self.add_bus(id, kind, None, latency)?;
        let src = format!("{}>src", input_port(id));
        let mut r = lock(&self.router);
        r.add_source(&src, render).map_err(err)?;
        r.connect(Route::new(&src, input_port(id).as_str())).map_err(err)
    }

    /// A source from another node: its output `port`, reached through `peer` at `addrs`. The latency record is the port's
    /// (what its owner reports, for example a device's output latency).
    pub fn add_remote(&mut self, id: &str, port: PortInfo, peer: PeerId, addrs: Vec<Multiaddr>, kind: SourceKind) -> Result<(), String> {
        if self.remote.is_none() {
            return Err("not on the network (connect_net first)".into());
        }
        self.peers.set(port.node.clone(), peer, addrs);
        let from = port.id.clone();
        let latency = port.latency.clone();
        if self.graph.port(&from).is_none() {
            self.graph.add_port(port).map_err(err)?;
        }
        self.add_bus(id, kind, Some(from.clone()), latency)?;
        self.graph.add_port(PortInfo::audio(NODE, id, Direction::In, PortFormat::STEREO)).map_err(err)?;
        self.graph.connect(&from, &input_port(id), ConnectOptions::default()).map_err(err)?;
        self.apply()
    }

    fn apply(&mut self) -> Result<(), String> {
        lock(&self.router).apply(&self.graph).map_err(err)?;
        match self.remote.as_mut() {
            Some(r) => r.apply(&self.graph).map_err(err),
            None => Ok(()),
        }
    }

    /// Every remote link's numbers.
    pub fn links(&self) -> Vec<LinkReport> {
        self.remote.as_ref().map(|r| r.reports()).unwrap_or_default()
    }

    /// The sources, by id.
    pub fn sources(&self) -> Vec<SourceView> {
        self.sources
            .iter()
            .map(|(id, s)| SourceView {
                id: id.clone(),
                kind: s.kind,
                from: s.from.clone(),
                latency: s.latency.clone(),
                level: s.tapped.meter.level(),
                armed: s.armed,
                trim: s.trim,
            })
            .collect()
    }

    /// The mix's meter.
    pub fn mix_level(&self) -> Level {
        self.mix.meter.level()
    }

    /// Arms or disarms a source for the next take.
    pub fn arm(&mut self, id: &str, armed: bool) -> Result<(), String> {
        self.sources.get_mut(id).ok_or_else(|| format!("no source {id}"))?.armed = armed;
        Ok(())
    }

    /// Sets a source's manual trim (frames; positive moves it earlier), for the next take and the last one, whose export
    /// re-aligns.
    pub fn set_trim(&mut self, id: &str, trim: i64) -> Result<(), String> {
        self.sources.get_mut(id).ok_or_else(|| format!("no source {id}"))?.trim = trim;
        if let Some(t) = self.take.as_mut()
            && t.manifest().sources.iter().any(|s| s.id == id)
        {
            t.set_trim(id, trim).map_err(err)?;
        }
        Ok(())
    }

    /// Where the session is: the mix frames read so far.
    pub fn frames(&self) -> u64 {
        self.mix.total
    }

    /// Starts a take now.
    pub fn record(&mut self, name: &str) {
        self.pump();
        let from = self.mix.total;
        self.record_from(name, from);
    }

    /// Starts a take at mix frame `from` (for example the next bar); audio before it is left out. A frame already read and
    /// gone starts the take now.
    pub fn record_from(&mut self, name: &str, from: u64) {
        let mut recs: BTreeMap<String, StemRecorder> =
            self.sources.iter().filter(|(_, s)| s.armed).map(|(id, _)| (id.clone(), StemRecorder::new(2, self.rate))).collect();
        recs.insert(HEARD.to_string(), StemRecorder::new(2, self.rate));
        self.run = Some(Run { name: name.to_string(), from: from.max(self.mix.total), recs });
    }

    /// Whether a take runs, and the frame it starts at.
    pub fn recording(&self) -> Option<u64> {
        self.run.as_ref().map(|r| r.from)
    }

    /// Stops the take and returns it: each armed source with its latency record and trim, and the mix as heard.
    pub fn stop(&mut self) -> Result<Option<Take>, RecordError> {
        self.pump();
        let Some(run) = self.run.take() else { return Ok(None) };
        let mut take = Take::new(&run.name, self.rate);
        for (id, rec) in run.recs {
            let Some(stem) = rec.finish() else { continue };
            if id == HEARD {
                take.add(HEARD, SourceKind::Mix, stem, LatencyRecord::default(), None)?;
            } else if let Some(s) = self.sources.get(&id) {
                take.add(&id, s.kind, stem, s.latency.clone(), None)?;
                if s.trim != 0 {
                    take.set_trim(&id, s.trim)?;
                }
            }
        }
        self.take = Some(take.clone());
        Ok(Some(take))
    }

    /// The last take, with the trims set since.
    pub fn last_take(&self) -> Option<&Take> {
        self.take.as_ref()
    }

    /// Moves what the taps hold into the meters and the running take. Call at least every second.
    pub fn pump(&mut self) {
        let mut buf = std::mem::take(&mut self.buf);
        self.mix.read(&mut self.scratch, &mut buf);
        let at = self.mix.total;
        self.mix.total += buf.len() as u64 / 2;
        if let Some(run) = self.run.as_mut()
            && let Some(r) = run.recs.get_mut(HEARD)
        {
            record(r, at, &buf, run.from);
        }
        let mix_total = self.mix.total;
        for (id, s) in &mut self.sources {
            let t = &mut s.tapped;
            t.read(&mut self.scratch, &mut buf);
            t.total += buf.len() as u64 / 2;
            // drained after the mix, a source is never ahead of it: the largest gap seen is the true one
            if t.total > 0 {
                t.behind = t.behind.max(mix_total.saturating_sub(t.total));
            }
            let at = t.behind + t.total - buf.len() as u64 / 2;
            if let Some(run) = self.run.as_mut()
                && let Some(r) = run.recs.get_mut(id)
            {
                record(r, at, &buf, run.from);
            }
        }
        self.buf = buf;
    }
}
