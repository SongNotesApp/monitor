//! The monitor as a stage app of a collab-managed project (C5): adding a source (listening to
//! a stream) needs `stream.subscribe`, and starting a take needs `stream.record` (which needs the
//! owners' consent). The answers come from [`Stage`]: the host's through the collab app, else the
//! stored host-signed certificate, else locked. Roles, links and grants are changed only in the
//! collab app; nothing here can.
use crate::Monitor;
use weirdnet_audio_record::{LatencyRecord, SourceKind};
use weirdnet_audio_stream::StreamInfo;
use weirdnet_songnotes::perm::{STREAM_RECORD, STREAM_SUBSCRIBE};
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
    /// [`Monitor::add_source`], if `stream.subscribe` is allowed.
    pub fn add_source_in(&mut self, stage: &Stage, now: i64, info: StreamInfo, kind: SourceKind, latency: LatencyRecord) -> Result<(), Locked> {
        check(stage, STREAM_SUBSCRIBE, now)?;
        self.add_source(info, kind, latency);
        Ok(())
    }

    /// [`Monitor::start`], if `stream.record` is allowed.
    pub fn start_in(&mut self, stage: &Stage, now: i64, take: &str) -> Result<(), Locked> {
        check(stage, STREAM_RECORD, now)?;
        self.start(take);
        Ok(())
    }
}
