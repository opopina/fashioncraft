# PatternMagic II / CREACOMPO interoperability & feature harvest

This folder documents an effort to let FashionCraft **read patterns from** and **learn
pattern-engineering techniques from** CREACOMPO GLOBAL / PatternMagic II (Toray ACS, internal
codename "Milan"), an established commercial apparel-CAD system.

## Provenance & clean-room stance

PatternMagic II is proprietary. This work was undertaken as **authorized reverse engineering** for
interoperability and reimplementation. The discipline applied throughout:

- **File-format reading is interoperability.** The `.pd2` reader (`crates/pd2`) is written against an
  independently reverse-engineered *specification* of the byte layout — field order, framing,
  compression and cipher parameters — not by transliterating the original application's code. A
  format reader lets users get their own data out; the format itself is the interoperable part.
- **Everything else is clean-room ideas, not code.** Where PatternMagic's design informs new
  FashionCraft features (seam-allowance treatments, notch systems, grading vocabulary), we take the
  *approach, the vocabulary and the data*, and reimplement independently. No proprietary source is
  copied into this MIT-licensed project.
- **Data assets** (size systems, standard bodies, grade tables, sample patterns) are treated as
  interop/test material, harvested with the system's own documented mechanisms.

> Note for maintainers: these notes and the reader are kept on a feature branch and committed
> locally. Before anything here is published, review what detail about a third-party commercial
> format should live in a public repository vs. internal notes.

## Documents

- [`pd2-format.md`](pd2-format.md) — the reverse-engineered `.pd2` container + body-codec + record
  spec that `crates/pd2` implements.
- `app-capabilities.md` *(planned)* — the whole-app capability map and what to clean-room into
  FashionCraft (seam allowance, notches, grading, measurements, nesting), with the managed/native
  boundary.

## Geometry import — working path

PatternMagic geometry imports into FashionCraft today via its **DXF-AAMA** export, which FashionCraft
already reads: all 21 jacket pieces and 10 one-piece-dress pieces import with boundaries, grade
points and notches (see `dxf-import.md`, regression test `tests/patternmagic_dxf.rs`). Use this for
geometry; the native `.pd2` reader is for metadata + format knowledge.

## Roadmap for this effort

1. **`.pd2` reader** — container, body codec and primitive/geometry decoding are done and validated
   (see `pd2-format.md`). The structural piece extractor (reflection traversal that attributes
   geometry to pieces) is **deferred**; its complete schema is captured in `piece-schema.md` so it
   can resume without re-deriving. Remaining there: per-type reflection version-group counts, the
   `PMCanvas` sub-object schemas, and mapping decoded pieces → FashionCraft panels.
2. **Data harvest** — DONE. The master databases open directly with `mdbtools` (not actually
   encrypted); see `master-data.md`. Recovered a ~167-code grade-point/measurement dictionary,
   per-garment-type panel→grade-point mappings, grade-rule sets and size-pitch tables, plus a
   261-entry English piece-name taxonomy. Full exports kept local (`_assets/mdb_csv/`).
3. **Seam-allowance code engine** — STARTED. FashionCraft already has a capable SA engine (7 corner
   treatments + self-intersection refusal); added the `SaCode` industrial-finish preset layer on top
   (see `seam-allowance.md`). The genuine gap — tapered/variable-width allowance — is specified there
   as an owner-reviewed change (it needs a codebase-wide struct-field refactor).
