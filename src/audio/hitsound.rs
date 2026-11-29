//! Hit sound: map sample if present, otherwise a short synthesized click.

use std::f32::consts::PI;
use std::fs::File;
use std::num::NonZeroU16;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use rodio::buffer::SamplesBuffer;
use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player, Source};

pub struct HitSound {
    _handle: MixerDeviceSink,
    player: Player,
    samples: Arc<[f32]>,
    sample_rate: NonZeroU32,
    volume: f32,
}

impl HitSound {
    pub fn open(map_dir: Option<&Path>, volume: f32) -> anyhow::Result<Self> {
        let handle = DeviceSinkBuilder::from_default_device()
            .map_err(|e| anyhow::anyhow!("hitsound device: {e}"))?
            .open_stream()
            .map_err(|e| anyhow::anyhow!("hitsound stream: {e}"))?;
        let player = Player::connect_new(handle.mixer());

        let (samples, sample_rate) = if let Some(dir) = map_dir {
            if let Some(path) = find_hit_sound(dir) {
                load_file_mono(&path).unwrap_or_else(|_| synthesize())
            } else {
                synthesize()
            }
        } else {
            synthesize()
        };

        let hs = Self {
            _handle: handle,
            player,
            samples: samples.into(),
            sample_rate,
            volume: volume.clamp(0.0, 1.0),
        };
        hs.player.set_volume(hs.volume);
        Ok(hs)
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, 1.0);
        self.player.set_volume(self.volume);
    }

    pub fn play(&self) {
        let ch = NonZeroU16::new(1).unwrap();
        let buf = SamplesBuffer::new(ch, self.sample_rate, self.samples.to_vec());
        self.player.append(buf);
    }
}

pub fn find_hit_sound(map_dir: &Path) -> Option<PathBuf> {
    const STEMS: &[&str] = &[
        "normal-hitnormal",
        "soft-hitnormal",
        "drum-hitnormal",
        "hitnormal",
    ];
    const EXTS: &[&str] = &[".wav", ".ogg", ".mp3", ".flac"];
    for stem in STEMS {
        for ext in EXTS {
            let p = map_dir.join(format!("{stem}{ext}"));
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

fn load_file_mono(path: &Path) -> anyhow::Result<(Vec<f32>, NonZeroU32)> {
    let file = File::open(path)?;
    let decoder = Decoder::try_from(file).map_err(|e| anyhow::anyhow!("decode hitsound: {e}"))?;
    let sample_rate = decoder.sample_rate();
    let channels = decoder.channels().get() as usize;
    let data: Vec<f32> = decoder.collect();
    if channels <= 1 {
        return Ok((data, sample_rate));
    }
    let mut mono = Vec::with_capacity(data.len() / channels);
    for chunk in data.chunks(channels) {
        let sum: f32 = chunk.iter().sum();
        mono.push(sum / channels as f32);
    }
    Ok((mono, sample_rate))
}

fn synthesize() -> (Vec<f32>, NonZeroU32) {
    let sr = NonZeroU32::new(44100).unwrap();
    let n = (44100.0 * 0.05) as usize;
    let mut data = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / 44100.0;
        let env = (-t * 55.0).exp();
        let tone = (2.0 * PI * 880.0 * t).sin();
        let noise = ((i.wrapping_mul(1103515245).wrapping_add(12345) >> 16) as f32 / 32768.0)
            * 2.0
            - 1.0;
        let v = env * (0.6 * tone + 0.4 * noise * (-t * 180.0).exp());
        data.push(v);
    }
    (data, sr)
}

#[allow(dead_code)]
pub fn silence_duration() -> Duration {
    Duration::from_millis(50)
}
