//! Session handshake (Hello/HelloAck), version/capability negotiation, and auth flows (Section 8.3).

use std::time::Instant;

use quinn::{RecvStream, SendStream};
use td_common::brand::{PROTOCOL_MAJOR, PROTOCOL_MINOR};
use td_crypto::{AuthRateLimiter, PakeClient, PakeHost};
use td_proto::v1::envelope::Msg;
use td_proto::v1::{
    AuthMethod, AuthRequest, AuthResult, Caps, Codec, Envelope, Hello, HelloAck, Monitor,
    PakeConfirm, PakeReply, Permissions, ProtocolVersion,
};

use crate::channels::{recv_proto, send_proto};
use crate::error::{TransportError, TransportResult};

#[derive(Debug, Clone, PartialEq)]
pub struct NegotiatedSession {
    pub remote_device_id: String,
    pub remote_device_name: String,
    pub selected_codec: Codec,
    pub granted_permissions: Permissions,
    pub monitors: Vec<Monitor>,
}

/// Choose the highest-priority codec supported by both viewer (decoders) and host (encoders).
/// Preference order: HEVC (if HW on both) > H264.
pub fn negotiate_codec(viewer_caps: &Caps, host_caps: &Caps) -> Codec {
    let both_hw = viewer_caps.hw_decode && host_caps.hw_encode;
    let viewer_has = |c: Codec| viewer_caps.decoders.contains(&(c as i32));
    let host_has = |c: Codec| host_caps.encoders.contains(&(c as i32));

    if both_hw && viewer_has(Codec::Hevc) && host_has(Codec::Hevc) {
        return Codec::Hevc;
    }
    if viewer_has(Codec::H264) && host_has(Codec::H264) {
        return Codec::H264;
    }
    if viewer_has(Codec::Hevc) && host_has(Codec::Hevc) {
        return Codec::Hevc;
    }
    Codec::H264
}

pub enum ClientAuth {
    Interactive { requested: Permissions },
    UnattendedPassword { password: String, remember: bool },
}

pub enum HostAuthPolicy {
    InteractiveDecision(Result<Permissions, String>),
    UnattendedPassword {
        password: String,
        permissions: Permissions,
    },
}

/// Run the viewer-side handshake and authentication on the control stream.
pub async fn client_handshake(
    send: &mut SendStream,
    recv: &mut RecvStream,
    local_device_id: String,
    local_device_name: String,
    local_caps: Caps,
    auth: ClientAuth,
) -> TransportResult<NegotiatedSession> {
    send_proto(
        send,
        &Envelope {
            msg: Some(Msg::Hello(Hello {
                version: Some(ProtocolVersion {
                    major: PROTOCOL_MAJOR as u32,
                    minor: PROTOCOL_MINOR as u32,
                }),
                device_id: local_device_id,
                device_name: local_device_name,
                caps: Some(local_caps.clone()),
            })),
        },
    )
    .await?;

    let ack_env: Envelope = recv_proto(recv).await?;
    let ack = match ack_env.msg {
        Some(Msg::HelloAck(a)) => a,
        other => {
            return Err(TransportError::UnexpectedMessage(format!(
                "expected HelloAck, got {other:?}"
            )));
        }
    };

    if let Some(v) = &ack.version {
        if v.major != PROTOCOL_MAJOR as u32 {
            return Err(TransportError::IncompatibleVersion {
                local_major: PROTOCOL_MAJOR as u32,
                local_minor: PROTOCOL_MINOR as u32,
                remote_major: v.major,
                remote_minor: v.minor,
            });
        }
    }
    if !ack.incompatible_reason.is_empty() {
        return Err(TransportError::IncompatibleVersion {
            local_major: PROTOCOL_MAJOR as u32,
            local_minor: PROTOCOL_MINOR as u32,
            remote_major: ack.version.as_ref().map_or(0, |v| v.major),
            remote_minor: ack.version.as_ref().map_or(0, |v| v.minor),
        });
    }

    let selected_codec = match &ack.caps {
        Some(host_caps) => negotiate_codec(&local_caps, host_caps),
        None => Codec::H264,
    };

    match auth {
        ClientAuth::Interactive { requested } => {
            send_proto(
                send,
                &Envelope {
                    msg: Some(Msg::AuthRequest(AuthRequest {
                        method: AuthMethod::AuthInteractive as i32,
                        spake2_msg: Vec::new(),
                        session_token: Vec::new(),
                        requested_permissions: Some(requested),
                    })),
                },
            )
            .await?;
        }
        ClientAuth::UnattendedPassword { password, remember } => {
            let pake = PakeClient::start(&password);
            send_proto(
                send,
                &Envelope {
                    msg: Some(Msg::AuthRequest(AuthRequest {
                        method: AuthMethod::AuthPake as i32,
                        spake2_msg: pake.outbound_message().to_vec(),
                        session_token: Vec::new(),
                        requested_permissions: None,
                    })),
                },
            )
            .await?;

            let reply_env: Envelope = recv_proto(recv).await?;
            match reply_env.msg {
                Some(Msg::PakeReply(reply)) => {
                    let (_key, confirm) = pake.finish(&reply.spake2_msg)?;
                    send_proto(
                        send,
                        &Envelope {
                            msg: Some(Msg::PakeConfirm(PakeConfirm {
                                hmac: confirm,
                                remember_device: remember,
                            })),
                        },
                    )
                    .await?;
                }
                Some(Msg::AuthResult(res)) => {
                    return Err(TransportError::AuthRejected {
                        reason: res.reason,
                        retry_after_secs: res.retry_after_secs,
                        attempts_remaining: res.attempts_remaining,
                    });
                }
                other => {
                    return Err(TransportError::UnexpectedMessage(format!(
                        "expected PakeReply, got {other:?}"
                    )));
                }
            }
        }
    }

    let res_env: Envelope = recv_proto(recv).await?;
    let res = match res_env.msg {
        Some(Msg::AuthResult(r)) => r,
        other => {
            return Err(TransportError::UnexpectedMessage(format!(
                "expected AuthResult, got {other:?}"
            )));
        }
    };

    if !res.ok {
        return Err(TransportError::AuthRejected {
            reason: res.reason,
            retry_after_secs: res.retry_after_secs,
            attempts_remaining: res.attempts_remaining,
        });
    }

    Ok(NegotiatedSession {
        remote_device_id: ack.device_id,
        remote_device_name: ack.device_name,
        selected_codec,
        granted_permissions: res.granted_permissions.unwrap_or_default(),
        monitors: ack.monitors,
    })
}

/// Run the host-side handshake and authentication on the control stream.
#[allow(clippy::too_many_arguments)]
pub async fn host_handshake(
    send: &mut SendStream,
    recv: &mut RecvStream,
    host_device_id: String,
    host_device_name: String,
    host_caps: Caps,
    monitors: Vec<Monitor>,
    policy: HostAuthPolicy,
    rate_limiter: &mut AuthRateLimiter,
    peer_key: &str,
) -> TransportResult<NegotiatedSession> {
    let hello_env: Envelope = recv_proto(recv).await?;
    let hello = match hello_env.msg {
        Some(Msg::Hello(h)) => h,
        other => {
            return Err(TransportError::UnexpectedMessage(format!(
                "expected Hello, got {other:?}"
            )));
        }
    };

    let remote_v = hello.version.unwrap_or_default();
    if remote_v.major != PROTOCOL_MAJOR as u32 {
        let reason = format!(
            "incompatible major version: host {PROTOCOL_MAJOR}.{PROTOCOL_MINOR}, viewer {}.{}",
            remote_v.major, remote_v.minor
        );
        send_proto(
            send,
            &Envelope {
                msg: Some(Msg::HelloAck(HelloAck {
                    version: Some(ProtocolVersion {
                        major: PROTOCOL_MAJOR as u32,
                        minor: PROTOCOL_MINOR as u32,
                    }),
                    device_id: host_device_id,
                    device_name: host_device_name,
                    caps: Some(host_caps),
                    monitors: Vec::new(),
                    auth_methods: Vec::new(),
                    incompatible_reason: reason,
                })),
            },
        )
        .await?;
        return Err(TransportError::IncompatibleVersion {
            local_major: PROTOCOL_MAJOR as u32,
            local_minor: PROTOCOL_MINOR as u32,
            remote_major: remote_v.major,
            remote_minor: remote_v.minor,
        });
    }

    let auth_methods = match &policy {
        HostAuthPolicy::InteractiveDecision(_) => vec![AuthMethod::AuthInteractive as i32],
        HostAuthPolicy::UnattendedPassword { .. } => vec![AuthMethod::AuthPake as i32],
    };

    let selected_codec = match &hello.caps {
        Some(vcaps) => negotiate_codec(vcaps, &host_caps),
        None => Codec::H264,
    };

    send_proto(
        send,
        &Envelope {
            msg: Some(Msg::HelloAck(HelloAck {
                version: Some(ProtocolVersion {
                    major: PROTOCOL_MAJOR as u32,
                    minor: PROTOCOL_MINOR as u32,
                }),
                device_id: host_device_id,
                device_name: host_device_name,
                caps: Some(host_caps),
                monitors: monitors.clone(),
                auth_methods,
                incompatible_reason: String::new(),
            })),
        },
    )
    .await?;

    let auth_env: Envelope = recv_proto(recv).await?;
    let auth_req = match auth_env.msg {
        Some(Msg::AuthRequest(r)) => r,
        other => {
            return Err(TransportError::UnexpectedMessage(format!(
                "expected AuthRequest, got {other:?}"
            )));
        }
    };

    let now = Instant::now();
    if let Some(remaining) = rate_limiter.check_blocked(peer_key, now) {
        let secs = remaining.as_secs().max(1) as u32;
        send_proto(
            send,
            &Envelope {
                msg: Some(Msg::AuthResult(AuthResult {
                    ok: false,
                    granted_permissions: None,
                    reason: "rate_limited".into(),
                    retry_after_secs: secs,
                    attempts_remaining: 0,
                    remember_token: Vec::new(),
                })),
            },
        )
        .await?;
        return Err(TransportError::AuthRejected {
            reason: "rate_limited".into(),
            retry_after_secs: secs,
            attempts_remaining: 0,
        });
    }

    match policy {
        HostAuthPolicy::InteractiveDecision(decision) => match decision {
            Ok(perms) => {
                rate_limiter.record_success(peer_key);
                send_proto(
                    send,
                    &Envelope {
                        msg: Some(Msg::AuthResult(AuthResult {
                            ok: true,
                            granted_permissions: Some(perms),
                            reason: String::new(),
                            retry_after_secs: 0,
                            attempts_remaining: 0,
                            remember_token: Vec::new(),
                        })),
                    },
                )
                .await?;
                Ok(NegotiatedSession {
                    remote_device_id: hello.device_id,
                    remote_device_name: hello.device_name,
                    selected_codec,
                    granted_permissions: perms,
                    monitors,
                })
            }
            Err(reason) => {
                send_proto(
                    send,
                    &Envelope {
                        msg: Some(Msg::AuthResult(AuthResult {
                            ok: false,
                            granted_permissions: None,
                            reason: reason.clone(),
                            retry_after_secs: 0,
                            attempts_remaining: 0,
                            remember_token: Vec::new(),
                        })),
                    },
                )
                .await?;
                Err(TransportError::AuthRejected {
                    reason,
                    retry_after_secs: 0,
                    attempts_remaining: 0,
                })
            }
        },
        HostAuthPolicy::UnattendedPassword {
            password,
            permissions,
        } => {
            if auth_req.method != AuthMethod::AuthPake as i32 {
                return Err(TransportError::AuthRejected {
                    reason: "pake_required".into(),
                    retry_after_secs: 0,
                    attempts_remaining: 0,
                });
            }
            let pake_host = PakeHost::start(&password);
            send_proto(
                send,
                &Envelope {
                    msg: Some(Msg::PakeReply(PakeReply {
                        spake2_msg: pake_host.outbound_message().to_vec(),
                        salt: Vec::new(),
                    })),
                },
            )
            .await?;

            let confirm_env: Envelope = recv_proto(recv).await?;
            let confirm = match confirm_env.msg {
                Some(Msg::PakeConfirm(c)) => c,
                other => {
                    return Err(TransportError::UnexpectedMessage(format!(
                        "expected PakeConfirm, got {other:?}"
                    )));
                }
            };

            let verified = pake_host.finish_and_verify(&auth_req.spake2_msg, &confirm.hmac)?;
            if verified.is_some() {
                rate_limiter.record_success(peer_key);
                send_proto(
                    send,
                    &Envelope {
                        msg: Some(Msg::AuthResult(AuthResult {
                            ok: true,
                            granted_permissions: Some(permissions),
                            reason: String::new(),
                            retry_after_secs: 0,
                            attempts_remaining: 0,
                            remember_token: Vec::new(),
                        })),
                    },
                )
                .await?;
                Ok(NegotiatedSession {
                    remote_device_id: hello.device_id,
                    remote_device_name: hello.device_name,
                    selected_codec,
                    granted_permissions: permissions,
                    monitors,
                })
            } else {
                let (rem, lock) = rate_limiter.record_failure(peer_key, Instant::now());
                let retry_after = lock.map_or(0, |d| d.as_secs() as u32);
                let reason = if retry_after > 0 {
                    "rate_limited".to_string()
                } else {
                    "invalid_password".to_string()
                };
                send_proto(
                    send,
                    &Envelope {
                        msg: Some(Msg::AuthResult(AuthResult {
                            ok: false,
                            granted_permissions: None,
                            reason: reason.clone(),
                            retry_after_secs: retry_after,
                            attempts_remaining: rem,
                            remember_token: Vec::new(),
                        })),
                    },
                )
                .await?;
                Err(TransportError::AuthRejected {
                    reason,
                    retry_after_secs: retry_after,
                    attempts_remaining: rem,
                })
            }
        }
    }
}
