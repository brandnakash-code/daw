mod oscillator;

pub use oscillator::*;

use std::fmt::Debug;
use std::ops::Deref;
use std::ops::DerefMut;
use std::ops::Index;
use std::ops::IndexMut;

use crate::audio::Frequency;
use crate::audio::midi::MidiCommand;
use crate::audio::track::MAX_FRAMES;

/// An command sent to the underlying [`AudioSource`].
#[derive(Debug, Clone, Copy)]
pub enum SourceCommand {
    /// Sets the frequency of an [`Oscillator`].
    SetFrequency(Frequency),
}

/// Represents anything that produces audio.
pub trait AudioSource: Send + 'static + Debug {
    fn process_block(&mut self, scratch: &mut PlanarAudioBuffer, frames: usize);

    /// A command to be handled by the [`AudioSource`]
    fn handle_command(&mut self, _cmd: SourceCommand) {}

    /// Optionally handle Midi.
    fn handle_midi(&mut self, _cmd: MidiCommand) {}

    fn is_midi(&self) -> bool;
}

pub struct InterspacedAudioBuffer<'a>(&'a mut [f32]);

impl InterspacedAudioBuffer<'_> {
    pub fn write(&mut self, channels: usize, other: &PlanarAudioBuffer) {
        for (frame_idx, frame) in self.0.chunks_mut(channels).enumerate() {
            for (ch_idx, sample) in frame.iter_mut().enumerate() {
                *sample = other.as_ref()[ch_idx][frame_idx];
            }
        }
    }
}

impl<'a> From<&'a mut [f32]> for InterspacedAudioBuffer<'a> {
    fn from(value: &'a mut [f32]) -> Self {
        Self(value)
    }
}

impl<'a> From<InterspacedAudioBuffer<'a>> for &'a mut [f32] {
    fn from(val: InterspacedAudioBuffer<'a>) -> Self {
        val.0
    }
}

impl<'a> Deref for InterspacedAudioBuffer<'a> {
    type Target = &'a mut [f32];

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for InterspacedAudioBuffer<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

/// An audio buffer in the form `Buffer[channel_index][sample_index]`.
pub struct PlanarAudioBuffer {
    channels: Vec<[f32; MAX_FRAMES]>,
}

impl PlanarAudioBuffer {
    #[must_use]
    pub fn new(num_channels: usize) -> Self {
        Self {
            channels: vec![[0.0; MAX_FRAMES]; num_channels],
        }
    }

    pub fn clear(&mut self, num_frames: usize) {
        for ch in &mut self.channels {
            ch[..num_frames].fill(0.0);
        }
    }

    #[must_use]
    pub const fn num_channels(&self) -> usize {
        self.channels.len()
    }

    pub fn iter(&self) -> impl Iterator<Item = &[f32; MAX_FRAMES]> {
        self.channels.iter()
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut [f32; MAX_FRAMES]> {
        self.channels.iter_mut()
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

    pub fn add_from(&mut self, other: &PlanarAudioBuffer) {
        for (ch_idx, ch) in other.channels.iter().enumerate() {
            for (sample_idx, &sample) in ch.iter().enumerate() {
                self.channels[ch_idx][sample_idx] += sample;
            }
        }
    }
}

impl Index<usize> for PlanarAudioBuffer {
    type Output = [f32; MAX_FRAMES];

    fn index(&self, index: usize) -> &Self::Output {
        &self.channels[index]
    }
}

impl IndexMut<usize> for PlanarAudioBuffer {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        &mut self.channels[index]
    }
}

impl AsRef<[[f32; MAX_FRAMES]]> for PlanarAudioBuffer {
    fn as_ref(&self) -> &[[f32; MAX_FRAMES]] {
        self.channels.as_slice()
    }
}
