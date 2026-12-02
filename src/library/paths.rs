//! App data paths.

use std::fs;
use std::io;
use std::path::PathBuf;

const APP_DIR: &str = "osu-cli";
const LEGACY_APP_DIR: &str = "mania-cli";

pub fn data_dir() -> Result<PathBuf, io::Error> {
    let base = dirs::data_dir().ok_or_else(|| {
        io::Error::new(io::ErrorKind::NotFound, "could not resolve data directory")
    })?;
    let dir = base.join(APP_DIR);
    if !dir.exists() {
        let legacy = base.join(LEGACY_APP_DIR);
        if legacy.exists() {
            // One-time migrate from the old app folder name.
            let _ = fs::rename(&legacy, &dir);
        }
    }
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

pub fn library_dir() -> Result<PathBuf, io::Error> {
    let dir = data_dir()?.join("library");
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Classic-layout copies of lazer mania/standard sets (`library/Lazer/<set>/`).
pub fn library_lazer_dir() -> Result<PathBuf, io::Error> {
    let dir = library_dir()?.join("Lazer");
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

pub fn config_path() -> Result<PathBuf, io::Error> {
    Ok(data_dir()?.join("config.json"))
}

pub fn default_lazer_dir() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Library/Application Support/osu")
}
