//! Discover mania beatmaps in osu!(lazer) hashed storage and resolve audio.
//!
//! Primary path: call `tools/lazer-realm-audio` to read `BeatmapSet.Files` /
//! `AudioFile` from a copied `client.realm` (same as the lazer client).
//! Fallback: binary proximity + duration heuristics when the tool is missing.

use std::collections::{HashMap, HashSet};
use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use walkdir::WalkDir;

use crate::beatmap::{parse_osu_file, Beatmap};
use crate::game::rating::{osu_estimate_star_rating, quaver_difficulty};

use super::{BeatmapEntry, BeatmapSource};

fn stars_for(map: &Beatmap) -> f32 {
    if map.is_standard() {
        return 0.0;
    }
    let notes: Vec<(i32, Option<i32>, u8)> = map
        .notes
        .iter()
        .map(|n| (n.time_ms, n.end_ms, n.column))
        .collect();
    osu_estimate_star_rating(quaver_difficulty(&notes, map.key_count, 1.0)) as f32
}

/// Lazer install root (`.../Application Support/osu`).
#[derive(Debug, Clone)]
pub struct LazerStore {
    pub root: PathBuf,
}

impl LazerStore {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn files_dir(&self) -> PathBuf {
        self.root.join("files")
    }

    pub fn realm_path(&self) -> PathBuf {
        self.root.join("client.realm")
    }

    pub fn path_for_hash(&self, hash: &str) -> PathBuf {
        let mut p = self.files_dir();
        if let Some(c0) = hash.chars().next() {
            p.push(c0.to_string());
        }
        if hash.len() >= 2 {
            p.push(&hash[..2]);
        }
        p.push(hash);
        p
    }
}

/// Scan hashed files for mania `.osu` beatmaps.
pub fn scan_lazer_mania(store: &LazerStore) -> Vec<BeatmapEntry> {
    let mut pending: Vec<(BeatmapEntry, String, String, Option<i64>, i32)> = Vec::new();
    let files = store.files_dir();
    if !files.is_dir() {
        return Vec::new();
    }

    let realm_map = load_realm_audio_map(&store.root).unwrap_or_default();
    let mut resolver = if realm_map.is_empty() {
        RealmAudioResolver::load(&store.realm_path()).ok()
    } else {
        None
    };

    for entry in WalkDir::new(&files).into_iter().filter_map(|e| e.ok()) {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Ok(head) = read_prefix(path, 32) else {
            continue;
        };
        let head = strip_utf8_bom(&head);
        if !head.starts_with(b"osu file format") {
            continue;
        }
        let Ok(map) = parse_osu_file(path) else {
            continue;
        };
        let hash = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let chart_end_ms = if map.is_standard() {
            map.circles
                .iter()
                .map(|c| c.time_ms)
                .max()
                .unwrap_or(0)
        } else {
            map.notes
                .iter()
                .map(|n| n.end_ms.unwrap_or(n.time_ms))
                .max()
                .unwrap_or(0)
        };

        let (note_count, hold_count) = if map.is_standard() {
            (map.circles.len(), 0)
        } else {
            (
                map.notes.len(),
                map.notes.iter().filter(|n| n.is_hold()).count(),
            )
        };
        let stars = stars_for(&map);
        pending.push((
            BeatmapEntry {
                artist: map.artist,
                title: map.title,
                version: map.version,
                creator: map.creator,
                mode: map.mode,
                key_count: map.key_count,
                circle_size: map.circle_size,
                approach_rate: map.approach_rate,
                overall_difficulty: map.overall_difficulty,
                note_count,
                hold_count,
                osu_path: path.to_path_buf(),
                audio_path: store.files_dir().join("__missing_audio__"),
                cover_path: None,
                source: BeatmapSource::Lazer,
                beatmap_set_id: map.beatmap_set_id,
                preview_time: map.preview_time,
                stars,
            },
            hash,
            map.audio_filename,
            map.beatmap_set_id,
            chart_end_ms,
        ));
    }

    // Exact map from Realm tool (osu content hash → audio hash).
    let mut exact_audio: HashMap<String, PathBuf> = HashMap::new();
    for (_, hash, audio_name, _, _) in &pending {
        if is_virtual_audio(audio_name) {
            continue;
        }
        if let Some(audio_hash) = realm_map.get(hash) {
            let path = store.path_for_hash(audio_hash);
            if path.is_file() {
                exact_audio.insert(hash.clone(), path);
            }
        }
    }

    let mut set_audio: HashMap<String, PathBuf> = HashMap::new();
    if let Some(resolver) = resolver.as_mut() {
        let mut groups: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, (_, hash, audio_name, set_id, _)) in pending.iter().enumerate() {
            if is_virtual_audio(audio_name) || exact_audio.contains_key(hash) {
                continue;
            }
            let key = set_id
                .map(|id| format!("set:{id}"))
                .unwrap_or_else(|| format!("hash:{hash}"));
            groups.entry(key).or_default().push(i);
        }

        for (key, indices) in &groups {
            let audio_name = pending[indices[0]].2.clone();
            let hashes: Vec<&str> = indices.iter().map(|&i| pending[i].1.as_str()).collect();
            let chart_end = indices.iter().map(|&i| pending[i].4).max().unwrap_or(0);
            if let Some(path) =
                resolver.resolve_for_set(store, &hashes, &audio_name, chart_end)
            {
                set_audio.insert(key.clone(), path);
            }
        }
    }

    let mut entries = Vec::with_capacity(pending.len());
    for (mut entry, hash, audio_name, set_id, chart_end) in pending {
        if !is_virtual_audio(&audio_name) {
            if let Some(path) = exact_audio.get(&hash) {
                entry.audio_path = path.clone();
            } else {
                let key = set_id
                    .map(|id| format!("set:{id}"))
                    .unwrap_or_else(|| format!("hash:{hash}"));
                if let Some(path) = set_audio.get(&key) {
                    entry.audio_path = path.clone();
                } else if let Some(resolver) = resolver.as_mut() {
                    if let Some(path) =
                        resolver.resolve_for_set(store, &[hash.as_str()], &audio_name, chart_end)
                    {
                        entry.audio_path = path;
                    }
                }
            }
        }
        entries.push(entry);
    }

    entries.sort_by(|a, b| {
        a.artist
            .cmp(&b.artist)
            .then(a.title.cmp(&b.title))
            .then(a.version.cmp(&b.version))
    });
    entries
}

/// Resolve audio for a lazer `.osu` path using realm map, then duration fallback.
pub fn resolve_lazer_audio(
    store: &LazerStore,
    osu_path: &Path,
    audio_filename: &str,
) -> Option<PathBuf> {
    if is_virtual_audio(audio_filename) {
        return None;
    }
    let hash = osu_path.file_name()?.to_str()?;
    if let Some(map) = load_realm_audio_map(&store.root) {
        if let Some(audio_hash) = map.get(hash) {
            let path = store.path_for_hash(audio_hash);
            if path.is_file() {
                return Some(path);
            }
        }
    }
    let map = parse_osu_file(osu_path).ok()?;
    let chart_end = if map.is_standard() {
        map.circles
            .iter()
            .map(|c| c.time_ms)
            .max()
            .unwrap_or(0)
    } else {
        map.notes
            .iter()
            .map(|n| n.end_ms.unwrap_or(n.time_ms))
            .max()
            .unwrap_or(0)
    };
    let mut resolver = RealmAudioResolver::load(&store.realm_path()).ok()?;
    resolver.resolve_for_set(store, &[hash], audio_filename, chart_end)
}

/// Load `{osuSha256: audioSha256}` via the C# realm tool (copying realm first).
pub fn load_realm_audio_map(lazer_dir: &Path) -> Option<HashMap<String, String>> {
    let realm_src = lazer_dir.join("client.realm");
    if !realm_src.is_file() {
        return None;
    }
    let tmp = env::temp_dir().join(format!(
        "mania-cli-realm-{}.copy",
        std::process::id()
    ));
    fs::copy(&realm_src, &tmp).ok()?;
    let output = run_realm_tool_args(&tmp, &[]);
    let _ = fs::remove_file(&tmp);
    let output = output?;
    if !output.status.success() {
        return None;
    }
    serde_json::from_slice(&output.stdout).ok()
}

/// Run `lazer-realm-audio` with optional prefix args (e.g. `export-sets`) then the realm path.
pub(crate) fn run_realm_tool_args(
    realm_copy: &Path,
    prefix: &[&str],
) -> Option<std::process::Output> {
    if let Ok(p) = env::var("MANIA_LAZER_REALM_TOOL") {
        let path = PathBuf::from(p);
        if path.is_file() {
            return Command::new(path)
                .args(prefix)
                .arg(realm_copy)
                .output()
                .ok();
        }
    }
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    // Prefer `dotnet <dll>` when the SDK is available — the apphost needs DOTNET_ROOT.
    let dll = manifest.join("tools/lazer-realm-audio/bin/Release/net8.0/LazerRealmAudio.dll");
    if dll.is_file() {
        if let Some(dotnet) = which_dotnet() {
            return Command::new(dotnet)
                .arg(&dll)
                .args(prefix)
                .arg(realm_copy)
                .output()
                .ok();
        }
    }
    for rel in [
        "tools/lazer-realm-audio/bin/Release/net8.0/LazerRealmAudio",
        "tools/lazer-realm-audio/bin/Debug/net8.0/LazerRealmAudio",
    ] {
        let bin = manifest.join(rel);
        if bin.is_file() {
            return Command::new(bin)
                .args(prefix)
                .arg(realm_copy)
                .output()
                .ok();
        }
    }
    None
}

fn which_dotnet() -> Option<PathBuf> {
    let home = dirs::home_dir()?;
    for p in [
        home.join(".dotnet/dotnet"),
        PathBuf::from("/usr/local/share/dotnet/dotnet"),
        PathBuf::from("/usr/local/bin/dotnet"),
    ] {
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

#[derive(Clone)]
struct NameOcc {
    name: String,
    pos: usize,
}

struct RealmAudioResolver {
    name_occs: Vec<NameOcc>,
    realm: Vec<u8>,
    /// Hash → duration ms (None = probe failed). Shared across sets in one scan.
    duration_cache: HashMap<String, Option<f64>>,
}

impl RealmAudioResolver {
    fn load(realm_path: &Path) -> io::Result<Self> {
        let realm = fs::read(realm_path)?;
        let name_occs = collect_audio_name_occurrences(&realm);
        Ok(Self {
            name_occs,
            realm,
            duration_cache: HashMap::new(),
        })
    }

    fn resolve_for_set(
        &mut self,
        store: &LazerStore,
        osu_hashes: &[&str],
        audio_filename: &str,
        chart_end_ms: i32,
    ) -> Option<PathBuf> {
        let mut osu_positions = Vec::new();
        for h in osu_hashes {
            let mut start = 0;
            let needle = h.as_bytes();
            while let Some(rel) = find_bytes(&self.realm[start..], needle) {
                let abs = start + rel;
                osu_positions.push(abs);
                start = abs + 1;
            }
        }
        if osu_positions.is_empty() {
            return None;
        }

        let mut candidates: HashSet<String> = HashSet::new();
        let files_root = store.files_dir();

        // Wide window around densest .osu-hash cluster (song hash can sit ~100KB away).
        if let Some((cluster_l, cluster_r)) = densest_cluster(&osu_positions, 200_000) {
            let start = cluster_l.saturating_sub(80_000);
            let end = (cluster_r + 80_000).min(self.realm.len());
            for h in find_hashes(&self.realm[start..end]) {
                if is_audio_file(&hash_path(&files_root, &h)) {
                    candidates.insert(h);
                }
            }
        }

        // Filename occurrences near any difficulty hash of this set.
        for occ in self.name_occs.iter().filter(|o| o.name == audio_filename) {
            if !osu_positions
                .iter()
                .any(|op| op.abs_diff(occ.pos) <= 150_000)
            {
                continue;
            }
            let start = occ.pos.saturating_sub(5_000);
            let end = (occ.pos + 20_000).min(self.realm.len());
            for h in find_hashes(&self.realm[start..end]) {
                if is_audio_file(&hash_path(&files_root, &h)) {
                    candidates.insert(h);
                }
            }
        }

        if candidates.is_empty() {
            return None;
        }

        self.pick_best_audio(store, &candidates, chart_end_ms)
    }

    fn pick_best_audio(
        &mut self,
        store: &LazerStore,
        candidates: &HashSet<String>,
        chart_end_ms: i32,
    ) -> Option<PathBuf> {
        let need = chart_end_ms.max(0) as f64;
        // ~160 kbps estimate used to pre-rank before expensive ffprobe.
        let expected_size = ((need / 1000.0) * 20_000.0).max(200_000.0) as u64;
        let mut by_size: Vec<(u64, String)> = Vec::new();

        for h in candidates {
            let path = store.path_for_hash(h);
            let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            by_size.push((size, h.clone()));
        }

        // Probe only the most plausible song-sized blobs (hitsounds are tiny).
        let mut probe_order = by_size.clone();
        probe_order.retain(|(sz, _)| *sz >= 200_000);
        probe_order.sort_by_key(|(sz, _)| sz.abs_diff(expected_size));
        probe_order.truncate(8);

        let mut scored: Vec<(i64, i64, String)> = Vec::new();
        for (size, h) in &probe_order {
            let path = store.path_for_hash(h);
            let dur = if let Some(cached) = self.duration_cache.get(h) {
                *cached
            } else {
                let d = probe_duration_ms(&path);
                self.duration_cache.insert(h.clone(), d);
                d
            };

            if let Some(dur) = dur {
                if dur < 15_000.0 {
                    continue;
                }
                if need > 0.0 && dur < need * 0.25 && *size < 500_000 {
                    continue;
                }
                let mut delta = (dur - need).abs() as i64;
                if need > 0.0 && dur > need * 1.8 {
                    delta += (dur - need * 1.8) as i64;
                }
                scored.push((delta, -(*size as i64), h.clone()));
            } else {
                let delta = size.abs_diff(expected_size) as i64;
                scored.push((delta + 50_000, -(*size as i64), h.clone()));
            }
        }

        if let Some((_, _, hash)) = scored.iter().min() {
            let path = store.path_for_hash(hash);
            if path.is_file() {
                return Some(path);
            }
        }

        by_size.sort_by(|a, b| b.0.cmp(&a.0));
        by_size
            .into_iter()
            .filter(|(sz, _)| *sz >= 200_000)
            .map(|(_, h)| store.path_for_hash(&h))
            .find(|p| p.is_file())
            .or_else(|| {
                candidates
                    .iter()
                    .map(|h| store.path_for_hash(h))
                    .find(|p| p.is_file())
            })
    }
}

fn densest_cluster(positions: &[usize], window: usize) -> Option<(usize, usize)> {
    if positions.is_empty() {
        return None;
    }
    let mut pos = positions.to_vec();
    pos.sort_unstable();
    let mut best_l = pos[0];
    let mut best_r = pos[0];
    let mut best_n = 1usize;
    for i in 0..pos.len() {
        let l = pos[i];
        let mut j = i;
        while j < pos.len() && pos[j] - l <= window {
            j += 1;
        }
        let n = j - i;
        if n >= best_n {
            best_n = n;
            best_l = l;
            best_r = pos[j - 1];
        }
    }
    Some((best_l, best_r))
}

fn collect_audio_name_occurrences(realm: &[u8]) -> Vec<NameOcc> {
    let mut out = Vec::new();
    const EXTS: &[&[u8]] = &[b".mp3\0", b".ogg\0", b".wav\0", b".flac\0", b".MP3\0", b".OGG\0"];
    for ext in EXTS {
        let mut search_from = 0;
        while let Some(rel) = find_bytes(&realm[search_from..], ext) {
            let end_name = search_from + rel + ext.len() - 1;
            let ext_start = search_from + rel;
            let mut start = ext_start;
            while start > 0 {
                let b = realm[start - 1];
                if b.is_ascii_graphic() || b == b' ' {
                    start -= 1;
                } else {
                    break;
                }
            }
            if start < ext_start {
                if let Ok(name) = std::str::from_utf8(&realm[start..end_name]) {
                    out.push(NameOcc {
                        name: name.to_string(),
                        pos: start,
                    });
                }
            }
            search_from = ext_start + 1;
        }
    }
    out
}

fn probe_duration_ms(path: &Path) -> Option<f64> {
    // MP3 often lacks n_frames; ffprobe reads container duration reliably.
    let output = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "csv=p=0",
        ])
        .arg(path)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&output.stdout);
    let secs: f64 = s.trim().parse().ok()?;
    Some(secs * 1000.0)
}

fn is_virtual_audio(name: &str) -> bool {
    let n = name.trim();
    n.is_empty() || n.eq_ignore_ascii_case("virtual")
}

fn is_lower_hex(b: u8) -> bool {
    matches!(b, b'0'..=b'9' | b'a'..=b'f')
}

fn find_hashes(data: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + 64 <= data.len() {
        if data[i..i + 64].iter().copied().all(is_lower_hex) {
            if i > 0 && is_lower_hex(data[i - 1]) {
                i += 1;
                continue;
            }
            let s = std::str::from_utf8(&data[i..i + 64]).expect("hex is utf8");
            out.push(s.to_string());
            i += 64;
            continue;
        }
        i += 1;
    }
    out
}

fn find_bytes(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

fn hash_path(files_root: &Path, hash: &str) -> PathBuf {
    let mut p = files_root.to_path_buf();
    if let Some(c0) = hash.chars().next() {
        p.push(c0.to_string());
    }
    if hash.len() >= 2 {
        p.push(&hash[..2]);
    }
    p.push(hash);
    p
}

fn is_audio_file(path: &Path) -> bool {
    let Ok(head) = read_prefix(path, 12) else {
        return false;
    };
    head.starts_with(b"ID3")
        || head.starts_with(b"OggS")
        || head.starts_with(b"fLaC")
        || head.starts_with(b"RIFF")
        || matches!(head.get(..2), Some([0xff, b]) if b & 0xe0 == 0xe0)
}

fn read_prefix(path: &Path, n: usize) -> io::Result<Vec<u8>> {
    use std::io::Read;
    let mut f = fs::File::open(path)?;
    let mut buf = vec![0u8; n];
    let read = f.read(&mut buf)?;
    buf.truncate(read);
    Ok(buf)
}

fn strip_utf8_bom(bytes: &[u8]) -> &[u8] {
    bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_hashes_lowercase_only_and_aligned() {
        let real = b"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let upper = b"AAAAAAAAAAAAAAAAaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        assert!(find_hashes(upper).is_empty());
        let mut long = Vec::new();
        long.extend_from_slice(b"xx");
        long.extend_from_slice(real);
        assert_eq!(
            find_hashes(&long),
            vec![std::str::from_utf8(real).unwrap().to_string()]
        );
    }

    #[test]
    fn freedom_dive_picks_long_track() {
        let root = crate::library::paths::default_lazer_dir();
        if !root.join("client.realm").is_file() {
            return;
        }
        let store = LazerStore::new(root);
        let osu = "9b7c3e535387d3316b6d8ee00e9f4a31acc276bd9fbd2e1174eddaf48c74b56a";
        let path = store.path_for_hash(osu);
        if !path.is_file() {
            return;
        }
        let map = parse_osu_file(&path).expect("parse");
        let audio = resolve_lazer_audio(&store, &path, &map.audio_filename).expect("audio");
        let size = fs::metadata(&audio).map(|m| m.len()).unwrap_or(0);
        assert!(
            size > 1_000_000,
            "expected song-sized file, got {size} bytes path={audio:?}"
        );
        // Prefer exact realm map hash when the tool is available.
        if let Some(m) = load_realm_audio_map(&store.root) {
            if let Some(h) = m.get(osu) {
                assert_eq!(
                    audio.file_name().and_then(|n| n.to_str()),
                    Some(h.as_str()),
                    "realm map mismatch"
                );
            }
        }
    }
}
