//! TOFU (Trust On First Use) + fingerprint pinning store.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::CryptoResult;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrustedPeer {
    pub device_id: String,
    pub device_name: String,
    pub fingerprint: String,
    pub first_seen_unix: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrustDecision {
    Trusted,
    FirstSeen {
        fingerprint: String,
    },
    Mismatch {
        expected_fingerprint: String,
        actual_fingerprint: String,
    },
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TrustStore {
    peers: BTreeMap<String, TrustedPeer>,
}

impl TrustStore {
    pub fn load_or_default(path: &Path) -> CryptoResult<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = std::fs::read_to_string(path)?;
        Ok(serde_json::from_str(&raw)?)
    }

    pub fn save(&self, path: &Path) -> CryptoResult<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let encoded = serde_json::to_string_pretty(self)?;
        std::fs::write(path, encoded)?;
        Ok(())
    }

    /// Check whether `device_id` matches the pinned fingerprint.
    pub fn check(&self, device_id: &str, actual_fingerprint: &str) -> TrustDecision {
        match self.peers.get(device_id) {
            None => TrustDecision::FirstSeen {
                fingerprint: actual_fingerprint.to_string(),
            },
            Some(entry) if entry.fingerprint == actual_fingerprint => TrustDecision::Trusted,
            Some(entry) => TrustDecision::Mismatch {
                expected_fingerprint: entry.fingerprint.clone(),
                actual_fingerprint: actual_fingerprint.to_string(),
            },
        }
    }

    /// Pin (or replace) the trusted fingerprint for a device.
    pub fn pin(
        &mut self,
        device_id: impl Into<String>,
        device_name: impl Into<String>,
        fingerprint: impl Into<String>,
        now_unix: u64,
    ) {
        let device_id = device_id.into();
        self.peers.insert(
            device_id.clone(),
            TrustedPeer {
                device_id,
                device_name: device_name.into(),
                fingerprint: fingerprint.into(),
                first_seen_unix: now_unix,
            },
        );
    }

    pub fn revoke(&mut self, device_id: &str) -> bool {
        self.peers.remove(device_id).is_some()
    }

    pub fn list(&self) -> Vec<&TrustedPeer> {
        self.peers.values().collect()
    }
}
