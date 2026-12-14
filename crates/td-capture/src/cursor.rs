//! Cursor shape caching (FNV-1a 64-bit hash) and separate cursor state (Task 2.4).

use std::collections::{HashMap, VecDeque};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CursorShapeData {
    pub shape_hash: u64,
    pub width: u32,
    pub height: u32,
    pub hotspot_x: i32,
    pub hotspot_y: i32,
    pub visible: bool,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CursorPosition {
    pub x: i32,
    pub y: i32,
    pub visible: bool,
}

/// Compute a fast deterministic 64-bit FNV-1a hash for cursor RGBA pixels + dimensions.
pub fn hash_cursor_shape(
    width: u32,
    height: u32,
    hotspot_x: i32,
    hotspot_y: i32,
    rgba: &[u8],
) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    let prime: u64 = 0x100000001b3;
    for b in width
        .to_le_bytes()
        .into_iter()
        .chain(height.to_le_bytes())
        .chain(hotspot_x.to_le_bytes())
        .chain(hotspot_y.to_le_bytes())
        .chain(rgba.iter().copied())
    {
        h ^= b as u64;
        h = h.wrapping_mul(prime);
    }
    h
}

/// Bounded LRU-ish cache of cursor shapes so the host only sends `CursorShape` when the shape actually changes.
#[derive(Debug)]
pub struct CursorShapeCache {
    capacity: usize,
    last_hash: Option<u64>,
    order: VecDeque<u64>,
    shapes: HashMap<u64, CursorShapeData>,
}

impl CursorShapeCache {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(4),
            last_hash: None,
            order: VecDeque::new(),
            shapes: HashMap::new(),
        }
    }

    /// Register a shape; returns `Some(shape)` only when it differs from the previously emitted shape.
    pub fn observe(
        &mut self,
        width: u32,
        height: u32,
        hotspot_x: i32,
        hotspot_y: i32,
        visible: bool,
        rgba: Vec<u8>,
    ) -> Option<CursorShapeData> {
        let hash = hash_cursor_shape(width, height, hotspot_x, hotspot_y, &rgba);
        if self.last_hash == Some(hash) {
            return None;
        }
        self.last_hash = Some(hash);

        if let Some(existing) = self.shapes.get(&hash) {
            return Some(existing.clone());
        }

        let data = CursorShapeData {
            shape_hash: hash,
            width,
            height,
            hotspot_x,
            hotspot_y,
            visible,
            rgba,
        };
        if self.shapes.len() >= self.capacity {
            if let Some(oldest) = self.order.pop_front() {
                self.shapes.remove(&oldest);
            }
        }
        self.order.push_back(hash);
        self.shapes.insert(hash, data.clone());
        Some(data)
    }

    pub fn len(&self) -> usize {
        self.shapes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.shapes.is_empty()
    }
}
