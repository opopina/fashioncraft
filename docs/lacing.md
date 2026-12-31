# Lacing

A lace is a cord threaded through eyelets of the cloth, pulled to a tension and tied: a
corset's back, a bodice's front, a boot. FashionCraft has tacks (two points drawn together,
`docs/authoring.md`); a lace is the next thing along: a *path* of points joined by stretches of
cord that each have a *length*, so a laced opening can be held shut, held a set distance open,
tightened or let out, and the cord and its eyelets are drawn on the cloth.

## What a lacing is

`GarmentTemplate.lacings: Vec<Lacing>` (`src/garment/lacing.rs`), serialized as `"lacings"`
and left out when empty (the optional-field convention of `docs/fcraft.md`; no format version
change, older documents read unchanged):

| Field | Meaning |
|---|---|
| `id` | Unique among the lacings. |
| `eyelets` | The points the cord runs through, in order: `{panel, uv}` in the piece's material coordinates (metres), as a tack's ends are. Two or more. Never vertex indices. |
| `rest_m` | The cord between each pair of consecutive eyelets, metres, one per stretch (one fewer than the eyelets). Empty means no cord to spare: every stretch pulls its eyelets together as a tack does. |
| `stiffness` | The cord's stiffness, N/m per stretch (`LACE_STIFFNESS = 1000` for a new lace; 10 to 100 000). |
| `tied` | Tied, holding the cloth; untied, the cord is still drawn through the eyelets but holds nothing and compiles to no seam. |
| `eyelet_m` | Outer diameter of the drawn eyelet (looks only, 9 mm by default). |

Eyelets follow their pieces through grading (`grading/apply.rs`), cutting, merging and
unfolding (`authoring/topology.rs`, `Carried::Eyelet`) and the pattern clipboard; a lacing
whose piece is deleted is pruned with the tacks.

## Physics

Each stretch of a tied lace compiles into one stitch of a `CompiledSeam` with id `lace:<id>`
(`GarmentTemplate::compile`), beside the tacks' `tack:` seams, with the cord's stiffness and
the stretch's rest length on its `StitchSample.rest_m`. For a gap `g = Σ cᵢ xᵢ` between the two
eyelets' barycentric points (coefficients summing to zero, as every stitch's), the energy is

```text
E = ½ · k · max(0, |g| − rest)²
```

nothing while the cord hangs slack, a spring beyond its length. With `u = g/|g|` the gradient
is `k (|g| − rest) cᵢ u` and the exact Hessian `k cᵢ cⱼ (u uᵀ + (|g| − rest)/|g| · (I − u uᵀ))`,
positive semidefinite while `|g| > rest`. At `rest = 0` the sewn-stitch law `½ k |g|²` is used
unchanged, so seams and tacks are exactly as before. The law is the elastic line's
(`vbd::line_energy`, `docs/elastic-seams.md`) over a weighted stitch instead of a mesh edge.

The same stitch is taken through every path a seam takes, so nothing is special-cased:

- CPU VBD: `Stitch.rest` in `VbdSolver::local` (through the autodiff `Jet`), refreshed by
  `set_garment`; `audit_energy`'s `sewing_j` and `seam_blocks` include it.
- GPU VBD: kind-2 terms carry the rest length in `b.y` (`vbd.wgsl`, in the term kernel and in
  the energy probe the line search uses); a stretch whose eyelets lie inside triangles is
  reduced to four vertices by `four_terms` as a tack is (the point moves to the nearest edge of
  its triangle; the CPU keeps every term). `tests/gpu_lacing.rs` (opt-in) checks the GPU's local
  gradients against the f64 terms every step on vertex-exact eyelets.
- Newton reference: `CompiledSeam::energy` / `elements`.
- OGC contact exclusions: the two eyelets' vertices of each stretch are kept out of each
  other's contacts, as a tack's are (`CompiledSeam::contact_exclusions`).
- The quiet sewing leaves laces at full stiffness with the tacks (`sewing::open_seams`, as the
  older ramp's `sdf_arrange::open_seam_mask` did).

`CompiledSeam::tensions` gives each stitch's pull in newtons (`k·w·max(0, |g| − rest)`);
`lacing::tensions` and `lacing::current_lengths` give a lacing's from the template and the
live state, which the editor shows.

**What this is not.** The cord does not slide through the eyelets: every stretch keeps the
length it was tied with, as if each eyelet gripped the lace (a laced corset is tightened
stretch by stretch for the same reason, the lace's friction at the eyelets being high), so
tension is not equalised along the cord. A penalty holds the eyelets near their rest distance;
it is not a nonintersection guarantee, and an eyelet is a point of the cloth, not a hole in it.
A criss-cross stretch runs along the opening further than it runs across it, so only a share
of its pull closes the opening (`across / length` of it): a lace that must hold an opening
shut against the cloth is stiffer than one that only gathers (the corset's is 5000 N/m).
The rest lengths are in the document, so tightening is a physical change: `same_physics`
resets the simulation as it does for a tack.

## Authoring

Commands (`authoring::Command`, one validated undo step each, listed to agents by `edit_ops`):

- `AddLacing { lacing }`, `SetLacing { lacing }` (replace by id), `RemoveLacings { ids }`.
- `LaceEdges { edges: EdgeLacing }`: two `BoundaryRef`s (a polygon's named edge or a
  rectangle's side, with a range and `reversed`, as a seam's), `pattern` (`criss_cross`,
  `spiral`, `ladder`), `pitch_m`, `inset_m`, `margin_m`, `gap_m`, `stiffness`. The same number
  of eyelets is set down both edges (as many as the shorter takes at the pitch inside the
  margins, two at least), each `inset_m` in from its edge toward the piece's inside, and the
  cord threaded in the pattern with each stretch as long as the edges held `gap_m` apart need
  (the eyelets' offsets along the edges and the two insets across). A criss-cross is two
  strands, `<id>-1` (from the first eyelet of A to the second of B and on) and `<id>-2`
  (a bar across the first pair, then from the second of A to the third of B and on); a spiral
  or a ladder is one.
- `authoring::prepare_lacing_tie_edit(template, compiled, state, id, take_up_m)`: tie a lace
  where the cloth hangs now (every stretch's cord its present eyelet-to-eyelet distance, less
  `take_up_m`), and `Lacing::tighten(by)` shortens every stretch (a negative `by` lets it out).

## Editor

**Lace mode** sits with Pin and Tack in the Grab tool's capsule in the 3D view. Click the
eyelets in the order the lace runs (numbered as you go, the cord drawn between them); **Tie
here** laces them with the cord as long as it hangs now, **Pull tight** pulls the cord tight
between pieces (a stretch along one piece keeps its length); Enter ties, Escape clears. The
cord stiffness slider sets a new lace's. Click an eyelet of a lace to pick it; the picked
lace's controls: **Tighten** / **Loosen** by the step (5 mm by default), **Tie here**, **Untie**
/ **Tie**, its stiffness, **Remove**, and its hardest pull and widest stretch as they are now.

**Lace these edges instead** on the sewing card (pair mode, both sides picked): pattern, pitch,
inset, margin and gap, then **Lace** runs `LaceEdges` on the two drafted sides (Reverse the B
side turns its row round) in place of a seam.

Eyelets are drawn as rings on the front face and the cord as a thin tube from eyelet to
eyelet, with the trims (`lacing::lacing_triangles`, the Trims display toggle), darker the
harder a stretch pulls (fully red at 60 N), pale when untied; the 2D board shows the rings and
the cord's path. Laces are not drawn as seam ribbons.

## Garment specs

`garment_spec` drafts emit `Draft.lacings` (eyelets in each piece's centred frame, shifted
into the template with the tacks). The 1860 corset's back is laced spirally through the
eyelets on its `eyelets` internal lines, one cord with the length each stretch needs when the
centre-back edges touch (`docs/garment-spec.md`, Corsets, which also records why criss-cross
was not kept there: a curled edge shortens the chord a diagonal spans, and the back opened).
Which pattern to use: bars (spiral, ladder) hold an opening shut pair by pair; criss-cross
diagonals hold it only as far as the edge between the eyelets stays straight.

## Tests

`tests/lacing.rs` (CPU): the stitch law against central finite differences (energy, gradient,
Hessian, symmetry, positive semidefiniteness on sampled directions, nothing while slack);
two weightless squares laced across a gap close to the cord's length and no further, pulled
tight they meet as by tacks, untied they stay apart; a lace tied where the cloth hangs moves
nothing and pulls nothing, tightened it pulls; the commands, validation, serialization and
the laced-edges helper. `src/garment/lacing.rs` unit-tests tightening and eyelet placement
along edges. `tests/gpu_lacing.rs` (opt-in, `--features desktop -- --ignored`) runs the same
squares on the GPU with its local gradients checked against the f64 terms. The corset's drape
with its lacing is measured in `tests/garment_spec_corset.rs`.

## Limits and next steps

- One cord length per stretch; no sliding, so no equalised tension and no single
  "cord length" knob (tightening shortens every stretch alike).
- Eyelets are points of the cloth; a hole, a grommet's stiffening or the cord's thickness in
  contact are not modelled. Where an eyelet lies inside a triangle its load spreads over the
  three corners; `garment_spec` puts eyelets on internal lines so they meet mesh vertices.
- The GPU path was run once on one Mac GPU (`tests/gpu_lacing.rs`); it stays opt-in.
- Not yet: a lace sliding through the eyelets with friction, a bow or knot, aglets, the cord
  colliding with the cloth, agent cm-tools for lacing (the generic `edit` tool runs the
  commands).
