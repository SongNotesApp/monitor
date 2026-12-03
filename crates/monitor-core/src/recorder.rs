//! Sources, meters and recording into a take.
use crate::meter::Meter;
use std::collections::BTreeMap;
use weirdnet_audio_record::{LatencyRecord, RecordError, SourceKind, StemRecorder, Take};
use weirdnet_audio_stream::{Frame, StreamInfo};

/// One source as the monitor shows it.
#[derive(Clone, Debug)]
pub struct SourceState {
    /// The stream's info.
    pub info: StreamInfo,
    /// Its meter.
    pub meter: Meter,
    /// Whether it is armed for recording.
    pub armed: bool,
    /// What it adds to the path.
    pub latency: LatencyRecord,
    /// A stem, a device output or a mix.
    pub kind: SourceKind,
}

/// The monitor: sources with meters, and a take while recording.
pub struct Monitor {
    sample_rate: u32,
    sources: BTreeMap<String, SourceState>,
    recording: Option<(String, BTreeMap<String, StemRecorder>)>,
}

impl Monitor {
    /// A monitor at this sample rate.
    pub fn new(sample_rate: u32) -> Self {
        Monitor { sample_rate, sources: BTreeMap::new(), recording: None }
    }

    /// Add or replace a source (raw PCM f32), armed. A talkback stream (the `kind=talkback`
    /// parameter) is always [`SourceKind::Talkback`] and starts disarmed: a voice joins a take only
    /// when armed on purpose, and never the mix.
    pub fn add_source(&mut self, info: StreamInfo, kind: SourceKind, latency: LatencyRecord) {
        let talkback = weirdnet_songnotes::talk::is_talkback(&info.params);
        let kind = if talkback { SourceKind::Talkback } else { kind };
        let ch = info.param("channels").and_then(|c| c.parse().ok()).unwrap_or(2);
        let meter = Meter::new(info.clock_rate, ch);
        self.sources.insert(info.id.to_string(), SourceState { info, meter, armed: !talkback, latency, kind });
    }

    /// Arm or disarm a source for the next take.
    pub fn arm(&mut self, id: &str, armed: bool) {
        if let Some(s) = self.sources.get_mut(id) {
            s.armed = armed;
        }
    }

    /// The sources, by id.
    pub fn sources(&self) -> &BTreeMap<String, SourceState> {
        &self.sources
    }

    /// Start a take; armed sources record from now on.
    pub fn start(&mut self, take: &str) {
        let recs = self
            .sources
            .iter()
            .filter(|(_, s)| s.armed)
            .map(|(id, s)| (id.clone(), StemRecorder::new(s.meter.channels(), s.info.clock_rate)))
            .collect();
        self.recording = Some((take.to_string(), recs));
    }

    /// Whether a take is running.
    pub fn is_recording(&self) -> bool {
        self.recording.is_some()
    }

    /// A frame arrived from source `id`: meter it, and record it if a take is running.
    pub fn feed(&mut self, id: &str, frame: &Frame) {
        let samples = frame.f32_samples();
        if let Some(s) = self.sources.get_mut(id) {
            s.meter.feed(&samples);
        }
        if let Some((_, recs)) = &mut self.recording
            && let Some(r) = recs.get_mut(id)
        {
            r.push(frame.pts, &samples);
        }
    }

    /// Stop the take and return it (sources that got no audio are left out).
    pub fn stop(&mut self) -> Result<Option<Take>, RecordError> {
        let Some((name, recs)) = self.recording.take() else { return Ok(None) };
        let mut take = Take::new(&name, self.sample_rate);
        for (id, r) in recs {
            let s = &self.sources[&id];
            if let Some(stem) = r.finish() {
                take.add(&id, s.kind, stem, s.latency.clone(), None)?;
            }
        }
        Ok(Some(take))
    }
}
