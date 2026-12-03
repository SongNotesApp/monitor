//! C5: the monitor listens and records only as the collab project allows (from the host, then
//! the stored certificate); a take needs the owners' consent.
use monitor_core::Monitor;
use weirdnet_audio_record::{LatencyRecord, SourceKind};
use weirdnet_audio_stream::StreamInfo;
use weirdnet_songnotes::perm::{STREAM_RECORD, STREAM_SUBSCRIBE};
use weirdnet_songnotes::stage::{CERT_TTL_MS, Cert, Source, Stage};
use weirdnet_songnotes::{Decision, Explained, Keypair, Panel, Permission, Person, ProjectId, ProjectView, RoleId, Standing, Step, UserId};

fn view(host: &UserId, me: &UserId, record: Decision) -> ProjectView {
    let right = |p: &str, d| Explained { who: me.clone(), permission: Permission::new(p), decision: d, chain: vec![Step::DefaultDeny] };
    ProjectView {
        project: ProjectId::new("p1"),
        title: "Jam".into(),
        host: host.clone(),
        standing: Standing::Member(RoleId::new("engineer")),
        people: vec![
            Person { user: host.clone(), role: RoleId::new("host"), apps: vec![] },
            Person { user: me.clone(), role: RoleId::new("engineer"), apps: vec![] },
        ],
        audit: vec![],
        consent_requests: vec![],
        grants: vec![],
        rights: vec![right(STREAM_SUBSCRIBE, Decision::Allowed), right(STREAM_RECORD, record)],
        at_ms: 0,
    }
}

#[test]
fn listening_and_recording_follow_the_project_rights() {
    let host = Keypair::generate_ed25519();
    let (h, me) = (UserId::of_keypair(&host), UserId::of_keypair(&Keypair::generate_ed25519()));
    let mut st = Stage::new("monitor", me.clone(), ProjectId::new("p1"), h.clone());
    let mut mon = Monitor::new(48_000);
    let src = || StreamInfo::pcm_f32("dm1", "Drums 1", 48_000, 1);

    let l = mon.add_source_in(&st, 1_000, src(), SourceKind::Stem, LatencyRecord::default()).unwrap_err();
    assert_eq!((l.permission, l.open.panel), (STREAM_SUBSCRIBE, Panel::Collab));
    assert!(mon.sources().is_empty());

    st.apply_view(view(&h, &me, Decision::NeedsConsent { owner: h.clone() }), 1_000);
    mon.add_source_in(&st, 1_000, src(), SourceKind::Stem, LatencyRecord::default()).unwrap();
    let l = mon.start_in(&st, 1_000, "take-1").unwrap_err();
    assert_eq!((l.owner, l.open.panel), (Some(h.clone()), Panel::Stage), "recording waits for the owner's consent");
    assert!(!mon.is_recording());

    let v = view(&h, &me, Decision::Allowed);
    st.apply_view(v.clone(), 2_000);
    st.apply_cert(Cert::issue(&host, &v, &me, 2_000, CERT_TTL_MS).unwrap(), 2_000).unwrap();
    st.lost_host();
    assert_eq!(st.source(3_000), Source::Stored);
    mon.start_in(&st, 3_000, "take-1").unwrap();
    assert!(mon.is_recording(), "the stored certificate allows it with the collab app closed");
    mon.stop().unwrap();
    assert!(mon.start_in(&st, 2_000 + CERT_TTL_MS + 1, "take-2").is_err(), "an expired certificate locks");
}

#[test]
fn talkback_needs_its_own_rights_starts_disarmed_and_stays_out_of_the_mix() {
    let host = Keypair::generate_ed25519();
    let (h, me) = (UserId::of_keypair(&host), UserId::of_keypair(&Keypair::generate_ed25519()));
    let mut st = Stage::new("monitor", me.clone(), ProjectId::new("p1"), h.clone());
    let mut v = view(&h, &me, Decision::Allowed);
    let right = |p: &str, d| Explained { who: me.clone(), permission: Permission::new(p), decision: d, chain: vec![Step::DefaultDeny] };
    v.rights.push(right(weirdnet_songnotes::perm::MIC_RECORD, Decision::NeedsConsent { owner: h.clone() }));
    st.apply_view(v.clone(), 1_000);
    let mut mon = Monitor::new(48_000);
    let mut voice = StreamInfo::pcm_f32("talk-p1-host", "Talkback", 48_000, 1);
    voice.params.push(weirdnet_songnotes::talk::talkback_param());

    let l = mon.add_source_in(&st, 1_000, voice.clone(), SourceKind::Stem, LatencyRecord::default()).unwrap_err();
    assert_eq!(l.permission, weirdnet_songnotes::perm::MIC_LISTEN, "hearing a voice is mic.listen, not stream.subscribe");
    v.rights.push(right(weirdnet_songnotes::perm::MIC_LISTEN, Decision::Allowed));
    st.apply_view(v.clone(), 1_000);
    mon.add_source_in(&st, 1_000, voice, SourceKind::Stem, LatencyRecord::default()).unwrap();
    mon.add_source_in(&st, 1_000, StreamInfo::pcm_f32("dm1", "Drums 1", 48_000, 1), SourceKind::Stem, LatencyRecord::default()).unwrap();
    let s = &mon.sources()["talk-p1-host"];
    assert!(!s.armed && s.kind == SourceKind::Talkback, "a voice is talkback and starts disarmed");

    let l = mon.arm_in(&st, 1_000, "talk-p1-host", true).unwrap_err();
    assert_eq!((l.permission, l.owner), (weirdnet_songnotes::perm::MIC_RECORD, Some(h.clone())), "arming waits for the speaker's consent");
    mon.start_in(&st, 1_000, "take-1").unwrap();
    for i in 0..10u64 {
        mon.feed("dm1", &weirdnet_audio_stream::Frame::pcm_f32(i, i * 48, 1, &[0.25; 48]));
        mon.feed("talk-p1-host", &weirdnet_audio_stream::Frame::pcm_f32(i, i * 48, 1, &[0.5; 48]));
    }
    let take = mon.stop().unwrap().unwrap();
    assert_eq!(take.manifest().sources.len(), 1, "the voice is not in the take");

    v.rights.retain(|e| e.permission.as_str() != weirdnet_songnotes::perm::MIC_RECORD);
    v.rights.push(right(weirdnet_songnotes::perm::MIC_RECORD, Decision::Allowed));
    st.apply_view(v, 2_000);
    mon.arm_in(&st, 2_000, "talk-p1-host", true).unwrap();
    mon.start_in(&st, 2_000, "take-2").unwrap();
    for i in 0..10u64 {
        mon.feed("dm1", &weirdnet_audio_stream::Frame::pcm_f32(i, i * 48, 1, &[0.25; 48]));
        mon.feed("talk-p1-host", &weirdnet_audio_stream::Frame::pcm_f32(i, i * 48, 1, &[0.5; 48]));
    }
    let take = mon.stop().unwrap().unwrap();
    assert_eq!(take.manifest().sources.len(), 2, "allowed: the voice is in the take");
    assert!(take.render_mix().unwrap().iter().all(|s| *s == 0.25), "and never in the mix");
}
