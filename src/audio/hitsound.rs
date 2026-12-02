//! Hit samples: beatmap overrides first, then a soft synthesized default.
//!
//! Filenames follow osu! skinning: `{normal|soft|drum}-hit{normal|whistle|finish|clap}[N]`.

use std::collections::HashMap;
use std::f32::consts::PI;
use std::fs::File;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rodio::{Decoder, Source};

use crate::audio::AudioPlayer;
use crate::beatmap::{HitCircle, Note, SampleControl, Slider};

const EXTS: &[&str] = &[".wav", ".ogg", ".mp3", ".flac"];

type Sample = (Arc<[f32]>, NonZeroU32);

/// Hitsound parameters shared by mania notes and standard circles.
#[derive(Debug, Clone)]
pub struct HitSampleParams {
    pub hit_sound: u8,
    pub normal_set: u8,
    pub addition_set: u8,
    pub sample_index: u8,
    pub sample_volume: u8,
    pub custom_sample: Option<String>,
}

impl From<&Note> for HitSampleParams {
    fn from(note: &Note) -> Self {
        Self {
            hit_sound: note.hit_sound,
            normal_set: note.normal_set,
            addition_set: note.addition_set,
            sample_index: note.sample_index,
            sample_volume: note.sample_volume,
            custom_sample: note.custom_sample.clone(),
        }
    }
}

impl From<&HitCircle> for HitSampleParams {
    fn from(circle: &HitCircle) -> Self {
        Self {
            hit_sound: circle.hit_sound,
            normal_set: circle.normal_set,
            addition_set: circle.addition_set,
            sample_index: circle.sample_index,
            sample_volume: circle.sample_volume,
            custom_sample: circle.custom_sample.clone(),
        }
    }
}

impl From<&Slider> for HitSampleParams {
    fn from(slider: &Slider) -> Self {
        Self {
            hit_sound: slider.hit_sound,
            normal_set: slider.normal_set,
            addition_set: slider.addition_set,
            sample_index: slider.sample_index,
            sample_volume: slider.sample_volume,
            custom_sample: slider.custom_sample.clone(),
        }
    }
}

pub struct HitSound {
    /// Stem → mono PCM (e.g. `soft-hitnormal`, `soft-hitnormal2`, or custom basename).
    bank: HashMap<String, Sample>,
    default_normal: Sample,
    default_whistle: Sample,
    default_finish: Sample,
    default_clap: Sample,
    master_volume: f32,
    map_dir: Option<PathBuf>,
}

impl HitSound {
    /// Load every hitsound-looking file under `map_dir`, keep soft defaults as fallback.
    pub fn open(map_dir: Option<&Path>, volume: f32) -> Self {
        let mut bank = HashMap::new();
        if let Some(dir) = map_dir {
            if let Ok(rd) = std::fs::read_dir(dir) {
                for ent in rd.flatten() {
                    let path = ent.path();
                    if !path.is_file() {
                        continue;
                    }
                    let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                        continue;
                    };
                    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
                        continue;
                    };
                    let ext_l = ext.to_ascii_lowercase();
                    if !matches!(ext_l.as_str(), "wav" | "ogg" | "mp3" | "flac") {
                        continue;
                    }
                    let key = stem.to_ascii_lowercase();
                    // Preload only skin/map hitsound stems; custom keysounds load on demand.
                    let is_hitsound = key.contains("-hit")
                        || key == "hitnormal"
                        || key == "hitwhistle"
                        || key == "hitfinish"
                        || key == "hitclap"
                        || key.starts_with("hitnormal")
                        || key.starts_with("hitwhistle")
                        || key.starts_with("hitfinish")
                        || key.starts_with("hitclap");
                    if !is_hitsound {
                        continue;
                    }
                    if let Ok(sample) = load_file_mono(&path) {
                        bank.entry(key).or_insert(sample);
                    }
                }
            }
        }

        Self {
            bank,
            default_normal: synthesize_soft_click(),
            default_whistle: synthesize_whistle(),
            default_finish: synthesize_finish(),
            default_clap: synthesize_clap(),
            master_volume: volume.clamp(0.0, 1.0),
            map_dir: map_dir.map(|p| p.to_path_buf()),
        }
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.master_volume = volume.clamp(0.0, 1.0);
    }

    /// Legacy single-click (empty press / no note context).
    pub fn play(&self, audio: &AudioPlayer) {
        let (samples, sr) = &self.default_normal;
        audio.play_oneshot(samples, *sr, self.master_volume * 0.85);
    }

    /// Play samples for a judged note head using map files when present.
    pub fn play_note(&self, audio: &AudioPlayer, note: &Note, ctrl: SampleControl) {
        self.play_hit(audio, &HitSampleParams::from(note), ctrl);
    }

    /// Play samples for a judged standard circle.
    pub fn play_circle(&self, audio: &AudioPlayer, circle: &HitCircle, ctrl: SampleControl) {
        self.play_hit(audio, &HitSampleParams::from(circle), ctrl);
    }

    pub fn play_slider(&self, audio: &AudioPlayer, slider: &Slider, ctrl: SampleControl) {
        self.play_hit(audio, &HitSampleParams::from(slider), ctrl);
    }

    /// Play samples from shared hit-sample parameters.
    pub fn play_hit(&self, audio: &AudioPlayer, sample: &HitSampleParams, ctrl: SampleControl) {
        let vol_pct = if sample.sample_volume > 0 {
            sample.sample_volume
        } else {
            ctrl.volume.max(1)
        };
        let note_vol = self.master_volume * (f32::from(vol_pct) / 100.0);

        if let Some(name) = sample.custom_sample.as_deref() {
            if self.play_named(audio, name, note_vol) {
                return;
            }
        }

        let normal_set = resolve_set(sample.normal_set, ctrl.sample_set);
        let addition_set = if sample.addition_set == 0 {
            normal_set
        } else {
            resolve_set(sample.addition_set, ctrl.sample_set)
        };
        let index = if sample.sample_index > 0 {
            sample.sample_index
        } else {
            ctrl.sample_index
        };

        // Always give key feedback with hitnormal (layered), then additions.
        self.play_kind(audio, normal_set, "normal", index, note_vol);

        let bits = sample.hit_sound;
        if bits & 2 != 0 {
            self.play_kind(audio, addition_set, "whistle", index, note_vol);
        }
        if bits & 4 != 0 {
            self.play_kind(audio, addition_set, "finish", index, note_vol);
        }
        if bits & 8 != 0 {
            self.play_kind(audio, addition_set, "clap", index, note_vol);
        }
    }

    fn play_kind(&self, audio: &AudioPlayer, set: &str, kind: &str, index: u8, vol: f32) {
        if let Some((samples, sr)) = self.lookup(set, kind, index) {
            audio.play_oneshot(samples, *sr, vol);
            return;
        }
        let (samples, sr) = match kind {
            "whistle" => &self.default_whistle,
            "finish" => &self.default_finish,
            "clap" => &self.default_clap,
            _ => &self.default_normal,
        };
        audio.play_oneshot(samples, *sr, vol);
    }

    fn play_named(&self, audio: &AudioPlayer, name: &str, vol: f32) -> bool {
        let stem = Path::new(name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(name)
            .to_ascii_lowercase();
        if let Some((samples, sr)) = self.bank.get(&stem) {
            audio.play_oneshot(samples, *sr, vol);
            return true;
        }
        if let Some(dir) = &self.map_dir {
            for ext in EXTS {
                let p = dir.join(format!("{stem}{ext}"));
                if p.is_file() {
                    if let Ok(sample) = load_file_mono(&p) {
                        audio.play_oneshot(&sample.0, sample.1, vol);
                        return true;
                    }
                }
            }
        }
        false
    }

    fn lookup(&self, set: &str, kind: &str, index: u8) -> Option<&Sample> {
        let suffix = if index >= 2 {
            format!("{set}-hit{kind}{index}")
        } else {
            format!("{set}-hit{kind}")
        };
        if let Some(s) = self.bank.get(&suffix) {
            return Some(s);
        }
        // Fallback without custom index.
        if index >= 2 {
            let base = format!("{set}-hit{kind}");
            if let Some(s) = self.bank.get(&base) {
                return Some(s);
            }
        }
        // Bare `hitnormal` style overrides.
        let bare = format!("hit{kind}");
        self.bank.get(&bare)
    }
}

fn resolve_set(note_set: u8, timing_set: u8) -> &'static str {
    let set = if note_set == 0 { timing_set } else { note_set };
    match set {
        1 => "normal",
        3 => "drum",
        _ => "soft",
    }
}

fn load_file_mono(path: &Path) -> anyhow::Result<Sample> {
    let file = File::open(path)?;
    let decoder = Decoder::try_from(file).map_err(|e| anyhow::anyhow!("decode hitsound: {e}"))?;
    let sample_rate = decoder.sample_rate();
    let channels = decoder.channels().get() as usize;
    let data: Vec<f32> = decoder.collect();
    let mono = if channels <= 1 {
        data
    } else {
        let mut out = Vec::with_capacity(data.len() / channels);
        for chunk in data.chunks(channels) {
            let sum: f32 = chunk.iter().sum();
            out.push(sum / channels as f32);
        }
        out
    };
    Ok((mono.into(), sample_rate))
}

/// Soft short click — closer to mania soft-hitnormal than a harsh beep.
fn synthesize_soft_click() -> Sample {
    let sr = NonZeroU32::new(44100).unwrap();
    let n = (44100.0 * 0.045) as usize;
    let mut data = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / 44100.0;
        let env = (-t * 70.0).exp();
        let body = (2.0 * PI * 420.0 * t).sin() * 0.55;
        let tick = (2.0 * PI * 1350.0 * t).sin() * (-t * 220.0).exp() * 0.28;
        let noise = ((i.wrapping_mul(1103515245).wrapping_add(12345) >> 16) as f32 / 32768.0)
            * 2.0
            - 1.0;
        let air = noise * (-t * 260.0).exp() * 0.12;
        data.push((body + tick + air) * env * 0.7);
    }
    (data.into(), sr)
}

fn synthesize_whistle() -> Sample {
    let sr = NonZeroU32::new(44100).unwrap();
    let n = (44100.0 * 0.07) as usize;
    let mut data = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / 44100.0;
        let env = (-t * 38.0).exp();
        let v = (2.0 * PI * 980.0 * t).sin() * 0.45 + (2.0 * PI * 1960.0 * t).sin() * 0.18;
        data.push(v * env * 0.55);
    }
    (data.into(), sr)
}

fn synthesize_finish() -> Sample {
    let sr = NonZeroU32::new(44100).unwrap();
    let n = (44100.0 * 0.12) as usize;
    let mut data = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / 44100.0;
        let env = (-t * 22.0).exp();
        let v = (2.0 * PI * 180.0 * t).sin() * 0.5 + (2.0 * PI * 90.0 * t).sin() * 0.35;
        data.push(v * env * 0.65);
    }
    (data.into(), sr)
}

fn synthesize_clap() -> Sample {
    let sr = NonZeroU32::new(44100).unwrap();
    let n = (44100.0 * 0.04) as usize;
    let mut data = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / 44100.0;
        let env = (-t * 90.0).exp();
        let noise = ((i.wrapping_mul(1664525).wrapping_add(1013904223) >> 16) as f32 / 32768.0)
            * 2.0
            - 1.0;
        let band = (2.0 * PI * 1800.0 * t).sin() * 0.25;
        data.push((noise * 0.7 + band) * env * 0.55);
    }
    (data.into(), sr)
}
