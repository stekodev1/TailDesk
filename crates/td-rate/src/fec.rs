//! Adaptive Reed-Solomon FEC for video datagrams (Task 8.2 / Section 9.6).

use reed_solomon_erasure::galois_8::ReedSolomon;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum FecError {
    #[error("Reed-Solomon error: {0}")]
    Rs(String),
}

pub type FecResult<T> = Result<T, FecError>;

/// Choose adaptive FEC parity ratio (0% if loss < 0.5%, up to 20% under sustained loss).
pub fn adaptive_parity_ratio(loss_rate: f32) -> f32 {
    if loss_rate < 0.005 {
        0.0
    } else if loss_rate < 0.02 {
        0.05
    } else if loss_rate < 0.05 {
        0.10
    } else if loss_rate < 0.10 {
        0.15
    } else {
        0.20
    }
}

/// Returns true when NACK retransmission is beneficial (RTT < 30 ms, Section 9.6).
pub fn should_use_nack(rtt_ms: f32) -> bool {
    rtt_ms < 30.0
}

/// Encode `data_shards` (equal-length) into `data_shards + parity_shards` using Reed-Solomon GF(2^8).
pub fn encode_fec_shards(data_shards: &[Vec<u8>], parity_count: usize) -> FecResult<Vec<Vec<u8>>> {
    if data_shards.is_empty() || parity_count == 0 {
        return Ok(data_shards.to_vec());
    }
    let shard_len = data_shards[0].len();
    let rs = ReedSolomon::new(data_shards.len(), parity_count)
        .map_err(|e| FecError::Rs(e.to_string()))?;

    let mut shards: Vec<Vec<u8>> = data_shards.to_vec();
    for _ in 0..parity_count {
        shards.push(vec![0u8; shard_len]);
    }
    rs.encode(&mut shards)
        .map_err(|e| FecError::Rs(e.to_string()))?;
    Ok(shards)
}

/// Reconstruct missing shards (up to `parity_count` erasures) in-place and return the original `data_count` shards.
pub fn decode_fec_shards(
    mut shards: Vec<Option<Vec<u8>>>,
    data_count: usize,
    parity_count: usize,
) -> FecResult<Vec<Vec<u8>>> {
    let rs = ReedSolomon::new(data_count, parity_count).map_err(|e| FecError::Rs(e.to_string()))?;
    rs.reconstruct_data(&mut shards)
        .map_err(|e| FecError::Rs(e.to_string()))?;
    let mut out = Vec::with_capacity(data_count);
    for slot in shards.into_iter().take(data_count) {
        out.push(slot.ok_or_else(|| FecError::Rs("missing reconstructed data shard".into()))?);
    }
    Ok(out)
}
