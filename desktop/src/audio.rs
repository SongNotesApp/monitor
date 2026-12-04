//! The monitor's output: a device, or no device with the router on its own clock.
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use weirdnet_audio_engine::router::{RouterControl, router};
use weirdnet_audio_engine::{AudioSink, CpalSink, SinkConfig, SinkHandle};

/// Where the mix plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    /// The default device.
    Default,
    /// PipeWire.
    PipeWire,
    /// No device: rendered on a clock, silent.
    None,
}

impl Output {
    /// `MONITOR_AUDIO`: `pipewire`, `none`, else the default device.
    pub fn parse(v: Option<&str>) -> Output {
        match v {
            Some("pipewire") => Output::PipeWire,
            Some("none") => Output::None,
            _ => Output::Default,
        }
    }
}

/// A started output; keep it alive.
pub struct Audio {
    _handle: Option<SinkHandle>,
    stop: Arc<AtomicBool>,
    /// For the status line.
    pub description: String,
    pub sample_rate: u32,
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Opens `output` and a stereo router rendered by it.
pub fn start(output: Output) -> Result<(RouterControl, Audio), String> {
    let mut sink = match output {
        Output::None => None,
        Output::Default => Some(CpalSink::new()),
        #[cfg(target_os = "linux")]
        Output::PipeWire => Some(CpalSink::pipewire().map_err(|e| e.to_string())?),
        #[cfg(not(target_os = "linux"))]
        Output::PipeWire => Some(CpalSink::new()),
    };
    let mut config = match &sink {
        Some(s) => s.default_config().map_err(|e| e.to_string())?,
        None => SinkConfig::new(48_000, 2),
    };
    config.channels = 2;
    let stop = Arc::new(AtomicBool::new(false));
    let (control, mut raudio) = router(config);
    match sink.as_mut() {
        Some(s) => {
            let h = s.start(config, raudio.into_render()).map_err(|e| e.to_string())?;
            let description = h.description().to_string();
            Ok((control, Audio { sample_rate: h.config().sample_rate, _handle: Some(h), stop, description }))
        }
        None => {
            let s = stop.clone();
            let rate = config.sample_rate;
            std::thread::Builder::new()
                .name("monitor-clocked".into())
                .spawn(move || {
                    let block = 256usize;
                    let mut buf = vec![0.0f32; block * 2];
                    let start = Instant::now();
                    let mut done = 0u64;
                    while !s.load(Ordering::Relaxed) {
                        raudio.render(&mut buf);
                        done += block as u64;
                        if let Some(wait) = Duration::from_secs_f64(done as f64 / f64::from(rate)).checked_sub(start.elapsed()) {
                            std::thread::sleep(wait);
                        }
                    }
                })
                .map_err(|e| e.to_string())?;
            Ok((control, Audio { _handle: None, stop, description: "no device (on its own clock)".into(), sample_rate: rate }))
        }
    }
}
