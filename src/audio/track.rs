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
            Self::Track(..) => write!(f, "send a command",),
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

    pub fn add(id: u64, track: Track) -> Self {
        Self {
            id,
            msg: TrackMsgInner::AddTrack(track),
        }
    }

    pub fn remove(id: u64, handle: TrackHandle) -> Self {
        Self {
            id,
            msg: TrackMsgInner::RemoveTrack(handle),
        }
    }
}

#[derive(Debug)]
pub enum EngineResponseInner {
    TrackAdd(TrackHandle),
    TrackRemove(Track),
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

    fn track_add(id: u64, handle: TrackHandle) -> Self {
        Self {
            id,
            response: EngineResponseInner::TrackAdd(handle),
        }
    }

    fn track_remove(id: u64, track: Track) -> Self {
        Self {
            id,
            response: EngineResponseInner::TrackRemove(track),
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
                            self.send_or_pend(EngineResponse::track_add(cmd.id, response))
                        {
                            return;
                        }
                    }
                },

                RemoveTrack(handle) => {
                    if let Ok(track) = self.tracks.remove(handle)
                        && let Pending = self.send_or_pend(EngineResponse::track_remove(id, track))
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

use crate::gen_sparse_vec::GenSparseVec;
pub struct TrackPool {
    tracks: GenSparseVec<Track>,
    master_volume: Gain,
}

impl TrackPool {
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        Self {
            tracks: crate::gen_sparse_vec::GenSparseVec::new(capacity),
            master_volume: 1.0,
        }
    }

    /// # Errors
    /// Returns the track if the collection is full.
    pub fn insert(&mut self, track: Track) -> Result<TrackHandle, Track> {
        self.tracks.insert(track)
    }

    /// # Errors
    /// Returns a [`track::HandleError`] if the handle is stale or points to an empty slot.
    pub fn get(&self, handle: TrackHandle) -> Result<&Track, track::HandleError> {
        self.tracks.get(handle).map_err(Into::into)
    }

    /// # Errors
    /// Returns a [`track::HandleError`] if the handle is stale or points to an empty slot.
    pub fn get_mut(&mut self, handle: TrackHandle) -> Result<&mut Track, track::HandleError> {
        self.tracks.get_mut(handle).map_err(Into::into)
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
        self.tracks.remove(handle).map_err(Into::into)
    }
}

impl From<crate::gen_sparse_vec::HandleError> for HandleError {
    fn from(error: crate::gen_sparse_vec::HandleError) -> Self {
        match error {
            crate::gen_sparse_vec::HandleError::StaleHandle(handle) => Self::StaleHandle(handle),
            crate::gen_sparse_vec::HandleError::EmptySlot(handle) => Self::EmptySlot(handle),
        }
    }
}

impl Default for TrackPool {
    fn default() -> Self {
        Self::new(TRACK_CAPACITY)
    }
}

use crate::gen_sparse_vec::GenHandle;
pub type TrackHandle = GenHandle;

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct ConstantSource(Sample);

    impl AudioSource for ConstantSource {
        fn next_sample(&mut self) -> Sample {
            self.0
        }

        fn handle_command(&mut self, _: SourceCommand) {}
    }

    #[test]
    fn pool_reuses_slots_and_rejects_stale_handles() {
        let mut pool = TrackPool::new(1);
        let first = pool.insert(Track::new(ConstantSource(0.5))).unwrap();

        assert!(pool.get(first).is_ok());
        pool.remove(first).unwrap();
        assert!(matches!(pool.get(first), Err(HandleError::StaleHandle(_))));

        let second = pool.insert(Track::new(ConstantSource(0.25))).unwrap();
        assert_eq!(second.slot(), first.slot());
        assert_ne!(second.generation(), first.generation());
        assert!((pool.next_sample() - 0.25_f32.tanh()).abs() < f32::EPSILON);
    }
}
