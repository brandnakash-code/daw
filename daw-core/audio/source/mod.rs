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
    fn process_block(&mut self, data: &mut [f32]);

    /// A command to be handled by the [`AudioSource`]
    fn handle_command(&mut self, _cmd: SourceCommand) {}

    /// Optionally handle Midi.
    fn handle_midi(&mut self, _cmd: MidiCommand) {}

    fn is_midi(&self) -> bool;
}

pub struct PlanarAudioBuffer {
    // channels[channel_index][sample_index]
    channels: Vec<Vec<f32>>,
}

impl PlanarAudioBuffer {
    pub fn new(num_channels: usize, max_frames: usize) -> Self {
        Self {
            channels: vec![vec![0.0; max_frames]; num_channels],
        }
    }

    pub fn clear(&mut self, num_frames: usize) {
        for ch in &mut self.channels {
            ch[..num_frames].fill(0.0);
        }
    }

    pub fn num_channels(&self) -> usize {
        self.channels.len()
    }

    pub fn as_mut_slices<'a>(
        &'a mut self,
        num_frames: usize,
        scratch: &'a mut Vec<&'a mut [f32]>,
    ) -> &'a mut [&'a mut [f32]] {
        scratch.clear();
        for ch in &mut self.channels {
            scratch.push(&mut ch[..num_frames]);
        }
        scratch.as_mut_slice()
    }
}
