# FashionCraft feature backlog (merge/inspiration roadmap)

Prioritized to-do list for later sessions, built from the gap/feature-request analysis across the
reference engines and FashionCraft's own issue tracker (see the memory note
`fashioncraft-feature-demand` and `docs/patternmagic/`). Each item lists the **demand signal**, the
**clean-room source** to lean on, and current **status**. License rule: GPL repos (Seamly2D,
rustle3d) are clean-room *ideas only*; MIT repos (GarmentCode, PatternSoft) port with attribution;
PatternMagic/CREACOMPO is clean-room ideas + harvested data (see `docs/patternmagic/`).

Caveat on demand: engagement on all trackers is low; ranking leans on comment-count, how
foundational an item is, and strategic fit — not vote counts. The strongest signal is *convergence*:
where FashionCraft's own users, a mature GPL CAD, and a commercial CAD all want the same thing.

## P0 — foundational (everything else rides on these)

1. **ID-keyed parametric dependency graph + safe mutation** — stable IDs, safe rename / re-parent /
   cascade-delete, formulas bound to measurements that re-solve on edit. *The single strongest
   convergent signal* (Seamly2D #1348 top-of-tracker/#1678/#906/#237; FashionCraft #25 highest-
   engagement/#34). Clean-room from Seamly2D's `VContainer` + qmuParser engine. Build it into the
   Rust core; it unblocks grading, linked editing, modular patterns and clean file diffs.
   **Status:** not started.

2. **Seam-allowance code engine (finish)** — FashionCraft already has per-edge width + 7 corner
   treatments + self-intersection refusal, and now an `SaCode` preset layer (done). Next:
   **tapered/variable-width (gradient) allowance** — the real industrial gap (PatternMagic Gradient/
   Uneven; Seamly2D per-node SA). Design is in `docs/patternmagic/seam-allowance.md` (safe-by-
   construction). **Status:** SaCode done; tapered SA = owner-reviewed change (needs the
   PolygonPattern `Default`/field refactor across ~112 sites).

## P1 — high-value capabilities

3. **Garment-feature generators** — darts, tucks, pleats, ease/gathers, slash-and-spread, and an
   **offset tool** as first-class parametric objects. Convergent (Seamly2D #819/#94/#36/#55/#369/
   #1472; FashionCraft #66 pleated skirt/#31 darts). Clean-room from Seamly2D + GarmentCode's
   edge/panel operators + PatternMagic `SACommandManager`. Pairs naturally with the AI assistant.

4. **Advanced curve tools** — French curve, arc-through-3-points, tangent constructions, and **G1
   handle snapping** (continuity when a curve meets a line/curve). Seamly2D #34 is the most-discussed
   issue in that tracker (24 comments); also #187/#1120/#869. Clean-room from Seamly2D's spline
   model (endpoint angle + tangent-length). Credibility feature for serious patternmakers.

5. **Trims first-class across 2D / 3D / UV / export** — zippers, buttons, buttonholes editable in the
   2D board and included in UV packing + export. *FashionCraft's own biggest demand cluster*
   (#49/#50/#51/#53 + bug #48). Treat as one initiative; also fixes the field's top cluster.

6. **Measurement & sizing workflow** — measurement-template linking (Seamly2D #131), **CSV /
   FreeSewing / Seamly import with a name-mapping layer** (PatternSoft #41, Seamly2D #149),
   spreadsheet-style multisize (#1768), metric/imperial interchange (#1158), multi-region EU/UK/US
   size labels (PatternSoft #42). Clean-room from PatternSoft/GarmentCode; validate against the
   **harvested PatternMagic grade-point dictionary** (167 points-of-measure, per-garment panel maps)
   in `docs/patternmagic/master-data.md`.

7. **Operations** — move/attach-point-to-point (Seamly2D #93, needed for raglan), segment-level
   selection in mirror/ops (#606), join dissimilar curved edges (#859). Clean-room from Seamly2D.

8. **Marker / nesting / layout** — a Marking mode: auto-nest with grainline constraints, manual
   drag/rotate/flip, fold-aware snapping, yardage, tiled output. Real FashionCraft gap (Seamly2D
   #110/#338/#337/#56/#1286; PatternMagic's Marking mode as reference). Self-contained module.

## P2 — valuable, more contained

9. **2D↔3D bridge polish** — edge-metadata-preserving export so seams sew cleanly in drape (Seamly2D
   #1567/#31); draw-on-avatar → editable pieces (FashionCraft #38); **body-scan import** (OBJ/PLY/
   STL from a phone scan — Seamly2D #32/#33), a genuine gap.

10. **Modular / joinable patterns** — compose a pattern from multiple files at an anchor point
    (jumpsuit = top + bottom; Seamly2D #1343) and master→derived with change propagation (#52). A
    natural fit once the P0 dependency graph exists.

11. **Headless / pipeline UX** — CLI exit codes, draping on imported dense bodies, pose-sequence
    export (Alembic/OBJ). Driven by a real power user (FashionCraft #83). Note: MD `.zprj` import in
    that issue conflicts with the ROADMAP's "no proprietary formats" stance — an owner policy call
    (same question as the `.pd2`/DXF interop decision).

12. **Plane development (3D→2D flattening)** — flatten a scanned/draped surface back to a pattern; the
    one native PatternMagic capability worth having (FashionCraft lacks it). Reimplement from
    published methods (ARAP/LSCM), not from RE.

## Cheap wins (slot in alongside)

- Auto-tile a piece larger than the paper instead of erroring (Seamly2D #1861).
- Graceful "missing measurement" dialog instead of a hard failure (Seamly2D #370).
- Background-image underlay: scale by a known real distance (Seamly2D #1101).
- FashionCraft bugs **#79 and #80 already have PRs offered** by the reporter — low-cost merges that
  help the headless-pipeline user (#83).

## Interop / tooling tracks (parallel)

- **PatternMagic `.pd2` import:** DXF-AAMA path works now for geometry (`docs/patternmagic/
  dxf-import.md`); the native reader (`crates/pd2`) does metadata. Finishing native geometry needs
  the hollow method bodies re-decompiled (see `docs/patternmagic/reextract-hollow-methods.md`).
- **Grade/size data:** harvested from the CREACOMPO master DBs (`docs/patternmagic/master-data.md`) —
  feed into items 1 and 6.
