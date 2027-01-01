//! Pure core state and queue logic for the local mini music player.
//!
//! No external crates, no background scanning, and zero persistent disk writes for playback position.
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Synthetic app identifier used for the built-in local mini music player.
pub const LOCAL_PLAYER_APP: &str = "windrift:local-player";

/// Audio extensions supported out of the box by Windows 11 Media Foundation.
pub const AUDIO_EXTS: &[&str] = &["mp3", "wav", "flac", "m4a", "aac", "wma", "ogg", "opus", "alac", "aiff", "aif"];

/// How long a paused local playback session keeps audio handles alive before releasing them.
pub const IDLE_RELEASE_SECS: u64 = 20;

/// Returns whether `path` has a supported audio file extension (case-insensitive).
pub fn is_audio_file(path: &str) -> bool {
    let name = path.rsplit(['\\', '/']).next().unwrap_or(path);
    let Some((_, ext)) = name.rsplit_once('.') else { return false };
    AUDIO_EXTS.iter().any(|e| ext.eq_ignore_ascii_case(e))
}

/// Returns true if any input is a supported audio file, or a directory containing
/// at least one audio file directly at its top level (shallow scan only).
pub fn has_audio_input(paths: &[String]) -> bool {
    paths.iter().any(|p| {
        if is_audio_file(p) {
            return true;
        }
        let path = Path::new(p);
        path.is_dir() && std::fs::read_dir(path).ok().is_some_and(|entries| entries.flatten().any(|e| e.file_type().is_ok_and(|t| t.is_file()) && is_audio_file(&e.file_name().to_string_lossy())))
    })
}

/// Collects supported audio files from files and top-level directories (1 level only,
/// never deep recursion so sleeping HDDs are not spun up unnecessarily).
/// Entries from directories are sorted case-insensitively by file name.
pub fn collect_audio_paths(inputs: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for p in inputs {
        if p.is_dir() {
            let mut dir_files: Vec<PathBuf> = std::fs::read_dir(p)
                .into_iter()
                .flatten()
                .flatten()
                .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
                .map(|e| e.path())
                .filter(|f| f.file_name().is_some_and(|n| is_audio_file(&n.to_string_lossy())))
                .collect();
            dir_files.sort_by_cached_key(|f| f.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default());
            out.extend(dir_files);
        } else if p.file_name().is_some_and(|n| is_audio_file(&n.to_string_lossy())) && p.is_file() {
            out.push(p.clone());
        }
    }
    out
}

/// In-memory playback queue for local audio files.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Queue {
    pub items: Vec<PathBuf>,
    pub index: usize,
}

impl Queue {
    pub fn load(&mut self, paths: Vec<PathBuf>, start: usize) {
        self.items = paths;
        self.index = if self.items.is_empty() { 0 } else { start.min(self.items.len() - 1) };
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn current(&self) -> Option<&Path> {
        self.items.get(self.index).map(PathBuf::as_path)
    }

    pub fn can_prev(&self) -> bool {
        !self.items.is_empty() && self.index > 0
    }

    pub fn can_next(&self) -> bool {
        self.index + 1 < self.items.len()
    }

    pub fn prev(&mut self) -> Option<&Path> {
        if !self.can_prev() {
            return None;
        }
        self.index -= 1;
        self.current()
    }

    pub fn advance(&mut self) -> Option<&Path> {
        if !self.can_next() {
            return None;
        }
        self.index += 1;
        self.current()
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.index = 0;
    }
}

/// Coalesces rapid seek requests while scrubbing the progress slider.
#[derive(Clone, Debug, Default)]
pub struct ScrubGate {
    last_sent: Option<Instant>,
}

impl ScrubGate {
    pub const MIN_GAP: Duration = Duration::from_millis(60);

    /// Returns `true` when a seek should be dispatched now (always true when `final_seek`).
    pub fn allow(&mut self, now: Instant, final_seek: bool) -> bool {
        if final_seek {
            self.last_sent = Some(now);
            return true;
        }
        if self.last_sent.is_none_or(|t| now.saturating_duration_since(t) >= Self::MIN_GAP) {
            self.last_sent = Some(now);
            true
        } else {
            false
        }
    }

    pub fn reset(&mut self) {
        self.last_sent = None;
    }
}

/// Returns whether a paused playback session should release audio/MediaFoundation handles.
pub fn should_release_idle(paused_since: Option<Instant>, now: Instant, timeout: Duration) -> bool {
    paused_since.is_some_and(|at| now.saturating_duration_since(at) >= timeout)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_supported_audio_extensions_case_insensitively() {
        for ok in [r"C:\Music\song.mp3", "a.FLAC", "/tmp/x.WaV", "track.m4a", "voice.ogg", "clip.OPUS", "old.wma", "sound.aac", "hi.alac", "rec.aiff", "rec.aif"] {
            assert!(is_audio_file(ok), "{ok}");
        }
        for bad in ["song.txt", "movie.mp4", "cover.png", "noext", r"C:\Music.mp3\notes.pdf", ""] {
            assert!(!is_audio_file(bad), "{bad}");
        }
    }

    #[test]
    fn collects_audio_files_shallowly_without_recursing() {
        let dir = std::env::temp_dir().join(format!("windrift-audio-collect-{}", std::process::id()));
        let sub = dir.join("nested");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(dir.join("b.mp3"), b"").unwrap();
        std::fs::write(dir.join("A.flac"), b"").unwrap();
        std::fs::write(dir.join("readme.txt"), b"").unwrap();
        std::fs::write(sub.join("deep.wav"), b"").unwrap();

        assert!(has_audio_input(&[dir.to_string_lossy().into_owned()]));
        assert!(!has_audio_input(&[dir.join("readme.txt").to_string_lossy().into_owned()]));
        assert!(has_audio_input(&[sub.to_string_lossy().into_owned()]));
        let collected = collect_audio_paths(std::slice::from_ref(&dir));
        let names: Vec<_> = collected.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["A.flac", "b.mp3"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn queue_navigates_within_bounds() {
        let mut q = Queue::default();
        assert!(q.is_empty() && !q.can_prev() && !q.can_next() && q.current().is_none());
        let items = ["a.mp3", "b.flac", "c.wav"].into_iter().map(PathBuf::from).collect();
        q.load(items, 5);
        assert_eq!(q.index, 2, "start index is clamped");
        assert_eq!(q.current(), Some(Path::new("c.wav")));
        assert!(q.can_prev() && !q.can_next());
        assert_eq!(q.advance(), None);
        assert_eq!(q.prev(), Some(Path::new("b.flac")));
        assert!(q.can_prev() && q.can_next());
        assert_eq!(q.prev(), Some(Path::new("a.mp3")));
        assert!(!q.can_prev() && q.can_next());
        assert_eq!(q.prev(), None);
        assert_eq!(q.advance(), Some(Path::new("b.flac")));
        assert_eq!(q.advance(), Some(Path::new("c.wav")));
        assert_eq!(q.advance(), None, "must stop after the last track without looping");
        assert_eq!(q.current(), Some(Path::new("c.wav")));
        q.clear();
        assert!(q.is_empty() && q.index == 0);
    }

    #[test]
    fn scrub_gate_throttles_drag_but_allows_final_seek() {
        let mut g = ScrubGate::default();
        let t0 = Instant::now();
        assert!(g.allow(t0, false));
        assert!(!g.allow(t0 + Duration::from_millis(20), false));
        assert!(g.allow(t0 + Duration::from_millis(25), true));
        assert!(!g.allow(t0 + Duration::from_millis(60), false));
        assert!(g.allow(t0 + Duration::from_millis(86), false));
        g.reset();
        assert!(g.allow(t0, false));
    }

    #[test]
    fn idle_release_respects_timeout() {
        let t0 = Instant::now();
        let timeout = Duration::from_secs(IDLE_RELEASE_SECS);
        assert!(!should_release_idle(None, t0 + timeout, timeout));
        assert!(!should_release_idle(Some(t0), t0 + Duration::from_secs(IDLE_RELEASE_SECS - 1), timeout));
        assert!(should_release_idle(Some(t0), t0 + timeout, timeout));
    }
}
