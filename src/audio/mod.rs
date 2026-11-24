pub mod commands {
    pub use crate::audio::source::SourceCommand;
    pub use crate::audio::track::TrackCommand;
    pub use crate::audio::track::TrackMsg;
}

pub mod engine;
pub mod source;
pub mod track;

pub use engine::*;
pub use source::AudioSource;
pub use track::Track;

pub type Sample = f32;
pub type Gain = f32;
pub type Frequency = f32;
pub type SampleRate = f32;
pub type Id = u64;
