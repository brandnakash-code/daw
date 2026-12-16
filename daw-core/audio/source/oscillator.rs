use crate::audio::commands::SourceCommand;
use crate::audio::prelude::*;
use crate::audio::source::PlanarAudioBuffer;

/// A sine wave [`AudioSource`].
#[derive(Debug)]
pub struct Oscillator {
    frequency: Frequency,
    sample_rate: SampleRate,
    phase: f32,
}

impl AudioSource for Oscillator {
    fn process_block(&mut self, scratch: &mut PlanarAudioBuffer, frames: usize) {
        for frame in 0..frames {
            let sample = (self.phase * 2.0 * std::f32::consts::PI).sin();

            self.phase += self.frequency / self.sample_rate;

            if self.phase >= 1.0 {
                self.phase -= 1.0;
            }

            for channel in 0..scratch.num_channels() {
                scratch[channel][frame] = sample;
            }
        }
    }

    fn handle_command(&mut self, cmd: SourceCommand) {
        match cmd {
            SourceCommand::SetFrequency(freq) => {
                self.set_frequency(freq);
            }
        }
    }

    fn is_midi(&self) -> bool {
        false
    }
}

impl Oscillator {
    /// Creates a new [`Oscillator`].
    #[must_use]
    pub const fn new(frequency: Frequency, sample_rate: SampleRate) -> Self {
        Self {
            frequency,
            sample_rate,
            phase: 0.0,
        }
    }

    /// Sets the frequency.
    pub const fn set_frequency(&mut self, frequency: Frequency) {
        self.frequency = frequency;
    }
}
