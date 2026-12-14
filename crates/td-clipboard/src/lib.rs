//! Bidirectional clipboard sync (text, PNG images, file lists) with loop-prevention hashing (Tasks 6.1 & 6.2).

use sha2::{Digest, Sha256};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ClipboardError {
    #[error("Clipboard permission denied")]
    PermissionDenied,

    #[error("Clipboard backend error: {0}")]
    Backend(String),
}

pub type ClipboardResult<T> = Result<T, ClipboardError>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipboardPayload {
    Text(String),
    ImagePng(Vec<u8>),
    FilePaths(Vec<String>),
}

impl ClipboardPayload {
    pub fn content_hash(&self) -> [u8; 32] {
        let mut h = Sha256::new();
        match self {
            Self::Text(s) => {
                h.update([0x01]);
                h.update(s.as_bytes());
            }
            Self::ImagePng(b) => {
                h.update([0x02]);
                h.update(b);
            }
            Self::FilePaths(paths) => {
                h.update([0x03]);
                for p in paths {
                    h.update(p.as_bytes());
                    h.update([0x00]);
                }
            }
        }
        h.finalize().into()
    }
}

pub trait ClipboardBackend: Send {
    fn read(&mut self) -> ClipboardResult<Option<ClipboardPayload>>;
    fn write(&mut self, payload: &ClipboardPayload) -> ClipboardResult<()>;
}

/// Synchronizer that enforces session permission and prevents ping-pong loops via SHA-256 content hashes.
pub struct ClipboardSync<B: ClipboardBackend> {
    backend: B,
    allowed: bool,
    last_hash: Option<[u8; 32]>,
}

impl<B: ClipboardBackend> ClipboardSync<B> {
    pub fn new(backend: B, allowed: bool) -> Self {
        Self {
            backend,
            allowed,
            last_hash: None,
        }
    }

    pub fn set_allowed(&mut self, allowed: bool) {
        self.allowed = allowed;
    }

    /// Poll local clipboard; returns `Some(payload)` only if allowed and changed since last sync.
    pub fn poll_local_change(&mut self) -> ClipboardResult<Option<ClipboardPayload>> {
        if !self.allowed {
            return Ok(None);
        }
        let Some(payload) = self.backend.read()? else {
            return Ok(None);
        };
        let hash = payload.content_hash();
        if self.last_hash == Some(hash) {
            return Ok(None);
        }
        self.last_hash = Some(hash);
        Ok(Some(payload))
    }

    /// Apply a remote clipboard update locally (recording its hash so `poll_local_change` won't echo it back).
    pub fn apply_remote(&mut self, payload: &ClipboardPayload) -> ClipboardResult<()> {
        if !self.allowed {
            return Err(ClipboardError::PermissionDenied);
        }
        let hash = payload.content_hash();
        if self.last_hash == Some(hash) {
            return Ok(());
        }
        self.backend.write(payload)?;
        self.last_hash = Some(hash);
        Ok(())
    }
}

/// Parse/format Linux `text/uri-list` for file clipboard interop (Task 6.2).
pub fn encode_uri_list(paths: &[String]) -> String {
    paths
        .iter()
        .map(|p| format!("file://{p}"))
        .collect::<Vec<_>>()
        .join("\r\n")
}

pub fn decode_uri_list(raw: &str) -> Vec<String> {
    raw.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| l.strip_prefix("file://").unwrap_or(l).to_string())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockClipboard(Option<ClipboardPayload>);

    impl ClipboardBackend for MockClipboard {
        fn read(&mut self) -> ClipboardResult<Option<ClipboardPayload>> {
            Ok(self.0.clone())
        }
        fn write(&mut self, payload: &ClipboardPayload) -> ClipboardResult<()> {
            self.0 = Some(payload.clone());
            Ok(())
        }
    }

    #[test]
    fn bidirectional_sync_deduplicates_and_respects_permission() {
        let mut host = ClipboardSync::new(MockClipboard::default(), true);
        let mut viewer = ClipboardSync::new(MockClipboard::default(), true);

        // Host copies text -> synced to viewer
        host.backend.0 = Some(ClipboardPayload::Text("Hola TailDesk".into()));
        let outbound = host.poll_local_change().unwrap().expect("change");
        viewer.apply_remote(&outbound).unwrap();

        // Viewer polling immediately after applying remote must NOT echo it back
        assert!(viewer.poll_local_change().unwrap().is_none());

        // Viewer copies PNG image -> synced to host
        let png = ClipboardPayload::ImagePng(vec![0x89, b'P', b'N', b'G', 1, 2, 3]);
        viewer.backend.0 = Some(png.clone());
        let img_out = viewer.poll_local_change().unwrap().expect("img");
        host.apply_remote(&img_out).unwrap();
        assert_eq!(host.backend.0, Some(png));

        // Revoking permission blocks remote apply
        host.set_allowed(false);
        assert!(host
            .apply_remote(&ClipboardPayload::Text("blocked".into()))
            .is_err());
    }

    #[test]
    fn file_uri_list_roundtrip() {
        let paths = vec!["/tmp/a.txt".into(), "/tmp/b.png".into()];
        let encoded = encode_uri_list(&paths);
        assert_eq!(decode_uri_list(&encoded), paths);
    }
}
