# pd2 — reader for PatternMagic II / CREACOMPO GLOBAL `.pd2` files

A clean-room Rust reader for the native pattern format of CREACOMPO GLOBAL / PatternMagic II
(Toray ACS). Written for **interoperability** — to let FashionCraft import patterns authored in
PatternMagic — from an independently reverse-engineered specification of the file format. No code
from the original application is copied here; see `docs/patternmagic/README.md` for the provenance
and clean-room stance.

## Status

| Layer | State |
|---|---|
| Container header (signature, `CREA2PMGR`, strings, sub-info, body length) | ✅ complete, validated to EOF on all samples |
| Body codec: RC2-CBC (both key variants) → raw DEFLATE | ✅ complete, decodes v1 / v5 / v8 samples |
| Tagged primitive record stream (`DataKind` 0–25) | ✅ complete |
| Top-of-file tables (`Summary`: names, counts, sizes) | ✅ complete |
| MF geometry (kinds 26–36: points, lines, arcs, curves) | ✅ complete |
| Boundary-geometry block parsers (Line/Curve/Arc) | ✅ complete, unit-tested + checked on real bytes |
| Structural piece extractor (reflection traversal → panels) | 📋 deferred — full schema captured in `docs/patternmagic/piece-schema.md` |

## Usage

```
cargo run --manifest-path crates/pd2/Cargo.toml --bin pd2dump -- <file.pd2> [max_records]
```

`pd2::Pd2File::open(path)` parses the container and decodes the body; `Pd2File::records()` walks the
tagged record stream; `pd2::model::Summary::parse(&file)` extracts the document metadata and counts.

## Integration plan

The reader is a standalone crate for now so the main FashionCraft crate keeps building standalone
(per `AGENTS.md`). Once the geometry/panel layer is done, a `pd2_import` module in the main crate
will turn a decoded `Pd2File` into editable panels through one `authoring::Edit`, mirroring
`pattern_import.rs` / `dxf_import.rs`.
