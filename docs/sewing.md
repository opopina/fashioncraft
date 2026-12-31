# The quiet sewing: closing a garment's seams without the snap

28 December 2026. `src/sewing.rs`. Found while putting the made-to-measure menswear on
(`docs/garment-spec.md`): every recurring fault of those drapes, the waistcoat's crossed
fronts, the shirt's bundled chest, the suit jacket turned round the body and its length folded
up at the midriff, began in the first tenth of a second of the simulation, and the cause is
systemic, not a flaw of any one pattern.

## What happened at the start

A seam is a spring: the energy `½ k Σ w |gap|²` of `src/garment/seam.rs`, with `k` =
`DEFAULT_SEAM_STIFFNESS` = 50 kN per metre of seam (N/m²) and `w` the sample's share of the
seam's length. Pieces start flat or wrapped round the body with their seams apart; the jacket
shell's shoulder seams start 43 cm open, its side seams 16, its sleeve seams 18, its collar 27
(`tests/garment_spec_menswear.rs`, `MENSWEAR_TRACE`). A shoulder seam 15 cm long and 43 cm open
pulls with 50 000 × 0.15 × 0.43 ≈ 3 kN on pieces that weigh a tenth of a kilogram.

Measured on the suit jacket, slim man, 120 Hz, 24 iterations:

| start | shoulder seams closed by | cloth speed | what followed |
|---|---|---|---|
| seams at full stiffness | 0.03 s (three steps) | 7.8 m/s at 0.01 s, 9.7 at 0.03 | the shell shut like a trap; the fronts slid 12 cm round the body and crossed, or the length folded up 18 cm at the midriff, which way depending on the buttons, the sleeves and whether the body was moving |
| the agent's ramp (a quarter, then 0.6, then full) | the same | the same | no change: a quarter of 3 kN is still kilonewtons. The ramp is also off for any garment with a lapel roll (`sdf_arrange::open_seam_mask`), so it never ran on a jacket |
| stiffness from a thousandth, rising on a curve over 1 s | 0.06 s | 5.9 m/s | the side seams closed gently and the turning stopped; the shoulders still snapped and the midriff fold stayed |
| each open seam's pull capped at 6 N | 0.1 s | 6.6 m/s | the fold stayed. Pieces of 100 g close 40 cm in a tenth of a second under 6 N |
| **quiet sewing** (below) | over 0.3 s, as a relaxation | see the results | |

Scaling the stiffness cannot calm the start: the pull grows with the gap, so a seam soft enough
to close slowly cannot hold a piece's weight, and a seam that holds its weight closes in a few
steps. The momentum of that closing is what does the damage: the seam snaps two points together
in a step and the cloth around them keeps the speed, whipping across the body and into other
pieces; from there the drape is whatever the collisions make of it.

## How other engines close seams

- **Blender** (`manual/physics/cloth/settings/shape.rst`; `source/blender/simulation/intern/SIM_mass_spring.cc`).
  Sewing springs are linear springs between loose edges of the cloth mesh, with "Max Sewing
  Force": "Maximum force that can be applied by sewing springs. Zero means unbounded, but it
  is not recommended to leave the field at zero in most cases, as it can cause instability due
  to extreme forces in the initial frames." The source applies the cap in
  `cloth_calc_spring_force`, with the comment that "sewing springs usually have a large
  distance at first so clamp the force so we don't get tunneling through collision objects."
  A capped force is the same at 40 cm as at 4, so the pieces are drawn together at a bounded
  acceleration. Blender's cloth is otherwise a mass-spring system with impulse collisions at a
  distance and no guarantee against intersection; its manual asks the user to start the cloth
  clear of collision objects, as OGC does here.
- **Houdini Vellum** (`vellum/paneling_draping.html`, `nodes/dop/vellumconstraints.html`).
  Stitches are XPBD distance constraints whose "Rest Length Scale" is set to 0 to pull the
  points together, with an "Attraction Stiffness" that "defines how strong to make the initial
  stitch stiffness" and a "Weld Frame Delay" that "controls how many frames before switching
  from a stitch constraint to a weld constraint". Panels are drawn "much larger than your
  character, as it will need excess material to wrap around the body", and when the material
  "is having a hard time wrapping around the character", a second drape node's "Inflate
  Collisions" "will slightly deflate the collision object and inflate it over time".
- **GarmentCode / GarmentCodeData** (`reference/GarmentCode/pygarment/meshgen`; Korosteleva et
  al. 2024, arXiv 2405.17609). Panels are sewn with springs (`add_cloth_mesh_sewing_spring`,
  `spring_ke` 50 000, `spring_kd` 10) in NVIDIA Warp's XPBD, with attachment constraints that
  hold a garment's waist above the body's waistline for the first frames and are then released,
  and self-collision switched off for edges that start intersecting.
- **rustle3d** (`reference/rustle3d/docs/physics.md` §3–4, `crates/r3d-sim/src/solver.rs`;
  the sibling XPBD engine). Seams are zero-rest-length distance constraints whose compliance is
  ramped from soft to stiff over a "sewing" of 0.6 s, with gravity rising from nothing with
  them "so pieces do not fall before they are sewn"; closed pairs are then welded into one
  particle; buttons and zippers are constraints "whose rest length shrinks to zero at a bounded
  speed" (0.5 m/s), "fastened at any time without snapping". Its M73 study measured the same
  whip as here: "the seam snaps two points together in a substep or two, the cloth around them
  follows at the speed the position change gives it", and found the cure in a quasi-static
  sewing: "A start that keeps no speed while sewing (velocities set to zero every substep for
  the first 0.6 s, positions solved as usual: a quasi-static sewing) takes the peak from 0.91
  to 0.006 J on the T-shirt, 3.10 to 0.014 J on the hoodie, 5.11 to 0.32 J on the M69 gown, and
  the first frame's crossings to 0 on every template." Its plan's first step is that calm
  start; "gravity's ramp, the seams' softness and the elastics' gathering time change little".
- The garment-from-pattern simulators of the literature, Umetani, Kaufman, Igarashi and
  Grinspun, *Sensitive Couture for Interactive Garment Modeling and Editing* (SIGGRAPH 2011),
  and Berthouzoz, Garg, Kaufman, Grinspun and Agrawala, *Parsing Sewing Patterns into 3D
  Garments* (SIGGRAPH 2013), assemble pattern pieces placed round a body with sewing springs
  in an implicit (Baraff–Witkin) solver; their papers were not read for this note (the PDFs are
  too large for the fetch used here) and nothing specific about their sewing forces is claimed.
  Rodríguez and Cirio, *True Seams: Modeling Seams in Digital Garments* (SIGGRAPH 2022) models
  the mechanics of a sewn seam, not its closing.

What all of them share: the seams never pull at the full stiffness across a large gap. Blender
caps the force; Vellum starts the stitches soft and welds them later; rustle3d starts them
soft, keeps no speed while they close and welds them; GarmentCodeData holds the garment where it
belongs until it is sewn.

## FashionCraft's quiet sewing

`crate::sewing::Sewing`, applied to any garment whose seams start more than `OPEN_M` = 5 cm
apart (the buttons' tacks, lacing and a lapel's roll keep their stiffness, as in the agent's
ramp):

- the open seams start at `SOFT` = 10⁻⁵ of their stiffness and rise to it on a geometric curve
  over `SEWING_S` = 0.3 s, the solver's seams refreshed (`VbdSolver::set_garment`) whenever
  they have risen a tenth;
- gravity rises from nothing over the same time, so no piece falls before it is held;
- after every step of that time the cloth's velocities are dropped: positions are solved as
  they always are, on the same implicit objective with the same gradient and Hessian, and the
  sewing is a relaxation that keeps no momentum. Nothing is projected after a solve.
- a seam that closes a piece on itself (a sleeve's underarm seam, a tube round a limb) holds
  at full stiffness from the first step, and that piece keeps its speed: sewn quietly with the
  rest, a set-in sleeve was still open when the shell closed under the arm and its edges were
  trapped there (10 cm open); shut at once and free to move, it slides out (the single-breasted
  suit's underarm closes to 6.5 mm). The cost is the tube's own snap, below.
- a seam setting a lively piece into the rest (a sleeve's head into the shell's armhole)
  starts its rise halfway through the sewing, so the shell is shut before the sleeves pull
  on it, as a tailor sets the sleeves in last: sewn with the shell's seams, the sleeves of
  the women's bodice block pinned its shoulder tips to the arms within a tenth of a second
  while the neck ends of its shoulder seams were still 15 cm apart, and those hooked on the
  neck and rested 4 to 6 cm open; set in last, every seam shuts within 3.4 mm.
- at 0.3 s the garment is let go with its seams at full stiffness.

The stiffness curve sets when the seams close: a stitch sample pulls `k w` per metre of gap
against the vertex's inertia `m / dt²`; at 120 Hz and 5 mm samples the two match near a share
of 5 · 10⁻³, which the curve reaches at about 0.16 s, so the shell closes over the next tenths
of a second as a relaxation instead of in three steps. rustle3d sews for 0.6 s; here 0.6 s left
a waistcoat put on open with its fronts flared at the sides and its buttons 17 mm short (kept
quiet until every seam was shut, 1.2 s, 22 mm short with its points 5 cm off), and 0.3 s
keeps the whip of the first steps out while leaving the rest of the closing to the cloth's own
motion.

Falsified by `sewing::tests::the_quiet_sewing_closes_a_seam_without_a_snap`: the two-panel
demo (two rectangles a hand apart, sewn along their facing edges, no gravity) closes to under
5 mm either way, but sewn as it stands its cloth moves at over 1 m/s and sewn quietly at less
than a quarter of that, and the seam stays shut after the cloth is let go.

Where it runs:

- the editor's simulation worker, whenever a new solver starts on a garment with open seams
  (`src/atelier/worker.rs`; the window stays "sewing" rather than at rest meanwhile, and the
  window agent's old staged ramp is gone);
- the headless agent's `simulate` (`quiet_sewing` in its answer, `docs/agents.md`);
- the menswear test's drape of a garment put on as it stands (`tests/garment_spec_menswear.rs`).

It does not run inside a dressing with the body moving (`crate::dressing`, the suit jacket put
on with the arms raised): cloth kept still or slowed while an arm comes down cannot slip out of
the pinch between the arm and the torso, and the arm came down through the under sleeve;
sewn still with the arms up and then let go, the body jumped 15 to 20 cm up the torso to where a
jacket sits with the arms raised, and stayed. There the open seams pull with at most 6 N each
until they shut, Blender's cap, while the arms come down from the first tenth of a second; the
shell still snaps in that case, and its midriff fold is the mark it leaves.

## Results on the menswear blocks

`tests/garment_spec_menswear.rs`, the slim man, CPU, 28 December 2026, every block put on
as it stands and sewn quietly, except the suit jacket, which is dressed with the arms raised
under the pull cap:

| block | rests from the draft | widest seam | buttons' tacks |
|---|---|---|---|
| waistcoat (3.5 s, buttoned at 2 s) | back hem −0.5 cm, points +1.3 and +1.4 | 13.2 mm | 20.5 mm |
| suit trousers (2.7 s) | waistband −1.7 cm, hems −1.1 and −1.4 | 3.3 mm | |
| pleated trousers with turn-ups (3.0 s) | waistband −2.0 cm, hems −2.0 and −2.0 | 3.6 mm | |
| classic shirt (4.2 s) | back hem +0.5 cm, fronts +3.0 and +2.7 | 2.7 mm | 3.9 mm |
| suit jacket (4.3 s, dressed) | back hem +2.5 cm, fronts +3.9 and +6.1 | 2.8 mm | 5.6 mm |
| suit jacket with set-in sleeves (4.5 s) | back hem +2.8 cm, fronts +6.0 and +5.7 | 7.2 mm | 5.3 mm |
| double-breasted suit (4.5 s) | back hem +3.1 cm, fronts +4.5 and +4.1 | 83 mm at the right sleeve's back seam (below); every other seam within 2.8 mm | 1.5 mm |
| overcoat (4.5 s) | back hem +7.8 cm, fronts +9.5 and +8.7 | 5.1 mm | 8.2 mm |
| women's bodice block with sleeves (4.0 s, the mannequin) | waist +2.3 cm front, +0.5 back | 3.4 mm | |

The sleeved blocks are measured with the sleeves set in last (the rule above); before it the
shirt rested within a centimetre of these numbers with its seams at 2.5 mm, the set-in suit
at 6.9 mm and the overcoat 8.5 cm up with 5.9 mm.

Every block passes its drape test as before. The shirt's front now hangs flat with its placket
on the centre line and its buttons within 2 mm (it bundled across the chest before,
`docs/garment-spec.md`); the trousers are unchanged within a centimetre; the waistcoat hangs
as it did, its points within 1.4 cm, though its side seam's worst point rests 13 mm open and
its buttons 20 mm short against 3 and 2 mm when its start snapped: a quiet start settles it
where friction holds it, and the snap used to shake the seams shut. The suit jacket keeps its
midriff fold, which the dressing's snap leaves.

### The double-breasted suit's right sleeve

A sleeve's own underarm seam closes a piece on itself and is left out of the quiet sewing:
it holds at full stiffness from the first step while the sleeve keeps its speed (sewn
quietly with the rest, the sleeve was still open when the shell closed under the arm and its
edges were trapped there, 10 cm open). So the tube snaps shut round the arm from 18 cm in
the first steps. On the single-breasted suit, the shirt and the overcoat that is harmless;
on the double-breasted suit, whose right sleeve starts a centimetre further out (its front's
lap changes the shell the sleeve clears), the right sleeve twists round the arm by 0.2 s and
its back seam to the armhole rests 9 cm open and its own underarm seam 8. Tried on it and
measured, each worse than the sewing above on at least one of the sleeved blocks:

| start | double-breasted suit | set-in single-breasted suit |
|---|---|---|
| the sewing above, at 14 or 17 cm ease | sleeve 88 mm open either way | closes |
| sleeve-to-shell seams held stiff from the first step | side seam 83 mm, rests +29 cm | underarm 83 mm |
| stiffness ramped, nothing held | rests +25 cm, underarm 100 mm | underarm 83 mm |
| ramped with the sleeves' tubes stiff, nothing held | rests +31 cm | closes, but the overcoat's back crumples at the neck |
| the sleeve's own seam ramped with the rest, sleeve free | rests +28 cm | underarm 101 mm, rests +16 cm |
| the sleeve's own seam ramped over the first tenth | rests +30 cm | underarm 78 mm, rests +16 cm |
| the sleeve keeping half its speed each step | rests +27 cm | rests +11 cm |
| dressed with the arms raised, set-in sleeves | thrown about: rests +34 cm, 210 mm open | |

The fault is held in the drape test as a known one and belongs with the start: a body
shrunk for the sewing (#109) lets a sleeve start closed round the arm.

## Limitations and what is left

Tracked as issues #107 (the Huber stitch energy), #108 (welded seams) and #109 (a body shrunk
and grown back); the scye the suit's side body waits on is #106.

- The stiffness curve is the sibling engine's recipe and 0.3 s the time that suited these
  blocks, not a calibration against any measurement of real dressing; the sewing is a start,
  not physics.
- A per-sample force cap (a Huber stitch energy, quadratic under a small gap and linear past
  it) would give the same bound inside the objective without refreshing the seams, and would
  work on the GPU kernels too; it changes the stitch energy and its Hessian in `src/vbd.rs`
  and the WGSL kernels and is not done.
- Welding closed seams (rustle3d, Vellum) is not done: a sewn seam here stays a stiff spring.
- Starting pieces close to a body shrunk and growing it back (Vellum's "Inflate Collisions")
  would let the shell start far nearer the body than the deep ellipse the arms force on it; the
  animation recorder and `VbdSolver::set_obstacle` make it possible and it is not tried.
