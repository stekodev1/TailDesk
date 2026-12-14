//! Binary 12-byte datagram framing and video frame fragmentation/reassembly (Section 8.5).

use std::collections::BTreeMap;

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::error::{TransportError, TransportResult};

pub const DATAGRAM_HEADER_LEN: usize = 12;

pub const DGRAM_TYPE_VIDEO: u8 = 0x01;
pub const DGRAM_TYPE_CURSOR: u8 = 0x02;
pub const DGRAM_TYPE_AUDIO: u8 = 0x03;

pub const FLAG_KEYFRAME: u8 = 1 << 0;
pub const FLAG_FEC_PARITY: u8 = 1 << 1;
pub const FLAG_INTRA_REFRESH_COMPLETE: u8 = 1 << 2;
pub const FLAG_LAST_OF_FRAME: u8 = 1 << 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DatagramHeader {
    pub dgram_type: u8,
    pub flags: u8,
    pub frame_id: u16,
    pub frag_idx: u16,
    pub frag_cnt: u16,
    pub capture_ts_us: u32,
}

impl DatagramHeader {
    pub fn encode(&self, out: &mut BytesMut) {
        out.put_u8(self.dgram_type);
        out.put_u8(self.flags);
        out.put_u16(self.frame_id);
        out.put_u16(self.frag_idx);
        out.put_u16(self.frag_cnt);
        out.put_u32(self.capture_ts_us);
    }

    pub fn decode(mut data: &[u8]) -> TransportResult<(Self, &[u8])> {
        if data.len() < DATAGRAM_HEADER_LEN {
            return Err(TransportError::InvalidDatagram(format!(
                "too short: {} < {DATAGRAM_HEADER_LEN}",
                data.len()
            )));
        }
        let dgram_type = data.get_u8();
        let flags = data.get_u8();
        let frame_id = data.get_u16();
        let frag_idx = data.get_u16();
        let frag_cnt = data.get_u16();
        let capture_ts_us = data.get_u32();
        Ok((
            Self {
                dgram_type,
                flags,
                frame_id,
                frag_idx,
                frag_cnt,
                capture_ts_us,
            },
            data,
        ))
    }
}

/// Split an encoded video frame into QUIC-sized datagrams (`<= max_datagram_size`).
pub fn fragment_video_frame(
    frame_id: u16,
    capture_ts_us: u32,
    base_flags: u8,
    payload: &[u8],
    max_datagram_size: usize,
) -> TransportResult<Vec<Bytes>> {
    if max_datagram_size <= DATAGRAM_HEADER_LEN {
        return Err(TransportError::InvalidDatagram(
            "max_datagram_size too small".into(),
        ));
    }
    let max_payload = max_datagram_size - DATAGRAM_HEADER_LEN;
    let total_frags = if payload.is_empty() {
        1
    } else {
        payload.len().div_ceil(max_payload)
    };
    if total_frags > u16::MAX as usize {
        return Err(TransportError::InvalidDatagram(
            "frame requires more than u16::MAX fragments".into(),
        ));
    }

    let frag_cnt = total_frags as u16;
    let mut out = Vec::with_capacity(total_frags);

    if payload.is_empty() {
        let mut buf = BytesMut::with_capacity(DATAGRAM_HEADER_LEN);
        DatagramHeader {
            dgram_type: DGRAM_TYPE_VIDEO,
            flags: base_flags | FLAG_LAST_OF_FRAME,
            frame_id,
            frag_idx: 0,
            frag_cnt: 1,
            capture_ts_us,
        }
        .encode(&mut buf);
        out.push(buf.freeze());
        return Ok(out);
    }

    for (idx, chunk) in payload.chunks(max_payload).enumerate() {
        let is_last = idx + 1 == total_frags;
        let flags = if is_last {
            base_flags | FLAG_LAST_OF_FRAME
        } else {
            base_flags
        };
        let mut buf = BytesMut::with_capacity(DATAGRAM_HEADER_LEN + chunk.len());
        DatagramHeader {
            dgram_type: DGRAM_TYPE_VIDEO,
            flags,
            frame_id,
            frag_idx: idx as u16,
            frag_cnt,
            capture_ts_us,
        }
        .encode(&mut buf);
        buf.extend_from_slice(chunk);
        out.push(buf.freeze());
    }

    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReassembledFrame {
    pub frame_id: u16,
    pub flags: u8,
    pub capture_ts_us: u32,
    pub payload: Vec<u8>,
}

struct PartialFrame {
    flags: u8,
    capture_ts_us: u32,
    frag_cnt: u16,
    received: usize,
    fragments: Vec<Option<Vec<u8>>>,
}

/// Low-latency video frame reassembler: drops incomplete older frames as soon as a newer frame completes.
pub struct FrameReassembler {
    max_in_flight: usize,
    partials: BTreeMap<u16, PartialFrame>,
    last_completed: Option<u16>,
}

impl FrameReassembler {
    pub fn new(max_in_flight: usize) -> Self {
        Self {
            max_in_flight: max_in_flight.max(2),
            partials: BTreeMap::new(),
            last_completed: None,
        }
    }

    /// Feed a raw video datagram. Returns `Some(ReassembledFrame)` when all fragments for a frame arrive.
    pub fn push(&mut self, datagram: &[u8]) -> TransportResult<Option<ReassembledFrame>> {
        let (hdr, payload) = DatagramHeader::decode(datagram)?;
        if hdr.dgram_type != DGRAM_TYPE_VIDEO {
            return Ok(None);
        }
        if hdr.flags & FLAG_FEC_PARITY != 0 {
            // Parity packets are handled by the FEC layer before reassembly.
            return Ok(None);
        }
        if hdr.frag_cnt == 0 || hdr.frag_idx >= hdr.frag_cnt {
            return Err(TransportError::InvalidDatagram(format!(
                "invalid fragment {}/{}",
                hdr.frag_idx, hdr.frag_cnt
            )));
        }

        if let Some(last) = self.last_completed {
            if is_older_u16(hdr.frame_id, last) {
                return Ok(None);
            }
        }

        if hdr.frag_cnt == 1 {
            self.complete_evict(hdr.frame_id);
            return Ok(Some(ReassembledFrame {
                frame_id: hdr.frame_id,
                flags: hdr.flags,
                capture_ts_us: hdr.capture_ts_us,
                payload: payload.to_vec(),
            }));
        }

        let entry = self
            .partials
            .entry(hdr.frame_id)
            .or_insert_with(|| PartialFrame {
                flags: hdr.flags,
                capture_ts_us: hdr.capture_ts_us,
                frag_cnt: hdr.frag_cnt,
                received: 0,
                fragments: vec![None; hdr.frag_cnt as usize],
            });

        if entry.frag_cnt != hdr.frag_cnt {
            return Err(TransportError::InvalidDatagram(
                "mismatched frag_cnt for frame".into(),
            ));
        }

        let slot = &mut entry.fragments[hdr.frag_idx as usize];
        if slot.is_none() {
            *slot = Some(payload.to_vec());
            entry.received += 1;
            entry.flags |= hdr.flags;
        }

        let is_complete = entry.received == entry.frag_cnt as usize;
        if is_complete {
            let partial = self.partials.remove(&hdr.frame_id).expect("just inserted");
            let total_len: usize = partial
                .fragments
                .iter()
                .map(|f| f.as_ref().map_or(0, Vec::len))
                .sum();
            let mut assembled = Vec::with_capacity(total_len);
            for frag in partial.fragments.into_iter().flatten() {
                assembled.extend_from_slice(&frag);
            }
            self.complete_evict(hdr.frame_id);
            return Ok(Some(ReassembledFrame {
                frame_id: hdr.frame_id,
                flags: partial.flags,
                capture_ts_us: partial.capture_ts_us,
                payload: assembled,
            }));
        }

        while self.partials.len() > self.max_in_flight {
            if let Some(&oldest) = self.partials.keys().next() {
                self.partials.remove(&oldest);
            }
        }

        Ok(None)
    }

    fn complete_evict(&mut self, completed_id: u16) {
        self.last_completed = Some(completed_id);
        self.partials
            .retain(|&id, _| !is_older_u16(id, completed_id));
    }
}

/// Wrapping u16 comparison: returns true if `a` is older than or equal to `b` in serial number arithmetic.
fn is_older_u16(a: u16, b: u16) -> bool {
    let diff = b.wrapping_sub(a);
    diff < 32768
}
