use std::collections::VecDeque;

use cpal::Stream;

use iced::Task;

use crate::audio::CommandSendFailure;
use crate::audio::track::{
    EngineResponse, EngineResponseInner, TrackCommand, TrackHandle, TrackMsg,
};
use crate::audio::{AudioEngine, Track, source::Oscillator};
use crate::gui::gui_track::{GuiTrack, TrackState, percent_to_db};
use crate::ordered_sparse_vec::OrderedSparseVec;

#[derive(Debug, Clone, Copy)]
pub enum Message {
    Exit,
    AddTrack,
    ChangeVolume(usize, i32),
}

pub struct AppState {
    pub(crate) tracks: OrderedSparseVec<GuiTrack>,
    engine: AudioEngine,
    _stream: &'static mut Stream,
    received: Vec<EngineResponse>,
    pending: VecDeque<(TrackHandle, TrackMsg)>,
}

impl Default for AppState {
    fn default() -> Self {
        let mut engine = AudioEngine::build(u16::MAX as usize).expect("Failed to build engine");
        let _stream: &'static mut Stream = engine.run().expect("Failed to start stream");

        Self {
            tracks: OrderedSparseVec::with_capacity(256),
            engine,
            _stream,
            received: Vec::with_capacity(256),
            pending: VecDeque::with_capacity(256),
        }
    }
}

impl AppState {
    pub fn add_track(&mut self, track: Track, name: String) -> Task<Message> {
        let id = self.engine.send_track(track).unwrap();
        let track = GuiTrack::new(id, name);
        self.tracks.push(track);
        Task::none()
    }

    fn send_command(&mut self, index: usize, cmd: TrackCommand) -> Task<Message> {
        let track = &mut self.tracks[index];

        match track.state() {
            TrackState::Init(handle) => {
                let &handle = handle;

                if let Err(err) = self.engine.send_command(handle, cmd) {
                    let CommandSendFailure(msg) = err;
                    self.pending.push_back((handle, msg));
                }
            }

            TrackState::Uninit(..) => {
                track.cache(cmd).expect("Should be uninit");
            }
        }

        Task::none()
    }

    pub fn add_oscillator(&mut self) -> Task<Message> {
        self.add_track(
            Oscillator::new(440.0, self.engine.sample_rate()).into(),
            "Oscillator".into(),
        )
    }

    pub fn set_volume(&mut self, index: usize, volume: i32) -> Task<Message> {
        let track: &mut GuiTrack = &mut self.tracks[index];
        track.set_volume(volume);

        let volume = percent_to_db(volume, -60.0);
        let cmd = TrackCommand::SetVolume(volume);

        self.send_command(index, cmd)
    }

    fn init_track(&mut self, id: u64, handle: TrackHandle) {
        for (_, track) in self.tracks.iter_mut() {
            if track.id().is_some_and(|x| x == id) {
                track.init(handle);
            }
        }
    }

    pub fn receieve_responses(&mut self) {
        self.engine.receieve_responses(&mut self.received);
        let mut resps = std::mem::take(&mut self.received);

        for resp in resps.drain(..) {
            let (id, resp) = resp.unpack();

            match resp {
                EngineResponseInner::TrackAdd(handle) => {
                    self.init_track(id, handle);
                }

                EngineResponseInner::TrackRemove(track) => drop(track),

                EngineResponseInner::TrackReject(err) => {
                    panic!("Was unable to insert track: {err}")
                }

                EngineResponseInner::HandleReject(_) => todo!(),
            }
        }

        self.received = resps;
    }
}
