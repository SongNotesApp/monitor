//! Peak and RMS metering with a falling peak hold.

/// A level reading, linear amplitude (1.0 is full scale).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Level {
    /// The largest absolute sample in the last block.
    pub peak: f32,
    /// The root mean square of the last block.
    pub rms: f32,
    /// The held peak: jumps up at once, falls at the meter's release rate.
    pub hold: f32,
    /// Whether any sample reached full scale since the last reset.
    pub clipped: bool,
}

impl Level {
    /// A linear amplitude in decibels full scale (minus infinity for silence).
    pub fn dbfs(x: f32) -> f32 {
        20.0 * x.max(1e-12).log10()
    }
}

/// A meter for one source.
#[derive(Clone, Debug)]
pub struct Meter {
    level: Level,
    release_db_per_s: f32,
    sample_rate: u32,
    channels: u16,
}

impl Meter {
    /// A meter for interleaved audio of this shape; the peak hold falls 20 dB per second.
    pub fn new(sample_rate: u32, channels: u16) -> Self {
        Meter { level: Level::default(), release_db_per_s: 20.0, sample_rate: sample_rate.max(1), channels: channels.max(1) }
    }

    /// Feed a block of interleaved samples.
    pub fn feed(&mut self, samples: &[f32]) {
        let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        let rms = if samples.is_empty() { 0.0 } else { (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt() };
        let secs = samples.len() as f32 / self.channels as f32 / self.sample_rate as f32;
        let fallen = self.level.hold * 10f32.powf(-self.release_db_per_s * secs / 20.0);
        self.level = Level { peak, rms, hold: fallen.max(peak), clipped: self.level.clipped || peak >= 1.0 };
    }

    /// Its channel count.
    pub fn channels(&self) -> u16 {
        self.channels
    }

    /// The reading.
    pub fn level(&self) -> Level {
        self.level
    }

    /// Clear the clip light and the hold.
    pub fn reset(&mut self) {
        self.level = Level::default();
    }
}
