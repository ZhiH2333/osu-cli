//! Audio playback via rodio 0.23.

use std::fs::File;
use std::num::{NonZeroU16, NonZeroU32};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use rodio::buffer::SamplesBuffer;
use rodio::cpal::BufferSize;
use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player, Source};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AudioError {
    #[error("audio device error: {0}")]
    Device(String),
    #[error("decode error: {0}")]
    Decode(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("seek error: {0}")]
    Seek(String),
}

/// Owns the device sink and player for the play session.
pub struct AudioPlayer {
    handle: MixerDeviceSink,
    player: Player,
    /// Estimated OS buffer latency in milliseconds.
    pub output_latency_ms: i32,
    /// Silence prepended before the decoded stream (ms).
    lead_in_ms: i32,
}

impl AudioPlayer {
    /// Open and queue audio. `lead_in_ms` of silence is prepended so playback
    /// can start in lockstep with the chart clock (osu!-style intro).
    pub fn open(path: &Path, lead_in_ms: i32) -> Result<Self, AudioError> {
        // ~20ms @ 48kHz — rodio's default ~50–100ms makes chart feel early.
        const TARGET_FRAMES: u32 = 1024;
        let mut handle = DeviceSinkBuilder::from_default_device()
            .map_err(|e| AudioError::Device(e.to_string()))?
            .with_buffer_size(BufferSize::Fixed(TARGET_FRAMES))
            .open_stream()
            .map_err(|e| AudioError::Device(e.to_string()))?;
        // Prevent eprintln on Drop from corrupting PixelCanvas / alternate screen.
        handle.log_on_drop(false);

        let sample_rate = handle.config().sample_rate().get();
        let frames = match handle.config().buffer_size() {
            BufferSize::Fixed(n) => *n,
            BufferSize::Default => TARGET_FRAMES,
        };
        let output_latency_ms = ((u64::from(frames) * 1000) / u64::from(sample_rate)) as i32;

        let player = Player::connect_new(handle.mixer());
        // Pause before append so the mixer cannot consume samples before play().
        player.pause();
        let file = File::open(path)?;
        let decoder = Decoder::try_from(file).map_err(|e| AudioError::Decode(e.to_string()))?;
        let lead = Duration::from_millis(lead_in_ms.max(0) as u64);
        player.append(decoder.delay(lead));
        Ok(Self {
            handle,
            player,
            output_latency_ms,
            lead_in_ms: lead_in_ms.max(0),
        })
    }

    /// Fire-and-forget one-shot into the same mixer as BGM (overlaps freely).
    pub fn play_oneshot(&self, samples: &Arc<[f32]>, sample_rate: NonZeroU32, volume: f32) {
        let ch = NonZeroU16::new(1).unwrap();
        let vol = volume.clamp(0.0, 1.0);
        let buf = SamplesBuffer::new(ch, sample_rate, samples.to_vec()).amplify(vol);
        self.handle.mixer().add(buf);
    }

    pub fn play(&self) {
        self.player.play();
    }

    pub fn pause(&self) {
        self.player.pause();
    }

    pub fn resume(&self) {
        self.player.play();
    }

    pub fn stop(&self) {
        self.player.stop();
    }

    pub fn set_volume(&self, volume: f32) {
        self.player.set_volume(volume.clamp(0.0, 1.0));
    }

    pub fn volume(&self) -> f32 {
        self.player.volume()
    }

    /// Seek to a chart-time position (ms), accounting for prepended lead-in silence.
    /// `latency_ms` advances the audio slightly so heard audio matches the clock.
    pub fn seek_chart_ms(&self, chart_ms: i32, latency_ms: i32) -> Result<(), AudioError> {
        let pos_ms = (chart_ms + self.lead_in_ms + latency_ms).max(0) as u64;
        self.player
            .try_seek(Duration::from_millis(pos_ms))
            .map_err(|e| AudioError::Seek(e.to_string()))
    }

    pub fn is_empty(&self) -> bool {
        self.player.empty()
    }

    pub fn is_paused(&self) -> bool {
        self.player.is_paused()
    }
}
