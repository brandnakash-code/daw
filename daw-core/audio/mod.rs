pub mod commands {

    pub use crate::audio::midi::MidiCommand;
    pub use crate::audio::source::SourceCommand;
    pub use crate::audio::track::TrackCommand;
    pub use crate::audio::track::TrackMsg;
}

pub mod prelude {

    use crate::audio;
    #[allow(clippy::wildcard_imports, reason = "For re-export convenience")]
    use crate::audio::*;

    pub use audio::Frequency;
    pub use audio::Gain;
    pub use audio::Id;
    pub use audio::Sample;
    pub use audio::SampleRate;

    pub use engine::AudioEngine;
    pub use engine::EngineResponse;

    pub use source::AudioSource;

    pub use track::Track;
    pub use track::TrackCommand;
    pub use track::TrackHandle;
    pub use track::TrackManager;
    pub use track::TrackMsg;
}

pub mod error {
    pub use crate::audio::engine::{CommandSendError, EngineError};
}

pub mod engine;
pub mod midi;
pub mod source;
pub mod track;

#[allow(missing_docs, reason = "Name is self evident")]
pub type Sample = f32;

#[allow(missing_docs, reason = "Name is self evident")]
pub type Gain = f32;

#[allow(missing_docs, reason = "Name is self evident")]
pub type Frequency = f32;

#[allow(missing_docs, reason = "Name is self evident")]
pub type SampleRate = f32;

#[allow(missing_docs, reason = "Name is self evident")]
pub type Id = u64;
