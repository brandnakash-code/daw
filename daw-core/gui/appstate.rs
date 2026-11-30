use std::collections::VecDeque;

use cpal::Stream;

use iced::{Task, Theme, theme};

use crate::audio::error::CommandSendError;
use crate::audio::prelude::*;
use crate::audio::source::Oscillator;

use crate::collections::OrderedVec;
use crate::gui;
use crate::gui::track::{TrackState, percent_to_db};

/// The [`iced`] message describing an interaction.
#[derive(Debug, Clone, Copy)]
pub enum Message {
    /// Exits the app.
    Exit,

    /// Adds a track (hardcoded to [`Oscillator`] for now)
    AddTrack,

    /// Changes the volume of a track given its index.
    ChangeVolume(usize, f32),
}

/// The [`iced`] app's state, holds all the front-end data.
pub struct AppState {
    tracks: OrderedVec<gui::Track>,
    engine: AudioEngine,
    _stream: &'static mut Stream,
    received: Vec<EngineResponse>,
    pending: VecDeque<(TrackHandle, TrackMsg)>,
    theme: Theme,
}

impl AppState {
    /// Initializees a new [`AppState`].
    pub fn new(theme: Theme) -> Self {
        let mut engine = AudioEngine::build(u16::MAX as usize).expect("Failed to build engine");
        let stream: &'static mut Stream = engine.run().expect("Failed to start stream");

        Self {
            tracks: OrderedVec::with_capacity(256),
            engine,
            _stream: stream,
            received: Vec::with_capacity(256),
            pending: VecDeque::with_capacity(256),
            theme,
        }
    }

    pub(crate) fn theme(&self) -> &Theme {
        &self.theme
    }

    pub(crate) fn add_track(&mut self, track: Track, name: String) -> Task<Message> {
        let id = self.engine.send_track(track).unwrap();
        let track = gui::Track::new(id, name);
        self.tracks.push(track);
        Task::none()
    }

    pub(crate) fn add_oscillator(&mut self) -> Task<Message> {
        self.add_track(
            Oscillator::new(440.0, self.engine.sample_rate()).into(),
            "Oscillator".into(),
        )
    }

    pub(crate) fn set_volume(&mut self, index: usize, volume: f32) -> Task<Message> {
        let track = &mut self.tracks[index];
        track.set_volume(volume);

        let volume = percent_to_db(volume, -60.0);
        let cmd = TrackCommand::SetVolume(volume);

        self.send_command(index, cmd)
    }

    pub(crate) fn iter_tracks(&self) -> impl Iterator<Item = (usize, &gui::Track)> {
        self.tracks.iter()
    }

    fn send_command(&mut self, index: usize, cmd: TrackCommand) -> Task<Message> {
        let track = &mut self.tracks[index];

        match track.state() {
            TrackState::Init(handle) => {
                let &handle = handle;

                if let Err(err) = self.engine.send_command(handle, cmd) {
                    let CommandSendError(msg) = err;
                    self.pending.push_back((handle, msg));
                }
            }

            TrackState::Uninit(..) => {
                track.cache(cmd).expect("Should be uninit");
            }
        }

        Task::none()
    }

    fn init_track(&mut self, id: u64, handle: TrackHandle) {
        for (_, track) in self.tracks.iter_mut() {
            if track.id().is_some_and(|x| x == id) {
                track.init(handle);
            }
        }
    }

    fn receieve_responses(&mut self) {
        use crate::audio::engine::EngineResponseInner::{
            HandleRejected, TrackAdded, TrackRejected, TrackRemoved,
        };

        self.engine.receieve_responses(&mut self.received);
        let mut resps = std::mem::take(&mut self.received);

        for resp in resps.drain(..) {
            let (id, resp) = resp.unpack();

            match resp {
                TrackAdded(handle) => {
                    self.init_track(id, handle);
                }

                TrackRemoved(track) => drop(track),

                TrackRejected(_track) => {
                    panic!("Was unable to insert track.")
                }

                HandleRejected(_) => todo!(),
            }
        }

        self.received = resps;
    }
}
