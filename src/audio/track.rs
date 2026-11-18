use std::fmt::Display;

use rtrb::{Consumer, Producer};
use thiserror::Error;

use crate::audio::commands::SourceCommand;
use crate::audio::{AudioSource, Gain, Sample, track};

const TRACK_CAPACITY: usize = 256;
const MAX_COMMANDS: usize = 16;

#[derive(Debug, Error)]
pub enum HandleError {
    #[error("Handle is stale")]
    StaleHandle(TrackHandle),
    #[error("Handle points to empty track")]
    EmptySlot(TrackHandle),
}

#[derive(Debug, Error)]
pub enum RejectError {
    #[error("Could not insert track into already filled slot")]
    SlotOccupied(Track),
    #[error("Could not insert track into already filled group")]
    GroupFull(Track),
    #[error("Could not insert track since the collection is full")]
    CollectionFull(Track),
    #[error("Invariant occured")]
    Invariant(Track),
}

enum MessageStatus {
    Sent,
    Pending,
}

#[derive(Debug, Clone, Copy)]
pub enum TrackCommand {
    Source(SourceCommand),
    SetVolume(Gain),
}

#[derive(Debug)]
pub struct Track {
    source: Box<dyn AudioSource + Send + 'static>,
    gain: Gain,
}

impl Track {
    pub fn new(source: impl AudioSource) -> Self {
        Self {
            source: Box::new(source),
            gain: 1.0,
        }
    }

    pub fn next_sample(&mut self) -> Sample {
        self.source.next_sample() * self.gain
    }

    pub fn handle_command(&mut self, cmd: TrackCommand) {
        use TrackCommand::{SetVolume, Source};
        match cmd {
            Source(source_cmd) => self.source.handle_command(source_cmd),
            SetVolume(volume) => {
                self.gain = volume;
            }
        }
    }
}

impl<Source: AudioSource + 'static + Send> From<Source> for Track {
    fn from(value: Source) -> Self {
        Track {
            source: Box::new(value),
            gain: 1.0,
        }
    }
}

#[derive(Debug)]
enum TrackMsgInner {
    Track(TrackHandle, TrackCommand),
    AddTrack(Track),
    RemoveTrack(TrackHandle),
}

impl Display for TrackMsgInner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Track(..) => write!(f, "send the command",),
            Self::AddTrack(_) => write!(f, "add a track"),
            Self::RemoveTrack(_) => write!(f, "remove a track"),
        }
    }
}

#[derive(Debug)]
pub struct TrackMsg {
    id: u64,
    msg: TrackMsgInner,
}

impl Display for TrackMsg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Message {} failed to {}", self.id, self.msg)
    }
}

impl TrackMsg {
    pub fn track(id: u64, handle: TrackHandle, cmd: TrackCommand) -> Self {
        Self {
            id,
            msg: TrackMsgInner::Track(handle, cmd),
        }
    }

    pub fn add_track(id: u64, track: Track) -> Self {
        Self {
            id,
            msg: TrackMsgInner::AddTrack(track),
        }
    }

    pub fn remove_track(id: u64, handle: TrackHandle) -> Self {
        Self {
            id,
            msg: TrackMsgInner::RemoveTrack(handle),
        }
    }
}

#[derive(Debug)]
pub enum EngineResponseInner {
    TrackAdded(TrackHandle),
    TrackRemoved(Track),
    TrackReject(RejectError),
    HandleReject(HandleError),
}

pub struct EngineResponse {
    id: u64,
    response: EngineResponseInner,
}

impl EngineResponse {
    fn handle_reject(id: u64, err: HandleError) -> Self {
        Self {
            id,
            response: EngineResponseInner::HandleReject(err),
        }
    }

    fn track_reject(id: u64, err: RejectError) -> Self {
        Self {
            id,
            response: EngineResponseInner::TrackReject(err),
        }
    }

    fn track_added(id: u64, handle: TrackHandle) -> Self {
        Self {
            id,
            response: EngineResponseInner::TrackAdded(handle),
        }
    }

    fn track_removed(id: u64, track: Track) -> Self {
        Self {
            id,
            response: EngineResponseInner::TrackRemoved(track),
        }
    }

    pub fn response(&self) -> &EngineResponseInner {
        &self.response
    }

    pub fn unpack(self) -> (u64, EngineResponseInner) {
        let Self { id, response } = self;
        (id, response)
    }
}

pub struct TrackManager {
    commands: Consumer<TrackMsg>,
    track_sender: Producer<EngineResponse>,
    pending_response: Option<EngineResponse>,
    tracks: TrackPool,
}

impl TrackManager {
    pub fn new(commands: Consumer<TrackMsg>, track_sender: Producer<EngineResponse>) -> Self {
        Self {
            commands,
            track_sender,
            pending_response: None,
            tracks: TrackPool::default(),
        }
    }

    pub fn handle_commands(&mut self) {
        use MessageStatus::Pending;
        use TrackMsgInner::{AddTrack, RemoveTrack, Track};

        if let Some(msg) = self.pending_response.take()
            && let Err(rtrb::PushError::Full(err)) = self.track_sender.push(msg)
        {
            self.pending_response = Some(err);
            return;
        }

        let mut i = 0;
        while let Ok(cmd) = self.commands.pop()
            && i < MAX_COMMANDS
        {
            i += 1;
            let id = cmd.id;
            match cmd.msg {
                Track(handle, track_cmd) => {
                    if let Err(err) = self.tracks.handle_command(handle, track_cmd) {
                        self.send_or_pend(EngineResponse::handle_reject(id, err));
                    }
                }
                AddTrack(track) => match self.tracks.insert(track) {
                    Err(track) => {
                        if let Pending = self.send_or_pend(EngineResponse::track_reject(
                            id,
                            RejectError::CollectionFull(track),
                        )) {
                            return;
                        }
                    }
                    Ok(response) => {
                        if let Pending =
                            self.send_or_pend(EngineResponse::track_added(cmd.id, response))
                        {
                            return;
                        }
                    }
                },
                RemoveTrack(handle) => {
                    if let Ok(track) = self.tracks.remove(handle)
                        && let Pending = self.send_or_pend(EngineResponse::track_removed(id, track))
                    {
                        return;
                    }
                }
            }
        }
    }

    fn send_or_pend(&mut self, response: EngineResponse) -> MessageStatus {
        use MessageStatus::{Pending, Sent};
        if let Err(rtrb::PushError::Full(response)) = self.track_sender.push(response) {
            self.pending_response = Some(response);
            Pending
        } else {
            Sent
        }
    }

    pub fn next_sample(&mut self) -> Sample {
        self.tracks.next_sample()
    }
}

pub struct TrackPool {
    tracks: Vec<Track>,
    sparse: Box<[u32]>,
    dense_to_sparse: Vec<u32>,
    generations: Box<[u64]>,
    free: Vec<u32>,
    master_volume: Gain,
}

impl TrackPool {
    pub const EMPTY_ID: u32 = u32::MAX;

    #[must_use]
    pub fn new(capacity: usize) -> Self {
        assert!(capacity < (u32::MAX as usize));

        Self {
            tracks: Vec::with_capacity(capacity),
            sparse: vec![Self::EMPTY_ID; capacity].into_boxed_slice(),
            dense_to_sparse: Vec::with_capacity(capacity),
            generations: vec![0; capacity].into_boxed_slice(),
            free: (0..capacity as u32).rev().collect(),
            master_volume: 1.0,
        }
    }

    /// # Errors
    /// Returns the track if the collection is full.
    pub fn insert(&mut self, track: Track) -> Result<TrackHandle, Track> {
        let Some(slot) = self.free.pop() else {
            return Err(track);
        };

        let dense_index = self.tracks.len();
        self.tracks.push(track);
        self.dense_to_sparse.push(slot);
        self.sparse[slot as usize] = dense_index as u32;

        Ok(TrackHandle::new(
            slot as usize,
            self.generations[slot as usize],
        ))
    }

    /// # Errors
    /// Returns a [`track::HandleError`] if the handle is stale or points to an empty slot.
    pub fn get(&self, handle: TrackHandle) -> Result<&Track, track::HandleError> {
        Ok(&self.tracks[self.dense_index(handle)?])
    }

    /// # Errors
    /// Returns a [`track::HandleError`] if the handle is stale or points to an empty slot.
    pub fn get_mut(&mut self, handle: TrackHandle) -> Result<&mut Track, track::HandleError> {
        let dense_index = self.dense_index(handle)?;
        Ok(&mut self.tracks[dense_index])
    }

    fn dense_index(&self, handle: TrackHandle) -> Result<usize, track::HandleError> {
        let slot = handle.slot();
        if self.generations.get(slot).copied() != Some(handle.generation()) {
            return Err(track::HandleError::StaleHandle(handle));
        }

        let dense_index = self.sparse[slot];
        if dense_index == Self::EMPTY_ID {
            return Err(track::HandleError::EmptySlot(handle));
        }

        Ok(dense_index as usize)
    }

    /// # Errors
    /// Returns a [`track::HandleError`] if the handle is stale or points to an empty slot.
    pub fn handle_command(
        &mut self,
        handle: TrackHandle,
        cmd: TrackCommand,
    ) -> Result<(), track::HandleError> {
        let track = self.get_mut(handle)?;
        track.handle_command(cmd);
        Ok(())
    }

    pub fn next_sample(&mut self) -> Sample {
        (self
            .tracks
            .iter_mut()
            .map(Track::next_sample)
            .sum::<Sample>()
            * self.master_volume)
            .tanh()
    }

    /// # Errors
    /// Returns a [`track::HandleError`] if the handle is stale or points to an empty slot.
    pub fn remove(&mut self, handle: TrackHandle) -> Result<Track, track::HandleError> {
        let dense_index = self.dense_index(handle)?;
        let slot = handle.slot();

        let removed = self.tracks.swap_remove(dense_index);
        self.dense_to_sparse.swap_remove(dense_index);

        self.sparse[slot] = Self::EMPTY_ID;
        self.generations[slot] = self.generations[slot].wrapping_add(1);
        self.free.push(slot as u32);

        if dense_index < self.tracks.len() {
            let moved_slot = self.dense_to_sparse[dense_index] as usize;
            self.sparse[moved_slot] = dense_index as u32;
        }

        Ok(removed)
    }
}

impl Default for TrackPool {
    fn default() -> Self {
        Self::new(TRACK_CAPACITY)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrackHandle {
    slot_index: usize,
    generation: u64,
}

impl TrackHandle {
    #[must_use]
    pub(crate) const fn new(slot: usize, generation: u64) -> Self {
        Self {
            slot_index: slot,
            generation,
        }
    }

    #[must_use]
    pub const fn slot(&self) -> usize {
        self.slot_index
    }

    #[must_use]
    pub const fn generation(&self) -> u64 {
        self.generation
    }
}
