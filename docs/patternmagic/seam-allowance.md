# Seam-allowance engine — status and enhancement plan

Task (c) of the PatternMagic effort was "start the seam-allowance code engine." On inspection,
**FashionCraft already has a capable seam-allowance engine** — more than the earlier whole-app
survey implied — so this is an *enhancement*, not a from-scratch build. This note records what
exists, the first additive step taken, and the clean-room plan for the industrial features still
missing.

## What already exists (`src/garment/markings.rs`)

- Per-edge allowance width: `PolygonPattern.seam_allowances: BTreeMap<edge, f64>` (metres),
  capped at `MAX_ALLOWANCE_M` (0.1).
- A real offset engine: `cutting_contour()` → `joined_offset()` builds the joined cutting contour,
  grouping each boundary's subdivided offset and resolving every corner, and **refuses** a contour
  that self-intersects or intrudes into the material (so an over-wide allowance fails explicitly).
- Seven corner treatments (`CornerTreatment`): `Miter`, `Prolonged` (extend to intersection),
  `Squared90` / `Squared90Prev` (right-angle to the outgoing/incoming edge), `AngledCut` (chamfer),
  `MirroredHem` / `MirroredHemPrev` (hem fold-backs). Holes are handled; draft-only (never enters
  the mesh/solver).

Mapping to PatternMagic's SA corner families (`SACommandManager/`) and Seamly2D's offsetting
(`vabstractpiece.cpp`): Miter↔Mitering/`AngleByLength`; Prolonged↔Extended/`AngleByIntersection`;
Squared90(Prev)↔RightAngle/`AngleBy…RightAngle`; MirroredHem(Prev)↔Folded/`AngleBy…Symmetry`;
AngledCut↔a bulk-reducing chamfer. So FashionCraft's corner coverage is already close to the
industrial set.

## Step taken now: the `SaCode` preset layer

Added `SaCode` (in `markings.rs`) — the industrial "seam-allowance **code**" concept, where an edge
carries a named finish that bundles a corner behaviour and a default width. Each code maps onto an
existing `CornerTreatment`; `PolygonPattern::apply_sa_code(edge, code, width)` sets the width and
treatment in one call, using only the existing draft maps (no struct/serialisation change, no effect
on the mesh or solver). This is purely additive and unit-tested. It gives callers/UI the familiar
"pick a finish" workflow over the engine that already exists.

## The genuine gap: variable-width (tapered / gradient) allowance

Every segment is currently offset by a **single width** (`joined_offset`, the `a + n*w`, `b + n*w`
step). Industrial CAD supports an allowance that **varies along an edge** — different width at the
two ends (PatternMagic "Gradient"/"Uneven"; Seamly2D's per-node `GetSABefore`/`GetSAAfter`).
FashionCraft cannot express this.

**Design (safe-by-construction).** Give each offset segment a `(w_start, w_end)` pair instead of a
scalar; offset endpoint `a` by `w_start` and `b` by `w_end`, and let each corner use the adjacent
segments' end widths. When `w_start == w_end` (every existing document), the arithmetic is
bit-identical to today, so existing behaviour and tests are unchanged and only the tapered path is
new. Data: a backward-compatible `seam_allowance_taper: BTreeMap<edge, [f64;2]>` field
(`#[serde(default, skip_serializing_if = "BTreeMap::is_empty")]`, like the other draft maps), with
`taper_of(edge)` and bounds validation alongside the width check.

**Why it's deferred for owner review.** `joined_offset` is a sophisticated, well-tested core
geometry function, and `PolygonPattern` is constructed as a struct literal in ~112 places with no
`Default` derive — so adding the field is a codebase-wide, owner-coordinated change (add `Default`
or a constructor, then the field), exactly the kind AGENTS.md routes through owner approval and a
diff review. The arithmetic change to `joined_offset` is contained and specified above; it should
land as its own reviewed commit.

## Follow-on (also owner-reviewed)

- Wire `apply_sa_code` / tapered widths into the authoring layer and the assistant tools.
- Consider a rounded (arc-fillet) corner treatment if a finish needs it (none of the current seven
  is a true radius).
- Cross-check the offset against Seamly2D's `Equidistant` corner cases and self-intersection cleanup
  for edge cases (clean-room, from the algorithm).
