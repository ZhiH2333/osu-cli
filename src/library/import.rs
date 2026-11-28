//! Import `.osz` archives into the local library.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use thiserror::Error;
use uuid::Uuid;
use zip::ZipArchive;

use super::paths::library_dir;

#[derive(Debug, Error)]
pub enum ImportError {
    #[error("io error: {0}")]
    Io(#[from] io::Error),
    #[error("zip error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("not an .osz file: {0}")]
    NotOsz(PathBuf),
    #[error("archive contains no .osu files")]
    NoOsu,
}

/// Unpack an `.osz` into the app library and return the destination folder.
pub fn import_osz(osz_path: &Path) -> Result<PathBuf, ImportError> {
    if osz_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("osz"))
        != Some(true)
    {
        return Err(ImportError::NotOsz(osz_path.to_path_buf()));
    }

    let lib = library_dir()?;
    fs::create_dir_all(&lib)?;

    let stem = osz_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("map");
    let dest = lib.join(format!("{stem}-{}", &Uuid::new_v4().to_string()[..8]));
    fs::create_dir_all(&dest)?;

    let file = File::open(osz_path)?;
    let mut archive = ZipArchive::new(file)?;
    let mut saw_osu = false;

    for i in 0..archive.len() {
        let mut file = archive.by_index(i)?;
        let name = file
            .enclosed_name()
            .ok_or_else(|| ImportError::Io(io::Error::new(io::ErrorKind::InvalidData, "bad zip path")))?
            .to_path_buf();

        // Flatten nested folders: keep basename only for safety, but preserve relative path when safe.
        let out_path = dest.join(&name);
        if file.is_dir() {
            fs::create_dir_all(&out_path)?;
            continue;
        }
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent)?;
        }
        if name
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("osu"))
            == Some(true)
        {
            saw_osu = true;
        }
        let mut outfile = File::create(&out_path)?;
        io::copy(&mut file, &mut outfile)?;
    }

    if !saw_osu {
        let _ = fs::remove_dir_all(&dest);
        return Err(ImportError::NoOsu);
    }

    Ok(dest)
}
