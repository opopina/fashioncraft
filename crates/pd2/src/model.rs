//! High-level document model extracted from a `.pd2` payload.
//!
//! The payload is walked in the same order the original `ReadFromBuffer` walks it. This module
//! currently captures the top-of-file tables (counts + the design/canvas metadata blocks); the
//! per-graphic `ReadSelf` schemas (pieces, curves, notches, darts) are the next layer and will be
//! filled in here as they are mapped. Kept deliberately small so the crate compiles and the
//! validated primitive layer can be exercised by `pd2dump`.

use crate::{Pd2File, Value};

/// The top-of-file tables, decoded in the same order as the original `ReadFromBuffer`.
#[derive(Debug, Default)]
pub struct Summary {
    pub layer_count: i32,
    pub parts_in_layer0: i32,
    pub graffiti_count: i32,
    pub document_name: String,
    pub product_name: String,
    pub canvas_comment: String,
    pub parts_count: u32,
    pub size_count: u16,
    pub master_size: u16,
}

impl Summary {
    /// Parse the leading tables. Stops cleanly before the per-graphic `ReadSelf` section
    /// (pieces/curves/notches), which is the next decode layer still to be mapped.
    pub fn parse(file: &Pd2File) -> Option<Summary> {
        let mut r = file.records();
        let mut s = Summary::default();
        s.layer_count = r.read().ok()?.as_i32()?;
        s.parts_in_layer0 = r.read().ok()?.as_i32()?;
        s.graffiti_count = r.read().ok()?.as_i32()?;

        // design table: DocumentName, ProductName, CanvasComment, ... (strings then scalars)
        if let Value::Bytes(design) = r.read().ok()? {
            let mut d = BytesBlock::new(&design);
            s.document_name = d.str_u16().unwrap_or_default();
            s.product_name = d.str_u16().unwrap_or_default();
            s.canvas_comment = d.str_u16().unwrap_or_default();
        }
        // canvas table: PartsCount(u32), SizeCount(u16), DesignMasterSize(u16)
        if let Value::Bytes(canvas) = r.read().ok()? {
            let mut c = BytesBlock::new(&canvas);
            s.parts_count = c.i32().unwrap_or(0) as u32;
            s.size_count = c.u16().unwrap_or(0);
            s.master_size = c.u16().unwrap_or(0);
        }
        Some(s)
    }
}

/// A "bytes block" (the design/canvas tables) — read via StartPutBytes/PutBytes in the original:
/// fields are packed raw, in a fixed order, with no per-field tags. Strings inside a block are
/// `[u16 byte-length][UTF-16LE]`.
pub struct BytesBlock<'a> {
    b: &'a [u8],
    p: usize,
}

impl<'a> BytesBlock<'a> {
    pub fn new(b: &'a [u8]) -> Self {
        BytesBlock { b, p: 0 }
    }
    /// A string in a bytes-block: [i16 charCount guard (-1=null, 0=empty)][u16 byteLen][UTF-16LE].
    pub fn str_u16(&mut self) -> Option<String> {
        let guard = self.u16()? as i16;
        if guard <= 0 {
            return Some(String::new());
        }
        let n = self.u16()? as usize; // byte length
        if self.p + n > self.b.len() {
            return None;
        }
        let s = &self.b[self.p..self.p + n];
        self.p += n;
        let u: Vec<u16> = s.chunks(2).filter(|c| c.len() == 2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        Some(String::from_utf16_lossy(&u))
    }
    pub fn u16(&mut self) -> Option<u16> {
        if self.p + 2 > self.b.len() {
            return None;
        }
        let v = u16::from_le_bytes([self.b[self.p], self.b[self.p + 1]]);
        self.p += 2;
        Some(v)
    }
    pub fn i32(&mut self) -> Option<i32> {
        if self.p + 4 > self.b.len() {
            return None;
        }
        let v = i32::from_le_bytes(self.b[self.p..self.p + 4].try_into().ok()?);
        self.p += 4;
        Some(v)
    }
    pub fn remaining(&self) -> usize {
        self.b.len().saturating_sub(self.p)
    }
}
