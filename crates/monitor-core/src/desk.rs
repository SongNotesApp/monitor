//! The monitor window's state and rules (S1b), with no UI: what the window shows ([`DeskView`]) and what its controls do
//! ([`Action`]). The GPUI shell only draws the view and sends actions.
//!
//! * Sources: a meter each, armed or not, the latency readout (the source's latency record and the link's whole delay) and a
//!   manual trim in milliseconds.
//! * Transport: Start and Stop ask the session host (they need `transport.control`); the position and tempo come from the
//!   follower.
//! * Record: on the next bar while the transport rolls, else at once; pressed again it stops and writes the take to
//!   `out/take-N` (raw sources, `manifest.json`, `mix.wav`) with the aligned files in `aligned/`. Export writes the last take
//!   again with the trims set since, re-aligned.
use crate::clock::next_bar_frame;
use crate::session::MonitorSession;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use weirdnet_audio_record::{LatencyQuality, SourceKind};
use weirdnet_audio_stream::clock::ClockFn;
use weirdnet_audio_stream::remote::LinkState;
use weirdnet_net::Message;
use weirdnet_songnotes::transport::{Control, TransportFollower};

/// What a control does.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// Arm or disarm a source.
    Arm(String),
    /// Move a source's trim by this many milliseconds (positive moves it earlier).
    Trim(String, f64),
    /// Set a source's trim back to zero.
    ResetTrim(String),
    /// Ask the host to start the transport.
    Start,
    /// Ask the host to stop it.
    Stop,
    /// Start a take (on the next bar while rolling), or stop and write it.
    Record,
    /// Write the last take again with the current trims.
    Export,
}

/// The session transport as the desk sees it: the follower (synced elsewhere) and a way to ask the host for a change.
pub struct TransportLink {
    /// The follower.
    pub follower: Arc<Mutex<TransportFollower>>,
    /// Sends a control request to the host (answers arrive through the follower).
    pub send: Box<dyn Fn(Control) + Send>,
}

/// One source row.
#[derive(Clone, Debug, PartialEq)]
pub struct SourceRow {
    /// Its id.
    pub id: String,
    /// "stem", "device output" or "talkback".
    pub kind: &'static str,
    /// The output it hears (`node/port`), for a remote source.
    pub from: Option<String>,
    /// The held peak, linear.
    pub level: f32,
    /// Reached full scale.
    pub clipped: bool,
    /// The next take records it.
    pub armed: bool,
    /// The latency record, milliseconds, and how it was obtained.
    pub latency_ms: f64,
    /// "reported", "measured", "estimated" or "unknown".
    pub latency_quality: &'static str,
    /// The link: its state and whole delay, milliseconds (local sources have none).
    pub link: Option<(String, Option<f64>)>,
    /// The trim, milliseconds.
    pub trim_ms: f64,
}

/// The transport row.
#[derive(Clone, Debug, PartialEq)]
pub struct TransportRow {
    /// Playing or about to.
    pub rolling: bool,
    /// The tempo in force.
    pub bpm: f64,
    /// Bar and beat, from 1, while playing.
    pub position: Option<(i64, i64)>,
}

/// A running take.
#[derive(Clone, Debug, PartialEq)]
pub struct Recording {
    /// Waiting for its start (the next bar).
    pub waiting: bool,
    /// Seconds recorded.
    pub seconds: f64,
}

/// Everything the window shows.
#[derive(Clone, Debug, PartialEq)]
pub struct DeskView {
    /// The sources.
    pub sources: Vec<SourceRow>,
    /// The mix's held peak, linear.
    pub mix_level: f32,
    /// The transport, when following one.
    pub transport: Option<TransportRow>,
    /// The running take.
    pub recording: Option<Recording>,
    /// The last take's folder.
    pub last_take: Option<PathBuf>,
    /// The newest message.
    pub message: Option<String>,
}

/// The desk.
pub struct Desk<Q: Message, R: Message> {
    /// The monitor.
    pub session: MonitorSession<Q, R>,
    transport: Option<TransportLink>,
    clock: ClockFn,
    align_ms: f64,
    out: PathBuf,
    takes: u32,
    last: Option<PathBuf>,
    message: Option<String>,
}

fn kind_name(k: SourceKind) -> &'static str {
    match k {
        SourceKind::Stem => "stem",
        SourceKind::DeviceOutput => "device output",
        SourceKind::Mix => "mix",
        SourceKind::Talkback => "talkback",
    }
}

fn quality_name(q: LatencyQuality) -> &'static str {
    match q {
        LatencyQuality::Unknown => "unknown",
        LatencyQuality::Reported => "reported",
        LatencyQuality::Estimated => "estimated",
        LatencyQuality::Measured => "measured",
    }
}

impl<Q: Message, R: Message> Desk<Q, R> {
    /// A desk over `session`, writing takes under `out`. `clock` is the clock the follower syncs on; `align_ms` the links'
    /// alignment (0 when off), which a bar's audio arrives after.
    pub fn new(session: MonitorSession<Q, R>, transport: Option<TransportLink>, clock: ClockFn, align_ms: f64, out: PathBuf) -> Self {
        Desk { session, transport, clock, align_ms, out, takes: 0, last: None, message: None }
    }

    /// Shows a message.
    pub fn say(&mut self, m: impl Into<String>) {
        self.message = Some(m.into());
    }

    /// Call often (each frame of the window): moves audio into the meters and the take.
    pub fn tick(&mut self) {
        self.session.pump();
    }

    fn plan(&self) -> Option<(weirdnet_songnotes::transport::Plan, i64)> {
        let t = self.transport.as_ref()?;
        let f = t.follower.lock().unwrap_or_else(|e| e.into_inner());
        Some((f.plan()?.clone(), f.offset_ns()?))
    }

    /// What the window shows now.
    pub fn view(&self) -> DeskView {
        let rate = f64::from(self.session.sample_rate());
        let links = self.session.links();
        let sources = self
            .session
            .sources()
            .into_iter()
            .map(|s| {
                let to = crate::session::input_port(&s.id);
                let link = links.iter().find(|l| l.to == to).map(|l| {
                    let state = match &l.state {
                        LinkState::Live => "live".to_string(),
                        LinkState::Waiting(w) => format!("waiting: {w}"),
                        LinkState::Denied(d) => format!("denied: {d}"),
                    };
                    (state, l.delay_frames.map(|d| f64::from(d) * 1000.0 / rate))
                });
                SourceRow {
                    kind: kind_name(s.kind),
                    from: s.from.as_ref().map(|p| p.to_string()),
                    level: s.level.hold,
                    clipped: s.level.clipped,
                    armed: s.armed,
                    latency_ms: f64::from(s.latency.frames) * 1000.0 / rate,
                    latency_quality: quality_name(s.latency.quality),
                    link,
                    trim_ms: s.trim as f64 * 1000.0 / rate,
                    id: s.id,
                }
            })
            .collect();
        let transport = self.transport.as_ref().map(|_| match self.plan() {
            Some((p, offset)) => {
                let session_now = i128::from((self.clock)()) + i128::from(offset);
                let beat = u64::try_from(session_now).ok().and_then(|t| p.beat_at(t));
                let bpb = i64::from(p.beats_per_bar.max(1));
                let bpm = u64::try_from(session_now).map_or(p.bpm, |t| p.bpm_at(t));
                TransportRow {
                    rolling: p.rolling,
                    bpm,
                    position: beat.map(|b| (b.floor() as i64).div_euclid(bpb) + 1).zip(beat.map(|b| (b.floor() as i64).rem_euclid(bpb) + 1)),
                }
            }
            None => TransportRow { rolling: false, bpm: 0.0, position: None },
        });
        let recording = self.session.recording().map(|from| {
            let now = self.session.frames();
            Recording { waiting: now < from, seconds: now.saturating_sub(from) as f64 / rate }
        });
        DeskView {
            sources,
            mix_level: self.session.mix_level().hold,
            transport,
            recording,
            last_take: self.last.clone(),
            message: self.message.clone(),
        }
    }

    /// Does what a control does.
    pub fn act(&mut self, a: Action) {
        let rate = f64::from(self.session.sample_rate());
        let result = match a {
            Action::Arm(id) => {
                let armed = self.session.sources().iter().find(|s| s.id == id).map(|s| s.armed);
                match armed {
                    Some(a) => self.session.arm(&id, !a).map(|()| format!("{id} {}", if a { "disarmed" } else { "armed" })),
                    None => Err(format!("no source {id}")),
                }
            }
            Action::Trim(id, ms) => {
                let now = self.session.sources().iter().find(|s| s.id == id).map(|s| s.trim);
                match now {
                    Some(t) => {
                        let t = t + (ms * rate / 1000.0).round() as i64;
                        self.session.set_trim(&id, t).map(|()| format!("{id} trim {:+.2} ms", t as f64 * 1000.0 / rate))
                    }
                    None => Err(format!("no source {id}")),
                }
            }
            Action::ResetTrim(id) => self.session.set_trim(&id, 0).map(|()| format!("{id} trim 0")),
            Action::Start | Action::Stop => match &self.transport {
                Some(t) => {
                    let start = a == Action::Start;
                    (t.send)(if start { Control::Start } else { Control::Stop });
                    Ok(format!("asked the host to {}", if start { "start" } else { "stop" }))
                }
                None => Err("no session transport (start with --transport)".into()),
            },
            Action::Record => self.record(),
            Action::Export => self.export(),
        };
        self.message = Some(result.unwrap_or_else(|e| e));
    }

    fn record(&mut self) -> Result<String, String> {
        if self.session.recording().is_some() {
            let take = self.session.stop().map_err(|e| e.to_string())?.ok_or("no take")?;
            self.takes += 1;
            let dir = self.out.join(format!("take-{}", self.takes));
            take.write(&dir).map_err(|e| e.to_string())?;
            take.export_aligned(&dir.join("aligned")).map_err(|e| e.to_string())?;
            let n = take.manifest().sources.len();
            let secs = take.manifest().sources.first().map_or(0.0, |s| s.frames as f64 / f64::from(self.session.sample_rate()));
            self.last = Some(dir.clone());
            return Ok(format!("take-{}: {n} sources, {secs:.1} s, written to {}", self.takes, dir.display()));
        }
        self.check_armed()?;
        let name = format!("take-{}", self.takes + 1);
        if let Some((plan, offset)) = self.plan().filter(|(p, _)| p.rolling) {
            self.session.pump();
            let (local, frame) = ((self.clock)(), self.session.frames());
            let delay = (self.align_ms.max(0.0) * 1e6) as u64;
            if let Some(from) = next_bar_frame(&plan, offset, local, frame, self.session.sample_rate(), delay) {
                self.session.record_from(&name, from);
                return Ok(format!(
                    "recording from the next bar ({:.2} s)",
                    from.saturating_sub(frame) as f64 / f64::from(self.session.sample_rate())
                ));
            }
        }
        self.session.record(&name);
        Ok("recording".into())
    }

    fn check_armed(&self) -> Result<(), String> {
        if self.session.sources().iter().all(|s| !s.armed) { Err("nothing is armed".into()) } else { Ok(()) }
    }

    fn export(&mut self) -> Result<String, String> {
        let dir = self.last.clone().ok_or("no take yet")?;
        let take = self.session.last_take().ok_or("no take yet")?;
        take.write(&dir).map_err(|e| e.to_string())?;
        take.export_aligned(&dir.join("aligned")).map_err(|e| e.to_string())?;
        Ok(format!("re-aligned with the current trims: {}", dir.join("aligned").display()))
    }
}
