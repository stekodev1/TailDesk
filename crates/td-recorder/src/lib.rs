//! Session recording and playback in `.tdrec` container format (Task 9.5 / Section 13.9.11).

use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::Path;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const TDREC_MAGIC: &[u8; 8] = b"TDREC001";

#[derive(Debug, Error)]
pub enum RecorderError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Invalid .tdrec magic header")]
    InvalidMagic,

    #[error("Metadata JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

pub type RecorderResult<T> = Result<T, RecorderError>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecordingHeader {
    pub peer_name: String,
    pub peer_id: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub codec: String,
    pub started_unix: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum RecordKind {
    VideoFrame = 1,
    EventMarker = 2,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedPacket {
    pub ts_ms: u64,
    pub kind: RecordKind,
    pub flags: u8,
    pub payload: Vec<u8>,
}

pub struct TdRecWriter {
    writer: BufWriter<File>,
    packet_count: u64,
}

impl TdRecWriter {
    pub fn create(path: &Path, header: &RecordingHeader) -> RecorderResult<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut writer = BufWriter::new(File::create(path)?);
        writer.write_all(TDREC_MAGIC)?;
        let meta = serde_json::to_vec(header)?;
        writer.write_all(&(meta.len() as u32).to_be_bytes())?;
        writer.write_all(&meta)?;
        Ok(Self {
            writer,
            packet_count: 0,
        })
    }

    pub fn write_packet(&mut self, pkt: &RecordedPacket) -> RecorderResult<()> {
        self.writer.write_all(&pkt.ts_ms.to_be_bytes())?;
        self.writer.write_all(&[pkt.kind as u8, pkt.flags])?;
        self.writer
            .write_all(&(pkt.payload.len() as u32).to_be_bytes())?;
        self.writer.write_all(&pkt.payload)?;
        self.packet_count += 1;
        Ok(())
    }

    pub fn finish(mut self) -> RecorderResult<u64> {
        self.writer.flush()?;
        Ok(self.packet_count)
    }
}

pub struct TdRecReader {
    header: RecordingHeader,
    reader: BufReader<File>,
}

impl TdRecReader {
    pub fn open(path: &Path) -> RecorderResult<Self> {
        let mut reader = BufReader::new(File::open(path)?);
        let mut magic = [0u8; 8];
        reader.read_exact(&mut magic)?;
        if &magic != TDREC_MAGIC {
            return Err(RecorderError::InvalidMagic);
        }
        let mut len_buf = [0u8; 4];
        reader.read_exact(&mut len_buf)?;
        let meta_len = u32::from_be_bytes(len_buf) as usize;
        let mut meta = vec![0u8; meta_len];
        reader.read_exact(&mut meta)?;
        let header: RecordingHeader = serde_json::from_slice(&meta)?;
        Ok(Self { header, reader })
    }

    pub fn header(&self) -> &RecordingHeader {
        &self.header
    }

    pub fn next_packet(&mut self) -> RecorderResult<Option<RecordedPacket>> {
        let mut ts_buf = [0u8; 8];
        match self.reader.read_exact(&mut ts_buf) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
            Err(e) => return Err(e.into()),
        }
        let mut meta = [0u8; 6];
        self.reader.read_exact(&mut meta)?;
        let kind = match meta[0] {
            1 => RecordKind::VideoFrame,
            _ => RecordKind::EventMarker,
        };
        let flags = meta[1];
        let payload_len = u32::from_be_bytes([meta[2], meta[3], meta[4], meta[5]]) as usize;
        let mut payload = vec![0u8; payload_len];
        self.reader.read_exact(&mut payload)?;
        Ok(Some(RecordedPacket {
            ts_ms: u64::from_be_bytes(ts_buf),
            kind,
            flags,
            payload,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_and_playback_30_second_session() {
        let dir = tempfile::tempdir().unwrap();
        let rec_path = dir.path().join("session.tdrec");
        let hdr = RecordingHeader {
            peer_name: "PC-Casa".into(),
            peer_id: "391004221".into(),
            width: 1920,
            height: 1080,
            fps: 30,
            codec: "H264".into(),
            started_unix: 1700000000,
        };

        let mut writer = TdRecWriter::create(&rec_path, &hdr).unwrap();
        // 30 seconds @ 30 fps = 900 frames + 1 event marker
        for i in 0..900u64 {
            writer
                .write_packet(&RecordedPacket {
                    ts_ms: (i * 1000) / 30,
                    kind: RecordKind::VideoFrame,
                    flags: u8::from(i % 60 == 0),
                    payload: vec![0xAA; 64],
                })
                .unwrap();
        }
        writer
            .write_packet(&RecordedPacket {
                ts_ms: 30_000,
                kind: RecordKind::EventMarker,
                flags: 0,
                payload: b"chat:hola".to_vec(),
            })
            .unwrap();
        let written = writer.finish().unwrap();
        assert_eq!(written, 901);

        let mut reader = TdRecReader::open(&rec_path).unwrap();
        assert_eq!(reader.header(), &hdr);
        let mut count = 0u64;
        let mut last_ts = 0u64;
        while let Some(pkt) = reader.next_packet().unwrap() {
            count += 1;
            last_ts = pkt.ts_ms;
        }
        assert_eq!(count, 901);
        assert_eq!(last_ts, 30_000);
    }
}
