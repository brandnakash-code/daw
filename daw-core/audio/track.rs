//! Contains all logic for the [`Track`], [`TrackManager`], and [`TrackPool`].

use std::fmt::Display;

use rtrb::{Consumer, Producer};

use crate::audio::commands::SourceCommand;
use crate::audio::error::HandleError;
use crate::audio::prelude::*;

use crate::gen_sparse_vec::GenHandle;
/// An alias for a [`GenHandle`] for a [`Track`] in a [`TrackPool`].
pub type TrackHandle = GenHandle;

const TRACK_CAPACITY: usize = 256;
const MAX_COMMANDS: usize = 16;

enum MessageStatus {
    Sent,
    Pending,
}

/// A command sent to a [`Track`].
#[derive(Debug, Clone, Copy)]
pub enum TrackCommand {
    /// A command intended for the [`AudioSource`].
    Source(SourceCommand),

    /// A command to set the volume of the track.
    SetVolume(Gain),
}

/// A wrapper for an [`AudioSource`], with a gain.
#[derive(Debug)]
pub struct Track {
    source: Box<dyn AudioSource + Send + 'static>,
    gain: Gain,
}

impl Track {
    pub(crate) fn new(source: impl AudioSource) -> Self {
        Self {
            source: Box::new(source),
            gain: 1.0,
        }
    }

    pub(crate) fn next_sample(&mut self) -> Sample {
        self.source.next_sample() * self.gain
    }

    pub(crate) fn handle_command(&mut self, cmd: TrackCommand) {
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
            Self::Track(..) => write!(f, "send a command"),
            Self::AddTrack(_) => write!(f, "add a track"),
            Self::RemoveTrack(_) => write!(f, "remove a track"),
        }
    }
}

/// A wrapper for [`TrackMsgInner`] with the command [`Id`].
#[derive(Debug)]
pub struct TrackMsg {
    id: Id,
    msg: TrackMsgInner,
}

impl Display for TrackMsg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Message {} failed to {}", self.id, self.msg)
    }
}

impl TrackMsg {
    /// Creates a new [`TrackMsg`] with a [`TrackCommand`].
    #[must_use]
    pub const fn track(id: Id, handle: TrackHandle, cmd: TrackCommand) -> Self {
        Self {
            id,
            msg: TrackMsgInner::Track(handle, cmd),
        }
    }

    /// Creates a [`TrackMsg`] that creates a new track.
    #[must_use]
    pub const fn add(id: u64, track: Track) -> Self {
        Self {
            id,
            msg: TrackMsgInner::AddTrack(track),
        }
    }

    /// Creates a [`TrackMsg`] that removes a track.
    #[must_use]
    pub const fn remove(id: u64, handle: TrackHandle) -> Self {
        Self {
            id,
            msg: TrackMsgInner::RemoveTrack(handle),
        }
    }
}

/// A no allcation struct that contains all the tracks.
pub struct TrackManager {
    commands: Consumer<TrackMsg>,
    responses: Producer<EngineResponse>,
    pending_response: Option<EngineResponse>,
    tracks: TrackPool,
}

impl TrackManager {
    /// Initalizes a new [`TrackManager`] using a commmand receiver and a response returner.
    pub fn new(commands: Consumer<TrackMsg>, responses: Producer<EngineResponse>) -> Self {
        Self {
            commands,
            responses,
            pending_response: None,
            tracks: TrackPool::default(),
        }
    }

    /// Handles received commands from the [`AudioEngine`].
    pub fn handle_commands(&mut self) {
        use MessageStatus::Pending;
        use TrackMsgInner::{AddTrack, RemoveTrack, Track};

        if let Some(msg) = self.pending_response.take()
            && let Err(rtrb::PushError::Full(err)) = self.responses.push(msg)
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
                        if let Pending = self.send_or_pend(EngineResponse::track_reject(id, track))
                        {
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
        if let Err(rtrb::PushError::Full(response)) = self.responses.push(response) {
            self.pending_response = Some(response);
            Pending
        } else {
            Sent
        }
    }

    /// Returns the next [`Sample`].
    pub(crate) fn next_sample(&mut self) -> Sample {
        self.tracks.next_sample()
    }
}

use crate::gen_sparse_vec::GenSparseVec;
/// Contains all the tracks using a [`GenSparseVec`].
pub struct TrackPool {
    tracks: GenSparseVec<Track>,
    master_volume: Gain,
}

impl TrackPool {
    /// Initializes given a capacity.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        Self {
            tracks: crate::gen_sparse_vec::GenSparseVec::new(capacity),
            master_volume: 1.0,
        }
    }

    /// Inserts a track into the collection.
    ///
    /// # Errors
    /// Returns the track if the collection is full.
    pub fn insert(&mut self, track: Track) -> Result<TrackHandle, Track> {
        self.tracks.insert(track)
    }

    /// Returns a reference to the track at the handle.
    ///
    /// # Errors
    /// Returns a [`track::HandleError`] if the handle is stale or points to an empty slot.
    pub fn get(&self, handle: TrackHandle) -> Result<&Track, HandleError> {
        self.tracks.get(handle)
    }

    /// Returns a mutable reference to the track at the handle.
    ///
    /// # Errors
    /// Returns a [`track::HandleError`] if the handle is stale or points to an empty slot.
    pub fn get_mut(&mut self, handle: TrackHandle) -> Result<&mut Track, HandleError> {
        self.tracks.get_mut(handle)
    }

    /// Gives a [`Command`](TrackCommand) to a [`Track`].
    ///
    /// # Errors
    /// Returns a [`track::HandleError`] if the handle is stale or points to an empty slot.
    pub fn handle_command(
        &mut self,
        handle: TrackHandle,
        cmd: TrackCommand,
    ) -> Result<(), HandleError> {
        let track = self.get_mut(handle)?;
        track.handle_command(cmd);
        Ok(())
    }

    /// Returns the next [`Sample`].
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
    pub fn remove(&mut self, handle: TrackHandle) -> Result<Track, HandleError> {
        self.tracks.remove(handle)
    }
}

impl Default for TrackPool {
    fn default() -> Self {
        Self::new(TRACK_CAPACITY)
    }
}
