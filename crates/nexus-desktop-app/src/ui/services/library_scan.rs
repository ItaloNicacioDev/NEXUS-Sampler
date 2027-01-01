//! Background library folder scanning.
//!
//! The "+" button picks a folder with `rfd::FileDialog::pick_folder`; this
//! service scans it on a background thread (never blocking the UI or audio
//! threads), reporting progress and results through a channel.

use crate::ui::services::cover_find::find_best_cover;
use crate::ui::services::library_manager::SUPPORTED_EXTENSIONS;
use crossbeam_channel::{Receiver, Sender};
use std::path::{Path, PathBuf};
use std::thread;

/// A background scan job in progress.
#[derive(Debug, Clone)]
pub struct ScanJob {
    pub dir: PathBuf,
    pub files_found: usize,
}

/// Messages sent from the scanner thread to the UI.
#[derive(Debug, Clone)]
pub enum ScanMessage {
    /// Progress update with the number of compatible files found so far.
    Progress { dir: PathBuf, files_found: usize },
    /// Scan finished: compatible files + cover found in the folder root.
    Completed {
        dir: PathBuf,
        instrument_paths: Vec<PathBuf>,
        cover: Option<PathBuf>,
    },
    /// Scan failed with an error message.
    Failed { dir: PathBuf, error: String },
}

/// Service that owns the background library scan thread.
#[derive(Default)]
pub struct LibraryScanService {
    pub active: Option<ScanJob>,
    rx: Option<Receiver<ScanMessage>>,
}

impl LibraryScanService {
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether a scan is currently running.
    pub fn is_active(&self) -> bool {
        self.active.is_some()
    }

    /// Start scanning `dir` in the background.
    ///
    /// Returns false if a scan is already running (only one scan at a time).
    pub fn start(&mut self, dir: PathBuf) -> bool {
        if self.is_active() {
            return false;
        }
        let (tx, rx) = crossbeam_channel::unbounded::<ScanMessage>();
        self.rx = Some(rx);
        self.active = Some(ScanJob {
            dir: dir.clone(),
            files_found: 0,
        });

        thread::spawn(move || {
            let _ = tx.send(ScanMessage::Progress {
                dir: dir.clone(),
                files_found: 0,
            });

            let mut paths = Vec::new();
            let mut found = 0usize;
            walk_dir(&dir, &tx, &mut found, &mut paths);

            let cover = find_best_cover(&dir);
            let _ = tx.send(ScanMessage::Completed {
                dir,
                instrument_paths: paths,
                cover,
            });
        });

        true
    }

    /// Drain all pending messages from the scanner thread.
    ///
    /// Terminal messages (`Completed`/`Failed`) clear the active job.
    pub fn poll(&mut self) -> Vec<ScanMessage> {
        let rx = match &self.rx {
            Some(rx) => rx,
            None => return Vec::new(),
        };
        let mut out = Vec::new();
        while let Ok(msg) = rx.try_recv() {
            if let ScanMessage::Progress { files_found, .. } = &msg {
                if let Some(job) = &mut self.active {
                    job.files_found = *files_found;
                }
            }
            let done = matches!(
                msg,
                ScanMessage::Completed { .. } | ScanMessage::Failed { .. }
            );
            out.push(msg);
            if done {
                self.active = None;
            }
        }
        out
    }
}

/// Recursively collect supported instrument files under `dir`.
///
/// Progress is reported every 16 files so the UI can show a live counter.
fn walk_dir(dir: &Path, tx: &Sender<ScanMessage>, found: &mut usize, paths: &mut Vec<PathBuf>) {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(err) => {
            // Unreadable folders are skipped; the root failure surfaces as a
            // Completed scan with zero files (warning on the UI side).
            let _ = err;
            return;
        }
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk_dir(&path, tx, found, paths);
        } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            if SUPPORTED_EXTENSIONS.contains(&ext.to_lowercase().as_str()) {
                paths.push(path);
                *found += 1;
                if *found % 16 == 0 {
                    let _ = tx.send(ScanMessage::Progress {
                        dir: dir.to_path_buf(),
                        files_found: *found,
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_service_starts_idle() {
        let mut service = LibraryScanService::new();
        assert!(!service.is_active());
        assert!(service.poll().is_empty());
    }

    #[test]
    fn scan_service_polls_completed_on_empty_temp_dir() {
        let temp_dir = std::env::temp_dir().join("nexus_scan_test_empty");
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir).unwrap();

        let mut service = LibraryScanService::new();
        assert!(service.start(temp_dir.clone()));
        assert!(service.is_active());

        // Second start must be rejected while active
        assert!(!service.start(temp_dir.clone()));

        let mut completed = false;
        for _ in 0..200 {
            for msg in service.poll() {
                if matches!(msg, ScanMessage::Completed { .. }) {
                    completed = true;
                }
            }
            if !service.is_active() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(completed);
        assert!(!service.is_active());

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn scan_service_finds_supported_files_recursively() {
        let temp_dir = std::env::temp_dir().join("nexus_scan_test_files");
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(temp_dir.join("sub")).unwrap();
        std::fs::write(temp_dir.join("a.wav"), b"fake").unwrap();
        std::fs::write(temp_dir.join("sub").join("b.sfz"), b"<region>").unwrap();
        std::fs::write(temp_dir.join("ignored.txt"), b"nope").unwrap();

        let mut service = LibraryScanService::new();
        service.start(temp_dir.clone());

        let mut total = 0usize;
        for _ in 0..200 {
            for msg in service.poll() {
                if let ScanMessage::Completed {
                    instrument_paths, ..
                } = msg
                {
                    total = instrument_paths.len();
                }
            }
            if !service.is_active() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(total, 2);

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
