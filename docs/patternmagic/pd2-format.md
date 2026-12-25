# The `.pd2` file format (reverse-engineered specification)

Native pattern format of CREACOMPO GLOBAL / PatternMagic II. This is an independently derived
specification used to build the clean-room reader in `crates/pd2`. Validated against three real
samples spanning three format versions (file versions 1.00, 5.00, 8.00).

## Container

All multi-byte integers are little-endian. Strings in the header are UTF-16LE.

| Field | Bytes | Notes |
|---|---|---|
| Signature | 2 | `FF FE` for file version Major < 11; a per-install registry value (observed `00 00`) for Major ≥ 11 |
| Magic | 22 | UTF-16LE `"CREA2PMGR D"` |
| 5 × header string | var | each = `[len:u8][0x10][UTF-16LE len bytes]`: `"Ver."+version`, `"0000"`, `"YYYY/MM/DD"`, DocumentName, ProductName (data omitted when len 0) |
| Marker | 2 | if byte[1] == 1, a sub-info block follows |
| Sub-info | var | `[i32 len][bytes][2-byte marker]` — present when marker[1]==1; itself encoded with the default codec/key |
| Body | var | `[i32 len][bytes]` |

The file version is parsed from the `"Ver.X.YY"` string; internally the data version is `(X+3, YY)`.

## Body codec

```
on read:  body ── RC2-CBC decrypt ──▶ raw DEFLATE inflate ──▶ payload
on write: payload ── DEFLATE deflate ──▶ RC2-CBC encrypt ──▶ body
```

- **DEFLATE** is raw (no zlib/gzip header) — inflate with a raw-deflate decoder (`wbits = -15`).
- **RC2** is CBC, **effective key length 128 bits**. The key material is the Base64-decode of a key
  string; the RC2 **Key** is that resized to 16 bytes and the **IV** resized to 8 bytes, where
  "resize" means: if shorter-or-equal, copy and zero-pad; if longer, XOR-fold (`a[j % n] ^= src[j]`).
- **Which key:** the sub-info may carry the body's key string; use it when present. Otherwise the
  built-in default applies — file version Major < 11 uses one default, Major ≥ 11 the other (the
  reader tries the stored key, then one default, then the other, so it is version-independent).
- Body length is always a multiple of the 8-byte RC2 block; trailing PKCS7 padding is harmless
  because the DEFLATE stream ends before it.

## Payload: the tagged record stream

The decompressed payload is a sequence of self-describing records:

```
[Major:u8][Minor:u8][kind:u8][count:u16][value]
```

The `[Major][Minor]` is a per-record version; a reader skips records newer than its own version
(forward compatibility). `count` is the element/length count for variable kinds, 0 for scalars.

`kind` (`DataKind`) value encodings:

| kind | type | value |
|---|---|---|
| 0 | bool | 1 byte |
| 1 | byte | 1 byte |
| 2 | byte[] | `count` bytes |
| 3 | long binary | `[i32 len][bytes]` |
| 4 | char | 2 bytes (UTF-16) |
| 5 | char[] | `count`×2 bytes |
| 6 | decimal | .NET decimal |
| 7 | double | 8 bytes IEEE-754 |
| 8, 13 | float | 4 bytes |
| 9 | i16 | 2 bytes |
| 10 | i32 | 4 bytes |
| 11 | i64 | 8 bytes |
| 12 | sbyte | 1 byte |
| 14 | string | .NET `BinaryReader` string (7-bit length prefix, UTF-8) |
| 15 | u16 | 2 bytes |
| 16 | u32 | 4 bytes |
| 17 | u64 | 8 bytes |
| 18 | Guid | 16 bytes |
| 19 | DateTime | i64 (`DateTime.FromBinary`) |
| 20–25 | i16[]/i32[]/i64[]/u16[]/u32[]/u64[] | `count` elements |
| 26–36 | MF geometry | MFRect(26), MFPoint(27), MFSize(28), MFVector(29), MFRectR(30), MFAbstractPath(31: line/arc/curve), MFPoint[](34), MF3DPoint(35), MF3DVector(36) — self-describing, see below |

### MF geometry byte layouts

Coordinates use a **fixed-point scale of 100000**: a coordinate is stored as `int32 = round(v×100000)`
when it is integral and in range, else as an 8-byte `f64`. A per-coordinate selector byte says which.
Decode: int32 value → `v = i / 100000.0` (with `i == i32::MIN` → −∞, `i == i32::MAX` → +∞); f64 used as-is.

- **MFPoint** = `[flag:u8][x][y]`, where flag selects the x/y encodings: `0` = x i32, y i32; `1` = x i32,
  y f64; `2` = x f64, y i32; `3` = x f64, y f64. Total 9 / 13 / 13 / 17 bytes.
- **MFSize**, **MFVector** — same shape as MFPoint (two scaled scalars + a flag).
- **MF3DPoint** — three scaled scalars + flag(s).
- **MFLine** = MFPoint `start` + MFPoint `end`.
- **MFCurve** = four MFPoints: `start`, `startCtrl`, `endCtrl`, `end` → a **cubic Bézier** segment.
- **MFArc** = `[startRadian:f64][sweepRadian:f64]` + MFCircle(`center`:MFPoint + `radius`:f64). Angles are
  plain doubles (not scaled).
- **MFRect** = MFPoint `origin` + MFSize `size`; **MFRectR** = MFRect + rotation angle.

In the record stream these are self-describing: the reader reads the selector byte(s)
(`GetByteTypeArrayLength`) then the flag-dependent data (`GetByteArrayLength(flag)`); the record's
`count` field is 0 for them.

### Bytes blocks

Several tables (design metadata, canvas table, per-layer header) are written as a single `byte[]`
record whose contents are then read field-by-field in a fixed order, with **no per-field tags**.
Inside such a block, a string is `[i16 charCount guard: -1=null, 0=empty][u16 byteLen][UTF-16LE]`.

## Top-of-file structure (walked in order)

1. `i32 layerCount`, `i32 partsInLayer0`, `i32 graffitiCount`
2. design-table `byte[]`: DocumentName, ProductName, CanvasComment, (reserved), 6× DB item
   (symbol+caption), OriginalDataBaseKey, flags, version, make/update dates …
3. canvas-table `byte[]`: PartsCount (u32), SizeCount (u16), DesignMasterSize (u16)
4. parts-label dictionary, then per layer: header block + pieces (each piece via its own `ReadSelf`
   — outline graphics, notches, darts, grainlines), images; then graffiti layers and sim results.

Steps 1–3 are implemented (`pd2::model::Summary`). Step 4's per-graphic schemas are the next layer.
