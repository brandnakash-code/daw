//! Midi Handling

mod sine_synth;
pub use sine_synth::*;

pub const MAX_VOICES: usize = 16;

use std::fmt::Debug;

use crate::audio::{Frequency, Sample, SampleRate};

/// Represents a note in scientific note notation.
#[allow(missing_docs, reason = "obvious")]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Note(pub u8);

impl Note {
    pub fn to_freq(&self) -> Frequency {
        440.0 * 2.0_f32.powf((self.0 as f32 - 69.0) / 12.0_f32)
    }
}

/// Represents a command sent to a midi track.
#[allow(missing_docs, reason = "obvious")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiCommand {
    NoteOn { note: Note, velocity: u8 },

    NoteOff { note: Note },
}

pub trait Voice {
    fn new(sample_rate: SampleRate) -> Self;

    fn is_empty(&self) -> bool;

    fn note(&self) -> Option<Note>;

    fn next_sample(&mut self) -> Sample;

    fn play_note(&mut self, note: Note, _velocity: u8);

    fn stop_playing_note(&mut self);
}
