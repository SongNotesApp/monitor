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
use songnotes_theme::edit::{self, Caret, Outcome, Rules};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use weirdnet_audio_record::{LatencyQuality, SourceKind};
use weirdnet_net::Message;
use weirdnet_songnotes::transport::{Control, TransportFollower};
use weirdnet_streaming::clock::ClockFn;
use weirdnet_streaming::remote::LinkState;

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
    /// Opens a field for typing, holding its value now.
    BeginTyping(Typed),
    /// A key while a field is open, as a chord (`"shift+left"`, `"ctrl+a"`): digits, one point and (in a trim) a leading minus or plus
    /// type at the caret; the arrows, "home", "end", "backspace" and "delete" move and remove as in any field; "enter" applies and
    /// "escape" cancels; anything else is ignored.
    TypingKey(String),
    /// Puts the caret at a character of the open field (a click); true keeps the selection's other end (a Shift-click).
    TypingCaret(usize, bool),
    /// Types pasted text into the open field at the caret.
    TypingPaste(String),
    /// Leaves the open field unchanged.
    CancelTyping,
    /// Sets a field from a whole text.
    TypeValue(Typed, String),
}

/// A value the window shows that takes a typed one.
#[derive(Clone, Debug, PartialEq)]
pub enum Typed {
    /// A source's trim, milliseconds (held to ±[`MAX_TRIM_MS`]).
    Trim(String),
    /// The session tempo, asked of the host (held to [`MIN_BPM`] to [`MAX_BPM`]).
    Tempo,
}

/// The largest typed trim either way, milliseconds.
pub const MAX_TRIM_MS: f64 = 1000.0;
/// The slowest tempo the monitor asks for.
pub const MIN_BPM: f64 = 20.0;
/// The fastest tempo the monitor asks for.
pub const MAX_BPM: f64 = 400.0;
/// What a field takes: a number, signed for a trim.
fn rules_of(f: &Typed) -> Rules {
    Rules::number(8, matches!(f, Typed::Trim(_)))
}

/// A number as a typed field shows it: to a hundredth, no trailing zeros.
pub fn number_text(v: f64) -> String {
    let s = format!("{:.2}", (v * 100.0).round() / 100.0);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.to_string() }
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
    /// The open field and its text.
    pub typing: Option<(Typed, String)>,
    /// The caret in the open field's text and the other end of the selection (see `songnotes_theme::edit`).
    pub caret: Caret,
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
    typing: Option<(Typed, String)>,
    caret: Caret,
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
        Desk { session, transport, clock, align_ms, out, takes: 0, last: None, message: None, typing: None, caret: Caret::default() }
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
            typing: self.typing.clone(),
            caret: self.caret,
        }
    }

    /// Does what a control does.
    pub fn act(&mut self, a: Action) {
        let rate = f64::from(self.session.sample_rate());
        let result = match a {
            Action::BeginTyping(f) => {
                let text = match &f {
                    Typed::Trim(id) => match self.session.sources().iter().find(|s| &s.id == id) {
                        Some(s) => number_text(s.trim as f64 * 1000.0 / rate),
                        None => return self.say(format!("no source {id}")),
                    },
                    Typed::Tempo => match self.view().transport {
                        Some(t) if t.bpm > 0.0 => number_text(t.bpm),
                        _ => return self.say("no session transport (start with --transport)"),
                    },
                };
                self.caret = Caret::end_of(&text);
                self.typing = Some((f.clone(), text));
                Ok(format!("Type the {}, Enter to apply, Escape to cancel", if f == Typed::Tempo { "tempo in BPM" } else { "trim in ms" }))
            }
            Action::TypingKey(key) => {
                let Some((f, text)) = self.typing.as_mut() else { return };
                match edit::key(text, &mut self.caret, &key, &rules_of(f)) {
                    Outcome::Escape => {
                        self.typing = None;
                        Ok("unchanged".into())
                    }
                    Outcome::Enter => {
                        let (f, text) = (f.clone(), text.clone());
                        let r = self.type_value(&f, &text);
                        if r.is_ok() {
                            self.typing = None;
                        }
                        r
                    }
                    Outcome::Edited | Outcome::Ignored => return,
                }
            }
            Action::TypingCaret(at, extend) => {
                if let Some((_, text)) = &self.typing {
                    self.caret.set(text, at, extend);
                }
                return;
            }
            Action::TypingPaste(pasted) => {
                if let Some((f, text)) = self.typing.as_mut() {
                    self.caret.paste(text, &pasted, &rules_of(f));
                }
                return;
            }
            Action::CancelTyping => match self.typing.take() {
                Some(_) => Ok("unchanged".into()),
                None => return,
            },
            Action::TypeValue(f, text) => self.type_value(&f, &text),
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

    /// Applies a typed value: held to its range, with a message saying so. Text that is not a number is refused.
    fn type_value(&mut self, f: &Typed, text: &str) -> Result<String, String> {
        let t = text.trim().trim_end_matches("ms").trim_end_matches("BPM").trim();
        let v: f64 = t.parse().ok().filter(|v: &f64| v.is_finite()).ok_or_else(|| format!("'{}' is not a number", text.trim()))?;
        match f {
            Typed::Trim(id) => {
                let ms = v.clamp(-MAX_TRIM_MS, MAX_TRIM_MS);
                let rate = f64::from(self.session.sample_rate());
                self.session.set_trim(id, (ms * rate / 1000.0).round() as i64)?;
                Ok(if ms != v {
                    format!("{id} trim limited to {} ms (allowed -{MAX_TRIM_MS} to {MAX_TRIM_MS})", number_text(ms))
                } else {
                    format!("{id} trim {:+.2} ms", ms)
                })
            }
            Typed::Tempo => {
                let t = self.transport.as_ref().ok_or("no session transport (start with --transport)")?;
                let bpm = v.clamp(MIN_BPM, MAX_BPM);
                (t.send)(Control::Tempo { bpm });
                Ok(if bpm != v {
                    format!("asked the host for {} BPM (limited to {MIN_BPM} to {MAX_BPM})", number_text(bpm))
                } else {
                    format!("asked the host for {} BPM", number_text(bpm))
                })
            }
        }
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
