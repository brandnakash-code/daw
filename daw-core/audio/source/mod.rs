//! Contains every [`AudioSource`].

mod oscillator;

pub use oscillator::*;

use std::fmt::Debug;

use crate::audio::Frequency;
use crate::audio::Sample;
use crate::audio::midi::MidiCommand;

/// An command sent to the underlying [`AudioSource`].
#[derive(Debug, Clone, Copy)]
pub enum SourceCommand {
    /// Sets the frequency of an [`Oscillator`].
    SetFrequency(Frequency),
}

/// Represents anything that produces audio.
pub trait AudioSource: Send + 'static + Debug {
    /// The next sample returned by an [`AudioSource`]
    fn next_sample(&mut self) -> Sample;

    /// A command to be handled by the [`AudioSource`]
    fn handle_command(&mut self, cmd: SourceCommand) {
        match cmd {
            _ => (),
        }
    }

    fn handle_midi(&mut self, _cmd: MidiCommand) {}
}
