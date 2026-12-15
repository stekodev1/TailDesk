//! Unattended authentication: Argon2id password hashing + SPAKE2 PAKE + rate limiting.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use spake2::{Ed25519Group, Identity, Password, Spake2};

use crate::error::{CryptoError, CryptoResult};

type HmacSha256 = Hmac<Sha256>;

const PAKE_CLIENT_ID: &[u8] = b"taildesk-viewer-v1";
const PAKE_HOST_ID: &[u8] = b"taildesk-host-v1";
const CONFIRM_LABEL_CLIENT: &[u8] = b"taildesk-pake-confirm-client";

/// Hash a password with Argon2id for local storage on the host.
pub fn hash_password(password: &str) -> CryptoResult<String> {
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();
    argon2
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| CryptoError::PasswordHash(e.to_string()))
}

/// Verify a plaintext password against a stored Argon2id PHC string.
pub fn verify_password(password: &str, phc_hash: &str) -> CryptoResult<bool> {
    let parsed =
        PasswordHash::new(phc_hash).map_err(|e| CryptoError::PasswordHash(e.to_string()))?;
    Ok(Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok())
}

/// Client-side SPAKE2 state.
pub struct PakeClient {
    state: Spake2<Ed25519Group>,
    outbound_msg: Vec<u8>,
}

impl PakeClient {
    pub fn start(password: &str) -> Self {
        let (state, outbound_msg) = Spake2::<Ed25519Group>::start_a(
            &Password::new(password.as_bytes()),
            &Identity::new(PAKE_CLIENT_ID),
            &Identity::new(PAKE_HOST_ID),
        );
        Self {
            state,
            outbound_msg,
        }
    }

    pub fn outbound_message(&self) -> &[u8] {
        &self.outbound_msg
    }

    /// Complete the SPAKE2 exchange and produce a confirmation MAC.
    pub fn finish(self, host_msg: &[u8]) -> CryptoResult<(Vec<u8>, Vec<u8>)> {
        let key = self
            .state
            .finish(host_msg)
            .map_err(|e| CryptoError::Pake(format!("{e:?}")))?;
        let confirm = compute_confirm_mac(&key, &self.outbound_msg, host_msg);
        Ok((key, confirm))
    }
}

/// Host-side SPAKE2 state.
pub struct PakeHost {
    state: Spake2<Ed25519Group>,
    outbound_msg: Vec<u8>,
}

impl PakeHost {
    pub fn start(password: &str) -> Self {
        let (state, outbound_msg) = Spake2::<Ed25519Group>::start_b(
            &Password::new(password.as_bytes()),
            &Identity::new(PAKE_CLIENT_ID),
            &Identity::new(PAKE_HOST_ID),
        );
        Self {
            state,
            outbound_msg,
        }
    }

    pub fn outbound_message(&self) -> &[u8] {
        &self.outbound_msg
    }

    /// Finish exchange and verify the client's confirmation MAC in constant time.
    pub fn finish_and_verify(
        self,
        client_msg: &[u8],
        client_confirm: &[u8],
    ) -> CryptoResult<Option<Vec<u8>>> {
        let key = self
            .state
            .finish(client_msg)
            .map_err(|e| CryptoError::Pake(format!("{e:?}")))?;
        let mut mac = HmacSha256::new_from_slice(&key).expect("HMAC accepts any key length");
        mac.update(CONFIRM_LABEL_CLIENT);
        mac.update(client_msg);
        mac.update(&self.outbound_msg);
        if mac.verify_slice(client_confirm).is_ok() {
            Ok(Some(key))
        } else {
            Ok(None)
        }
    }
}

fn compute_confirm_mac(key: &[u8], client_msg: &[u8], host_msg: &[u8]) -> Vec<u8> {
    let mut mac = HmacSha256::new_from_slice(key).expect("HMAC accepts any key length");
    mac.update(CONFIRM_LABEL_CLIENT);
    mac.update(client_msg);
    mac.update(host_msg);
    mac.finalize().into_bytes().to_vec()
}

/// Exponential-backoff rate limiter for authentication attempts (5 failures -> 30s, 60s, 120s...).
#[derive(Debug, Default)]
pub struct AuthRateLimiter {
    entries: HashMap<String, AttemptState>,
}

#[derive(Debug, Clone)]
struct AttemptState {
    failures: u32,
    locked_until: Option<Instant>,
}

pub const MAX_ATTEMPTS_BEFORE_LOCKOUT: u32 = 5;
pub const BASE_LOCKOUT_SECS: u64 = 30;

impl AuthRateLimiter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Check whether `key` (device_id or IP) is currently locked out.
    /// Returns `Some(remaining)` if blocked, `None` if allowed.
    pub fn check_blocked(&self, key: &str, now: Instant) -> Option<Duration> {
        let state = self.entries.get(key)?;
        let until = state.locked_until?;
        if until > now {
            Some(until.duration_since(now))
        } else {
            None
        }
    }

    /// Record a failed attempt. Returns `(attempts_remaining, lockout_duration_if_triggered)`.
    pub fn record_failure(&mut self, key: &str, now: Instant) -> (u32, Option<Duration>) {
        let state = self.entries.entry(key.to_string()).or_insert(AttemptState {
            failures: 0,
            locked_until: None,
        });
        state.failures += 1;
        if state.failures >= MAX_ATTEMPTS_BEFORE_LOCKOUT {
            let exp = (state.failures - MAX_ATTEMPTS_BEFORE_LOCKOUT).min(6);
            let secs = BASE_LOCKOUT_SECS.saturating_mul(1u64 << exp);
            let dur = Duration::from_secs(secs);
            state.locked_until = Some(now + dur);
            (0, Some(dur))
        } else {
            (MAX_ATTEMPTS_BEFORE_LOCKOUT - state.failures, None)
        }
    }

    /// Reset failure counter on successful authentication.
    pub fn record_success(&mut self, key: &str) {
        self.entries.remove(key);
    }
}

/// Section 10.2: Compute an HMAC-SHA256 authentication proof bound to both peers' DTLS/TLS
/// fingerprints and the session ID, preventing any signaling-server MITM from swapping SDP/certs.
pub fn compute_fingerprint_bound_auth(
    derived_key: &[u8],
    nonce: &[u8],
    fp_a: &str,
    fp_b: &str,
    session_id: &str,
) -> Vec<u8> {
    let mut mac = HmacSha256::new_from_slice(derived_key).expect("HMAC accepts any key length");
    mac.update(b"taildesk-auth-v1:");
    mac.update(nonce);
    mac.update(b"|");
    mac.update(fp_a.as_bytes());
    mac.update(b"|");
    mac.update(fp_b.as_bytes());
    mac.update(b"|");
    mac.update(session_id.as_bytes());
    mac.finalize().into_bytes().to_vec()
}

/// Constant-time verification of a fingerprint-bound HMAC proof (Section 10.2).
pub fn verify_fingerprint_bound_auth(
    derived_key: &[u8],
    nonce: &[u8],
    fp_a: &str,
    fp_b: &str,
    session_id: &str,
    proof: &[u8],
) -> bool {
    let mut mac = HmacSha256::new_from_slice(derived_key).expect("HMAC accepts any key length");
    mac.update(b"taildesk-auth-v1:");
    mac.update(nonce);
    mac.update(b"|");
    mac.update(fp_a.as_bytes());
    mac.update(b"|");
    mac.update(fp_b.as_bytes());
    mac.update(b"|");
    mac.update(session_id.as_bytes());
    mac.verify_slice(proof).is_ok()
}

/// Section 10.4: Derive a 6-character human verification code (e.g. `7F3-A91`) from
/// `SHA-256(fp_a || fp_b)` (order-independent) so both peers see the exact same code.
pub fn compute_verification_code(fp_a: &str, fp_b: &str) -> String {
    use sha2::{Digest, Sha256};
    let (first, second) = if fp_a <= fp_b {
        (fp_a, fp_b)
    } else {
        (fp_b, fp_a)
    };
    let mut h = Sha256::new();
    h.update(first.as_bytes());
    h.update(b"||");
    h.update(second.as_bytes());
    let digest = h.finalize();
    let hex = format!("{:02X}{:02X}{:02X}", digest[0], digest[1], digest[2]);
    format!("{}-{}", &hex[0..3], &hex[3..6])
}
