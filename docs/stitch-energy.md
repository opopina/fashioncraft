# The stitch energy: a bounded pull, and welded seams

A seam is sewn by stitch samples, each a point of one boundary paired with a point of the other
by rest arclength (`src/garment/seam.rs`, `CompiledSeam::samples`), with a weight `w` in metres
of seam. Until 29 December 2026 every sample was the quadratic penalty `½ k w |gap|²` with
`k` = `DEFAULT_SEAM_STIFFNESS` = 50 kN per metre of seam, inside the implicit objective of every
solver (the VBD sweeps, the coupled seam blocks, the Newton reference, the energy audit and the
GPU kernels). Its pull grows with the gap, so a shoulder seam that starts 43 cm open pulls with
about 3 kN on a piece that weighs a tenth of a kilogram, and the shell shuts in three steps at
8 m/s, turning or folding the pieces round the body (the made-to-measure blocks on
`feature/corset`, `docs/sewing.md` there; issue #107).

## The capped stitch energy (#107)

Each sample's pull along its gap is (`seam::capped_pull`, with `K = k w`):

- `K r` while the gap `r ≤ g₀`: the quadratic energy `½ K r²`, unchanged;
- `K g₀ (1 + s − s² / 2)` with `s = (r − g₀) / g₀` up to `r = 2 g₀`, rising smoothly from
  `K g₀` to `1.5 K g₀` with a level slope there (the energy `K g₀² (½ + s + s² / 2 − s³ / 6)`);
- `1.5 K g₀` beyond: the energy linear in the gap, `K g₀² · 11 / 6 + 1.5 K g₀ (r − 2 g₀)`.

A sample pulls with at most `1.5 K g₀` whatever the gap, about `1.5 k g₀` per metre of seam,
against the kilonewtons of the quadratic a few decimetres out. The energy is C² (continuous
with its gradient and Hessian at both joins) and convex, its Hessian
`φ′ ĝ ĝᵀ + φ / r (I − ĝ ĝᵀ)` positive semi-definite everywhere, so the sewing stays in the same
implicit objective, gradient and Hessian as the cloth, with nothing projected after a solve.
Under the cap gap nothing changes: a solver going on from a rested state whose gaps are all
under it takes the same steps bit for bit with or without the cap
(`tests/stitch_cap.rs::a_seam_at_rest_under_the_cap_is_exactly_where_it_was`).

**Opt-in.** Every seam compiles unbounded (`CompiledSeam::cap_gap_m` infinite: the quadratic
law every document has had, so every existing garment drafts, starts and drapes as before). A
garment is capped on purpose with `CompiledGarment::with_seam_cap(g₀)` (tacks stay unbounded,
as a button must hold whatever pulls on it) and handed to a running solver with
`VbdSolver::set_garment`, which refreshes each stitch's cap with its stiffness: a dressing
caps its start and lifts the cap once the seams are shut, in place of the stiffness ramp and
the per-seam 6 N cap on `feature/corset`, with the bound inside the objective on every solver
meanwhile. `seam::SEAM_CAP_GAP_M` = 3 cm is the measured value for that.

**Why not a default.** Drawn on every garment at `g₀` = 1 cm (a bound of 750 N per metre of
seam), the cap changed three drapes of the CPU suites for the worse: a leather bomber's
shoulder seam stayed 14.3 mm open, the bounded pull no longer enough to drag the stiff shell
over the body's friction, a muscular man's polo cuffs strained 12.9 % (7.3 % before) and the
trench's lapel notch settled at 9.2 mm (limit 10). At 3 cm (2.25 kN per metre) the bomber and
the polo were as before and the trench's notch still differed (6.5 mm on Woman · medium). A cap
low enough to bound the start is high enough to change how some seams settle, and that is a
judgement per garment, by eye, not a block decision: the same conclusion as the scye's on
`feature/scye-pitches`. The other failures at the capped default were tests that state the
quadratic law at large gaps or pin a bit-for-bit trajectory, and a torture sweep of seam folds
that crushed a face under the gentler pull; all pass unchanged with the law unbounded.

Issue #107 asked for a Huber energy, quadratic under `g₀` and linear past it. That was the first
cut: its gradient is continuous but its Hessian jumps at `g₀`, and the Newton reference solver,
whose line-searched steps crossed the kink on a multi-layer seam, converged only linearly. The
band from `g₀` to `2 g₀` smooths the Hessian; past it the energy is exactly the linear one
asked for, with the bound `1.5 K g₀` in place of `K g₀`.

**What the cap changes, and what it does not.** A drape whose *accepted* states keep every gap
under `g₀` can still differ from the unbounded one: the VBD local step backtracks along its
Newton direction and judges each trial by the energy there, and a far trial, with that vertex's
gap past the cap, has less sewing energy under the cap, so a trial the quadratic refused can be
accepted and the path on from it differs (the three-layer waistband skirt of
`tests/multilayer_seams.rs` closed to the same 0.3 mm with its layers swinging differently when
the cap was the default). The Newton reference solver needed one more thing: near a minimum
the decrease a step promises falls under the objective's floating-point resolution, and its
Armijo test passed or failed on roundoff, leaving the iterate crawling at a residual of
2 × 10⁻¹⁰ N on 0.13 J with steps that were random fractions of Newton's; the stiff quadratic
seams had hidden this by passing the full step by luck. The test now allows `16 ε |E|` of
roundoff, and the reference converges to its 10⁻¹² N tolerance on the fanned three-panel and
multi-layer fixtures with the cap on.

Where it lives, one expression for all (`seam::stitch_energy`, generic over the solvers'
scalar and automatic-differentiation types):

- `VbdSolver::local` (`src/vbd.rs`), the per-vertex energy the CPU sweeps minimise, and the
  coupled seam blocks (`src/vbd/seam_blocks.rs`);
- `CompiledSeam::energy` and `CompiledSeam::elements` (`StitchPoint::element`: the gradient and
  the exact semi-definite Hessian), which the Newton reference solver, the energy audit
  (`sewing_j`) and the solver lab assemble;
- the GPU kernel (`src/vbd.wgsl`, term kind 2: `b.y` carries the cap gap, 0 keeps the
  quadratic for a mouse grab or a tack), evaluated in both `evaluate` and `energy_value` with
  the same three stretches, so the GPU keeps the CPU's objective. The kernel validates without a GPU
  (`tests/vbd_shader.rs`); it was **not run on hardware** for this change (no GPU authorised in
  the session), so its parity with the CPU rests on the formulas, not a measurement.

The solver lab's constraints (`src/solver_lab/constraints.rs`) and its dense patch factor
the quadratic penalty only; a capped garment is not represented there. `VbdSolver::set_garment`
refreshes each stitch's cap with its stiffness, so a dressing may lower or raise the cap as it
does the stiffness.

**Measured** (CPU, 29 December 2026, `tests/stitch_cap.rs`, the two-panel demo's 40 × 60 cm
right panel moved 40 cm from the left one's sewn edge, no gravity, 120 Hz): at a 1 cm cap the
seam's bounded pull is 45 N on a 48 g piece and the fastest vertex reached 25.8 m/s against
51.6 m/s unbounded, the seam under 5 mm at 0.175 s against 0.133 s, 0.8 mm against 0.4 mm at
1.5 s; at the 3 cm value the bounded pull is 135 N, peak 46.8 m/s against 51.6, shut under 5 mm at 0.133 s like the unbounded seam, 0.3 mm at 1.5 s. The per-sample pull never exceeds `1.5 k w g₀` (checked
on every sample's gradient), the gradient and Hessian match finite differences of the energy
under the cap, in the band and past twice the cap, and the Hessian is semi-definite along
random directions. A bounded pull is not a gentle start by itself: the sibling engine measured
6.6 m/s under a 6 N cap per seam, and the corset branch's quiet sewing (stiffness from a
thousandth rising over 0.3 s, velocities dropped) is still what keeps the first steps from
whipping; the cap bounds the worst of it inside the objective, on every solver, without
refreshing the seams while it is on.

## Welded seams (#108)

A sewn seam stayed a stiff spring between two sets of vertices for the whole simulation: once
shut that is wasted work and a source of chatter (two sewn vertices pull each other back and
forth between their local solves), its stitches stay in every contact exclusion list, and a
snag can pull it open again. Houdini Vellum switches a stitch to a weld after a frame delay;
rustle3d welds a pair closed within 1 mm after the first frame, the two particles one for the
cloth's constraints with the group's mass (`reference/rustle3d/docs/physics.md`, "Welded
seams (M58)": clean drapes 38 → 39, sliding 16 → 12, seams open over 10 mm 29 → 23 on its
hundred patterns).

**What a weld is here** (`src/vbd/weld.rs`, `VbdSolver::welds`). A seam's `pairs` are the
points of its common partition on one side with the point sewn to each on the other. Where both
points are mesh vertices (a weight of 1 on one vertex of each side) the pair can be merged into
one solver degree of freedom without touching the mesh: the engine's own drafted garments,
whose two sides of a seam are subdivided alike, have such a pair at every partition point; an
eased seam (a sleeve cap into an armhole, the two-panel demo's 3 × 4 against 4 × 7) has none
and stays a stitched spring. Which pairs a seam may weld is decided once, when the solver
starts: from `CompiledSeam::weld_pairs()` (the export-eligible pairs, keeping ≥ 3-layer
stretches manifold), vertex pairs only, neither vertex pinned, the two not joined by a
triangle, hinge or line (the element would collapse); a pair whose union would put two
vertices of one element in a group is left out when the groups are made.

**When.** A seam is welded once every probe gap of it is under `WELD_GAP_M` = 1 mm for
`WELD_STEPS` = 3 consecutive committed steps (not on the start state: rustle3d found welding a
stretched start kept its stretch). The new groups' members take their representative's position
and velocity (they were under a millimetre from it). `VbdSolver::set_garment` unwelds a seam
whose stiffness or cap changed (a ramp running on it), and it welds again once it has stayed
shut; a tear or a seam edit recompiles the garment and starts a new solver, unwelded.

**In the solver.** Each group's representative is its lowest vertex. The CPU sweep solves
representatives only, with the group's terms (the union of its members' triangles, hinges,
lines, stitches and contacts: no element holds two members), the group's inertia target (the
members' weighted by their inertias) and inertia (their sum), inside every member's OGC ball;
members take the representative's position after each colour. The colouring runs on the
adjacency with groups merged onto their representatives, a member taking its representative's
colour for its neighbours' sake, so a colour still shares no element whatever has been welded.
Stitches whose terms cancel under the welds (every vertex welded to its partner with the same
weight) are skipped; a partly welded stitch stays. The OGC world (`OgcWorld::set_welds`) keeps
every vertex of a group out of contact with the other members' neighbourhoods, as the faces
round a welded pair now meet at a point, and rebuilds its candidates; the seam's own exclusions
stay. `VbdMetrics::welded_seams` and `welded_vertices` report the state; `max_seam_gap_m` is
measured on the probes as before (a welded seam's is zero). The Newton reference solver keeps
every seam a spring; the coupled seam blocks (off by default) ignore the welds.

**On the GPU** (`src/gpu_vbd.rs`). The resident rest terms are packed per weld generation with
every vertex id mapped to its representative and the cancelled stitches left out (a term's
incidence counts a vertex once, however many of its slots became that vertex); the kind-2
kernel sums the weight of every slot that is the local vertex, so a stitch whose two sides are
one welded vertex pulls on it once with the right coefficient. Each step the contact, friction
and grab terms are mapped the same way, a representative's incidence row is its whole group's,
its target the group's and its ball the tightest member's, members are flagged pinned and set to
the representative's position before the upload and after the readback, and a group with a
precision-refined member is refined whole on the CPU. The weld decision follows the GPU step as
it does the CPU's. The kernel validates without a GPU (`tests/vbd_shader.rs`); **the GPU weld
path was not run on hardware** in this session.

**Measured** (CPU, 29 December 2026): the T-shirt preset on the mannequin, three seconds at 60 Hz (`tests/weld_seams.rs`): four of its eight seams weld (the sleeves' eased seams stay springs); the widest seam at the end is 2.00 mm welded against 1.99 mm with springs alone, and the cloth's rms speed at the end of each second 98, 56 and 22 mm/s welded against 119, 68 and 22 mm/s: a little quieter early, the same at rest. Merging a new group at its representative's position instead of its centre of mass had left it moving at 58 mm/s at three seconds: a millimetre's snap in stiff cloth is strain energy. Welding is **opt-in** (`VbdSolver::set_welding`,
off by default, as the cap and the scye): with welds on by default the bit-for-bit fixtures of
`tests/cloth_safety.rs` and a multi-layer physics check moved, so every existing drape stays as
it was until a garment or a dressing asks. The block sweeps (`tests/garment_spec_*.rs`) were not
re-run with welds on; that measurement, seams open at rest and settling time per garment, is the
next step before any default changes.
