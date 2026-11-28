//! Audio playback via rodio 0.23.

use std::fs::File;
use std::path::Path;
use std::time::Duration;

use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AudioError {
    #[error("audio device error: {0}")]
    Device(String),
    #[error("decode error: {0}")]
    Decode(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

/// Owns the device sink and player for the play session.
pub struct AudioPlayer {
    _handle: MixerDeviceSink,
    player: Player,
}

impl AudioPlayer {
    pub fn open(path: &Path) -> Result<Self, AudioError> {
        let handle = DeviceSinkBuilder::open_default_sink()
            .map_err(|e| AudioError::Device(e.to_string()))?;
        let player = Player::connect_new(handle.mixer());
        let file = File::open(path)?;
        let decoder = Decoder::try_from(file).map_err(|e| AudioError::Decode(e.to_string()))?;
        player.append(decoder);
        player.pause();
        Ok(Self {
            _handle: handle,
            player,
        })
    }

    pub fn play(&self) {
        self.player.play();
    }

    pub fn pause(&self) {
        self.player.pause();
    }

    pub fn stop(&self) {
        self.player.stop();
    }

    pub fn is_empty(&self) -> bool {
        self.player.empty()
    }

    pub fn set_volume(&self, volume: f32) {
        self.player.set_volume(volume.clamp(0.0, 1.0));
    }

    /// Block for `delay`, then start playback.
    pub fn play_after_delay(&self, delay: Duration) {
        if !delay.is_zero() {
            std::thread::sleep(delay);
        }
        self.play();
    }
}
