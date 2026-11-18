use cpal::Stream;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use rtrb::{Consumer, Producer, PushError, RingBuffer};
use thiserror::Error;

use crate::audio::source::SourceCommand;
use crate::audio::track::{EngineResponse, TrackCommand, TrackHandle, TrackManager, TrackMsg};
use crate::audio::{Id, SampleRate, Track};

/// An error returned by the [`AudioEngine`].
#[derive(Error, Debug)]
pub enum EngineError {
    /// An error where no output device was found.
    #[error("No output device found")]
    NoOutputDevice,

    /// An error where the default config for the output
    /// was unable to be obtained.
    #[error("Failed to get default output config")]
    ConfigFailure,

    /// A error where the stream was failed to be built.
    #[error("Failed to build output stream")]
    StreamBuildFailure,

    /// An error where the stream fails to start.
    #[error("Failed to start stream")]
    StreamStartFailure,
}

/// Error for when the queue is full.
#[derive(Debug, Error)]
#[error("Failed to send command {0}")]
pub struct CommandSendFailure(pub TrackMsg);

impl From<PushError<TrackMsg>> for CommandSendFailure {
    fn from(value: PushError<TrackMsg>) -> Self {
        let PushError::Full(msg) = value;
        Self(msg)
    }
}

pub struct AudioEngine {
    sample_rate: SampleRate,
    stream: Option<Stream>,
    cmd_tx: Producer<TrackMsg>,
    response_rx: Consumer<EngineResponse>,
    next_id: Id,
}

impl AudioEngine {
    /// Constructs an AudioEngine from default settings.
    pub fn build(capacity: usize) -> Result<Self, EngineError> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or(EngineError::NoOutputDevice)?;
        let config = device
            .default_output_config()
            .map_err(|_err| EngineError::ConfigFailure)?;

        let sample_rate = config.sample_rate() as f32;
        let channels = config.channels() as usize;

        let (cmd_tx, cmd_rx) = RingBuffer::<TrackMsg>::new(capacity);
        let (response_tx, response_rx) = RingBuffer::<EngineResponse>::new(capacity);

        let mut track_manager = TrackManager::new(cmd_rx, response_tx);

        let stream = device
            .build_output_stream(
                config.config(),
                move |data: &mut [f32], _| {
                    track_manager.handle_commands();

                    for frame in data.chunks_mut(channels) {
                        let value = track_manager.next_sample();

                        for sample in frame {
                            *sample = value;
                        }
                    }
                },
                |err| eprintln!("Audio error: {err}"),
                None,
            )
            .map_err(|_err| EngineError::StreamBuildFailure)?;
        let stream = Some(stream);

        Ok(Self {
            sample_rate,
            stream,
            cmd_tx,
            response_rx,
            next_id: 0,
        })
    }

    fn next_id(&mut self) -> Id {
        self.next_id.wrapping_add(1)
    }

    pub fn send_command(
        &mut self,
        handle: TrackHandle,
        cmd: TrackCommand,
    ) -> Result<Id, CommandSendFailure> {
        let id = self.next_id();

        self.cmd_tx
            .push(TrackMsg::track(id, handle, cmd))
            .map_err(CommandSendFailure::from);

        Ok(id)
    }

    pub fn send_track(&mut self, track: Track) -> Result<Id, CommandSendFailure> {
        let id = self.next_id();
        self.cmd_tx
            .push(TrackMsg::add_track(id, track))
            .map_err(CommandSendFailure::from)?;

        Ok(id)
    }

    /// Writes responses from the [`TrackManager`] into a [`Vec`].
    pub fn receieve_responses(&mut self, responses: &mut Vec<EngineResponse>) {
        while let Ok(response) = self.response_rx.pop() {
            responses.push(response);
        }
    }

    pub fn run(&mut self) -> Result<&'static mut Stream, EngineError> {
        println!("About to play stream...");

        if let Some(stream) = self.stream.take() {
            stream
                .play()
                .map_err(|_err| EngineError::StreamStartFailure)?;
            println!("Stream.play() returned, leaking stream now!");
            let stream: &'static mut Stream = Box::leak(Box::new(stream));
            return Ok(stream);
        }

        Err(EngineError::StreamStartFailure)
    }

    pub const fn sample_rate(&self) -> SampleRate {
        self.sample_rate
    }

    pub fn set_track_volume(
        &mut self,
        handle: TrackHandle,
        volume: f32,
    ) -> Result<Id, CommandSendFailure> {
        let cmd = TrackCommand::SetVolume(volume);

        self.send_command(handle, cmd)
    }

    pub fn set_frequency(
        &mut self,
        handle: TrackHandle,
        frequency: f32,
    ) -> Result<Id, CommandSendFailure> {
        let cmd = TrackCommand::Source(SourceCommand::SetFrequency(frequency));

        self.send_command(handle, cmd)
    }
}
