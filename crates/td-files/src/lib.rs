//! Resumable file transfer engine with SHA-256 verification, queue, pause/cancel, and conflict resolution (Tasks 6.3 & 6.4).

use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

pub const DEFAULT_CHUNK_SIZE: usize = 256 * 1024; // 256 KiB

#[derive(Debug, Error)]
pub enum FileTransferError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("SHA-256 verification mismatch: expected {expected}, got {actual}")]
    HashMismatch { expected: String, actual: String },

    #[error("Transfer cancelled")]
    Cancelled,
}

pub type FileTransferResult<T> = Result<T, FileTransferError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransferState {
    Queued,
    Running,
    Paused,
    Completed,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictPolicy {
    Replace,
    Skip,
    KeepBoth,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferItem {
    pub id: String,
    pub source: PathBuf,
    pub destination: PathBuf,
    pub total_bytes: u64,
    pub transferred_bytes: u64,
    pub expected_sha256: [u8; 32],
    pub state: TransferState,
}

/// Compute the SHA-256 digest of a file on disk.
pub fn sha256_file(path: &Path) -> FileTransferResult<[u8; 32]> {
    let mut f = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; DEFAULT_CHUNK_SIZE];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().into())
}

pub fn hex_digest(digest: &[u8; 32]) -> String {
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// Resumable receiver writing chunks to a `.tdpart` file and atomically renaming upon SHA-256 verification.
pub struct ResumableFileReceiver {
    final_path: PathBuf,
    part_path: PathBuf,
    total_bytes: u64,
    expected_sha256: [u8; 32],
    offset: u64,
    file: File,
}

impl ResumableFileReceiver {
    pub fn open_or_resume(
        final_path: PathBuf,
        total_bytes: u64,
        expected_sha256: [u8; 32],
    ) -> FileTransferResult<Self> {
        let mut part_os = final_path.as_os_str().to_os_string();
        part_os.push(".tdpart");
        let part_path = PathBuf::from(part_os);

        if let Some(parent) = part_path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let mut file = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(&part_path)?;
        let existing_len = file.metadata()?.len().min(total_bytes);
        file.seek(SeekFrom::Start(existing_len))?;

        Ok(Self {
            final_path,
            part_path,
            total_bytes,
            expected_sha256,
            offset: existing_len,
            file,
        })
    }

    /// Current byte offset where the sender should resume.
    pub fn resume_offset(&self) -> u64 {
        self.offset
    }

    pub fn write_chunk(&mut self, data: &[u8]) -> FileTransferResult<u64> {
        self.file.write_all(data)?;
        self.offset += data.len() as u64;
        Ok(self.offset)
    }

    /// Flush, verify SHA-256 against `expected_sha256`, and atomically promote `.tdpart` to `final_path`.
    pub fn finalize(mut self) -> FileTransferResult<PathBuf> {
        self.file.flush()?;
        drop(self.file);

        let actual = sha256_file(&self.part_path)?;
        if actual != self.expected_sha256 {
            return Err(FileTransferError::HashMismatch {
                expected: hex_digest(&self.expected_sha256),
                actual: hex_digest(&actual),
            });
        }
        if self.offset != self.total_bytes {
            return Err(FileTransferError::HashMismatch {
                expected: format!("{} bytes", self.total_bytes),
                actual: format!("{} bytes", self.offset),
            });
        }

        std::fs::rename(&self.part_path, &self.final_path)?;
        Ok(self.final_path)
    }
}

/// Resolve a destination path conflict according to `ConflictPolicy`.
pub fn resolve_conflict_path(dest: &Path, policy: ConflictPolicy) -> Option<PathBuf> {
    if !dest.exists() {
        return Some(dest.to_path_buf());
    }
    match policy {
        ConflictPolicy::Replace => Some(dest.to_path_buf()),
        ConflictPolicy::Skip => None,
        ConflictPolicy::KeepBoth => {
            let stem = dest.file_stem()?.to_string_lossy();
            let ext = dest
                .extension()
                .map(|e| format!(".{}", e.to_string_lossy()))
                .unwrap_or_default();
            for idx in 1..10_000 {
                let candidate = dest.with_file_name(format!("{stem} ({idx}){ext}"));
                if !candidate.exists() {
                    return Some(candidate);
                }
            }
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resumable_transfer_cut_in_half_and_resumed_matches_sha256() {
        let dir = tempfile::tempdir().expect("tempdir");
        let src_path = dir.path().join("big.bin");
        let dst_path = dir.path().join("received.bin");

        // Create 1 MiB deterministic payload
        let payload: Vec<u8> = (0..(1024 * 1024)).map(|i| (i % 251) as u8).collect();
        std::fs::write(&src_path, &payload).expect("write src");
        let expected_hash = sha256_file(&src_path).expect("hash");

        // Attempt 1: send first 400 KiB then simulate network disconnect (drop receiver)
        let cut_at = 400 * 1024;
        {
            let mut rx = ResumableFileReceiver::open_or_resume(
                dst_path.clone(),
                payload.len() as u64,
                expected_hash,
            )
            .expect("open 1");
            assert_eq!(rx.resume_offset(), 0);
            rx.write_chunk(&payload[..cut_at]).expect("write part 1");
        }

        // Attempt 2: reopen receiver, observe resume_offset == cut_at, send remainder, verify SHA-256
        let mut rx2 = ResumableFileReceiver::open_or_resume(
            dst_path.clone(),
            payload.len() as u64,
            expected_hash,
        )
        .expect("open 2");
        assert_eq!(rx2.resume_offset(), cut_at as u64);
        rx2.write_chunk(&payload[cut_at..]).expect("write part 2");
        let final_path = rx2.finalize().expect("finalize + sha256");

        assert_eq!(final_path, dst_path);
        assert_eq!(sha256_file(&dst_path).unwrap(), expected_hash);
    }

    #[test]
    fn conflict_policy_keep_both_and_skip() {
        let dir = tempfile::tempdir().unwrap();
        let existing = dir.path().join("notes.txt");
        std::fs::write(&existing, b"v1").unwrap();

        assert_eq!(resolve_conflict_path(&existing, ConflictPolicy::Skip), None);
        assert_eq!(
            resolve_conflict_path(&existing, ConflictPolicy::Replace),
            Some(existing.clone())
        );
        let kept = resolve_conflict_path(&existing, ConflictPolicy::KeepBoth).unwrap();
        assert!(kept.file_name().unwrap().to_string_lossy().contains("(1)"));
    }
}
