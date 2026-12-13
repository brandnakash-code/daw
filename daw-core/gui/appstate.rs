use std::collections::{HashMap, VecDeque};

use cpal::Stream;

use iced::{Task, Theme, theme};

use crate::audio::error::CommandSendError;
use crate::audio::midi::{MidiCommand, Note, SineSynth};
use crate::audio::prelude::*;
use crate::audio::source::Oscillator;

use crate::gui::track::{TrackState, percent_to_db};
use crate::gui::{self, TrackType};

/// The [`iced`] message describing an interaction.
#[derive(Debug, Clone, Copy)]
pub enum Message {
    /// Exits the app.
    Exit,

    /// Selects a track for MIDI.
    SelectTrack(usize),

    /// Adds a track.
    AddTrack(TrackType),

    /// Changes the volume of a track given its index.
    ChangeVolume(usize, f32),

    /// Plays a note.
    PlayNote(Note),

    /// Release a note.
    ReleaseNote(Note),

    /// Shows the track selection panel.
    ShowTrackSelection,

    /// Pauses playback.
    Pause,

    /// Plays playback.
    Play,
}

/// The [`iced`] app's state, holds all the front-end data.
pub struct AppState {
    engine: AudioEngine,
    _stream: &'static mut Stream,
    theme: Theme,

    received: Vec<EngineResponse>,
    pending: VecDeque<(TrackHandle, TrackMsg)>,

    tracks: HashMap<usize, gui::Track>,
    ids: Vec<usize>,
    next_id: usize,
    selected_track: Option<usize>,

    is_showing_track_choices: bool,
}

impl AppState {
    /// Initializes a new [`AppState`].
    ///
    /// # Panics
    /// Panics if the [`AudioEngine`] fails to build or the [`Stream`] fails to run.
    #[must_use]
    pub fn new(theme: Theme) -> Self {
        let mut engine = AudioEngine::build(u16::MAX as usize).expect("Failed to build engine");
        let stream: &'static mut Stream = engine.run().expect("Failed to start stream");

        Self {
            tracks: HashMap::new(),
            ids: Vec::new(),
            engine,
            _stream: stream,
            received: Vec::new(),
            pending: VecDeque::new(),
            theme,
            next_id: 0,
            selected_track: None,
            is_showing_track_choices: false,
        }
    }

    pub const fn is_showing_track_choices(&self) -> bool {
        self.is_showing_track_choices
    }

    pub const fn theme(&self) -> &Theme {
        &self.theme
    }

    pub fn iter_tracks(&self) -> impl Iterator<Item = (usize, &gui::Track)> {
        self.tracks.iter().map(|(&index, track)| (index, track))
    }

    pub fn is_paused(&self) -> bool {
        self.engine.is_paused()
    }

    fn init_track(&mut self, id: u64, handle: TrackHandle) {
        let mut cached_commands = Vec::new();

        for track in self.tracks.values_mut() {
            if track.id().is_some_and(|x| x == id) {
                cached_commands = track.init(handle);
                break;
            }
        }

        for cmd in cached_commands {
            if let Err(err) = self.engine.send_command(handle, cmd) {
                let CommandSendError(msg) = err;
                self.pending.push_back((handle, msg));
            }
        }
    }

    /// # Panics
    /// Panics if the track is failed to be inserted or a handle was rejected.
    pub fn receieve_responses(&mut self) {
        use crate::audio::engine::EngineResponseInner::{
            HandleRejected, TrackAdded, TrackRejected, TrackRemoved,
        };

        self.engine.receieve_responses(&mut self.received);
        let mut resps = std::mem::take(&mut self.received);

        if !resps.is_empty() {
            dbg!("State: Handling responses");
        }

        for resp in resps.drain(..) {
            let (id, resp) = resp.unpack();

            match resp {
                TrackAdded(handle) => self.init_track(id, handle),

                TrackRemoved(track) => drop(track),

                TrackRejected(_track) => panic!("Was unable to insert track."),

                HandleRejected(err) => panic!("Handle was rejected: {err}"),
            }
        }

        self.received = resps;
    }

    // All the functions called by Iced go after here.

    pub fn pause(&mut self) -> Task<Message> {
        self.engine.pause();
        Task::none()
    }

    pub fn play(&mut self) -> Task<Message> {
        self.engine.play();
        Task::none()
    }

    pub fn track_ids(&self) -> &[usize] {
        &self.ids
    }

    pub const fn selected_track(&self) -> Option<usize> {
        self.selected_track
    }

    pub fn hide_track_choices(&mut self) -> Task<Message> {
        self.is_showing_track_choices = false;
        Task::none()
    }

    pub fn show_track_choices(&mut self) -> Task<Message> {
        self.is_showing_track_choices = true;
        Task::none()
    }

    pub fn select_track(&mut self, index: usize) -> Task<Message> {
        self.selected_track = Some(index);
        Task::none()
    }

    /// # Panics
    /// Panics if the message fails to send.
    pub fn add_track(&mut self, track: Track, name: String) -> Task<Message> {
        dbg!("State: Adding track");
        let id = self.engine.send_track(track).unwrap();
        let track = gui::Track::new(id, name);
        self.tracks.insert(self.next_id, track);
        self.ids.push(self.next_id);
        self.next_id += 1;
        Task::none()
    }

    pub fn add_sine_synth(&mut self) -> Task<Message> {
        self.add_track(
            SineSynth::new(self.engine.sample_rate()).into(),
            "Sine Synth".into(),
        )
    }

    pub fn add_oscillator(&mut self) -> Task<Message> {
        self.add_track(
            Oscillator::new(440.0, self.engine.sample_rate()).into(),
            "Oscillator".into(),
        )
    }

    /// # Panics
    /// Panics if the message fails to send.
    pub fn set_volume(&mut self, index: usize, volume: f32) -> Task<Message> {
        let track = self.tracks.get_mut(&index).unwrap();
        track.set_volume(volume);

        let volume = percent_to_db(volume, -60.0);
        let cmd = TrackCommand::SetVolume(volume);

        self.send_command(index, cmd)
    }

    pub fn play_note(&mut self, note: Note) -> Task<Message> {
        if let Some(selected) = self.selected_track {
            dbg!("State: Sending note command");
            self.send_command(
                selected,
                TrackCommand::Midi(MidiCommand::NoteOn { note, velocity: 1 }),
            )
        } else {
            Task::none()
        }
    }

    pub fn release_note(&mut self, note: Note) -> Task<Message> {
        if let Some(selected) = self.selected_track {
            dbg!("State: Sending release note command");
            self.send_command(selected, TrackCommand::Midi(MidiCommand::NoteOff { note }))
        } else {
            Task::none()
        }
    }

    fn send_command(&mut self, index: usize, cmd: TrackCommand) -> Task<Message> {
        dbg!("State (send_command): Entered");
        let track = self.tracks.get_mut(&index).unwrap();

        dbg!("State (send_command): Matching state");
        match track.state() {
            TrackState::Init(handle) => {
                dbg!("State (send_command): Track specified was init");
                let &handle = handle;

                if let Err(err) = self.engine.send_command(handle, cmd) {
                    dbg!("State(send_command): Command was not sent");
                    let CommandSendError(msg) = err;
                    self.pending.push_back((handle, msg));
                }
            }

            TrackState::Uninit(..) => {
                dbg!("State (send_command): Command is being cached");
                track.cache(cmd).expect("Should be uninit");
            }
        }

        Task::none()
    }
}
