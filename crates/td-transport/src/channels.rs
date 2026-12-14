//! Prioritized logical channels over a QUIC connection (Section 8.2).

use prost::Message;
use quinn::{Connection, RecvStream, SendStream};
use td_proto::{encode_length_prefixed, MAX_FRAME_LEN};

use crate::error::{TransportError, TransportResult};

pub const PRIORITY_CONTROL: i32 = 100;
pub const PRIORITY_INPUT: i32 = 100;
pub const PRIORITY_CLIPBOARD: i32 = 10;
pub const PRIORITY_CHAT: i32 = 0;
pub const PRIORITY_FILES: i32 = -100;

/// Write a 4-byte length-prefixed protobuf message onto a QUIC `SendStream`.
pub async fn send_proto<M: Message>(stream: &mut SendStream, msg: &M) -> TransportResult<()> {
    let framed = encode_length_prefixed(msg);
    stream.write_all(&framed).await?;
    Ok(())
}

/// Read a 4-byte length-prefixed protobuf message from a QUIC `RecvStream`.
pub async fn recv_proto<M: Message + Default>(stream: &mut RecvStream) -> TransportResult<M> {
    let mut len_buf = [0u8; 4];
    stream.read_exact(&mut len_buf).await?;
    let len = u32::from_be_bytes(len_buf) as usize;
    if len > MAX_FRAME_LEN {
        return Err(TransportError::UnexpectedMessage(format!(
            "frame length {len} exceeds MAX_FRAME_LEN"
        )));
    }
    let mut body = vec![0u8; len];
    stream.read_exact(&mut body).await?;
    Ok(M::decode(body.as_slice())?)
}

/// Open the highest-priority bidirectional `control` stream.
pub async fn open_control_stream(conn: &Connection) -> TransportResult<(SendStream, RecvStream)> {
    let (send, recv) = conn.open_bi().await?;
    let _ = send.set_priority(PRIORITY_CONTROL);
    Ok((send, recv))
}

/// Open the highest-priority unidirectional `input` stream (viewer -> host).
pub async fn open_input_stream(conn: &Connection) -> TransportResult<SendStream> {
    let send = conn.open_uni().await?;
    let _ = send.set_priority(PRIORITY_INPUT);
    Ok(send)
}

/// Open a low-priority bidirectional `files` stream so transfers never delay input/control.
pub async fn open_file_stream(conn: &Connection) -> TransportResult<(SendStream, RecvStream)> {
    let (send, recv) = conn.open_bi().await?;
    let _ = send.set_priority(PRIORITY_FILES);
    Ok((send, recv))
}

/// Open a medium-priority bidirectional `clipboard` stream.
pub async fn open_clipboard_stream(conn: &Connection) -> TransportResult<(SendStream, RecvStream)> {
    let (send, recv) = conn.open_bi().await?;
    let _ = send.set_priority(PRIORITY_CLIPBOARD);
    Ok((send, recv))
}

/// Open a low-priority bidirectional `chat` stream.
pub async fn open_chat_stream(conn: &Connection) -> TransportResult<(SendStream, RecvStream)> {
    let (send, recv) = conn.open_bi().await?;
    let _ = send.set_priority(PRIORITY_CHAT);
    Ok((send, recv))
}
