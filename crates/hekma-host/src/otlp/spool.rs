//! Optional bounded on-disk ring-spool for OTLP batches (Phase 4A / PR 4.3).
//!
//! When an operator enables `--otlp-spool-dir <DIR>`, failed OTLP batches are
//! persisted as numbered JSON files inside `<DIR>` (capped at
//! [`DEFAULT_SPOOL_MAX_BYTES`] = 16 MiB, evicting oldest files when full) and
//! replayed in FIFO order once the collector recovers — including across host
//! restarts.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Default on-disk ring-spool size ceiling (16 MiB).
pub const DEFAULT_SPOOL_MAX_BYTES: u64 = 16 * 1024 * 1024;

/// Bounded FIFO on-disk ring-spool for undelivered OTLP JSON payloads.
#[derive(Debug)]
pub struct DiskSpool {
    dir: PathBuf,
    max_bytes: u64,
    seq: AtomicU64,
}

impl DiskSpool {
    /// Open or create a ring-spool directory bounded to `max_bytes`.
    /// Removes any orphaned `*.json.tmp` files left behind by a prior crash.
    pub fn open(dir: PathBuf, max_bytes: u64) -> std::io::Result<Self> {
        std::fs::create_dir_all(&dir)?;
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.ends_with(".json.tmp"))
                {
                    let _ = std::fs::remove_file(&path);
                }
            }
        }
        let next_seq = list_entries(&dir)
            .iter()
            .filter_map(|p| parse_seq(p))
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        Ok(Self {
            dir,
            max_bytes: max_bytes.max(1024),
            seq: AtomicU64::new(next_seq),
        })
    }

    /// Persist one failed OTLP payload durably (write + `sync_all` + atomic
    /// rename) and evict oldest spooled files if total size exceeds `max_bytes`.
    pub fn push(&self, payload: &str) -> std::io::Result<()> {
        use std::io::Write;
        let bytes = payload.as_bytes();
        if (bytes.len() as u64) > self.max_bytes {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!(
                    "OTLP batch ({} bytes) exceeds disk spool cap ({} bytes)",
                    bytes.len(),
                    self.max_bytes
                ),
            ));
        }
        let id = self.seq.fetch_add(1, Ordering::Relaxed);
        let tmp = self.dir.join(format!("{id:020}.json.tmp"));
        let dst = self.dir.join(format!("{id:020}.json"));
        {
            let mut file = std::fs::File::create(&tmp)?;
            file.write_all(bytes)?;
            file.sync_all()?;
        }
        std::fs::rename(&tmp, &dst)?;
        self.enforce_cap();
        Ok(())
    }

    /// Return up to `limit` oldest pending spooled `(path, payload)` entries.
    pub fn peek(&self, limit: usize) -> Vec<(PathBuf, String)> {
        let mut out = Vec::new();
        for path in list_entries(&self.dir).into_iter().take(limit) {
            if let Ok(text) = std::fs::read_to_string(&path) {
                out.push((path, text));
            }
        }
        out
    }

    /// Delete one spooled file after successful delivery.
    pub fn ack(&self, path: &Path) {
        let _ = std::fs::remove_file(path);
    }

    /// Current total size in bytes of pending spooled files.
    pub fn pending_bytes(&self) -> u64 {
        list_entries(&self.dir)
            .iter()
            .filter_map(|p| std::fs::metadata(p).ok().map(|m| m.len()))
            .sum()
    }

    fn enforce_cap(&self) {
        let entries = list_entries(&self.dir);
        let mut total: u64 = entries
            .iter()
            .filter_map(|p| std::fs::metadata(p).ok().map(|m| m.len()))
            .sum();
        for path in entries {
            if total <= self.max_bytes {
                break;
            }
            let len = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            if std::fs::remove_file(&path).is_ok() {
                total = total.saturating_sub(len);
            }
        }
    }
}

fn parse_seq(path: &Path) -> Option<u64> {
    let name = path.file_name()?.to_str()?;
    let stem = name.strip_suffix(".json")?;
    stem.parse::<u64>().ok()
}

fn list_entries(dir: &Path) -> Vec<PathBuf> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<(u64, PathBuf)> = read
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let seq = parse_seq(&path)?;
            Some((seq, path))
        })
        .collect();
    files.sort_by_key(|(seq, _)| *seq);
    files.into_iter().map(|(_, p)| p).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disk_spool_persists_fifo_replays_across_reopen_and_evicts_oldest_over_cap() {
        let dir = tempfile::tempdir().unwrap();
        let spool = DiskSpool::open(dir.path().to_path_buf(), 1024).unwrap();
        spool.push(&"a".repeat(400)).unwrap();
        spool.push(&"b".repeat(400)).unwrap();
        spool.push(&"c".repeat(400)).unwrap(); // total 1200 > 1024 => evicts "a"

        // Reopen simulates host restart.
        let reopened = DiskSpool::open(dir.path().to_path_buf(), 1024).unwrap();
        assert!(reopened.pending_bytes() <= 1024);
        let pending = reopened.peek(10);
        assert_eq!(pending.len(), 2);
        assert!(pending[0].1.starts_with('b'));
        assert!(pending[1].1.starts_with('c'));

        reopened.ack(&pending[0].0);
        assert_eq!(reopened.peek(10).len(), 1);

        // AI-55 M4: oversized payloads return an error rather than silently succeeding,
        // and orphaned `.json.tmp` files are cleaned up on open().
        let err = reopened.push(&"x".repeat(2048)).unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidInput);
        let orphan = dir.path().join("00000000000000009999.json.tmp");
        std::fs::write(&orphan, "partial").unwrap();
        let _cleaned = DiskSpool::open(dir.path().to_path_buf(), 1024).unwrap();
        assert!(!orphan.exists());
    }
}
