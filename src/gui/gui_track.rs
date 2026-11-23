use crate::audio::track::{TrackCommand, TrackHandle};

#[derive(Debug, Clone)]
pub enum TrackState {
    Init(TrackHandle),
    Uninit(u64, Vec<TrackCommand>),
}

pub struct GuiTrack {
    state: TrackState,
    volume: i32,
    name: String,
}

impl GuiTrack {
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

    pub fn init(&mut self, handle: TrackHandle) -> Vec<TrackCommand> {
        let mut placeholder = Vec::with_capacity(0);

        take_mut::take(&mut self.state, |state| match state {
            TrackState::Uninit(_, cmds) => {
                let _placeholder = std::mem::replace(&mut placeholder, cmds);
                TrackState::Init(handle)
            }

            x => x,
        });

        placeholder
    }

    pub fn id(&self) -> Option<u64> {
        if let TrackState::Uninit(id, _) = self.state {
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

    pub fn cache(&mut self, cmd: TrackCommand) -> Result<(), TrackCommand> {
        let TrackState::Uninit(_, ref mut cmds) = self.state else {
            return Err(cmd);
        };

        cmds.push(cmd);
        Ok(())
    }

    pub fn set_volume(&mut self, volume: i32) {
        self.volume = volume;
    }

    pub fn state(&self) -> &TrackState {
        &self.state
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn volume(&self) -> i32 {
        self.volume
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
