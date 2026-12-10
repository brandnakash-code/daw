use crate::audio::SampleRate;
use crate::audio::midi::{MAX_VOICES, Note, Voice};
use crate::audio::prelude::*;
use crate::audio::source::{AudioSource, SourceCommand};

use super::MidiCommand;

#[derive(Debug)]
struct SineSynthVoice {
    note: Option<Note>,
    phase_speed: f32,
    phase: f32,
    sample_rate: SampleRate,
}

impl Voice for SineSynthVoice {
    fn new(sample_rate: SampleRate) -> Self {
        Self {
            note: None,
            phase_speed: 0.0,
            phase: 0.0,
            sample_rate,
        }
    }

    fn is_empty(&self) -> bool {
        self.note.is_none()
    }

    fn note(&self) -> Option<Note> {
        self.note
    }

    fn next_sample(&mut self) -> Sample {
        if self.is_empty() {
            return 0.0;
        }

        let value = (self.phase * 2.0 * std::f32::consts::PI).sin();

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
    }

    fn stop_playing_note(&mut self) {
        self.note = None;
    }
}

#[derive(Debug)]
pub struct SineSynth {
    voices: [SineSynthVoice; MAX_VOICES],
    sample_rate: SampleRate,
}

impl SineSynth {
    pub fn new(sample_rate: SampleRate) -> Self {
        Self {
            voices: std::array::from_fn(|_| SineSynthVoice::new(sample_rate)),
            sample_rate,
        }
    }
}

impl AudioSource for SineSynth {
    fn next_sample(&mut self) -> Sample {
        let mut sum = 0.0;

        for voice in &mut self.voices {
            sum += voice.next_sample();
        }

        sum
    }

    fn handle_command(&mut self, _cmd: SourceCommand) {}

    fn handle_midi(&mut self, cmd: MidiCommand) {
        dbg!("Handling Midi!");
        match cmd {
            MidiCommand::NoteOff { note } => {
                for voice in &mut self.voices {
                    if voice.note() == Some(note) {
                        voice.stop_playing_note();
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
}
