//! Self-signed Ed25519 TLS 1.3 configuration with fingerprint pinning for QUIC.

use std::sync::Arc;

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime};
use rustls::{CertificateError, DigitallySignedStruct, Error as TlsError, SignatureScheme};
use td_crypto::{fingerprint_from_bytes, DeviceIdentity};

use crate::error::TransportResult;

/// Compute the `XXXX-XXXX-XXXX-XXXX` fingerprint of a DER-encoded X.509 certificate.
pub fn cert_fingerprint(cert_der: &[u8]) -> String {
    fingerprint_from_bytes(cert_der)
}

/// Extract the peer's leaf certificate fingerprint from an established `quinn::Connection`.
pub fn peer_cert_fingerprint(conn: &quinn::Connection) -> Option<String> {
    let identity = conn.peer_identity()?;
    let certs = identity.downcast::<Vec<CertificateDer<'static>>>().ok()?;
    certs.first().map(|c| cert_fingerprint(c.as_ref()))
}

/// Policy for verifying a remote peer's self-signed certificate.
#[derive(Debug, Clone)]
pub enum FingerprintPolicy {
    /// Accept any valid self-signed cert (TOFU initial discovery / handshake; caller checks fingerprint afterwards).
    AcceptAny,
    /// Require exact match against a pinned `XXXX-XXXX-XXXX-XXXX` fingerprint.
    RequirePinned(String),
}

#[derive(Debug)]
struct FingerprintCertVerifier {
    policy: FingerprintPolicy,
    supported: rustls::crypto::WebPkiSupportedAlgorithms,
}

#[allow(deprecated)]
fn ring_provider() -> rustls::crypto::CryptoProvider {
    rustls::crypto::ring::default_provider()
}

impl FingerprintCertVerifier {
    fn new(policy: FingerprintPolicy) -> Self {
        let provider = ring_provider();
        Self {
            policy,
            supported: provider.signature_verification_algorithms,
        }
    }
}

impl ServerCertVerifier for FingerprintCertVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, TlsError> {
        if let FingerprintPolicy::RequirePinned(expected) = &self.policy {
            let actual = cert_fingerprint(end_entity.as_ref());
            if actual != *expected {
                return Err(TlsError::InvalidCertificate(
                    CertificateError::ApplicationVerificationFailure,
                ));
            }
        }
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.supported)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.supported)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.supported.supported_schemes()
    }
}

pub fn build_server_tls_config(
    identity: &DeviceIdentity,
    alpns: &[&[u8]],
) -> TransportResult<(quinn::ServerConfig, String)> {
    let (cert_der, key_der) = identity.generate_self_signed_cert()?;
    let fp = cert_fingerprint(&cert_der);

    let certs = vec![CertificateDer::from(cert_der)];
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key_der));

    let provider = Arc::new(ring_provider());
    let mut server_crypto = rustls::ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .with_no_client_auth()
        .with_single_cert(certs, key)?;
    server_crypto.alpn_protocols = alpns.iter().map(|a| a.to_vec()).collect();

    let quic_crypto = quinn::crypto::rustls::QuicServerConfig::try_from(server_crypto)
        .map_err(|e| TlsError::General(e.to_string()))?;

    let server_config = quinn::ServerConfig::with_crypto(Arc::new(quic_crypto));
    Ok((server_config, fp))
}

pub fn build_client_tls_config(
    policy: FingerprintPolicy,
    alpns: &[&[u8]],
) -> TransportResult<quinn::ClientConfig> {
    let provider = Arc::new(ring_provider());
    let mut client_crypto = rustls::ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(FingerprintCertVerifier::new(policy)))
        .with_no_client_auth();
    client_crypto.alpn_protocols = alpns.iter().map(|a| a.to_vec()).collect();

    let quic_crypto = quinn::crypto::rustls::QuicClientConfig::try_from(client_crypto)
        .map_err(|e| TlsError::General(e.to_string()))?;
    Ok(quinn::ClientConfig::new(Arc::new(quic_crypto)))
}
