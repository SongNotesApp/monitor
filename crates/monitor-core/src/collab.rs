//! The monitor as a stage app of a collab-managed project (C5): adding a source (listening to
//! a stream) needs `stream.subscribe`, and starting a take needs `stream.record` (which needs the
//! owners' consent). Talkback (C6) has its own rights: hearing a voice needs `mic.listen`, and
//! arming one for a take needs `mic.record` (with the speaker's consent); a voice is never in the mix. The answers come from [`Stage`]: the host's through the collab app, else the
//! stored host-signed certificate, else locked. Roles, links and grants are changed only in the
//! collab app; nothing here can.
use crate::Monitor;
use weirdnet_audio_record::{LatencyRecord, SourceKind};
use weirdnet_audio_stream::StreamInfo;
use weirdnet_songnotes::perm::{MIC_LISTEN, MIC_RECORD, STREAM_RECORD, STREAM_SUBSCRIBE};
use weirdnet_songnotes::stage::{Gate, Stage};
use weirdnet_songnotes::{DeepLink, UserId};

/// Why an action was refused: the reasons and where to go in the collab app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Locked {
    /// The permission asked.
    pub permission: &'static str,
    /// The reasons, first the deciding one.
    pub why: Vec<String>,
    /// Open in Collab.
    pub open: DeepLink,
    /// Someone has to consent first (their user id).
    pub owner: Option<UserId>,
}

fn short(u: &UserId) -> String {
    let s = u.as_str();
    format!("…{}", &s[s.len().saturating_sub(6)..])
}

/// `Ok` when `permission` is allowed now.
pub fn check(stage: &Stage, permission: &'static str, now: i64) -> Result<(), Locked> {
    match stage.gate(permission, now, short) {
        Gate::Allowed => Ok(()),
        Gate::Locked { why, open } => Err(Locked { permission, why, open, owner: None }),
        Gate::NeedsConsent { owner, why, open } => Err(Locked { permission, why, open, owner: Some(owner) }),
    }
}

impl Monitor {
    /// [`Monitor::add_source`], if `stream.subscribe` is allowed (`mic.listen` for talkback).
    pub fn add_source_in(&mut self, stage: &Stage, now: i64, info: StreamInfo, kind: SourceKind, latency: LatencyRecord) -> Result<(), Locked> {
        check(stage, if weirdnet_songnotes::talk::is_talkback(&info.params) { MIC_LISTEN } else { STREAM_SUBSCRIBE }, now)?;
        self.add_source(info, kind, latency);
        Ok(())
    }

    /// [`Monitor::arm`]; arming a talkback voice needs `mic.record`.
    pub fn arm_in(&mut self, stage: &Stage, now: i64, id: &str, armed: bool) -> Result<(), Locked> {
        if armed && self.sources().get(id).is_some_and(|s| s.kind == SourceKind::Talkback) {
            check(stage, MIC_RECORD, now)?;
        }
        self.arm(id, armed);
        Ok(())
    }

    /// [`Monitor::start`], if `stream.record` is allowed, and `mic.record` too when a talkback
    /// voice is armed.
    pub fn start_in(&mut self, stage: &Stage, now: i64, take: &str) -> Result<(), Locked> {
        check(stage, STREAM_RECORD, now)?;
        if self.sources().values().any(|s| s.armed && s.kind == SourceKind::Talkback) {
            check(stage, MIC_RECORD, now)?;
        }
        self.start(take);
        Ok(())
    }
}
