//! Cryptographic primitives for TailDesk: Ed25519 identity, TOFU pinning, Argon2id, SPAKE2, and rate limiting.

pub mod auth;
pub mod error;
pub mod identity;
pub mod trust;

pub use auth::{
    compute_fingerprint_bound_auth, compute_verification_code, hash_password,
    verify_fingerprint_bound_auth, verify_password, AuthRateLimiter, PakeClient, PakeHost,
};
pub use error::{CryptoError, CryptoResult};
pub use identity::{
    device_id_from_pubkey, fingerprint_from_bytes, fingerprint_from_pubkey, format_device_id,
    DeviceIdentity,
};
pub use trust::{TrustDecision, TrustStore, TrustedPeer};

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn identity_is_stable_across_restarts() {
        let dir = tempfile::tempdir().expect("tempdir");
        let key_path = dir.path().join("identity.key");

        let id1 = DeviceIdentity::load_or_create(&key_path).expect("create");
        let id2 = DeviceIdentity::load_or_create(&key_path).expect("reload");

        assert_eq!(id1.device_id(), id2.device_id());
        assert_eq!(id1.device_id().len(), 9);
        assert_eq!(id1.formatted_device_id().len(), 11); // XXX XXX XXX
        assert_eq!(id1.fingerprint(), id2.fingerprint());
        assert_eq!(id1.fingerprint().len(), 19); // XXXX-XXXX-XXXX-XXXX

        let (cert, key) = id1.generate_self_signed_cert().expect("cert");
        assert!(!cert.is_empty());
        assert!(!key.is_empty());
    }

    #[test]
    fn tofu_pinning_detects_first_seen_trusted_and_mismatch() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store_path = dir.path().join("trusted.json");
        let mut store = TrustStore::load_or_default(&store_path).expect("load");

        let id = DeviceIdentity::generate();
        let dev_id = id.device_id();
        let fp = id.fingerprint();

        assert_eq!(
            store.check(&dev_id, &fp),
            TrustDecision::FirstSeen {
                fingerprint: fp.clone()
            }
        );

        store.pin(&dev_id, "PC-Casa", &fp, 1700000000);
        store.save(&store_path).expect("save");

        let reloaded = TrustStore::load_or_default(&store_path).expect("reload");
        assert_eq!(reloaded.check(&dev_id, &fp), TrustDecision::Trusted);

        let imposter = DeviceIdentity::generate();
        assert_eq!(
            reloaded.check(&dev_id, &imposter.fingerprint()),
            TrustDecision::Mismatch {
                expected_fingerprint: fp,
                actual_fingerprint: imposter.fingerprint(),
            }
        );
    }

    #[test]
    fn spake2_good_and_bad_password() {
        let client = PakeClient::start("correct-horse-battery");
        let host = PakeHost::start("correct-horse-battery");
        let c_msg = client.outbound_message().to_vec();
        let h_msg = host.outbound_message().to_vec();

        let (c_key, confirm) = client.finish(&h_msg).expect("client finish");
        let h_key = host
            .finish_and_verify(&c_msg, &confirm)
            .expect("host finish")
            .expect("should verify");
        assert_eq!(c_key, h_key);

        // Wrong password fails confirmation
        let bad_client = PakeClient::start("wrong-password");
        let host2 = PakeHost::start("correct-horse-battery");
        let c_msg2 = bad_client.outbound_message().to_vec();
        let h_msg2 = host2.outbound_message().to_vec();
        let (_k, bad_confirm) = bad_client.finish(&h_msg2).expect("client finish");
        let res = host2
            .finish_and_verify(&c_msg2, &bad_confirm)
            .expect("host finish");
        assert!(res.is_none());
    }

    #[test]
    fn argon2_hash_and_verify() {
        let hash = hash_password("super-secret-pass").expect("hash");
        assert!(verify_password("super-secret-pass", &hash).expect("verify"));
        assert!(!verify_password("nope", &hash).expect("verify wrong"));
    }

    #[test]
    fn rate_limiter_locks_after_five_failures_with_exponential_backoff() {
        let mut rl = AuthRateLimiter::new();
        let t0 = Instant::now();
        for i in 1..=4 {
            let (rem, lock) = rl.record_failure("peer-1", t0);
            assert_eq!(rem, 5 - i);
            assert!(lock.is_none());
        }
        let (rem, lock5) = rl.record_failure("peer-1", t0);
        assert_eq!(rem, 0);
        assert_eq!(lock5, Some(Duration::from_secs(30)));
        assert!(rl
            .check_blocked("peer-1", t0 + Duration::from_secs(10))
            .is_some());
        assert!(rl
            .check_blocked("peer-1", t0 + Duration::from_secs(31))
            .is_none());

        // 6th failure -> 60s
        let (_, lock6) = rl.record_failure("peer-1", t0 + Duration::from_secs(31));
        assert_eq!(lock6, Some(Duration::from_secs(60)));

        // Success clears lockout
        rl.record_success("peer-1");
        assert!(rl
            .check_blocked("peer-1", t0 + Duration::from_secs(32))
            .is_none());
    }

    #[test]
    fn fingerprint_bound_auth_rejects_mitm_tampering_and_verification_code_matches() {
        let key = b"derived-argon2id-key-32-bytes!!!";
        let nonce = b"random-session-nonce-16";
        let fp_a = "7F3A-91C2-0B44-E6D1";
        let fp_b = "11AA-22BB-33CC-44DD";
        let sid = "sess-42";

        let proof = compute_fingerprint_bound_auth(key, nonce, fp_a, fp_b, sid);
        assert!(verify_fingerprint_bound_auth(
            key, nonce, fp_a, fp_b, sid, &proof
        ));

        // MITM swapping peer fingerprint MUST fail verification
        assert!(!verify_fingerprint_bound_auth(
            key,
            nonce,
            fp_a,
            "DEAD-BEEF-0000-1111",
            sid,
            &proof
        ));

        // Section 10.4 6-char verification code is identical on both peers
        let code_ab = compute_verification_code(fp_a, fp_b);
        let code_ba = compute_verification_code(fp_b, fp_a);
        assert_eq!(code_ab, code_ba);
        assert_eq!(code_ab.len(), 7); // XXX-XXX
    }
}
