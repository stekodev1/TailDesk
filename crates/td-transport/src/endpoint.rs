//! QUIC server and client endpoints tuned for Tailscale (MTU 1280) and LAN (PMTUD 1452).

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use quinn::congestion::BbrConfig;
use quinn::{Endpoint, MtuDiscoveryConfig, TransportConfig, VarInt};
use td_common::brand::{ALPN_PROBE, ALPN_SESSION};
use td_crypto::DeviceIdentity;

use crate::error::TransportResult;
use crate::tls::{build_client_tls_config, build_server_tls_config, FingerprintPolicy};

/// Low-latency QUIC transport configuration per Section 8.1.
pub fn build_transport_config() -> TransportConfig {
    let mut cfg = TransportConfig::default();
    cfg.initial_mtu(1200);
    let mut mtu_disc = MtuDiscoveryConfig::default();
    mtu_disc.upper_bound(1452);
    cfg.mtu_discovery_config(Some(mtu_disc));
    cfg.keep_alive_interval(Some(Duration::from_secs(1)));
    cfg.max_idle_timeout(Some(
        Duration::from_secs(10)
            .try_into()
            .expect("valid idle timeout"),
    ));
    cfg.congestion_controller_factory(Arc::new(BbrConfig::default()));
    cfg.datagram_receive_buffer_size(Some(4 * 1024 * 1024));
    cfg.datagram_send_buffer_size(4 * 1024 * 1024);
    cfg.max_concurrent_bidi_streams(VarInt::from_u32(64));
    cfg.max_concurrent_uni_streams(VarInt::from_u32(64));
    cfg
}

pub struct QuicServer {
    endpoint: Endpoint,
    cert_fingerprint: String,
}

impl QuicServer {
    pub fn bind(bind_addr: SocketAddr, identity: &DeviceIdentity) -> TransportResult<Self> {
        let (mut server_cfg, cert_fingerprint) =
            build_server_tls_config(identity, &[ALPN_SESSION, ALPN_PROBE])?;
        server_cfg.transport_config(Arc::new(build_transport_config()));

        let endpoint = Endpoint::server(server_cfg, bind_addr)?;
        Ok(Self {
            endpoint,
            cert_fingerprint,
        })
    }

    pub fn local_addr(&self) -> TransportResult<SocketAddr> {
        Ok(self.endpoint.local_addr()?)
    }

    pub fn cert_fingerprint(&self) -> &str {
        &self.cert_fingerprint
    }

    pub async fn accept(&self) -> Option<quinn::Incoming> {
        self.endpoint.accept().await
    }

    pub fn close(&self) {
        self.endpoint.close(VarInt::from_u32(0), b"shutdown");
    }
}

pub struct QuicClient {
    endpoint: Endpoint,
}

impl QuicClient {
    pub fn new(bind_addr: SocketAddr) -> TransportResult<Self> {
        let endpoint = Endpoint::client(bind_addr)?;
        Ok(Self { endpoint })
    }

    pub async fn connect(
        &self,
        remote: SocketAddr,
        policy: FingerprintPolicy,
    ) -> TransportResult<quinn::Connection> {
        self.connect_with_alpn(remote, policy, ALPN_SESSION).await
    }

    pub async fn connect_with_alpn(
        &self,
        remote: SocketAddr,
        policy: FingerprintPolicy,
        alpn: &[u8],
    ) -> TransportResult<quinn::Connection> {
        let mut client_cfg = build_client_tls_config(policy, &[alpn])?;
        client_cfg.transport_config(Arc::new(build_transport_config()));
        let connecting = self
            .endpoint
            .connect_with(client_cfg, remote, "taildesk.local")?;
        let conn = connecting.await?;
        Ok(conn)
    }

    pub fn close(&self) {
        self.endpoint.close(VarInt::from_u32(0), b"shutdown");
    }
}
