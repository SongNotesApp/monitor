//! The session clock as the monitor uses it: when the next bar's audio arrives in its router, to record on a bar.
//!
//! The plan (weirdnet-songnotes `transport`) says when each beat plays, on session time. The follower's offset puts that on
//! this machine's clock; aligned links deliver what was played at session time `t` at `t` plus the alignment delay; and the
//! router's mix frames advance with the device. So a bar's audio arrives at mix frame
//! `frame_now + (bar local time + delay - local_now) × rate`, within about a block (the mix tap is read up to a block late).
use weirdnet_songnotes::transport::Plan;

/// The beat the next bar starts on: after `beat`, or the first bar at or after the start when the plan has not started.
fn next_bar(plan: &Plan, beat: Option<f64>) -> f64 {
    let bpb = f64::from(plan.beats_per_bar.max(1));
    match beat {
        Some(b) => ((b / bpb).floor() + 1.0) * bpb,
        None => (plan.segments.first().map_or(0.0, |s| s.beat) / bpb).ceil() * bpb,
    }
}

/// The mix frame at which the next bar's audio arrives, while the plan rolls. `offset_ns` is the follower's (session time
/// minus local time); `local_now` and `frame_now` are read together; `delay_ns` is the links' alignment delay.
pub fn next_bar_frame(plan: &Plan, offset_ns: i64, local_now: u64, frame_now: u64, rate: u32, delay_ns: u64) -> Option<u64> {
    if !plan.rolling {
        return None;
    }
    let session_now = i128::from(local_now) + i128::from(offset_ns);
    let beat = plan.beat_at(u64::try_from(session_now).ok()?);
    let at = plan.time_of(next_bar(plan, beat))?;
    let ahead = at - i128::from(offset_ns) + i128::from(delay_ns) - i128::from(local_now);
    u64::try_from(i128::from(frame_now) + ahead * i128::from(rate) / 1_000_000_000).ok()
}

/// Frames in `bars` bars at `bpm`.
pub fn bars_frames(bars: f64, bpm: f64, beats_per_bar: u32, rate: u32) -> u64 {
    (bars * f64::from(beats_per_bar.max(1)) * 60.0 / bpm.max(1.0) * f64::from(rate)).round() as u64
}

#[cfg(test)]
mod tests {
    use super::*;
    use weirdnet_songnotes::transport::TransportHost;

    const S: u64 = 1_000_000_000;

    #[test]
    fn the_next_bar_lands_on_the_mix_frame_after_offset_and_delay() {
        // 120 bpm, 4/4: a bar is 2 s. The host's clock is 3 s ahead of ours.
        let mut h = TransportHost::new(120.0, 4);
        let start = h.start(10 * S); // a 1 s lead: session time 11 s
        let plan = h.plan().clone();
        let offset = 3 * S as i64;
        // before the start (session 10.5 s, local 7.5 s): bar 0 at session 11 s, local 8 s, plus 80 ms
        let f = next_bar_frame(&plan, offset, 7 * S + S / 2, 1000, 48_000, 80_000_000).unwrap();
        assert_eq!(start, 11 * S);
        assert_eq!(f, 1000 + 48_000 / 2 + 3840);
        // 0.5 s into bar 0 (session 11.5 s): bar 1 at session 13 s, 1.5 s away
        let f = next_bar_frame(&plan, offset, 8 * S + S / 2, 0, 48_000, 0).unwrap();
        assert_eq!(f, 72_000);
        assert_eq!(bars_frames(2.0, 120.0, 4, 48_000), 192_000);
        h.stop(12 * S);
        assert_eq!(next_bar_frame(h.plan(), offset, 9 * S, 0, 48_000, 0), None, "stopped: no bar");
    }
}
