//! Local IPC protocol between `td-service`, `td-agent`, and the Tauri desktop UI (Task 7.2).

use serde::{Deserialize, Serialize};
use thiserror::Error;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

pub const MAX_IPC_MSG_LEN: usize = 4 * 1024 * 1024;
pub const WINDOWS_PIPE_NAME: &str = r"\\.\pipe\TailDeskServiceIpc";
pub const UNIX_SOCKET_PATH: &str = "/run/taildesk/service.sock";

#[derive(Debug, Error)]
pub enum IpcError {
    #[error("IPC I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("IPC JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("IPC frame too large: {0} bytes")]
    FrameTooLarge(usize),
}

pub type IpcResult<T> = Result<T, IpcError>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum IpcMessage {
    Ping {
        seq: u64,
    },
    Pong {
        seq: u64,
        service_mode: bool,
    },
    AgentHello {
        session_id: u32,
        desktop: String,
    },
    TriggerSpecialAction {
        action: String,
    },
    SetLocalInputBlocked {
        blocked: bool,
    },
    SetPrivacyMode {
        enabled: bool,
    },
    SessionStatus {
        active: bool,
        peer_name: Option<String>,
    },
    Ack {
        ok: bool,
        detail: Option<String>,
    },
}

/// Write a length-prefixed JSON IPC frame (4-byte BE length + UTF-8 JSON).
pub async fn write_ipc_msg<W: AsyncWrite + Unpin>(
    writer: &mut W,
    msg: &IpcMessage,
) -> IpcResult<()> {
    let payload = serde_json::to_vec(msg)?;
    if payload.len() > MAX_IPC_MSG_LEN {
        return Err(IpcError::FrameTooLarge(payload.len()));
    }
    writer
        .write_all(&(payload.len() as u32).to_be_bytes())
        .await?;
    writer.write_all(&payload).await?;
    writer.flush().await?;
    Ok(())
}

/// Read a length-prefixed JSON IPC frame.
pub async fn read_ipc_msg<R: AsyncRead + Unpin>(reader: &mut R) -> IpcResult<IpcMessage> {
    let mut len_buf = [0u8; 4];
    reader.read_exact(&mut len_buf).await?;
    let len = u32::from_be_bytes(len_buf) as usize;
    if len > MAX_IPC_MSG_LEN {
        return Err(IpcError::FrameTooLarge(len));
    }
    let mut body = vec![0u8; len];
    reader.read_exact(&mut body).await?;
    Ok(serde_json::from_slice(&body)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn ipc_framed_roundtrip_over_duplex_channel() {
        let (mut a, mut b) = tokio::io::duplex(4096);
        let msg = IpcMessage::AgentHello {
            session_id: 1,
            desktop: r"winsta0\winlogon".into(),
        };
        write_ipc_msg(&mut a, &msg).await.expect("write");
        let received = read_ipc_msg(&mut b).await.expect("read");
        assert_eq!(received, msg);

        let reply = IpcMessage::Ack {
            ok: true,
            detail: Some("ready".into()),
        };
        write_ipc_msg(&mut b, &reply).await.expect("write reply");
        assert_eq!(read_ipc_msg(&mut a).await.expect("read reply"), reply);
    }
}
