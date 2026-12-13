mod sine_synth;
pub use sine_synth::*;

pub const MAX_VOICES: usize = 16;

use std::fmt::Debug;

use crate::audio::{Frequency, Sample, source::AudioSource};

/// A note in scientific note notation.
#[allow(missing_docs, reason = "obvious")]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Note(pub u8);

impl Note {
    #[must_use]
    pub fn to_freq(&self) -> Frequency {
        440.0 * 2.0_f32.powf((f32::from(self.0) - 69.0) / 12.0_f32)
    }
}

/// A command sent to a midi track.
#[allow(missing_docs, reason = "obvious")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiCommand {
    NoteOn { note: Note, velocity: u8 },

    NoteOff { note: Note },
}

/// A single voice in a [`MidiSource`].
pub trait Voice {
    fn is_empty(&self) -> bool;

    fn note(&self) -> Option<Note>;

    fn next_sample(&mut self) -> Sample;

    fn play_note(&mut self, note: Note, velocity: u8);

    fn stop_note(&mut self);
}

pub trait MidiSource: AudioSource {
    fn play_note(&mut self, note: Note, velocity: u8);

    fn stop_note(&mut self, note: Note);
}
