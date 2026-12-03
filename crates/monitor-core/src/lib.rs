//! The monitor's behaviour, with no UI: a meter per source and a take recorder over
//! weirdnet-audio-record.
#![forbid(unsafe_code)]

pub mod clock;
pub mod collab;
pub mod desk;
pub mod meter;
pub mod recorder;
pub mod session;

pub use meter::{Level, Meter};
pub use recorder::{Monitor, SourceState};
pub use session::{MonitorSession, SourceView};
