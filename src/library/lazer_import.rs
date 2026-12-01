//! Materialise osu!(lazer) mania/standard sets into classic folders under `library/Lazer/`.
//!
//! Reads set/file lists via `lazer-realm-audio export-sets`, then hard-links
//! (copy fallback) blobs from the hashed `files/` store.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use thiserror::Error;

use super::lazer::{run_realm_tool_args, LazerStore};
use super::paths::library_lazer_dir;

#[derive(Debug, Error)]
pub enum LazerImportError {
    #[error("io error: {0}")]
    Io(#[from] io::Error),
    #[error("lazer data dir not found: {0}")]
    MissingLazer(PathBuf),
    #[error("client.realm not found in {0}")]
    MissingRealm(PathBuf),
    #[error("lazer-realm-audio tool missing or failed (build tools/lazer-realm-audio)")]
    ToolFailed,
    #[error("invalid export-sets JSON: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone, Default)]
pub struct LazerImportStats {
    pub imported: usize,
    pub skipped: usize,
    pub files_linked: usize,
    pub files_copied: usize,
    pub missing: usize,
    pub errors: usize,
}

#[derive(Debug, Deserialize)]
struct ExportSet {
    folder: String,
    files: Vec<ExportFile>,
}

#[derive(Debug, Deserialize)]
struct ExportFile {
    hash: String,
    filename: String,
}

/// Resolve the real lazer data root (honours `storage.ini` FullPath when present).
pub fn resolve_lazer_data_dir(configured: &Path) -> PathBuf {
    let storage = configured.join("storage.ini");
    if let Ok(text) = fs::read_to_string(&storage) {
        for line in text.lines() {
            let line = line.trim();
            if let Some(rest) = line.strip_prefix("FullPath") {
                let value = rest
                    .trim_start_matches(|c: char| c == '=' || c.is_whitespace())
                    .trim();
                if !value.is_empty() {
                    let p = PathBuf::from(value);
                    if p.is_dir() {
                        return p;
                    }
                }
            }
        }
    }
    configured.to_path_buf()
}

/// Copy mania + standard sets from lazer hashed storage into `library/Lazer/`.
///
/// Existing destination folders are skipped. `on_progress` receives short status lines.
pub fn import_lazer_maps(
    lazer_dir: &Path,
    force_copy: bool,
    mut on_progress: impl FnMut(&str),
) -> Result<LazerImportStats, LazerImportError> {
    let root = resolve_lazer_data_dir(lazer_dir);
    if !root.is_dir() {
        return Err(LazerImportError::MissingLazer(root));
    }
    let realm_src = root.join("client.realm");
    if !realm_src.is_file() {
        return Err(LazerImportError::MissingRealm(root));
    }

    let dest_root = library_lazer_dir()?;
    let store = LazerStore::new(root.clone());

    on_progress("reading client.realm…");
    let sets = load_export_sets(&realm_src)?;
    on_progress(&format!("found {} mania/standard set(s)", sets.len()));

    let mut stats = LazerImportStats::default();
    for (i, set) in sets.iter().enumerate() {
        let dest = dest_root.join(&set.folder);
        if dest.is_dir() {
            stats.skipped += 1;
            continue;
        }

        on_progress(&format!(
            "[{}/{}] {}",
            i + 1,
            sets.len(),
            set.folder
        ));

        if let Err(e) = materialise_set(&store, set, &dest, force_copy, &mut stats) {
            stats.errors += 1;
            on_progress(&format!("error {}: {e}", set.folder));
            let _ = fs::remove_dir_all(&dest);
            continue;
        }
        stats.imported += 1;
    }

    Ok(stats)
}

fn load_export_sets(realm_src: &Path) -> Result<Vec<ExportSet>, LazerImportError> {
    let tmp = std::env::temp_dir().join(format!(
        "mania-cli-realm-export-{}.copy",
        std::process::id()
    ));
    fs::copy(realm_src, &tmp)?;
    let output = run_realm_tool_args(&tmp, &["export-sets"]);
    let _ = fs::remove_file(&tmp);
    let output = output.ok_or(LazerImportError::ToolFailed)?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        if !err.trim().is_empty() {
            return Err(LazerImportError::Io(io::Error::other(err.trim())));
        }
        return Err(LazerImportError::ToolFailed);
    }
    Ok(serde_json::from_slice(&output.stdout)?)
}

fn materialise_set(
    store: &LazerStore,
    set: &ExportSet,
    dest: &Path,
    force_copy: bool,
    stats: &mut LazerImportStats,
) -> Result<(), LazerImportError> {
    fs::create_dir_all(dest)?;
    let mut linked_any = false;
    for file in &set.files {
        let src = store.path_for_hash(&file.hash);
        if !src.is_file() {
            stats.missing += 1;
            continue;
        }
        let dst = dest.join(&file.filename);
        if dst.exists() {
            linked_any = true;
            continue;
        }
        match link_or_copy(&src, &dst, force_copy)? {
            LinkResult::Linked => stats.files_linked += 1,
            LinkResult::Copied => stats.files_copied += 1,
        }
        linked_any = true;
    }
    if !linked_any {
        let _ = fs::remove_dir_all(dest);
        return Err(LazerImportError::Io(io::Error::other(
            "no files could be linked",
        )));
    }
    Ok(())
}

enum LinkResult {
    Linked,
    Copied,
}

fn link_or_copy(src: &Path, dst: &Path, force_copy: bool) -> io::Result<LinkResult> {
    if force_copy {
        fs::copy(src, dst)?;
        return Ok(LinkResult::Copied);
    }
    match fs::hard_link(src, dst) {
        Ok(()) => Ok(LinkResult::Linked),
        Err(_) => {
            fs::copy(src, dst)?;
            Ok(LinkResult::Copied)
        }
    }
}
