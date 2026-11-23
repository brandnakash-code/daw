mod types;
use types::*;

use std::collections::VecDeque;

use cpal::Stream;

use rustc_hash::FxHashMap;

use iced::Length::Fill;
use iced::alignment::Horizontal::{Left, Right};
use iced::widget::{
    Column, Container, Scrollable, Space, button, column, container, row, scrollable, slider,
    space, text,
};
use iced::{Element, Task, window};

use crate::audio::commands::TrackMsg;
use crate::audio::source::Oscillator;
use crate::audio::track::TrackCommand;
use crate::audio::track::{EngineResponse, TrackHandle};
use crate::audio::{AudioEngine, CommandSendFailure, Track};

use crate::ordered_sparse_vec::OrderedSparseVec;

#[derive(Debug, Clone, Copy)]
enum Message {
    Exit,
    AddTrack,
    ChangeVolume(usize, i32),
}

pub struct AppState {
    tracks: OrderedSparseVec<GuiTrack>,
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
    fn add_track(&mut self, track: Track, name: String) -> Task<Message> {
        let id = self.engine.send_track(track).unwrap();
        let track = GuiTrack::new(id, name);
        self.tracks.push(track);
        Task::none()
    }

    fn send_command(&mut self, index: usize, cmd: TrackCommand) -> Task<Message> {
        let track = &mut self.tracks[index];

        match track.state() {
            TrackState::Init(handle) => {
                if let Err(err) = self.engine.send_command(handle, cmd) {
                    let CommandSendFailure(msg) = err;
                    self.pending.push_back((handle, msg));
                }
            }
            
            TrackState::Uninit(_) => {
                track.;
            }
        }

        Task::none()
    }

    fn add_oscillator(&mut self) -> Task<Message> {
        self.add_track(
            Oscillator::new(440.0, self.engine.sample_rate()).into(),
            "Oscillator".into(),
        )
    }

    fn set_volume(&mut self, index: usize, volume: i32) -> Task<Message> {
        let track: &mut GuiTrack = &mut self.tracks[index];
        track.set_volume(volume);

        let volume = percent_to_db(volume, -60.0);
        let cmd = TrackCommand::SetVolume(volume);

        match track.state() {
            TrackState::Init(handle) => {
                if let Err(err) = self
                    .engine
                    .send_command(handle, TrackCommand::SetVolume(volume))
                {
                    let CommandSendFailure(msg) = err;
                    self.pending.push((handle, msg));
                }
            }

            TrackState::Uninit(id) => {
                self.unsent.push((id, cmd));
            }
        }

        Task::none()
    }

    fn init_track(&mut self, id: u64, handle: TrackHandle) -> Option<u64> {
        self.tracks.init(id, handle)
    }
}

pub fn view(state: &AppState) -> Element<'_, Message> {
    column!(
        container(button("Add Oscillator").on_press(Message::AddTrack))
            .center_x(Fill)
            .center_y(40),
        side_track_bar(state)
    )
    .into()
}

pub fn update(state: &mut AppState, message: Message) -> Task<Message> {
    use crate::audio::track::EngineResponseInner::*;

    state.engine.receieve_responses(&mut state.received);

    while let Some(response) = state.received.pop() {
        match response.unpack() {
            (id, TrackAdd(handle)) => state.uninit_tracks.insert(id, v),
        }
    }
    match message {
        Message::Exit => window::latest().and_then(window::close),
        Message::AddTrack => state.add_oscillator(),
        Message::ChangeVolume(index, volume) => state.set_volume(index, volume),
    }
}

fn side_track_bar(state: &AppState) -> Scrollable<'_, Message> {
    scrollable(column(state.tracks.iter().enumerate().map(
        |(index, track)| {
            container(
                row!(
                    column!(
                        text(track.name()).center().align_x(Left).size(24),
                        container(slider(0..=100, state.tracks[index].volume(), move |new| {
                            Message::ChangeVolume(index, new)
                        }))
                        .align_bottom(Fill)
                        .align_left(Fill)
                    ),
                    container(button("X")).align_right(Fill).center_y(Fill)
                )
                .height(80)
                .width(240)
                .padding(10),
            )
            .into()
        },
    )))
    .height(Fill)
}
