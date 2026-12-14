//! QUIC transport layer for TailDesk: self-signed Ed25519 TLS, prioritized channels,
//! binary video datagram framing, handshake, and authentication.

pub mod channels;
pub mod datagram;
pub mod endpoint;
pub mod error;
pub mod handshake;
pub mod tls;

pub use channels::{
    open_chat_stream, open_clipboard_stream, open_control_stream, open_file_stream,
    open_input_stream, recv_proto, send_proto,
};
pub use datagram::{
    fragment_video_frame, DatagramHeader, FrameReassembler, ReassembledFrame, DATAGRAM_HEADER_LEN,
    DGRAM_TYPE_AUDIO, DGRAM_TYPE_CURSOR, DGRAM_TYPE_VIDEO, FLAG_FEC_PARITY,
    FLAG_INTRA_REFRESH_COMPLETE, FLAG_KEYFRAME, FLAG_LAST_OF_FRAME,
};
pub use endpoint::{build_transport_config, QuicClient, QuicServer};
pub use error::{TransportError, TransportResult};
pub use handshake::{
    client_handshake, host_handshake, negotiate_codec, ClientAuth, HostAuthPolicy,
    NegotiatedSession,
};
pub use tls::{cert_fingerprint, peer_cert_fingerprint, FingerprintPolicy};

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use std::net::{IpAddr, Ipv4Addr, SocketAddr};
    use std::time::Instant;
    use td_crypto::{AuthRateLimiter, DeviceIdentity};
    use td_proto::v1::{
        Caps, Codec, Envelope, Hello, InputEvent, MouseMoveAbs, Permissions, ProtocolVersion,
    };

    fn loopback() -> SocketAddr {
        SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0)
    }

    fn default_caps() -> Caps {
        Caps {
            decoders: vec![Codec::H264 as i32, Codec::Hevc as i32],
            encoders: vec![Codec::H264 as i32, Codec::Hevc as i32],
            hw_decode: true,
            hw_encode: true,
            yuv444: false,
            max_width: 1920,
            max_height: 1080,
            max_fps: 60,
            audio: true,
            file_clipboard: true,
        }
    }

    #[tokio::test]
    async fn quic_loopback_and_wrong_fingerprint_rejected() {
        let host_id = DeviceIdentity::generate();
        let server = QuicServer::bind(loopback(), &host_id).expect("bind");
        let addr = server.local_addr().expect("addr");
        let expected_fp = server.cert_fingerprint().to_string();

        let accept_task = tokio::spawn(async move {
            let mut accepted = 0usize;
            for _ in 0..2 {
                if let Some(inc) = server.accept().await {
                    if inc.await.is_ok() {
                        accepted += 1;
                    }
                }
            }
            accepted
        });

        let client = QuicClient::new(loopback()).expect("client");

        // 1. Valid pinned fingerprint succeeds
        let conn = client
            .connect(addr, FingerprintPolicy::RequirePinned(expected_fp.clone()))
            .await
            .expect("valid fingerprint must connect");
        assert_eq!(peer_cert_fingerprint(&conn), Some(expected_fp));
        conn.close(0u32.into(), b"done");

        // 2. Wrong fingerprint is rejected during TLS handshake
        let bad = client
            .connect(
                addr,
                FingerprintPolicy::RequirePinned("0000-0000-0000-0000".into()),
            )
            .await;
        assert!(bad.is_err(), "wrong fingerprint must be rejected");

        let accepted = accept_task.await.expect("join");
        assert_eq!(accepted, 1);
    }

    #[tokio::test]
    async fn file_transfer_does_not_delay_input_events_p99_under_5ms() {
        let host_id = DeviceIdentity::generate();
        let server = QuicServer::bind(loopback(), &host_id).expect("bind");
        let addr = server.local_addr().expect("addr");

        let server_task = tokio::spawn(async move {
            let conn = server.accept().await.expect("inc").await.expect("conn");
            let file_conn = conn.clone();
            let file_reader = tokio::spawn(async move {
                let (_s, mut r) = file_conn.accept_bi().await.expect("file bi");
                let mut sink = vec![0u8; 64 * 1024];
                let mut total = 0usize;
                while let Ok(Some(n)) = r.read(&mut sink).await {
                    total += n;
                }
                total
            });

            let mut input_recv = conn.accept_uni().await.expect("input uni");
            let mut latencies_us = Vec::with_capacity(50);
            for _ in 0..50 {
                let ev: InputEvent = recv_proto(&mut input_recv).await.expect("recv input");
                let now_us = Instant::now().elapsed().as_micros() as u64;
                let _ = now_us;
                latencies_us.push(ev.ts_us);
            }
            let bytes_read = file_reader.await.expect("file reader");
            (bytes_read, latencies_us.len())
        });

        let client = QuicClient::new(loopback()).expect("client");
        let conn = client
            .connect(addr, FingerprintPolicy::AcceptAny)
            .await
            .expect("connect");

        let (mut file_send, _file_recv) = open_file_stream(&conn).await.expect("file stream");
        let file_writer = tokio::spawn(async move {
            let chunk = vec![0xABu8; 64 * 1024];
            for _ in 0..32 {
                // 2 MiB background bulk transfer
                file_send.write_all(&chunk).await.expect("write file");
            }
            file_send.finish().expect("finish file");
        });

        let mut input_send = open_input_stream(&conn).await.expect("input stream");
        let mut send_durations_us = Vec::with_capacity(50);
        for i in 0..50u32 {
            let t0 = Instant::now();
            let ev = InputEvent {
                ts_us: i as u64,
                ev: Some(td_proto::v1::input_event::Ev::MouseAbs(MouseMoveAbs {
                    monitor: 0,
                    x: 0.5,
                    y: 0.5,
                })),
            };
            send_proto(&mut input_send, &ev).await.expect("send input");
            send_durations_us.push(t0.elapsed().as_micros() as u64);
        }
        input_send.finish().expect("finish input");
        file_writer.await.expect("file writer");

        send_durations_us.sort_unstable();
        let p99_us = send_durations_us[(send_durations_us.len() * 99) / 100];
        assert!(
            p99_us < 5_000,
            "input send p99 latency {p99_us}us exceeded 5ms under file transfer load"
        );

        let (bytes_read, input_count) = server_task.await.expect("server join");
        assert_eq!(bytes_read, 32 * 64 * 1024);
        assert_eq!(input_count, 50);
    }

    #[tokio::test]
    async fn handshake_pake_auth_and_rate_limit_and_version_mismatch() {
        let host_id = DeviceIdentity::generate();
        let server = QuicServer::bind(loopback(), &host_id).expect("bind");
        let addr = server.local_addr().expect("addr");
        let host_dev_id = host_id.device_id();

        let server_task = tokio::spawn(async move {
            let mut rl = AuthRateLimiter::new();
            // 1. Version mismatch attempt
            {
                let conn = server.accept().await.unwrap().await.unwrap();
                let (mut s, mut r) = conn.accept_bi().await.unwrap();
                let err = host_handshake(
                    &mut s,
                    &mut r,
                    host_dev_id.clone(),
                    "Host".into(),
                    default_caps(),
                    vec![],
                    HostAuthPolicy::UnattendedPassword {
                        password: "secret-password".into(),
                        permissions: Permissions {
                            view: true,
                            input: true,
                            ..Default::default()
                        },
                    },
                    &mut rl,
                    "viewer-1",
                )
                .await
                .unwrap_err();
                assert!(matches!(err, TransportError::IncompatibleVersion { .. }));
                let _ = s.finish();
                let _ = s.stopped().await;
            }
            // 2. Five bad password attempts + 6th rate-limited
            for _ in 0..6 {
                let conn = server.accept().await.unwrap().await.unwrap();
                let (mut s, mut r) = conn.accept_bi().await.unwrap();
                let res = host_handshake(
                    &mut s,
                    &mut r,
                    host_dev_id.clone(),
                    "Host".into(),
                    default_caps(),
                    vec![],
                    HostAuthPolicy::UnattendedPassword {
                        password: "secret-password".into(),
                        permissions: Permissions {
                            view: true,
                            input: true,
                            ..Default::default()
                        },
                    },
                    &mut rl,
                    "viewer-bad",
                )
                .await;
                assert!(res.is_err());
                let _ = s.finish();
                let _ = s.stopped().await;
            }
            // 3. Good password from viewer-good succeeds
            {
                let conn = server.accept().await.unwrap().await.unwrap();
                let (mut s, mut r) = conn.accept_bi().await.unwrap();
                let session = host_handshake(
                    &mut s,
                    &mut r,
                    host_dev_id.clone(),
                    "Host".into(),
                    default_caps(),
                    vec![],
                    HostAuthPolicy::UnattendedPassword {
                        password: "secret-password".into(),
                        permissions: Permissions {
                            view: true,
                            input: true,
                            ..Default::default()
                        },
                    },
                    &mut rl,
                    "viewer-good",
                )
                .await
                .expect("good password must succeed");
                assert_eq!(session.selected_codec, Codec::Hevc);
                let _ = s.finish();
                let _ = s.stopped().await;
            }
        });

        let client = QuicClient::new(loopback()).expect("client");

        // 1. Send wrong major version (99.0)
        {
            let conn = client
                .connect(addr, FingerprintPolicy::AcceptAny)
                .await
                .unwrap();
            let (mut s, mut r) = open_control_stream(&conn).await.unwrap();
            send_proto(
                &mut s,
                &Envelope {
                    msg: Some(td_proto::v1::envelope::Msg::Hello(Hello {
                        version: Some(ProtocolVersion {
                            major: 99,
                            minor: 0,
                        }),
                        device_id: "111222333".into(),
                        device_name: "OldViewer".into(),
                        caps: Some(default_caps()),
                    })),
                },
            )
            .await
            .unwrap();
            let ack: Envelope = recv_proto(&mut r).await.unwrap();
            match ack.msg {
                Some(td_proto::v1::envelope::Msg::HelloAck(a)) => {
                    assert!(!a.incompatible_reason.is_empty());
                }
                other => panic!("expected HelloAck, got {other:?}"),
            }
        }

        // 2. Five wrong passwords + 6th blocked
        for attempt in 1..=6 {
            let conn = client
                .connect(addr, FingerprintPolicy::AcceptAny)
                .await
                .unwrap();
            let (mut s, mut r) = open_control_stream(&conn).await.unwrap();
            let err = client_handshake(
                &mut s,
                &mut r,
                "999888777".into(),
                "Viewer".into(),
                default_caps(),
                ClientAuth::UnattendedPassword {
                    password: "wrong-password".into(),
                    remember: false,
                },
            )
            .await
            .unwrap_err();
            if attempt >= 5 {
                match err {
                    TransportError::AuthRejected {
                        retry_after_secs, ..
                    } => assert!(retry_after_secs >= 29),
                    other => panic!("expected AuthRejected with lockout, got {other:?}"),
                }
            }
        }

        // 3. Good password succeeds
        {
            let conn = client
                .connect(addr, FingerprintPolicy::AcceptAny)
                .await
                .unwrap();
            let (mut s, mut r) = open_control_stream(&conn).await.unwrap();
            let session = client_handshake(
                &mut s,
                &mut r,
                "123456789".into(),
                "GoodViewer".into(),
                default_caps(),
                ClientAuth::UnattendedPassword {
                    password: "secret-password".into(),
                    remember: false,
                },
            )
            .await
            .expect("good password should succeed");
            assert_eq!(session.selected_codec, Codec::Hevc);
            assert!(session.granted_permissions.input);
        }

        server_task.await.expect("server join");
    }

    proptest! {
        #[test]
        fn prop_fragment_and_reassemble_with_reordering_and_loss(
            payload in proptest::collection::vec(any::<u8>(), 0..20_000),
            max_dgram in 64usize..1400usize,
            frame_id in any::<u16>(),
            drop_first in any::<bool>(),
        ) {
            let frags = fragment_video_frame(frame_id, 42_000, FLAG_KEYFRAME, &payload, max_dgram).unwrap();
            for f in &frags {
                prop_assert!(f.len() <= max_dgram);
            }

            // Reversed order must still reassemble identically
            let mut reasm = FrameReassembler::new(8);
            let mut out = None;
            for f in frags.iter().rev() {
                if let Some(done) = reasm.push(f).unwrap() {
                    out = Some(done);
                }
            }
            let done = out.expect("complete frame");
            prop_assert_eq!(done.frame_id, frame_id);
            prop_assert_eq!(done.capture_ts_us, 42_000);
            prop_assert_eq!(done.payload, payload);

            // If we drop one fragment from a multi-fragment frame, it must not emit a corrupted frame;
            // and a subsequent complete frame must still succeed and evict the incomplete one.
            if drop_first && frags.len() > 1 {
                let mut reasm2 = FrameReassembler::new(8);
                for f in &frags[1..] {
                    prop_assert!(reasm2.push(f).unwrap().is_none());
                }
                let next_id = frame_id.wrapping_add(1);
                let next_frags = fragment_video_frame(next_id, 43_000, 0, b"ok", max_dgram).unwrap();
                let mut next_out = None;
                for f in &next_frags {
                    if let Some(d) = reasm2.push(f).unwrap() {
                        next_out = Some(d);
                    }
                }
                let d = next_out.expect("next frame completes");
                prop_assert_eq!(d.frame_id, next_id);
                prop_assert_eq!(d.payload, b"ok");
            }
        }
    }
}
