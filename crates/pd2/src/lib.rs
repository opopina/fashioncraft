//! Reader for PatternMagic II / CREACOMPO GLOBAL `.pd2` pattern files.
//!
//! Clean-room implementation written from a reverse-engineered specification of the
//! format (see `pd2-format-spec`), NOT transliterated from the original application.
//!
//! Container (validated against real samples; the header parse lands exactly on EOF):
//!   [2] signature (FF FE for file version Major<11, else a registry value, e.g. 00 00)
//!   [22] UTF-16LE "CREA2PMGR D"
//!   5x length-prefixed strings, each = [len:u8][0x10][UTF-16LE data]:
//!       "Ver."+version, "0000", "YYYY/MM/DD", DocumentName, ProductName
//!   [2] marker; if marker[1]==1: [i32 len][sub-info][2 marker]   (sub-info = SHINOMA codec)
//!   [i32 len][body]
//!
//! Body codec: RC2-CBC (effective 128-bit)  ->  raw DEFLATE.
//!   Key: Base64-decode a key string -> bytes; RC2 Key = resize(bytes,16), IV = resize(bytes,8).
//!   resize(): if src<=dst copy+zero-pad; if src>dst XOR-fold (a[j % dst] ^= src[j]).
//!   Default key for unencrypted files is the one stored in the sub-info, else "SHINOMA".
//!
//! Decompressed payload = a stream of tagged records:
//!   [Major:u8][Minor:u8][kind:u8][count:u16 LE][value]      (records newer than the
//!   reader version are skipped). `DataKind` value encodings are in `Value::read`.

use std::io::Read;

pub mod geom;
pub mod model;
pub mod piece;
pub mod walk;

/// Base64 of UTF-16LE "SHINOMA" — default body key for file version Major < 11.
pub const KEY_SHINOMA: &str = "UwBIAEkATgBPAE0AQQA=";
/// Second built-in key ("dbCryptoKey") — used by Major >= 11 files; also stored in sub-info.
pub const KEY_DBCRYPTO: &str = "IwBiACIAOAAAAE0ADwAcAA==";

#[derive(Debug, thiserror::Error)]
pub enum Pd2Error {
    #[error("not a CREA2PMGR .pd2 file")]
    BadMagic,
    #[error("truncated at {0}")]
    Truncated(&'static str),
    #[error("RC2 body did not inflate (wrong key?)")]
    BadBody,
    #[error("unknown DataKind {0}")]
    UnknownKind(u8),
    #[error("expected {0} record, found {1}")]
    Unexpected(&'static str, &'static str),
    #[error("malformed {0}")]
    Malformed(&'static str),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

/// Short name of a value's kind, for error messages.
pub fn kind_name(v: &Value) -> &'static str {
    match v {
        Value::Bool(_) => "bool",
        Value::Byte(_) => "byte",
        Value::Bytes(_) => "bytes",
        Value::Char(_) => "char",
        Value::Chars(_) => "chars",
        Value::Decimal(_) => "decimal",
        Value::Double(_) => "double",
        Value::Float(_) => "float",
        Value::Short(_) => "short",
        Value::Int(_) => "int",
        Value::Long(_) => "long",
        Value::SByte(_) => "sbyte",
        Value::Str(_) => "str",
        Value::UShort(_) => "ushort",
        Value::UInt(_) => "uint",
        Value::ULong(_) => "ulong",
        Value::Guid(_) => "guid",
        Value::DateTime(_) => "datetime",
        Value::ShortArr(_) | Value::IntArr(_) | Value::LongArr(_) | Value::UShortArr(_)
        | Value::UIntArr(_) | Value::ULongArr(_) => "array",
        Value::Point(_) | Value::Point3(_) | Value::Size(_) | Value::Rect(_)
        | Value::Path(_) | Value::PointArr(_) => "geom",
    }
}

type R<T> = Result<T, Pd2Error>;

/// Parsed container header plus the decoded (decrypted+inflated) payload.
pub struct Pd2File {
    pub version: String,     // e.g. "8.00"
    pub date: String,        // "YYYY/MM/DD"
    pub document_name: String,
    pub product_name: String,
    pub encrypted: bool,     // true if sub-info carried an explicit encrypt key
    pub payload: Vec<u8>,    // decompressed tagged-record stream
}

impl Pd2File {
    pub fn open(path: impl AsRef<std::path::Path>) -> R<Pd2File> {
        Self::parse(&std::fs::read(path)?)
    }

    pub fn parse(bytes: &[u8]) -> R<Pd2File> {
        let mut c = Cur { b: bytes, p: 0 };
        c.skip(2, "signature")?;             // signature
        // "CREA2PMGR D" is 22 UTF-16 bytes; sanity-check the magic.
        let magic = c.take(22, "magic")?;
        if &magic[0..18] != b"C\0R\0E\0A\x002\0P\0M\0G\0R\0" {
            return Err(Pd2Error::BadMagic);
        }
        let _ver_field = c.pstr()?;          // "Ver.8.00"
        let version = _ver_field.strip_prefix("Ver.").unwrap_or(&_ver_field).to_string();
        let _zero = c.pstr()?;               // "0000"
        let date = c.pstr()?;                // "YYYY/MM/DD"
        let document_name = c.pstr()?;
        let product_name = c.pstr()?;        // may be empty (len 0)

        let marker = c.take(2, "marker")?;
        let mut body_key = KEY_SHINOMA.to_string();
        let mut encrypted = false;
        if marker[1] == 1 {
            let sub_len = c.i32("subinfo len")? as usize;
            let sub = c.take(sub_len, "subinfo")?.to_vec();
            c.skip(2, "subinfo marker")?;
            // Sub-info is itself SHINOMA-encoded; it may carry the body's encrypt key.
            if let Ok(plain) = decode_body(&sub, KEY_SHINOMA) {
                if let Some(k) = extract_subinfo_key(&plain) {
                    body_key = k;
                    encrypted = true;
                }
            }
        }
        let body_len = c.i32("body len")? as usize;
        let body = c.take(body_len, "body")?;
        // Unencrypted Major>=11 files store the dbCrypto key in the sub-info; if parsing the
        // sub-info found none but SHINOMA fails, fall back to the dbCrypto constant.
        let payload = decode_body(body, &body_key)
            .or_else(|_| decode_body(body, KEY_DBCRYPTO))
            .map_err(|_| Pd2Error::BadBody)?;

        Ok(Pd2File { version, date, document_name, product_name, encrypted, payload })
    }

    /// A record reader positioned at the start of the payload.
    pub fn records(&self) -> Reader<'_> {
        Reader { b: &self.payload, p: 0, last_ver: (0, 0) }
    }
}

/// RC2-CBC decrypt (effective 128-bit) then raw-inflate.
pub fn decode_body(body: &[u8], key_b64: &str) -> R<Vec<u8>> {
    let raw = base64_decode(key_b64);
    let key = resize(&raw, 16);
    let iv = resize(&raw, 8);
    let dec = rc2_cbc_decrypt(&key, &iv, body);
    let mut out = Vec::new();
    flate2::read::DeflateDecoder::new(&dec[..])
        .read_to_end(&mut out)
        .map_err(|_| Pd2Error::BadBody)?;
    if out.is_empty() {
        return Err(Pd2Error::BadBody);
    }
    Ok(out)
}

/// Resize a key-material array exactly as the original `ResizeBytesArray`:
/// grow => copy + zero-pad; shrink => XOR-fold into the smaller array.
fn resize(src: &[u8], n: usize) -> Vec<u8> {
    let mut a = vec![0u8; n];
    if src.len() <= n {
        a[..src.len()].copy_from_slice(src);
    } else {
        let mut k = 0usize;
        for &byte in src {
            a[k] ^= byte;
            k = (k + 1) % n;
        }
    }
    a
}

/// RC2-CBC decrypt with no unpadding (body length is always a multiple of the 8-byte block;
/// trailing PKCS7 padding is harmless — the deflate stream ends before it).
fn rc2_cbc_decrypt(key: &[u8], iv: &[u8], data: &[u8]) -> Vec<u8> {
    use cipher::BlockDecrypt;
    let cipher = rc2::Rc2::new_with_eff_key_len(key, 128);
    let mut out = vec![0u8; data.len()];
    let mut prev = [0u8; 8];
    prev.copy_from_slice(&iv[..8]);
    for (i, chunk) in data.chunks(8).enumerate() {
        if chunk.len() < 8 {
            break;
        }
        let mut block = [0u8; 8];
        block.copy_from_slice(chunk);
        let cipher_block = block;
        cipher.decrypt_block((&mut block).into());
        for j in 0..8 {
            block[j] ^= prev[j];
        }
        prev = cipher_block;
        out[i * 8..i * 8 + 8].copy_from_slice(&block);
    }
    out
}

/// Pull the stored encrypt-key string (UTF-16LE Base64 token) out of a decoded sub-info blob.
/// The sub-info holds [version][bool hasKey][key bytes][bool hasPw][pw bytes]; rather than fully
/// re-parse it, we locate the embedded Base64 token, which is what the body key is keyed from.
fn extract_subinfo_key(plain: &[u8]) -> Option<String> {
    // Decode UTF-16LE then scan for a base64-looking token ending in '=='/'=' of plausible length.
    let s: String = plain
        .chunks(2)
        .filter(|c| c.len() == 2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .filter(|&u| u != 0)
        .filter_map(|u| char::from_u32(u as u32))
        .collect();
    // Known key tokens are short; find the longest base64 run.
    let is_b64 = |ch: char| ch.is_ascii_alphanumeric() || ch == '+' || ch == '/' || ch == '=';
    let mut best = String::new();
    let mut cur = String::new();
    for ch in s.chars() {
        if is_b64(ch) {
            cur.push(ch);
        } else {
            if cur.len() > best.len() {
                best = cur.clone();
            }
            cur.clear();
        }
    }
    if cur.len() > best.len() {
        best = cur;
    }
    if best.len() >= 12 && best.ends_with('=') {
        Some(best)
    } else {
        None
    }
}

fn base64_decode(s: &str) -> Vec<u8> {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.decode(s).unwrap_or_default()
}

// ---- low-level cursor over the container header ----

struct Cur<'a> {
    b: &'a [u8],
    p: usize,
}
impl<'a> Cur<'a> {
    fn take(&mut self, n: usize, what: &'static str) -> R<&'a [u8]> {
        if self.p + n > self.b.len() {
            return Err(Pd2Error::Truncated(what));
        }
        let s = &self.b[self.p..self.p + n];
        self.p += n;
        Ok(s)
    }
    fn skip(&mut self, n: usize, what: &'static str) -> R<()> {
        self.take(n, what).map(|_| ())
    }
    fn i32(&mut self, what: &'static str) -> R<i32> {
        let s = self.take(4, what)?;
        Ok(i32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }
    /// A header string: [len:u8][0x10 type][UTF-16LE data].
    fn pstr(&mut self) -> R<String> {
        let len = self.take(1, "pstr len")?[0] as usize;
        self.skip(1, "pstr type")?; // 0x10
        let data = self.take(len, "pstr data")?;
        Ok(utf16le(data))
    }
}

fn utf16le(b: &[u8]) -> String {
    let u: Vec<u16> = b.chunks(2).filter(|c| c.len() == 2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    String::from_utf16_lossy(&u)
}

// ---- the tagged record stream ----

/// A decoded value from the payload record stream (DataKind-tagged).
#[derive(Debug, Clone)]
pub enum Value {
    Bool(bool),
    Byte(u8),
    Bytes(Vec<u8>),
    Char(char),
    Chars(String),
    Decimal(String),
    Double(f64),
    Float(f32),
    Short(i16),
    Int(i32),
    Long(i64),
    SByte(i8),
    Str(String),
    UShort(u16),
    UInt(u32),
    ULong(u64),
    Guid([u8; 16]),
    DateTime(i64),
    ShortArr(Vec<i16>),
    IntArr(Vec<i32>),
    LongArr(Vec<i64>),
    UShortArr(Vec<u16>),
    UIntArr(Vec<u32>),
    ULongArr(Vec<u64>),
    // MF geometry (kinds 26..=36)
    Point(geom::Point),
    Point3(geom::Point3),
    Size(geom::Size),
    Rect(geom::Rect),
    Path(geom::Path),
    PointArr(Vec<geom::Point>),
}

impl Value {
    pub fn as_i32(&self) -> Option<i32> {
        match self {
            Value::Int(v) => Some(*v),
            Value::Short(v) => Some(*v as i32),
            Value::UShort(v) => Some(*v as i32),
            Value::UInt(v) => Some(*v as i32),
            Value::Byte(v) => Some(*v as i32),
            Value::SByte(v) => Some(*v as i32),
            Value::ULong(v) => Some(*v as i32),
            Value::Long(v) => Some(*v as i32),
            _ => None,
        }
    }
}

/// Cursor over the decompressed payload, reading tagged records.
pub struct Reader<'a> {
    b: &'a [u8],
    p: usize,
    /// `(Major, Minor)` version of the most recently read record.
    pub last_ver: (u8, u8),
}

impl<'a> Reader<'a> {
    pub fn pos(&self) -> usize { self.p }
    pub fn remaining(&self) -> usize { self.b.len().saturating_sub(self.p) }
    pub fn at_end(&self) -> bool { self.p >= self.b.len() }

    fn u8(&mut self) -> R<u8> {
        let v = *self.b.get(self.p).ok_or(Pd2Error::Truncated("u8"))?;
        self.p += 1;
        Ok(v)
    }
    fn u16(&mut self) -> R<u16> {
        let s = self.bytes(2)?;
        Ok(u16::from_le_bytes([s[0], s[1]]))
    }
    fn bytes(&mut self, n: usize) -> R<&'a [u8]> {
        if self.p + n > self.b.len() {
            return Err(Pd2Error::Truncated("bytes"));
        }
        let s = &self.b[self.p..self.p + n];
        self.p += n;
        Ok(s)
    }

    /// Read one record and require it to be an `i32`.
    pub fn read_int(&mut self) -> R<i32> {
        match self.read()? {
            Value::Int(v) => Ok(v),
            other => Err(Pd2Error::Unexpected("i32", kind_name(&other))),
        }
    }
    /// Read one record and require it to be a bool.
    pub fn read_bool(&mut self) -> R<bool> {
        match self.read()? {
            Value::Bool(v) => Ok(v),
            other => Err(Pd2Error::Unexpected("bool", kind_name(&other))),
        }
    }
    /// Read one record and require it to be a byte block.
    pub fn read_block(&mut self) -> R<Vec<u8>> {
        match self.read()? {
            Value::Bytes(v) => Ok(v),
            other => Err(Pd2Error::Unexpected("bytes", kind_name(&other))),
        }
    }
    /// Read one record and require it to be a u64/ulong.
    pub fn read_u64(&mut self) -> R<u64> {
        match self.read()? {
            Value::ULong(v) => Ok(v),
            Value::Long(v) => Ok(v as u64),
            other => Err(Pd2Error::Unexpected("u64", kind_name(&other))),
        }
    }
    /// Read one record and require it to be a Guid.
    pub fn read_guid(&mut self) -> R<[u8; 16]> {
        match self.read()? {
            Value::Guid(g) => Ok(g),
            other => Err(Pd2Error::Unexpected("guid", kind_name(&other))),
        }
    }
    /// Read one record and require it to be a byte.
    pub fn read_byte(&mut self) -> R<u8> {
        match self.read()? {
            Value::Byte(v) => Ok(v),
            Value::SByte(v) => Ok(v as u8),
            other => Err(Pd2Error::Unexpected("byte", kind_name(&other))),
        }
    }
    /// Read one record and require it to be a u32/uint.
    pub fn read_u32_val(&mut self) -> R<u32> {
        match self.read()? {
            Value::UInt(v) => Ok(v),
            Value::Int(v) => Ok(v as u32),
            other => Err(Pd2Error::Unexpected("u32", kind_name(&other))),
        }
    }
    /// Read one record and require it to be a u16/ushort.
    pub fn read_u16_val(&mut self) -> R<u16> {
        match self.read()? {
            Value::UShort(v) => Ok(v),
            Value::Short(v) => Ok(v as u16),
            other => Err(Pd2Error::Unexpected("u16", kind_name(&other))),
        }
    }
    /// Skip one record of any kind.
    pub fn skip(&mut self) -> R<()> {
        self.read().map(|_| ())
    }

    /// Peek whether the next record is a byte-block (`DataKind::Bytes` == 2) without consuming.
    /// Mirrors the C# `ReadBinary(dbver) as byte[]` reflection read, which yields a usable block
    /// only when one is actually present (and otherwise leaves the stream positioned for the next
    /// read), so a version group with no stored block contributes zero records here.
    pub fn peek_is_bytes(&self) -> bool {
        self.b.get(self.p + 2).copied() == Some(2)
    }

    /// Non-destructive hex dump of the next `n` payload bytes (diagnostics only).
    pub fn peek_hex(&self, n: usize) -> String {
        let end = (self.p + n).min(self.b.len());
        self.b[self.p..end]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Non-destructive decode of the next `n` records as `@pos vMaj.Min kind[count]`
    /// (diagnostics only) — uses the same `read()` logic so value sizes are exact.
    pub fn dump_records(&self, n: usize) -> String {
        let mut c = Reader { b: self.b, p: self.p, last_ver: self.last_ver };
        let mut out = Vec::new();
        for _ in 0..n {
            let pos = c.p;
            match c.read() {
                Ok(v) => {
                    let val = match &v {
                        Value::Bool(b) => format!("={b}"),
                        Value::Byte(b) => format!("={b}"),
                        Value::Int(i) => format!("={i}"),
                        Value::UInt(i) => format!("={i}"),
                        Value::Short(i) => format!("={i}"),
                        Value::UShort(i) => format!("={i}"),
                        Value::ULong(i) => format!("={i}"),
                        Value::Bytes(b) => {
                            let mut s = format!("[{}]", b.len());
                            if b.len() >= 4 {
                                let t = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
                                s.push_str(&format!(" u32={t}"));
                            }
                            if b.len() == 12 {
                                let ser = u64::from_le_bytes(b[4..12].try_into().unwrap());
                                s.push_str(&format!(" ser={ser}"));
                            }
                            s
                        }
                        _ => String::new(),
                    };
                    out.push(format!("@{pos} v{}.{} {}{}", c.last_ver.0, c.last_ver.1, kind_name(&v), val))
                }
                Err(e) => {
                    out.push(format!("@{pos} ERR {e}"));
                    break;
                }
            }
        }
        out.join("\n")
    }

    /// Read one record: [Major u8][Minor u8][kind u8][count u16][value].
    /// (Version gating is ignored — we keep every record.)
    pub fn read(&mut self) -> R<Value> {
        let major = self.u8()?;
        let minor = self.u8()?;
        self.last_ver = (major, minor);
        let kind = self.u8()?;
        let count = self.u16()? as usize;
        self.value(kind, count)
    }

    fn value(&mut self, kind: u8, count: usize) -> R<Value> {
        Ok(match kind {
            0 => Value::Bool(self.u8()? != 0),
            1 => Value::Byte(self.u8()?),
            2 => Value::Bytes(self.bytes(count)?.to_vec()),
            3 => {
                let n = {
                    let s = self.bytes(4)?;
                    i32::from_le_bytes([s[0], s[1], s[2], s[3]]) as usize
                };
                Value::Bytes(self.bytes(n)?.to_vec())
            }
            4 => Value::Char(char::from_u32(self.u16()? as u32).unwrap_or('\u{FFFD}')),
            5 => Value::Chars(utf16le(self.bytes(count * 2)?)),
            6 => Value::Decimal(utf16le(self.bytes(count)?)), // 16-byte .NET decimal in practice; count-based here
            7 => {
                let s = self.bytes(8)?;
                Value::Double(f64::from_le_bytes(s.try_into().unwrap()))
            }
            8 | 13 => {
                let s = self.bytes(4)?;
                Value::Float(f32::from_le_bytes(s.try_into().unwrap()))
            }
            9 => Value::Short(self.u16()? as i16),
            10 => {
                let s = self.bytes(4)?;
                Value::Int(i32::from_le_bytes(s.try_into().unwrap()))
            }
            11 => {
                let s = self.bytes(8)?;
                Value::Long(i64::from_le_bytes(s.try_into().unwrap()))
            }
            12 => Value::SByte(self.u8()? as i8),
            14 => Value::Str(self.net_string()?),
            15 => Value::UShort(self.u16()?),
            16 => {
                let s = self.bytes(4)?;
                Value::UInt(u32::from_le_bytes(s.try_into().unwrap()))
            }
            17 => {
                let s = self.bytes(8)?;
                Value::ULong(u64::from_le_bytes(s.try_into().unwrap()))
            }
            18 => Value::Guid(self.bytes(16)?.try_into().unwrap()),
            19 => {
                let s = self.bytes(8)?;
                Value::DateTime(i64::from_le_bytes(s.try_into().unwrap()))
            }
            20 => Value::ShortArr((0..count).map(|_| self.u16().map(|v| v as i16)).collect::<R<_>>()?),
            21 => Value::IntArr((0..count).map(|_| {
                let s = self.bytes(4)?; Ok(i32::from_le_bytes(s.try_into().unwrap()))
            }).collect::<R<_>>()?),
            22 => Value::LongArr((0..count).map(|_| {
                let s = self.bytes(8)?; Ok(i64::from_le_bytes(s.try_into().unwrap()))
            }).collect::<R<_>>()?),
            23 => Value::UShortArr((0..count).map(|_| self.u16()).collect::<R<_>>()?),
            24 => Value::UIntArr((0..count).map(|_| {
                let s = self.bytes(4)?; Ok(u32::from_le_bytes(s.try_into().unwrap()))
            }).collect::<R<_>>()?),
            25 => Value::ULongArr((0..count).map(|_| {
                let s = self.bytes(8)?; Ok(u64::from_le_bytes(s.try_into().unwrap()))
            }).collect::<R<_>>()?),
            // MF geometry (26..=36): self-describing. Decode from the current position with a
            // geometry cursor, then advance past exactly what it consumed.
            26..=36 => {
                let mut g = geom::GCur::new(&self.b[self.p..]);
                let v = match kind {
                    26 => Value::Rect(g.rect().ok_or(Pd2Error::Truncated("rect"))?),
                    27 => Value::Point(g.point().ok_or(Pd2Error::Truncated("point"))?),
                    28 => Value::Size(g.size().ok_or(Pd2Error::Truncated("size"))?),
                    29 => Value::Point({
                        let p = g.point().ok_or(Pd2Error::Truncated("vector"))?;
                        p // MFVector shares the point layout
                    }),
                    30 => {
                        // MFRectR = MFRect + rotation angle (flag-tagged scalar). Surface the rect.
                        let r = g.rect().ok_or(Pd2Error::Truncated("rectr"))?;
                        g.tagged_scalar().ok_or(Pd2Error::Truncated("rectr angle"))?;
                        Value::Rect(r)
                    }
                    31 => Value::Path(g.path().ok_or(Pd2Error::Truncated("path"))?),
                    34 => {
                        let mut pts = Vec::with_capacity(count);
                        for _ in 0..count {
                            pts.push(g.point().ok_or(Pd2Error::Truncated("pointarr"))?);
                        }
                        Value::PointArr(pts)
                    }
                    35 => Value::Point3(g.point3().ok_or(Pd2Error::Truncated("3dpoint"))?),
                    36 => Value::Point3(g.point3().ok_or(Pd2Error::Truncated("3dvector"))?),
                    _ => return Err(Pd2Error::UnknownKind(kind)),
                };
                let consumed = g.p;
                self.p += consumed;
                v
            }
            k => return Err(Pd2Error::UnknownKind(k)),
        })
    }

    /// .NET BinaryReader.ReadString: 7-bit-encoded length prefix, then UTF-8.
    fn net_string(&mut self) -> R<String> {
        let mut len = 0usize;
        let mut shift = 0;
        loop {
            let b = self.u8()?;
            len |= ((b & 0x7f) as usize) << shift;
            if b & 0x80 == 0 {
                break;
            }
            shift += 7;
        }
        Ok(String::from_utf8_lossy(self.bytes(len)?).to_string())
    }
}
