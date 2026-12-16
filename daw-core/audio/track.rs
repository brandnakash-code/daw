use std::fmt::Display;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use rtrb::{Consumer, Producer};
use slotmap::{Handle, HandleError, SlotMap};

use crate::audio::commands::SourceCommand;
use crate::audio::midi::MidiCommand;
use crate::audio::prelude::*;
use crate::audio::source::{InterspacedAudioBuffer, PlanarAudioBuffer};

/// An alias for a [`Handle`] for a [`Track`] in a [`TrackManager`].
pub type TrackHandle = Handle;

const TRACK_CAPACITY: usize = 256;
const MAX_COMMANDS: usize = 16;
pub const MAX_FRAMES: usize = 512;

/// A command sent to a [`Track`].
#[derive(Debug, Clone, Copy)]
pub enum TrackCommand {
    /// A command intended for the [`AudioSource`].
    Source(SourceCommand),

    /// A midi command intended for the [`MidiSource`]
    Midi(MidiCommand),

    /// A command to set the volume of the track.
    SetVolume(Gain),

    /// Pauses playback.
    Pause,

    /// Unpauses playback.
    Unpause,
}

/// A wrapper for an [`AudioSource`], with a gain.
#[derive(Debug)]
pub struct Track {
    source: Box<dyn AudioSource>,
    gain: Gain,
    is_muted: bool,
}

impl Track {
    pub fn new(source: impl AudioSource) -> Self {
        Self {
            source: Box::new(source),
            gain: 0.1,
            is_muted: false,
        }
    }

    pub fn process_block(&mut self, scratch: &mut PlanarAudioBuffer, frames: usize) {
        if self.is_muted {
            // Scratch buffer is cleared before passed through,
            // so no need to write '0's
            return;
        }

        self.source.process_block(scratch, frames);

        for channel in scratch.iter_mut() {
            for sample in channel.iter_mut().take(frames) {
                *sample *= self.gain;
            }
        }
    }

    #[must_use]
    pub fn is_midi(&self) -> bool {
        self.source.is_midi()
    }

    pub fn handle_command(&mut self, cmd: TrackCommand) {
        use TrackCommand::{Midi, Pause, SetVolume, Source, Unpause};

        dbg!("Track received command.");

        match cmd {
            Source(source_cmd) => self.source.handle_command(source_cmd),

            Midi(midi_cmd) => self.source.handle_midi(midi_cmd),

            SetVolume(volume) => self.gain = volume,

            Pause => self.is_muted = true,

            Unpause => self.is_muted = false,
        }
    }
}

impl<Source: AudioSource + 'static + Send> From<Source> for Track {
    fn from(value: Source) -> Self {
        Track {
            source: Box::new(value),
            gain: 1.0,
            is_muted: false,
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
    tracks: SlotMap<Track>,
    master_volume: Gain,
    is_paused: Arc<AtomicBool>,
    channels: usize,
    master_buffer: PlanarAudioBuffer,
    scratch_buffer: PlanarAudioBuffer,
}

impl TrackManager {
    /// Initalizes a new [`TrackManager`] using a commmand receiver and a response returner.
    pub fn new(
        commands: Consumer<TrackMsg>,
        responses: Producer<EngineResponse>,
        is_paused: &Arc<AtomicBool>,
        channels: usize,
    ) -> Self {
        Self {
            commands,
            responses,
            pending_response: None,
            tracks: SlotMap::with_capacity(TRACK_CAPACITY),
            master_volume: 0.1,
            is_paused: Arc::clone(is_paused),
            channels,
            master_buffer: PlanarAudioBuffer::new(channels),
            scratch_buffer: PlanarAudioBuffer::new(channels),
        }
    }

    /// Handles received commands from the [`AudioEngine`].
    pub fn handle_commands(&mut self) {
        use TrackMsgInner::{AddTrack, RemoveTrack, Track};

        if let Some(msg) = self.pending_response.take()
            && let Err(rtrb::PushError::Full(err)) = self.responses.push(msg)
        {
            dbg!("TrackManager: Responses are full");
            self.pending_response = Some(err);
            return;
        }

        let mut i = 0;
        while i < MAX_COMMANDS
            && let Ok(cmd) = self.commands.pop()
        {
            i += 1;
            let id = cmd.id;

            match cmd.msg {
                Track(handle, track_cmd) => {
                    dbg!("TrackManager: Received track command.");
                    if let Err(err) = self.handle_track_command(handle, track_cmd) {
                        self.send_or_pend(EngineResponse::handle_reject(id, err));
                    }
                }

                AddTrack(track) => match self.tracks.insert(track) {
                    Err(track) => {
                        dbg!("TrackManager: Received track add, rejected");
                        if self.send_or_pend(EngineResponse::track_reject(id, track)) {
                            dbg!("TrackManager: Caching rejection response");
                            return;
                        }
                    }

                    Ok(response) => {
                        dbg!("TrackManager: Received track add, accepted");
                        if self.send_or_pend(EngineResponse::track_add(cmd.id, response)) {
                            dbg!("TrackManager: Caching accepted response");
                            return;
                        }
                    }
                },

                RemoveTrack(handle) => {
                    dbg!("TrackManager: Received track remove");
                    if let Ok(track) = self.tracks.remove(handle)
                        && self.send_or_pend(EngineResponse::track_remove(id, track))
                    {
                        dbg!("TrackManager: Caching remove track response");
                        return;
                    }
                    dbg!(
                        "TrackManager: Track either failed to be removed, or was removed and response was sent."
                    );
                }
            }
        }
    }

    /// Returns true if pending.
    fn send_or_pend(&mut self, response: EngineResponse) -> bool {
        dbg!("TrackManager: Sending response");
        if let Err(rtrb::PushError::Full(response)) = self.responses.push(response) {
            dbg!("TrackManager: Was unable to send response, cache is full.");
            self.pending_response = Some(response);
            true
        } else {
            dbg!("TrackManager: Sent response");
            false
        }
    }

    /// Gives a [`Command`](TrackCommand) to a [`Track`].
    ///
    /// # Errors
    /// Returns a [`track::HandleError`] if the handle is stale or points to an empty slot.
    fn handle_track_command(
        &mut self,
        handle: TrackHandle,
        cmd: TrackCommand,
    ) -> Result<(), HandleError> {
        dbg!("Handling command.");
        let track = self.tracks.get_mut(handle)?;
        track.handle_command(cmd);
        Ok(())
    }

    // /// Returns the next [`Sample`].
    // fn next_sample(&mut self) -> Sample {
    //     let collect_samples = |(_, track): (_, &mut Track)| {
    //         if self.is_paused.load(Ordering::Acquire) {
    //             if track.is_midi() {
    //                 return track.next_sample();
    //             }

    //             return 0.0;
    //         }

    //         track.next_sample()
    //     };

    //     (self.tracks.iter_mut().map(collect_samples).sum::<Sample>() * self.master_volume).tanh()
    // }

    pub fn process_block(&mut self, output: &mut InterspacedAudioBuffer, frames: usize) {
        if self.channels == 0 {
            output.fill(0.0);
            return;
        }

        self.master_buffer.clear(frames);
        for (_, track) in &mut self.tracks {
            self.scratch_buffer.clear(frames);
            track.process_block(&mut self.scratch_buffer, frames);

            self.master_buffer.add_from(&self.scratch_buffer);
        }

        output.write(self.channels, &self.master_buffer);
    }
}
