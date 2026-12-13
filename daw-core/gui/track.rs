use crate::audio::track::{TrackCommand, TrackHandle};

#[derive(Debug, Clone)]
pub enum TrackState {
    Init(TrackHandle),
    Uninit(u64, Vec<TrackCommand>),
}

/// The front-end representation of a track.
pub struct Track {
    state: TrackState,
    volume: f32,
    name: String,
}

impl Track {
    #[must_use]
    pub const fn new(id: u64, name: String) -> Self {
        Self {
            state: TrackState::Uninit(id, Vec::new()),
            name,
            volume: 100.0,
        }
    }

    #[must_use]
    pub const fn is_init(&self) -> bool {
        matches!(self.state, TrackState::Init(_))
    }

    pub fn init(&mut self, handle: TrackHandle) -> Vec<TrackCommand> {
        let mut placeholder = Vec::new();

        take_mut::take(&mut self.state, |state| match state {
            TrackState::Uninit(_, cmds) => {
                let _placeholder = std::mem::replace(&mut placeholder, cmds);
                TrackState::Init(handle)
            }

            x @ TrackState::Init(_) => x,
        });

        placeholder
    }

    #[must_use]
    pub const fn id(&self) -> Option<u64> {
        if let TrackState::Uninit(id, _) = self.state {
            Some(id)
        } else {
            None
        }
    }

    #[must_use]
    pub const fn handle(&self) -> Option<TrackHandle> {
        if let TrackState::Init(handle) = self.state {
            Some(handle)
        } else {
            None
        }
    }

    /// # Errors
    /// Returns the [`TrackCommand`] if the track was cached.
    pub fn cache(&mut self, cmd: TrackCommand) -> Result<(), TrackCommand> {
        let TrackState::Uninit(_, ref mut cmds) = self.state else {
            return Err(cmd);
        };

        cmds.push(cmd);
        Ok(())
    }

    pub const fn set_volume(&mut self, volume: f32) {
        self.volume = volume;
    }

    #[must_use]
    pub const fn state(&self) -> &TrackState {
        &self.state
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub const fn volume(&self) -> f32 {
        self.volume
    }
}

pub fn percent_to_db(volume: f32, min_db: f32) -> f32 {
    let clamped = volume.clamp(0.0, 100.0);

    if clamped <= 0.0 {
        return 0.0;
    }

    let normalized = clamped / 100.0;
    let db = min_db * (1.0 - normalized);

    10.0_f32.powf(db / 20.0)
}
