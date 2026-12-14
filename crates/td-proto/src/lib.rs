//! Protobuf definitions and framing helpers for TailDesk wire protocol v1.

#![allow(clippy::all)]

pub mod v1 {
    include!(concat!(env!("OUT_DIR"), "/taildesk.v1.rs"));
}

use bytes::{BufMut, BytesMut};
use prost::Message;

/// Maximum length-prefixed control/input protobuf frame (16 MiB).
pub const MAX_FRAME_LEN: usize = 16 * 1024 * 1024;

/// Encode a protobuf message with a 4-byte big-endian length prefix.
pub fn encode_length_prefixed<M: Message>(msg: &M) -> Vec<u8> {
    let len = msg.encoded_len();
    let mut buf = BytesMut::with_capacity(4 + len);
    buf.put_u32(len as u32);
    msg.encode(&mut buf)
        .expect("encoding to BytesMut cannot fail");
    buf.to_vec()
}

/// Decode a single length-prefixed protobuf message from a slice, returning the message and bytes consumed.
pub fn decode_length_prefixed<M: Message + Default>(
    data: &[u8],
) -> Result<Option<(M, usize)>, prost::DecodeError> {
    if data.len() < 4 {
        return Ok(None);
    }
    let len = u32::from_be_bytes([data[0], data[1], data[2], data[3]]) as usize;
    if len > MAX_FRAME_LEN {
        return Err(prost::DecodeError::new("frame exceeds MAX_FRAME_LEN"));
    }
    if data.len() < 4 + len {
        return Ok(None);
    }
    let msg = M::decode(&data[4..4 + len])?;
    Ok(Some((msg, 4 + len)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use v1::envelope::Msg;
    use v1::{Caps, Codec, Envelope, Hello, InputEvent, Key, ProtocolVersion};

    #[test]
    fn envelope_hello_roundtrip() {
        let env = Envelope {
            msg: Some(Msg::Hello(Hello {
                version: Some(ProtocolVersion { major: 1, minor: 0 }),
                device_id: "482913077".into(),
                device_name: "Workstation-1".into(),
                caps: Some(Caps {
                    decoders: vec![Codec::H264 as i32, Codec::Hevc as i32],
                    encoders: vec![Codec::H264 as i32, Codec::Hevc as i32],
                    hw_decode: true,
                    hw_encode: true,
                    yuv444: true,
                    max_width: 3840,
                    max_height: 2160,
                    max_fps: 120,
                    audio: true,
                    file_clipboard: true,
                }),
            })),
        };

        let framed = encode_length_prefixed(&env);
        let (decoded, consumed) = decode_length_prefixed::<Envelope>(&framed)
            .expect("decode")
            .expect("complete");
        assert_eq!(consumed, framed.len());
        assert_eq!(decoded, env);
    }

    #[test]
    fn input_event_roundtrip() {
        let ev = InputEvent {
            ts_us: 123_456_789,
            ev: Some(v1::input_event::Ev::Key(Key {
                scancode: 0x1E,
                extended: false,
                down: true,
                usb_hid: 0x04,
            })),
        };

        let framed = encode_length_prefixed(&ev);
        let (decoded, consumed) = decode_length_prefixed::<InputEvent>(&framed)
            .expect("decode")
            .expect("complete");
        assert_eq!(consumed, framed.len());
        assert_eq!(decoded, ev);
    }
}
