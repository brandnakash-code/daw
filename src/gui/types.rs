use std::ops::{Index, IndexMut};

use crate::audio::{
    Track,
    track::{TrackCommand, TrackHandle},
};

#[derive(Debug, Clone)]
pub enum TrackState {
    Init(TrackHandle),
    Uninit(u64, Vec<TrackCommand>),
}

pub struct TrackDisplay {
    state: TrackState,
    name: String,
    volume: i32,
}

impl TrackDisplay {
    pub fn new(id: u64, name: String) -> Self {
        Self {
            state: TrackState::Uninit(id, Vec::new()),
            name,
            volume: 100,
        }
    }

    pub fn is_init(&self) -> bool {
        matches!(self.state, TrackState::Init(_))
    }

    pub fn init(&mut self, handle: TrackHandle) {
        self.state = TrackState::Init(handle)
    }

    pub fn id(&self) -> Option<u64> {
        if let TrackState::Uninit(id) = self.state {
            Some(id)
        } else {
            None
        }
    }

    pub fn handle(&self) -> Option<TrackHandle> {
        if let TrackState::Init(handle) = self.state {
            Some(handle)
        } else {
            None
        }
    }

    pub fn set_volume(&mut self, volume: i32) {
        self.volume = volume;
    }

    pub fn state(&self) -> TrackState {
        self.state
    }
}

pub struct TrackMap {
    tracks: Vec<TrackDisplay>,
}

impl TrackMap {
    pub fn new() -> Self {
        Self { tracks: Vec::new() }
    }

    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            tracks: Vec::with_capacity(capacity),
        }
    }

    pub fn get(&self, index: usize) -> Option<&TrackDisplay> {
        self.tracks.get(index)
    }

    pub fn get_mut(&mut self, index: usize) -> Option<&mut TrackDisplay> {
        self.tracks.get_mut(index)
    }

    pub fn push(&mut self, name: String, id: u64) {
        self.tracks.push(TrackDisplay::new(id, name));
    }

    pub fn init(&mut self, id: u64, handle: TrackHandle) -> Option<u64> {
        self.tracks
            .iter_mut()
            .find(|track| track.id().is_some_and(|track_id| track_id == id))
            .map(|track| track.init(handle))?;
        Some(id)
    }

    pub fn iter(&self) -> impl Iterator<Item = &TrackDisplay> {
        self.tracks.iter()
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut TrackDisplay> {
        self.tracks.iter_mut()
    }
}

impl Index<usize> for TrackMap {
    type Output = TrackDisplay;

    fn index(&self, index: usize) -> &Self::Output {
        &self.tracks[index]
    }
}

impl IndexMut<usize> for TrackMap {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        &mut self.tracks[index]
    }
}

pub fn percent_to_db(volume: i32, min_db: f32) -> f32 {
    let volume = volume as f32;
    let clamped = volume.clamp(0.0, 100.0);

    if clamped <= 0.0 {
        return 0.0;
    }

    let normalized = clamped / 100.0;
    let db = min_db * (1.0 - normalized);

    10.0_f32.powf(db / 20.0)
}
