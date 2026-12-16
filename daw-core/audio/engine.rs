use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use cpal::Stream;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use rtrb::{Consumer, Producer, PushError, RingBuffer};
use slotmap::HandleError;
use thiserror::Error;

use crate::audio::prelude::*;
use crate::audio::source::InterspacedAudioBuffer;

/// An error returned by the [`AudioEngine`].
#[derive(Error, Debug)]
pub enum EngineError {
    /// An error where no output device was found.
    #[error("No output device found")]
    NoOutputDevice,

    /// An error where the default config for the output
    /// was unable to be obtained.
    #[error("Failed to get default output config")]
    Config,

    /// A error where the stream was failed to be built.
    #[error("Failed to build output stream")]
    StreamBuild,

    /// An error where the stream fails to start.
    #[error("Failed to start stream")]
    StreamStart,
}

/// Error for when the queue is full.
#[derive(Debug, Error)]
#[error("Failed to send command {0}")]
pub struct CommandSendError(pub TrackMsg);

impl From<PushError<TrackMsg>> for CommandSendError {
    fn from(value: PushError<TrackMsg>) -> Self {
        let PushError::Full(msg) = value;
        Self(msg)
    }
}

/// A response from the [`Engine`](crate::audio::AudioEngine).
#[derive(Debug)]
pub enum EngineResponseInner {
    TrackAdded(TrackHandle),
    TrackRemoved(Track),
    TrackRejected(Track),
    HandleRejected(HandleError),
}

/// A wrapper for [`EngineResponseInner`].
pub struct EngineResponse {
    id: u64,
    response: EngineResponseInner,
}

impl EngineResponse {
    #[must_use]
    pub const fn handle_reject(id: u64, err: HandleError) -> Self {
        Self {
            id,
            response: EngineResponseInner::HandleRejected(err),
        }
    }

    #[must_use]
    pub const fn track_reject(id: u64, track: Track) -> Self {
        Self {
            id,
            response: EngineResponseInner::TrackRejected(track),
        }
    }

    #[must_use]
    pub const fn track_add(id: u64, handle: TrackHandle) -> Self {
        Self {
            id,
            response: EngineResponseInner::TrackAdded(handle),
        }
    }

    #[must_use]
    pub const fn track_remove(id: u64, track: Track) -> Self {
        Self {
            id,
            response: EngineResponseInner::TrackRemoved(track),
        }
    }

    #[must_use]
    pub const fn response(&self) -> &EngineResponseInner {
        &self.response
    }

    #[must_use]
    pub fn unpack(self) -> (u64, EngineResponseInner) {
        let Self { id, response } = self;
        (id, response)
    }
}

/// The controller for the audio thread.
pub struct AudioEngine {
    sample_rate: SampleRate,
    stream: Option<Stream>,
    cmd_tx: Producer<TrackMsg>,
    response_rx: Consumer<EngineResponse>,
    next_id: Id,
    is_paused: Arc<AtomicBool>,
}

impl AudioEngine {
    /// Constructs an `AudioEngine` from default settings.
    ///
    /// # Errors
    /// Returns an [`EngineError`] if build fails.
    pub fn build(capacity: usize) -> Result<Self, EngineError> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or(EngineError::NoOutputDevice)?;
        let config = device
            .default_output_config()
            .map_err(|_err| EngineError::Config)?;

        #[allow(
            clippy::cast_precision_loss,
            reason = "Sample rate should be a small number"
        )]
        let sample_rate = config.sample_rate() as f32;
        let channels = config.channels() as usize;

        let (cmd_tx, cmd_rx) = RingBuffer::<TrackMsg>::new(capacity);
        let (response_tx, response_rx) = RingBuffer::<EngineResponse>::new(capacity);
        let is_paused = Arc::new(AtomicBool::new(false));

        let mut track_manager = TrackManager::new(cmd_rx, response_tx, &is_paused, channels);

        let stream = device
            .build_output_stream(
                config.config(),
                move |output: &mut [f32], _| {
                    track_manager.handle_commands();

                    let frames = output.len() / channels;

                    let mut output = InterspacedAudioBuffer::from(output);

                    track_manager.process_block(&mut output, frames);
                },
                |err| eprintln!("Audio error: {err}"),
                None,
            )
            .map_err(|_err| EngineError::StreamBuild)?;
        let stream = Some(stream);

        Ok(Self {
            sample_rate,
            stream,
            cmd_tx,
            response_rx,
            next_id: 0,
            is_paused,
        })
    }

    const fn next_id(&mut self) -> Id {
        self.next_id.wrapping_add(1)
    }

    /// Sends a command to the [`TrackManager`].
    ///
    /// # Errors
    /// Returns the command if the queue is full.
    pub fn send_command(
        &mut self,
        handle: TrackHandle,
        cmd: TrackCommand,
    ) -> Result<Id, CommandSendError> {
        let id = self.next_id();

        self.cmd_tx
            .push(TrackMsg::track(id, handle, cmd))
            .map_err(CommandSendError::from)?;

        dbg!("Engine: Command was sent");

        Ok(id)
    }

    /// Sends a track to the [`TrackManager`].
    ///
    /// # Errors
    /// Returns the command if the queue is full.
    pub fn send_track(&mut self, track: Track) -> Result<Id, CommandSendError> {
        dbg!("Engine: Sending track");
        let id = self.next_id();
        self.cmd_tx
            .push(TrackMsg::add(id, track))
            .map_err(CommandSendError::from)?;

        Ok(id)
    }

    /// Writes responses from the [`TrackManager`] into a buffer.
    pub fn receieve_responses(&mut self, responses: &mut Vec<EngineResponse>) {
        while let Ok(response) = self.response_rx.pop() {
            dbg!("Engine: Received response");
            responses.push(response);
        }
    }

    /// Starts the stream, and leaks it to return a [`&'static mut Stream`].
    ///
    /// # Errors
    /// Returns an [`EngineError`] if the stream fails to start.
    pub fn run(&mut self) -> Result<&'static mut Stream, EngineError> {
        dbg!("Engine: Starting stream");

        if let Some(stream) = self.stream.take() {
            stream.play().map_err(|_err| EngineError::StreamStart)?;
            dbg!("Engine: Stream.play() returned, leaking stream now!");
            let stream: &'static mut Stream = Box::leak(Box::new(stream));
            return Ok(stream);
        }

        unreachable!("Stream must exist to create the engine.")
    }

    /// Returns the [`SampleRate`].
    pub const fn sample_rate(&self) -> SampleRate {
        self.sample_rate
    }

    /// Sets the [`Volume`] of a [`Track`], given it's [`Handle`](TrackHandle).
    ///
    /// # Errors
    /// Returns the command if the queue is full.
    pub fn set_track_volume(
        &mut self,
        handle: TrackHandle,
        volume: f32,
    ) -> Result<Id, CommandSendError> {
        let cmd = TrackCommand::SetVolume(volume);

        self.send_command(handle, cmd)
    }

    /// Sets the [`Frequency`] of a [`Track`] given it's [`Handle`](TrackHandle).
    ///
    /// # Errors
    /// Returns the command if the queue is full.
    pub fn set_frequency(
        &mut self,
        handle: TrackHandle,
        frequency: f32,
    ) -> Result<Id, CommandSendError> {
        use crate::audio::commands::SourceCommand;

        let cmd = TrackCommand::Source(SourceCommand::SetFrequency(frequency));

        self.send_command(handle, cmd)
    }

    pub fn pause(&mut self) {
        self.is_paused.store(true, Ordering::Release);
    }

    pub fn play(&mut self) {
        self.is_paused.store(false, Ordering::Relaxed);
    }

    pub fn is_paused(&self) -> bool {
        self.is_paused.load(Ordering::Acquire)
    }
}
