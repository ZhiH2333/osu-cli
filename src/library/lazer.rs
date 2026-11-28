//! Discover mania beatmaps in osu!(lazer) hashed storage and resolve audio.
//!
//! Audio resolution is **filename-cohesive**: we only accept an audio blob that is
//! paired with the map's `AudioFilename` in `client.realm`, choosing the pair whose
//! filename occurrence is closest to the beatmap's content-hash occurrence(s).
//! We never fall back to "any nearby audio", which previously caused wrong songs.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use walkdir::WalkDir;

use crate::beatmap::parse_osu_file;

use super::{BeatmapEntry, BeatmapSource};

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
    let mut pending: Vec<(BeatmapEntry, String, String, Option<i64>)> = Vec::new();
    let files = store.files_dir();
    if !files.is_dir() {
        return Vec::new();
    }

    let resolver = RealmAudioResolver::load(&store.realm_path()).ok();

    for entry in WalkDir::new(&files).into_iter().filter_map(|e| e.ok()) {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Ok(head) = read_prefix(path, 32) else {
            continue;
        };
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

        pending.push((
            BeatmapEntry {
                artist: map.artist,
                title: map.title,
                version: map.version,
                creator: map.creator,
                key_count: map.key_count,
                overall_difficulty: map.overall_difficulty,
                note_count: map.notes.len(),
                osu_path: path.to_path_buf(),
                audio_path: store.files_dir().join("__missing_audio__"),
                source: BeatmapSource::Lazer,
            },
            hash,
            map.audio_filename,
            map.beatmap_set_id,
        ));
    }

    // Resolve once per beatmap set so difficulties share the same audio.
    let mut set_audio: HashMap<String, PathBuf> = HashMap::new();
    if let Some(resolver) = resolver.as_ref() {
        let mut groups: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, (_, hash, audio_name, set_id)) in pending.iter().enumerate() {
            if is_virtual_audio(audio_name) {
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
            if let Some(path) = resolver.resolve_for_set(store, &hashes, &audio_name) {
                set_audio.insert(key.clone(), path);
            }
        }
    }

    let mut entries = Vec::with_capacity(pending.len());
    for (mut entry, hash, audio_name, set_id) in pending {
        if !is_virtual_audio(&audio_name) {
            let key = set_id
                .map(|id| format!("set:{id}"))
                .unwrap_or_else(|| format!("hash:{hash}"));
            if let Some(path) = set_audio.get(&key) {
                entry.audio_path = path.clone();
            } else if let Some(resolver) = resolver.as_ref() {
                if let Some(path) = resolver.resolve_for_set(store, &[hash.as_str()], &audio_name) {
                    entry.audio_path = path;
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

/// Resolve audio for a lazer `.osu` path using realm heuristics.
pub fn resolve_lazer_audio(
    store: &LazerStore,
    osu_path: &Path,
    audio_filename: &str,
) -> Option<PathBuf> {
    if is_virtual_audio(audio_filename) {
        return None;
    }
    let hash = osu_path.file_name()?.to_str()?;
    let resolver = RealmAudioResolver::load(&store.realm_path()).ok()?;
    resolver.resolve_for_set(store, &[hash], audio_filename)
}

#[derive(Clone)]
struct NameHashPair {
    name: String,
    hash: String,
    name_pos: usize,
}

struct RealmAudioResolver {
    /// (AudioFilename, audio content hash, filename byte offset in realm)
    pairs: Vec<NameHashPair>,
    realm: Vec<u8>,
}

impl RealmAudioResolver {
    fn load(realm_path: &Path) -> io::Result<Self> {
        let realm = fs::read(realm_path)?;
        let files_root = realm_path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join("files");
        let pairs = build_name_hash_pairs(&realm, &files_root);
        Ok(Self { pairs, realm })
    }

    /// Pick audio for a set of osu content hashes that share one AudioFilename.
    fn resolve_for_set(
        &self,
        store: &LazerStore,
        osu_hashes: &[&str],
        audio_filename: &str,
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

        // Prefer filename occurrences near many of this set's osu hashes, then closer ones.
        let mut best: Option<(usize, usize, &str)> = None; // (-count as inv, dist, hash)
        for pair in self.pairs.iter().filter(|p| p.name == audio_filename) {
            let mut near_count = 0usize;
            let mut min_dist = usize::MAX;
            for op in &osu_positions {
                let dist = op.abs_diff(pair.name_pos);
                if dist <= 40_000 {
                    near_count += 1;
                    min_dist = min_dist.min(dist);
                }
            }
            if near_count == 0 {
                continue;
            }
            let rank = (usize::MAX - near_count, min_dist);
            if best
                .as_ref()
                .map(|(c, d, _)| rank < (usize::MAX - *c, *d))
                .unwrap_or(true)
            {
                best = Some((near_count, min_dist, pair.hash.as_str()));
            }
        }

        let hash = best?.2;
        let path = store.path_for_hash(hash);
        path.is_file().then_some(path)
    }
}

fn build_name_hash_pairs(realm: &[u8], files_root: &Path) -> Vec<NameHashPair> {
    let mut pairs = Vec::new();
    const EXTS: &[&[u8]] = &[b".mp3\0", b".ogg\0", b".wav\0", b".flac\0", b".MP3\0", b".OGG\0"];

    for ext in EXTS {
        let mut search_from = 0;
        while let Some(rel) = find_bytes(&realm[search_from..], ext) {
            let end_name = search_from + rel + ext.len() - 1; // NUL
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
                    if let Some(hash) = nearest_audio_hash(realm, files_root, start, end_name + 1) {
                        pairs.push(NameHashPair {
                            name: name.to_string(),
                            hash,
                            name_pos: start,
                        });
                    }
                }
            }
            search_from = ext_start + 1;
        }
    }
    pairs
}

fn nearest_audio_hash(
    realm: &[u8],
    files_root: &Path,
    name_start: usize,
    name_end: usize,
) -> Option<String> {
    for win in [80usize, 200, 500, 1000] {
        let after = &realm[name_end..(name_end + win).min(realm.len())];
        for h in find_hashes(after) {
            if is_audio_file(&hash_path(files_root, &h)) {
                return Some(h);
            }
        }
        let before = &realm[name_start.saturating_sub(win)..name_start];
        for h in find_hashes(before).into_iter().rev() {
            if is_audio_file(&hash_path(files_root, &h)) {
                return Some(h);
            }
        }
    }
    None
}

fn is_virtual_audio(name: &str) -> bool {
    let n = name.trim();
    n.is_empty() || n.eq_ignore_ascii_case("virtual")
}

fn is_lower_hex(b: u8) -> bool {
    matches!(b, b'0'..=b'9' | b'a'..=b'f')
}

/// Extract lowercase SHA-256 hex strings with run-start alignment.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_hashes_lowercase_only_and_aligned() {
        let real = b"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        assert_eq!(real.len(), 64);
        let upper = b"AAAAAAAAAAAAAAAAaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        assert!(find_hashes(upper).is_empty());

        let mut long = Vec::new();
        long.extend_from_slice(b"xx");
        long.extend_from_slice(real);
        long.extend_from_slice(b"bbbbbbbb");
        let found = find_hashes(&long);
        assert_eq!(found, vec![std::str::from_utf8(real).unwrap().to_string()]);
    }

    #[test]
    fn resolve_local_lazer_regret_if_present() {
        let root = crate::library::paths::default_lazer_dir();
        if !root.join("client.realm").is_file() {
            return;
        }
        let store = LazerStore::new(root);
        let resolver = RealmAudioResolver::load(&store.realm_path()).expect("realm");
        let hash = "0e05b392f57cfd4adea5121e7f5a781d7f0dcf9b8f5cf8aced70644a85a7b7f7";
        let path = resolver.resolve_for_set(&store, &[hash], "audio.mp3");
        assert!(
            path.as_ref().is_some_and(|p| p.is_file()),
            "resolve failed: {path:?}"
        );
    }

    #[test]
    fn set_scoped_resolve_is_stable() {
        let root = crate::library::paths::default_lazer_dir();
        if !root.join("client.realm").is_file() {
            return;
        }
        let store = LazerStore::new(root);
        let resolver = RealmAudioResolver::load(&store.realm_path()).expect("realm");
        let a = "95824c1ddd26f503def5a63cd083c2461597f834c8817798af711af7362dcdce";
        let b = "9275d6c9ac2b5088ea31ff97f80802963a92eab487fb2c75270bfbf0fd47ff62";
        let once = resolver.resolve_for_set(&store, &[a, b], "audio.mp3");
        let twice = resolver.resolve_for_set(&store, &[a, b], "audio.mp3");
        assert_eq!(once, twice);
        if let Some(path) = once {
            assert!(path.is_file());
        }
    }
}
