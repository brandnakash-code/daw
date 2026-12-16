use crate::audio::SampleRate;
use crate::audio::midi::{MAX_VOICES, MidiSource, Note, Voice};
use crate::audio::prelude::*;
use crate::audio::source::{AudioSource, PlanarAudioBuffer, SourceCommand};

use super::MidiCommand;

#[derive(Debug)]
struct SineSynthVoice {
    sample_rate: SampleRate,
    phase_speed: f32,
    phase: f32,
    volume: f32,
    fade_step: f32,
    note: Option<Note>,
}

impl SineSynthVoice {
    const FADE_OUT_LENGTH: f32 = 0.005; // 5 ms

    fn new(sample_rate: SampleRate) -> Self {
        let fade_samples = sample_rate * Self::FADE_OUT_LENGTH;
        Self {
            phase_speed: 0.0,
            phase: 0.0,
            sample_rate,
            note: None,
            volume: 0.0,
            fade_step: 1.0 / fade_samples,
        }
    }
}

impl Voice for SineSynthVoice {
    fn is_empty(&self) -> bool {
        self.note.is_none()
    }

    fn note(&self) -> Option<Note> {
        self.note
    }

    fn next_sample(&mut self) -> Sample {
        if self.is_empty() {
            if self.volume > 0.0 {
                self.volume = (self.volume - self.fade_step).max(0.0);
            } else {
                return 0.0;
            }
        }

        let value = self.volume * (self.phase * 2.0 * std::f32::consts::PI).sin();

        self.phase += self.phase_speed;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }

        value
    }

    fn play_note(&mut self, note: Note, _velocity: u8) {
        self.phase = 0.0;
        self.phase_speed = note.to_freq() / self.sample_rate;
        self.note = Some(note);
        self.volume = 1.0;
    }

    fn stop_note(&mut self) {
        self.note = None;
    }
}

#[derive(Debug)]
pub struct SineSynth {
    voices: [SineSynthVoice; MAX_VOICES],
}

impl SineSynth {
    #[must_use]
    pub fn new(sample_rate: SampleRate) -> Self {
        Self {
            voices: std::array::from_fn(|_| SineSynthVoice::new(sample_rate)),
        }
    }
}

impl AudioSource for SineSynth {
    fn process_block(&mut self, scratch: &mut PlanarAudioBuffer, frames: usize) {
        for frame_idx in 0..frames {
            let mut sample = 0.0;

            for voice in &mut self.voices {
                sample += voice.next_sample();
            }

            for channel_idx in 0..scratch.num_channels() {
                scratch[channel_idx][frame_idx] = sample;
            }
        }
    }

    fn handle_command(&mut self, _cmd: SourceCommand) {}

    fn handle_midi(&mut self, cmd: MidiCommand) {
        dbg!("Handling Midi!");
        match cmd {
            MidiCommand::NoteOff { note } => {
                for voice in &mut self.voices {
                    if voice.note() == Some(note) {
                        voice.stop_note();
                        break;
                    }
                }
            }

            MidiCommand::NoteOn { note, velocity } => {
                for voice in &mut self.voices {
                    if voice.is_empty() {
                        voice.play_note(note, velocity);
                        break;
                    }
                }

                // TODO: Rotate oldest note for newest note.
                // Drop the note if full for now.
            }
        }
    }

    fn is_midi(&self) -> bool {
        true
    }
}

impl MidiSource for SineSynth {
    fn play_note(&mut self, note: Note, velocity: u8) {
        for voice in &mut self.voices {
            if voice.is_empty() {
                voice.play_note(note, velocity);
            }
        }
    }

    fn stop_note(&mut self, note: Note) {
        for voice in &mut self.voices {
            if voice.note().is_some_and(|voice_note| voice_note == note) {
                voice.stop_note();
            }
        }
    }
}
