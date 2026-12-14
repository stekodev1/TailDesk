//! Ed25519 device identity, 9-digit ID, fingerprint, and X.509 cert generation.

use std::path::Path;

use ed25519_dalek::pkcs8::EncodePrivateKey;
use ed25519_dalek::{SigningKey, VerifyingKey};
use rand::rngs::OsRng;
use rcgen::{CertificateParams, DnType, KeyPair};
use sha2::{Digest, Sha256};

use crate::error::{CryptoError, CryptoResult};

#[derive(Clone)]
pub struct DeviceIdentity {
    signing_key: SigningKey,
}

impl DeviceIdentity {
    /// Generate a fresh random Ed25519 identity.
    pub fn generate() -> Self {
        let signing_key = SigningKey::generate(&mut OsRng);
        Self { signing_key }
    }

    /// Reconstruct from 32-byte Ed25519 secret seed.
    pub fn from_seed(seed: [u8; 32]) -> Self {
        Self {
            signing_key: SigningKey::from_bytes(&seed),
        }
    }

    /// Load identity from `path`, or generate and persist a new one if absent.
    pub fn load_or_create(path: &Path) -> CryptoResult<Self> {
        if path.exists() {
            let raw = std::fs::read(path)?;
            if raw.len() != 32 {
                return Err(CryptoError::InvalidKeyLength(raw.len()));
            }
            let mut seed = [0u8; 32];
            seed.copy_from_slice(&raw);
            return Ok(Self::from_seed(seed));
        }

        let id = Self::generate();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, id.signing_key.to_bytes())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
        }
        Ok(id)
    }

    pub fn verifying_key(&self) -> VerifyingKey {
        self.signing_key.verifying_key()
    }

    pub fn public_key_bytes(&self) -> [u8; 32] {
        self.signing_key.verifying_key().to_bytes()
    }

    /// Deterministic 9-digit numeric ID derived from `SHA-256(pubkey)` (e.g. `482913077`).
    pub fn device_id(&self) -> String {
        device_id_from_pubkey(&self.public_key_bytes())
    }

    /// Display-formatted 9-digit ID (`482 913 077`).
    pub fn formatted_device_id(&self) -> String {
        format_device_id(&self.device_id())
    }

    /// Human-verifiable fingerprint (`XXXX-XXXX-XXXX-XXXX`) derived from `SHA-256(pubkey)`.
    pub fn fingerprint(&self) -> String {
        fingerprint_from_pubkey(&self.public_key_bytes())
    }

    /// Generate a self-signed X.509 certificate (DER) and PKCS#8 private key (DER)
    /// bound to this Ed25519 identity for QUIC TLS 1.3.
    pub fn generate_self_signed_cert(&self) -> CryptoResult<(Vec<u8>, Vec<u8>)> {
        let pkcs8 = self
            .signing_key
            .to_pkcs8_der()
            .map_err(|e| CryptoError::CertGen(e.to_string()))?;
        let pkcs8_bytes = pkcs8.as_bytes().to_vec();
        let key_pair = KeyPair::from_pkcs8_der_and_sign_algo(
            &pkcs8_bytes.as_slice().into(),
            &rcgen::PKCS_ED25519,
        )
        .map_err(|e| CryptoError::CertGen(e.to_string()))?;

        let mut params = CertificateParams::new(vec![
            "taildesk.local".to_string(),
            self.device_id(),
            "localhost".to_string(),
        ])
        .map_err(|e| CryptoError::CertGen(e.to_string()))?;
        params
            .distinguished_name
            .push(DnType::CommonName, format!("TailDesk {}", self.device_id()));

        let cert = params
            .self_signed(&key_pair)
            .map_err(|e| CryptoError::CertGen(e.to_string()))?;

        Ok((cert.der().to_vec(), pkcs8_bytes))
    }
}

/// Derive a stable 9-digit ID in range `100_000_000..=999_999_999` from an Ed25519 public key.
pub fn device_id_from_pubkey(pubkey: &[u8; 32]) -> String {
    let digest = Sha256::digest(pubkey);
    let n = u64::from_be_bytes([
        digest[0], digest[1], digest[2], digest[3], digest[4], digest[5], digest[6], digest[7],
    ]);
    let nine_digits = 100_000_000 + (n % 900_000_000);
    format!("{nine_digits:09}")
}

/// Format a 9-digit ID as `XXX XXX XXX`.
pub fn format_device_id(id: &str) -> String {
    let digits: String = id.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() == 9 {
        format!("{} {} {}", &digits[0..3], &digits[3..6], &digits[6..9])
    } else {
        digits
    }
}

/// Derive a `XXXX-XXXX-XXXX-XXXX` uppercase hex fingerprint from a 32-byte public key or cert DER.
pub fn fingerprint_from_bytes(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    format!(
        "{:02X}{:02X}-{:02X}{:02X}-{:02X}{:02X}-{:02X}{:02X}",
        digest[0], digest[1], digest[2], digest[3], digest[4], digest[5], digest[6], digest[7]
    )
}

pub fn fingerprint_from_pubkey(pubkey: &[u8; 32]) -> String {
    fingerprint_from_bytes(pubkey)
}
