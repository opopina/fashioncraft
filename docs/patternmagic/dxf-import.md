# Importing PatternMagic / CREACOMPO patterns via DXF-AAMA

This is the **working, recommended path** for getting PatternMagic II / CREACOMPO GLOBAL patterns
into FashionCraft today. PatternMagic exports the industry-standard **DXF-AAMA** interchange format,
and FashionCraft already reads it (`src/garment/dxf_aama/`) — so no new import code is needed.

## Workflow

1. In PatternMagic, export the pattern to DXF (its `XMMfcConvertDxfPlugin` / "Convert DXF"). Both the
   `.dxf` and `.aam` extensions it produces are DXF-AAMA text.
2. In FashionCraft, open the file through the pattern-import flow (the same one that reads any
   DXF-AAMA / DXF-ASTM pattern). Each DXF BLOCK becomes an editable panel.

## Verified against the sample exports

Checked with `cloth-template dxf-inspect` on the bundled CREACOMPO samples:

| File | Pieces | Imported with a usable boundary |
|---|---|---|
| `ACS-Jacket.dxf` | 21 | 21 / 21 |
| `ACS-OnePiece.aam` | 10 | 10 / 10 |

FashionCraft's reader identifies the author (`TORAY A.C.S CREACOMPO`), selects the AAMA dialect, and
imports each piece's boundary polyline, internal lines, notches, grade points, grain, name, size and
quantity. For the jacket: 21 panels, 619 grade points, 67 notches, with real-world piece dimensions
(e.g. 651.6 × 271.4 mm).

## Known, benign import notes (FashionCraft's existing DXF behaviour, not PatternMagic-specific)

- Drill holes and some notches very close to a boundary end are reported and skipped.
- Curved boundaries are flattened to polylines within a small tolerance.
- Piece texts (QUANTITY / ANNOTATION) are kept as the panel's cutting notes.

## Relationship to the native `.pd2` reader

The native `.pd2` reader (`crates/pd2`) decodes the container, body codec, primitive stream and MF
geometry, and is the right tool for `.pd2` **metadata**. For **geometry**, DXF-AAMA is more robust:
reaching piece geometry inside a `.pd2` requires traversing the whole document, which on the
available samples is blocked by un-decompilable (hollow) methods and large populated metadata
subtrees (see `piece-schema.md`). Use DXF for geometry; use the native reader for format knowledge
and metadata, and finish the native extractor only if the hollow methods are recovered (by
IL-disassembling the rebuilt DLLs, since their IL is present — dnSpy merely failed to lower it to C#).
