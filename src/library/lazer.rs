//! Discover mania beatmaps in osu!(lazer) hashed storage and resolve audio.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use walkdir::WalkDir;

use crate::beatmap::{parse_osu_file, parse_osu_str, Beatmap};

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
    let mut entries = Vec::new();
    let files = store.files_dir();
    if !files.is_dir() {
        return entries;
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
        let audio_path = if is_virtual_audio(&map.audio_filename) {
            store.files_dir().join("__missing_audio__")
        } else {
            resolver
                .as_ref()
                .and_then(|r| r.resolve(store, &hash, &map.audio_filename))
                .unwrap_or_else(|| store.files_dir().join("__missing_audio__"))
        };

        entries.push(BeatmapEntry {
            artist: map.artist,
            title: map.title,
            version: map.version,
            creator: map.creator,
            key_count: map.key_count,
            overall_difficulty: map.overall_difficulty,
            note_count: map.notes.len(),
            osu_path: path.to_path_buf(),
            audio_path,
            source: BeatmapSource::Lazer,
        });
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
    let hash = osu_path.file_name()?.to_str()?;
    let resolver = RealmAudioResolver::load(&store.realm_path()).ok()?;
    resolver.resolve(store, hash, audio_filename)
}

/// Load a beatmap from lazer and attach a resolved audio path when possible.
pub fn load_lazer_beatmap(store: &LazerStore, osu_path: &Path) -> io::Result<(Beatmap, Option<PathBuf>)> {
    let content = fs::read_to_string(osu_path)?;
    let mut map = parse_osu_str(&content).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    map.path = Some(osu_path.to_path_buf());
    let audio = resolve_lazer_audio(store, osu_path, &map.audio_filename);
    Ok((map, audio))
}

struct RealmAudioResolver {
    /// filename → candidate audio content hashes
    by_name: HashMap<String, HashSet<String>>,
    realm: Vec<u8>,
}

impl RealmAudioResolver {
    fn load(realm_path: &Path) -> io::Result<Self> {
        let realm = fs::read(realm_path)?;
        let files_root = realm_path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join("files");
        let by_name = build_filename_index(&realm, &files_root);
        Ok(Self { by_name, realm })
    }

    fn resolve(&self, store: &LazerStore, osu_hash: &str, audio_filename: &str) -> Option<PathBuf> {
        let idx = find_bytes(&self.realm, osu_hash.as_bytes())?;
        // Prefer a tight window first (fewer wrong-set collisions), then widen.
        for window in [5_000usize, 20_000usize] {
            if let Some(path) = self.resolve_in_window(store, idx, window, audio_filename) {
                return Some(path);
            }
        }
        // Last resort: unique global filename mapping.
        let named = self.by_name.get(audio_filename)?;
        if named.len() == 1 {
            let h = named.iter().next()?;
            let path = store.path_for_hash(h);
            if path.is_file() {
                return Some(path);
            }
        }
        None
    }

    fn resolve_in_window(
        &self,
        store: &LazerStore,
        idx: usize,
        window: usize,
        audio_filename: &str,
    ) -> Option<PathBuf> {
        let start = idx.saturating_sub(window);
        let end = (idx + window).min(self.realm.len());
        let slice = &self.realm[start..end];

        let near: HashSet<String> = find_hashes(slice)
            .into_iter()
            .filter(|h| is_audio_file(&store.path_for_hash(h)))
            .collect();
        if near.is_empty() {
            return None;
        }

        let named = self
            .by_name
            .get(audio_filename)
            .cloned()
            .unwrap_or_default();
        let inter: Vec<String> = near.intersection(&named).cloned().collect();
        if let Some(h) = inter.first() {
            return Some(store.path_for_hash(h));
        }
        if near.len() == 1 {
            let h = near.iter().next()?;
            return Some(store.path_for_hash(h));
        }

        // Prefer hash appearing shortly after the audio filename in the window.
        if let Some(rel) = find_bytes(slice, audio_filename.as_bytes()) {
            let after = &slice[rel..rel.saturating_add(400).min(slice.len())];
            for h in find_hashes(after) {
                if near.contains(&h) {
                    return Some(store.path_for_hash(&h));
                }
            }
        }

        // Stable pick: closest hash position to the osu hash inside the window.
        let local_osu = idx - start;
        let mut best: Option<(usize, String)> = None;
        for h in &near {
            if let Some(pos) = find_bytes(slice, h.as_bytes()) {
                let dist = pos.abs_diff(local_osu);
                if best.as_ref().map(|(d, _)| dist < *d).unwrap_or(true) {
                    best = Some((dist, h.clone()));
                }
            }
        }
        best.map(|(_, h)| store.path_for_hash(&h))
    }
}

fn build_filename_index(realm: &[u8], files_root: &Path) -> HashMap<String, HashSet<String>> {
    let mut map: HashMap<String, HashSet<String>> = HashMap::new();
    const EXTS: &[&[u8]] = &[b".mp3\0", b".ogg\0", b".wav\0", b".flac\0", b".MP3\0", b".OGG\0"];

    for ext in EXTS {
        let mut search_from = 0;
        while let Some(rel) = find_bytes(&realm[search_from..], ext) {
            let end_name = search_from + rel + ext.len() - 1; // points at NUL
            let ext_start = search_from + rel;
            // Walk back for start of printable filename.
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
                    let after = &realm[end_name + 1..(end_name + 1 + 400).min(realm.len())];
                    for h in find_hashes(after) {
                        if is_audio_file(&hash_path(files_root, &h)) {
                            map.entry(name.to_string()).or_default().insert(h);
                            break;
                        }
                    }
                    let before = &realm[start.saturating_sub(400)..start];
                    for h in find_hashes(before).into_iter().rev() {
                        if is_audio_file(&hash_path(files_root, &h)) {
                            map.entry(name.to_string()).or_default().insert(h);
                            break;
                        }
                    }
                }
            }
            search_from = ext_start + 1;
        }
    }
    map
}

fn is_virtual_audio(name: &str) -> bool {
    let n = name.trim();
    n.is_empty() || n.eq_ignore_ascii_case("virtual")
}

fn is_lower_hex(b: u8) -> bool {
    matches!(b, b'0'..=b'9' | b'a'..=b'f')
}

/// Extract lowercase SHA-256 hex strings.
///
/// Only `[0-9a-f]{64}` (not uppercase). Accepting `A-F` shifts match alignment in
/// binary Realm blobs and yields non-existent "hashes", which made audio resolve fail.
fn find_hashes(data: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + 64 <= data.len() {
        if data[i..i + 64].iter().copied().all(is_lower_hex) {
            // Prefer maximal run alignment: if previous byte is also hex, this is a
            // mid-run slice; skip so we match like regex findall from run starts.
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
        // Uppercase must not match.
        let upper = b"AAAAAAAAAAAAAAAAaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        assert!(find_hashes(upper).is_empty());

        // Longer run: only aligned 64-chunks from the start of the run.
        let mut long = Vec::new();
        long.extend_from_slice(b"xx");
        long.extend_from_slice(real);
        long.extend_from_slice(b"bbbbbbbb"); // 8 more hex, not a full hash
        let found = find_hashes(&long);
        assert_eq!(found, vec![std::str::from_utf8(real).unwrap().to_string()]);
    }

    #[test]
    fn find_hashes_skips_mid_run_false_start() {
        // 70 hex chars: should yield only the first 64, not a shifted window.
        let mut run = vec![b'a'; 70];
        run.insert(0, b'!');
        let found = find_hashes(&run);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].len(), 64);
        assert!(found[0].chars().all(|c| c == 'a'));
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
        let path = resolver.resolve(&store, hash, "audio.mp3");
        assert!(
            path.as_ref().is_some_and(|p| p.is_file()),
            "resolve failed: {path:?}"
        );
    }
}
