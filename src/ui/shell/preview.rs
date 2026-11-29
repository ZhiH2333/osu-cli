//! Song-select preview player (silent on failure).

use std::path::{Path, PathBuf};

use crate::audio::AudioPlayer;

pub struct PreviewPlayer {
    player: Option<AudioPlayer>,
    current: Option<PathBuf>,
}

impl Default for PreviewPlayer {
    fn default() -> Self {
        Self {
            player: None,
            current: None,
        }
    }
}

impl PreviewPlayer {
    pub fn stop(&mut self) {
        if let Some(p) = self.player.take() {
            p.stop();
        }
        self.current = None;
    }

    /// Start (or restart) preview for `path` at `preview_ms` (`<0` → 0).
    pub fn play(&mut self, path: &Path, preview_ms: i32, volume: f32) {
        if !path.is_file() {
            self.stop();
            return;
        }
        if self.current.as_deref() == Some(path) {
            return;
        }
        self.stop();
        let Ok(player) = AudioPlayer::open(path, 0) else {
            return;
        };
        let seek_ms = preview_ms.max(0);
        let _ = player.seek_chart_ms(seek_ms, 0);
        player.set_volume((volume * 0.55).clamp(0.0, 1.0));
        player.play();
        self.current = Some(path.to_path_buf());
        self.player = Some(player);
    }
}
