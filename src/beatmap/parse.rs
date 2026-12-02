//! Parse osu!mania / osu!standard `.osu` files.

use std::fs;
use std::path::Path;

use thiserror::Error;

use super::slider_path::sample_slider_path;
use super::timing::DEFAULT_SLIDER_MULTIPLIER;
use super::types::{Beatmap, HitCircle, Note, Point2, Slider, TimingPoint};

#[derive(Debug, Error)]
pub enum ParseError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("unsupported beatmap mode (mode={0})")]
    UnsupportedMode(u8),
    #[error("missing required field: {0}")]
    MissingField(&'static str),
    #[error("invalid hit object: {0}")]
    InvalidHitObject(String),
    #[error("invalid key count: {0}")]
    InvalidKeyCount(u8),
}

/// Column from osu!mania x position.
pub fn column_from_x(x: i32, key_count: u8) -> u8 {
    if key_count == 0 {
        return 0;
    }
    let col = (x as i64 * key_count as i64).div_euclid(512) as i32;
    col.clamp(0, key_count as i32 - 1) as u8
}

pub fn parse_osu_str(content: &str) -> Result<Beatmap, ParseError> {
    // Strip UTF-8 BOM so the first line/keys parse cleanly.
    let content = content.strip_prefix('\u{feff}').unwrap_or(content);

    let mut title = String::new();
    let mut title_unicode = String::new();
    let mut artist = String::new();
    let mut artist_unicode = String::new();
    let mut version = String::new();
    let mut creator = String::new();
    let mut audio_filename = String::new();
    let mut background_filename: Option<String> = None;
    let mut mode: Option<u8> = None;
    let mut circle_size: Option<f32> = None;
    let mut overall_difficulty = 5.0_f32;
    let mut approach_rate: Option<f32> = None;
    let mut slider_multiplier = DEFAULT_SLIDER_MULTIPLIER;
    let mut audio_lead_in = 0_i32;
    let mut countdown = 1_u8;
    let mut preview_time = -1_i32;
    let mut beatmap_set_id: Option<i64> = None;
    let mut section = String::new();
    let mut timing_points: Vec<TimingPoint> = Vec::new();
    let mut hit_lines: Vec<String> = Vec::new();

    for raw in content.lines() {
        let line = raw.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line.to_ascii_lowercase();
            continue;
        }

        match section.as_str() {
            "[general]" => {
                if let Some((k, v)) = split_kv(line) {
                    match k.to_ascii_lowercase().as_str() {
                        "audiofilename" => audio_filename = v.to_string(),
                        "mode" => mode = v.parse().ok(),
                        "audioleadin" => audio_lead_in = v.parse().unwrap_or(0),
                        "countdown" => {
                            countdown = v.parse::<u8>().unwrap_or(1).min(3);
                        }
                        "previewtime" => preview_time = v.parse().unwrap_or(-1),
                        _ => {}
                    }
                }
            }
            "[metadata]" => {
                if let Some((k, v)) = split_kv(line) {
                    match k.to_ascii_lowercase().as_str() {
                        "title" => title = v.to_string(),
                        "titleunicode" => title_unicode = v.to_string(),
                        "artist" => artist = v.to_string(),
                        "artistunicode" => artist_unicode = v.to_string(),
                        "version" => version = v.to_string(),
                        "creator" => creator = v.to_string(),
                        "beatmapsetid" => beatmap_set_id = v.parse().ok(),
                        _ => {}
                    }
                }
            }
            "[difficulty]" => {
                if let Some((k, v)) = split_kv(line) {
                    match k.to_ascii_lowercase().as_str() {
                        "circlesize" => {
                            circle_size = Some(v.parse().unwrap_or(4.0));
                        }
                        "overalldifficulty" => {
                            overall_difficulty = v.parse().unwrap_or(5.0);
                        }
                        "approachrate" => {
                            approach_rate = v.parse().ok();
                        }
                        "slidermultiplier" => {
                            slider_multiplier = v.parse().unwrap_or(DEFAULT_SLIDER_MULTIPLIER);
                            if !slider_multiplier.is_finite() || slider_multiplier <= 0.0 {
                                slider_multiplier = DEFAULT_SLIDER_MULTIPLIER;
                            }
                        }
                        _ => {}
                    }
                }
            }
            "[events]" => {
                if background_filename.is_none() {
                    if let Some(bg) = parse_background_event(line) {
                        background_filename = Some(bg);
                    }
                }
            }
            "[timingpoints]" => {
                if let Some(tp) = parse_timing_point(line) {
                    timing_points.push(tp);
                }
            }
            "[hitobjects]" => {
                hit_lines.push(line.to_string());
            }
            _ => {}
        }
    }

    // Legacy maps omit Mode; osu! defaults to standard (0).
    let mode = mode.unwrap_or(0);
    if mode != 0 && mode != 3 {
        return Err(ParseError::UnsupportedMode(mode));
    }
    // CS defaults to 5 when the difficulty section is incomplete.
    let cs = circle_size.unwrap_or(5.0);
    if audio_filename.is_empty() {
        return Err(ParseError::MissingField("AudioFilename"));
    }

    let approach_rate = approach_rate.unwrap_or(overall_difficulty);
    timing_points.sort_by_key(|t| t.time_ms);

    // Prefer *Unicode fields when present (matches osu! client display).
    let title = coalesce_meta(&title_unicode, &title, "Unknown Title");
    let artist = coalesce_meta(&artist_unicode, &artist, "Unknown Artist");
    let version = if version.trim().is_empty() {
        "Normal".to_string()
    } else {
        version
    };

    let mut map = Beatmap {
        title,
        artist,
        version,
        creator,
        audio_filename,
        background_filename,
        mode,
        key_count: 0,
        circle_size: cs,
        approach_rate,
        overall_difficulty,
        slider_multiplier,
        audio_lead_in,
        countdown,
        preview_time,
        beatmap_set_id,
        timing_points,
        notes: Vec::new(),
        circles: Vec::new(),
        sliders: Vec::new(),
        path: None,
    };

    if mode == 3 {
        let key_count = cs.round().clamp(1.0, 18.0) as u8;
        if key_count == 0 {
            return Err(ParseError::InvalidKeyCount(key_count));
        }
        map.key_count = key_count;
        let mut notes = Vec::with_capacity(hit_lines.len());
        for line in &hit_lines {
            notes.push(parse_mania_hit_object(line, key_count)?);
        }
        notes.sort_by_key(|n| (n.time_ms, n.column));
        map.notes = notes;
    } else {
        for line in &hit_lines {
            match parse_standard_hit_object(line, &map)? {
                StandardObject::Circle(c) => map.circles.push(c),
                StandardObject::Slider(s) => map.sliders.push(s),
                StandardObject::Skip => {}
            }
        }
        map.circles
            .sort_by_key(|c| (c.time_ms, c.x as i32, c.y as i32));
        map.sliders
            .sort_by_key(|s| (s.time_ms, s.x as i32, s.y as i32));
    }

    Ok(map)
}

enum StandardObject {
    Circle(HitCircle),
    Slider(Slider),
    Skip,
}

/// Parse one TimingPoints CSV line. Invalid lines are skipped by caller.
fn parse_timing_point(line: &str) -> Option<TimingPoint> {
    // time, beatLength, meter, sampleSet, sampleIndex, volume, uninherited, effects
    let parts: Vec<&str> = line.split(',').map(str::trim).collect();
    if parts.len() < 2 {
        return None;
    }
    let time_ms: i32 = parts[0].parse().ok()?;
    let beat_length: f64 = parts[1].parse().ok()?;
    if !beat_length.is_finite() {
        return None;
    }
    let meter = parts.get(2).and_then(|s| s.parse().ok()).unwrap_or(4);
    let sample_set = parts.get(3).and_then(|s| s.parse().ok()).unwrap_or(0);
    let sample_index = parts.get(4).and_then(|s| s.parse().ok()).unwrap_or(0);
    let volume = parts
        .get(5)
        .and_then(|s| s.parse().ok())
        .unwrap_or(100)
        .min(100);
    let uninherited = parts
        .get(6)
        .map(|s| *s != "0")
        .unwrap_or(beat_length > 0.0);
    let effects = parts.get(7).and_then(|s| s.parse().ok()).unwrap_or(0);
    Some(TimingPoint {
        time_ms,
        beat_length,
        meter,
        sample_set,
        sample_index,
        volume,
        uninherited,
        effects,
    })
}

pub fn parse_osu_file(path: &Path) -> Result<Beatmap, ParseError> {
    let content = fs::read_to_string(path)?;
    let mut map = parse_osu_str(&content)?;
    map.path = Some(path.to_path_buf());
    Ok(map)
}

fn split_kv(line: &str) -> Option<(&str, &str)> {
    let (k, v) = line.split_once(':')?;
    Some((k.trim(), v.trim()))
}

fn coalesce_meta(primary: &str, fallback: &str, placeholder: &str) -> String {
    let primary = primary.trim();
    if !primary.is_empty() {
        return primary.to_string();
    }
    let fallback = fallback.trim();
    if !fallback.is_empty() {
        return fallback.to_string();
    }
    placeholder.to_string()
}

/// Background event: `0,0,"file.jpg"[,x,y]` (quotes optional).
fn parse_background_event(line: &str) -> Option<String> {
    let trimmed = line.trim();
    if !trimmed.starts_with("0,0,") {
        return None;
    }
    let rest = &trimmed[4..];
    let name = if let Some(q1) = rest.find('"') {
        let q2 = rest[q1 + 1..].find('"')?;
        rest[q1 + 1..q1 + 1 + q2].to_string()
    } else {
        rest.split(',').next()?.trim().to_string()
    };
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".mp4")
        || lower.ends_with(".avi")
        || lower.ends_with(".mov")
        || lower.ends_with(".webm")
        || lower.ends_with(".flv")
        || lower.ends_with(".mkv")
    {
        return None;
    }
    Some(name.to_string())
}

fn parse_mania_hit_object(line: &str, key_count: u8) -> Result<Note, ParseError> {
    let parts: Vec<&str> = line.split(',').collect();
    if parts.len() < 5 {
        return Err(ParseError::InvalidHitObject(line.to_string()));
    }
    let x: i32 = parts[0]
        .parse()
        .map_err(|_| ParseError::InvalidHitObject(line.to_string()))?;
    let time_ms: i32 = parts[2]
        .parse()
        .map_err(|_| ParseError::InvalidHitObject(line.to_string()))?;
    let obj_type: u8 = parts[3]
        .parse()
        .map_err(|_| ParseError::InvalidHitObject(line.to_string()))?;
    let hit_sound: u8 = parts[4].parse().unwrap_or(0);

    let column = column_from_x(x, key_count);
    let is_hold = obj_type & 128 != 0;

    let (end_ms, sample_raw) = if is_hold {
        let extra = parts
            .get(5)
            .ok_or_else(|| ParseError::InvalidHitObject(line.to_string()))?;
        let mut segs = extra.splitn(2, ':');
        let end_raw = segs.next().unwrap_or("");
        let end: i32 = end_raw
            .parse()
            .map_err(|_| ParseError::InvalidHitObject(line.to_string()))?;
        (Some(end), segs.next().unwrap_or(""))
    } else {
        (None, parts.get(5).copied().unwrap_or(""))
    };

    let (normal_set, addition_set, sample_index, sample_volume, custom_sample) =
        parse_hit_sample(sample_raw);

    Ok(Note {
        column,
        time_ms,
        end_ms,
        hit_sound,
        normal_set,
        addition_set,
        sample_index,
        sample_volume,
        custom_sample,
    })
}

/// Parse a Mode 0 hit object.
fn parse_standard_hit_object(line: &str, map: &Beatmap) -> Result<StandardObject, ParseError> {
    let parts: Vec<&str> = line.split(',').collect();
    if parts.len() < 5 {
        return Err(ParseError::InvalidHitObject(line.to_string()));
    }
    let obj_type: u8 = parts[3]
        .parse()
        .map_err(|_| ParseError::InvalidHitObject(line.to_string()))?;

    // Spinners (bit 3) skipped in MVP.
    if obj_type & 8 != 0 {
        return Ok(StandardObject::Skip);
    }

    let x: f32 = parts[0]
        .parse()
        .map_err(|_| ParseError::InvalidHitObject(line.to_string()))?;
    let y: f32 = parts[1]
        .parse()
        .map_err(|_| ParseError::InvalidHitObject(line.to_string()))?;
    let time_ms: i32 = parts[2]
        .parse()
        .map_err(|_| ParseError::InvalidHitObject(line.to_string()))?;
    let hit_sound: u8 = parts[4].parse().unwrap_or(0);

    if obj_type & 2 != 0 {
        // Slider: x,y,time,type,hitSound,curve,slides,length,...
        if parts.len() < 8 {
            return Err(ParseError::InvalidHitObject(line.to_string()));
        }
        let curve = parts[5];
        let spans: u32 = parts[6].parse().unwrap_or(1).max(1);
        let pixel_length: f64 = parts[7].parse::<f64>().unwrap_or(0.0).max(1.0);
        let sample_raw = parts.get(10).or_else(|| parts.get(parts.len() - 1)).copied().unwrap_or("");
        // Prefer trailing hitSample (after edge sounds) when present.
        let sample_raw = if sample_raw.contains(':') {
            sample_raw
        } else {
            ""
        };
        let (normal_set, addition_set, sample_index, sample_volume, custom_sample) =
            parse_hit_sample(sample_raw);

        let mut controls = vec![Point2::new(x, y)];
        let curve_body = curve.get(1..).unwrap_or(""); // skip curve type char + optional |
        let curve_body = curve_body.trim_start_matches('|');
        for pt in curve_body.split('|') {
            if pt.is_empty() {
                continue;
            }
            let Some((xs, ys)) = pt.split_once(':') else {
                continue;
            };
            let Ok(px) = xs.parse::<f32>() else { continue };
            let Ok(py) = ys.parse::<f32>() else { continue };
            controls.push(Point2::new(px, py));
        }
        let path = sample_slider_path(&controls, pixel_length as f32);
        let span_ms = map.slider_span_duration_ms(time_ms, pixel_length);
        let end_ms = time_ms + (span_ms * f64::from(spans)).round() as i32;
        return Ok(StandardObject::Slider(Slider {
            x,
            y,
            time_ms,
            end_ms,
            spans,
            path,
            hit_sound,
            normal_set,
            addition_set,
            sample_index,
            sample_volume,
            custom_sample,
        }));
    }

    // Hit circles (bit 0).
    if obj_type & 1 == 0 {
        return Ok(StandardObject::Skip);
    }

    let sample_raw = parts.get(5).copied().unwrap_or("");
    let (normal_set, addition_set, sample_index, sample_volume, custom_sample) =
        parse_hit_sample(sample_raw);

    Ok(StandardObject::Circle(HitCircle {
        x,
        y,
        time_ms,
        hit_sound,
        normal_set,
        addition_set,
        sample_index,
        sample_volume,
        custom_sample,
    }))
}

/// `normalSet:additionSet:index:volume:filename`
fn parse_hit_sample(raw: &str) -> (u8, u8, u8, u8, Option<String>) {
    if raw.is_empty() {
        return (0, 0, 0, 0, None);
    }
    let parts: Vec<&str> = raw.split(':').collect();
    let normal_set = parts.first().and_then(|s| s.parse().ok()).unwrap_or(0);
    let addition_set = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
    let sample_index = parts.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
    let sample_volume = parts.get(3).and_then(|s| s.parse().ok()).unwrap_or(0);
    let custom = parts
        .get(4)
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    (
        normal_set,
        addition_set,
        sample_index,
        sample_volume,
        custom,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"osu file format v14

[General]
AudioFilename: audio.mp3
AudioLeadIn: 0
PreviewTime: 1000
Mode: 3

[Metadata]
Title:Test
Artist:Artist
Creator:Mapper
Version:4K Easy

[Difficulty]
CircleSize:4
OverallDifficulty:5
SliderMultiplier:1.4

[Events]
0,0,"bg.jpg",0,0

[TimingPoints]
0,500,4,1,0,100,1,0
1000,-50,4,1,0,100,0,1

[HitObjects]
64,192,1000,1,0,0:0:0:0:
192,192,1200,1,0,0:0:0:0:
320,192,1400,128,0,1800:0:0:0:0:
448,192,1600,1,0,0:0:0:0:
"#;

    const STD_SAMPLE: &str = r#"osu file format v14

[General]
AudioFilename: audio.mp3
AudioLeadIn: 0
PreviewTime: 500
Mode: 0

[Metadata]
Title:StdTest
Artist:Artist
Creator:Mapper
Version:Easy

[Difficulty]
CircleSize:4
ApproachRate:8
OverallDifficulty:7
SliderMultiplier:1.4

[TimingPoints]
0,500,4,1,0,100,1,0

[HitObjects]
128,128,1000,5,0,0:0:0:0:
256,192,1500,1,2,0:0:0:0:
100,100,2000,2,0,B|200:200|300:100,1,150
256,192,3000,12,0,4000
"#;

    #[test]
    fn column_mapping_4k() {
        assert_eq!(column_from_x(64, 4), 0);
        assert_eq!(column_from_x(192, 4), 1);
        assert_eq!(column_from_x(320, 4), 2);
        assert_eq!(column_from_x(448, 4), 3);
    }

    #[test]
    fn parse_sample_mania() {
        let map = parse_osu_str(SAMPLE).expect("parse");
        assert_eq!(map.mode, 3);
        assert_eq!(map.key_count, 4);
        assert!((map.circle_size - 4.0).abs() < 1e-6);
        assert_eq!(map.title, "Test");
        assert_eq!(map.audio_filename, "audio.mp3");
        assert_eq!(map.background_filename.as_deref(), Some("bg.jpg"));
        assert_eq!(map.notes.len(), 4);
        assert!(map.circles.is_empty());
        assert!(!map.notes[0].is_hold());
        assert!(map.notes[2].is_hold());
        assert_eq!(map.notes[2].end_ms, Some(1800));
        assert_eq!(map.notes[2].column, 2);
        assert_eq!(map.countdown, 1);
        assert!((map.slider_multiplier - 1.4).abs() < 1e-6);
        assert_eq!(map.timing_points.len(), 2);
        assert!(map.timing_points[0].uninherited);
        assert!(!map.timing_points[1].uninherited);
        assert!(map.timing_points[1].is_kiai());
        let scroll = map.scroll_map();
        assert!((scroll.sv_at(1200.0) - 2.0).abs() < 1e-6);
        // first note @1000 → auto lead-in 800 so session has 1800ms prep
        assert_eq!(map.effective_lead_in_ms(), 800);
    }

    #[test]
    fn parse_standard_circles_and_sliders() {
        let map = parse_osu_str(STD_SAMPLE).expect("parse");
        assert_eq!(map.mode, 0);
        assert!(map.is_standard());
        assert_eq!(map.key_count, 0);
        assert!((map.circle_size - 4.0).abs() < 1e-6);
        assert!((map.approach_rate - 8.0).abs() < 1e-6);
        assert!((map.overall_difficulty - 7.0).abs() < 1e-6);
        assert!(map.notes.is_empty());
        assert_eq!(map.circles.len(), 2);
        assert_eq!(map.sliders.len(), 1);
        assert!((map.circles[0].x - 128.0).abs() < 1e-6);
        assert!((map.circles[0].y - 128.0).abs() < 1e-6);
        assert_eq!(map.circles[0].time_ms, 1000);
        assert_eq!(map.circles[1].time_ms, 1500);
        assert_eq!(map.circles[1].hit_sound, 2);
        assert_eq!(map.sliders[0].time_ms, 2000);
        assert!(map.sliders[0].end_ms > map.sliders[0].time_ms);
        assert!(!map.sliders[0].path.is_empty());
        assert!((map.circle_radius() - (54.4 - 4.48 * 4.0)).abs() < 1e-3);
        assert!(map.approach_preempt_ms() < 1200.0);
        assert_eq!(map.effective_lead_in_ms(), 800);
    }

    #[test]
    fn standard_ar_defaults_to_od() {
        let raw = STD_SAMPLE.replace("ApproachRate:8\n", "");
        let map = parse_osu_str(&raw).expect("parse");
        assert!((map.approach_rate - 7.0).abs() < 1e-6);
    }

    #[test]
    fn effective_lead_in_respects_audio_lead_in_and_min() {
        let early = SAMPLE.replace("AudioLeadIn: 0", "AudioLeadIn: 2500");
        let map = parse_osu_str(&early).expect("parse");
        assert_eq!(map.effective_lead_in_ms(), 2500);

        // first objects already late enough → no auto pad
        let late = SAMPLE.replace(
            "64,192,1000,1,0,0:0:0:0:\n192,192,1200,1,0,0:0:0:0:\n320,192,1400,128,0,1800:0:0:0:0:\n448,192,1600,1,0,0:0:0:0:",
            "64,192,5000,1,0,0:0:0:0:",
        );
        let map = parse_osu_str(&late).expect("parse");
        assert_eq!(map.effective_lead_in_ms(), 0);
    }

    #[test]
    fn countdown_label_sequence() {
        let map = parse_osu_str(SAMPLE).expect("parse");
        assert_eq!(map.countdown_label(-2000), None);
        assert_eq!(map.countdown_label(-1900), Some("3")); // first=1000, remain=2900
        assert_eq!(map.countdown_label(-500), Some("2"));
        assert_eq!(map.countdown_label(200), Some("1"));
        assert_eq!(map.countdown_label(600), Some("GO"));
        assert_eq!(map.countdown_label(1000), None);

        let off = SAMPLE.replace("Mode: 3", "Countdown: 0\nMode: 3");
        let map = parse_osu_str(&off).expect("parse");
        assert_eq!(map.countdown, 0);
        assert_eq!(map.countdown_label(-1900), None);
    }

    #[test]
    fn reject_unsupported_mode() {
        let bad = SAMPLE.replace("Mode: 3", "Mode: 1");
        let err = parse_osu_str(&bad).unwrap_err();
        assert!(matches!(err, ParseError::UnsupportedMode(1)));
    }

    #[test]
    fn unicode_preferred_over_romanized() {
        let raw = SAMPLE
            .replace("Artist:Artist", "Artist:Romaji\nArtistUnicode:ユニーク")
            .replace("Title:Test", "Title:Romaji\nTitleUnicode:テスト");
        let map = parse_osu_str(&raw).expect("parse");
        assert_eq!(map.artist, "ユニーク");
        assert_eq!(map.title, "テスト");
    }

    #[test]
    fn unicode_and_empty_artist_fallback() {
        let raw = SAMPLE
            .replace("Artist:Artist", "Artist:\nArtistUnicode:ユニーク")
            .replace("Title:Test", "Title:\nTitleUnicode:テスト");
        let map = parse_osu_str(&raw).expect("parse");
        assert_eq!(map.artist, "ユニーク");
        assert_eq!(map.title, "テスト");
    }

    #[test]
    fn empty_metadata_uses_placeholder() {
        let raw = SAMPLE
            .replace("Artist:Artist", "Artist:")
            .replace("Title:Test", "Title:");
        let map = parse_osu_str(&raw).expect("parse");
        assert_eq!(map.artist, "Unknown Artist");
        assert_eq!(map.title, "Unknown Title");
    }

    #[test]
    fn bom_and_case_insensitive_keys() {
        let raw = format!("\u{feff}{}", SAMPLE.replace("Title:Test", "title:BomTest"));
        let map = parse_osu_str(&raw).expect("parse");
        assert_eq!(map.title, "BomTest");
    }

    #[test]
    fn missing_mode_defaults_to_standard() {
        let raw = STD_SAMPLE.replace("Mode: 0\n", "");
        let map = parse_osu_str(&raw).expect("parse");
        assert_eq!(map.mode, 0);
        assert!(map.is_standard());
    }
}
