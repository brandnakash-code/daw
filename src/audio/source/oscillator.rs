use crate::audio::commands::SourceCommand;
use crate::audio::{AudioSource, Frequency, Sample, SampleRate};

/// A sine wave [`AudioSource`].
#[derive(Debug)]
pub struct Oscillator {
    frequency: Frequency,
    sample_rate: SampleRate,
    phase: f32,
}

impl AudioSource for Oscillator {
    fn next_sample(&mut self) -> Sample {
        let value = (self.phase * 2.0 * std::f32::consts::PI).sin();

        self.phase += self.frequency / self.sample_rate;

        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }

        value
    }

    fn handle_command(&mut self, cmd: SourceCommand) {
        match cmd {
            SourceCommand::SetFrequency(freq) => {
                self.set_frequency(freq);
            }
        }
    }
}

impl Oscillator {
    /// Creates a new [`Oscillator`].
    pub fn new(frequency: Frequency, sample_rate: SampleRate) -> Self {
        Self {
            frequency,
            sample_rate,
            phase: 0.0,
        }
    }

    /// Sets the frequency.
    pub fn set_frequency(&mut self, frequency: Frequency) {
        self.frequency = frequency;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oscillator() {
        let mut oscillator = Oscillator::new(440.0, 1.0);

        assert_eq!(oscillator.frequency, 440.0);
        assert_eq!(oscillator.phase, 0.0);
        assert_eq!(oscillator.sample_rate, 1.0);

        oscillator.set_frequency(880.0);
        assert_eq!(oscillator.frequency, 880.0);

        oscillator.handle_command(SourceCommand::SetFrequency(440.0));
        assert_eq!(oscillator.frequency, 440.0);
    }
}
