# GarmentSpec v3 archetype drafting blueprint

**Status (29 November 2026).** Implemented in `src/garment_spec/outerwear.rs` and
`src/garment_spec/lower.rs` and documented in [garment-spec.md](garment-spec.md#garmentspec-v3-jackets-trousers-jumpsuits-capes):
`jacket` (with the `bomber`, `hoodie`, `coat` and `blazer` styles), `trousers` (`pants`,
`cargo`, `shorts`), `jumpsuit` (full, and bib overalls) and `cape` (`cloak`); set-in and raglan
sleeves; `band_rib`, `hood` and `stand` collars; rib cuffs; rib and waistband hems; `closed`,
`zip` (sewn shut, zipper drawn) and `open` fronts; patch and cargo pockets. Each passes the
sewing audit and `check_vbd_initialization` on the 1.75 m mannequin and the 161 cm reshaped
avatar, and a few CPU VBD steps (`tests/garment_spec_v3.rs`). The `corset` kind has had its own block,
the 1860 closed-front corset, since 25 December 2026 (`src/garment_spec/corset.rs`, built from
Mandy Barrington's *Stays and Corsets* method rather than the `cathrin` sketch below; see
[garment-spec.md](garment-spec.md#corsets-25-december-2026)). Reserved, refused with an
explanation: `two_piece` and `kimono` sleeves, `shirt_collar`, `lapel`,
`shirt_cuff`, `single_breasted` and `double_breasted` fronts, `welt` pockets. Where the code
departs from the text below it says so in garment-spec.md: a cropped jacket ends at the waist,
the hood is 30 cm high, the trousers use draft_garment's crotch extensions (H/16 and H/10) with
straight leg lines, raglan sleeves start flat beside the arm, and a cape's side is sewn from the
shoulder down to the hem.

The text below is the original plan. All coefficients in the equations are proposed
FashionCraft defaults.

The equations adapt construction ideas from the pinned MIT sources below. All
coefficients in the equations are proposed FashionCraft defaults. They approximate
measurements that `garment_spec::Body` does not supply, including head, neck, wrist
and thigh girths, front and back body arcs, and front and back crotch lengths.

## Spec and compatibility

| Field | Canonical values | Default for the new draft blocks |
|---|---|---|
| `kind` | `jacket`, `trousers`, `jumpsuit`, `corset`, `cape` | Existing `dress` default stays in place |
| `sleeve_style` | `set_in`, `raglan`, `two_piece`, `kimono` | `set_in` where a sleeve is requested; jacket requests a sleeve by default |
| `collar` | `none`, `band_rib`, `hood`, `shirt_collar`, `lapel`, `stand` | `none` |
| `cuffs` | `none`, `rib`, `shirt_cuff` | `none` |
| `hem_band` | `none`, `rib`, `waistband` | `none` |
| `front_opening` | `closed`, `zip`, `single_breasted`, `double_breasted`, `open` | `closed`; `cape` defaults to `open` |
| `pockets` | `none`, `patch`, `cargo`, `welt` | `none` |

Rust variants are `Jacket`, `Trousers`, `Jumpsuit`, `Corset` and `Cape`.
Accept `bomber`, `hoodie`, `coat`, `blazer` as aliases for `jacket`;
`pants`, `cargo`, `shorts` for `trousers`; `overalls` for `jumpsuit`; and
`cloak` for `cape`. Write canonical names. Aliases select a block. For example,
a cropped zip bomber is `jacket` + `length: crop` + `front_opening: zip` +
`collar: band_rib` + `cuffs: rib` + `hem_band: rib`. A hoodie uses `collar: hood`,
a coat uses a longer `length`, and cargo trousers use `pockets: cargo`.
Shorts use `length: mini` or a suitable `length_cm`. Resolve natural-language
style defaults before deserializing the spec.

Use optional fields at the input boundary so omission can be distinguished from an
explicit request. Preserve the existing `dress`, `top`, `skirt` fields and draft
paths, strict unknown-field handling, and the existing project and template
versions. A new spec compiles to named polygon panels in `GarmentTemplate` v2.
Update both deserialization and the tool schema. The existing `straps` field
continues to select coverage and sleeve length. A jumpsuit defaults to the bib and
straps below; explicit `wide_straps`, `short_sleeves` or `long_sleeves` selects
the full upper body, sleeveless for `wide_straps`. For jackets, explicit
`sleeveless` omits the sleeve and requires a set-in armhole outline. Skip cuff
generation when there is no sleeve and return a diagnostic for explicit cuffs in
that case. A jumpsuit cannot have a separate lower waistband in this draft.

First implementation scope includes set-in and raglan sleeves, the two-piece
split below, bands, hood, stand, patch and cargo pockets, and the closed, zip
and open front treatments specified per block. Reserve the other schema values
until they have their own geometry and seam tests. In particular, a tailored sleeve,
shirt collar, lapel and fold, overlapping button plackets, welt pocket cutout and
integrated kimono arm have distinct constructions. Give explicit errors for
reserved values and inapplicable combinations. A front opening and a non-default
legacy `closure` on the same new block are conflicting input. Legacy closures
continue to use their original draft paths.

## Common geometry and seam contract

* All draft distances are metres. Board `x` points right and `y` down; for a
  vertical draft datum at world height Y, material `y = Y - world_y`. World
  `+z` is front and `+x` is the wearer's left. Suffixes `plus` and `minus`
  refer to world x signs. Use s = clamp(height / 1.75, 0.5, 1.5).
  Write B, W, H for bust, waist, hip girths; YS, YB, YW, YH for their
  shoulder, bust, waist and hip heights. The leg joint samples are
  (xJ,YJ), (xK,YK), (xA,YA) from hip to ankle. `G(Y)` denotes `Body::girth_at(Y)`
  (linear interpolation, constant at ends, B if empty). Use B, W and H
  directly at their named drafting stations.
* `P -> Q` is a straight edge. `C(P,U,V,Q)` is the cubic
  `(1-t)^3 P + 3(1-t)^2 t U + 3(1-t)t^2 V + t^3 Q`, for `t in [0,1]`.
  `V(P,Q) = C(P,(Px,Py+dy/3),(Qx,Qy-dy/3),Q)`, with `dy = Qy-Py`.
  Thus x interpolates by smoothstep and y linearly. Paths can be traversed in
  either direction. Split cubics with de Casteljau and locate a rest-arclength
  fraction by inverting arclength. `len` for drafting means analytic
  arclength; at serialization, realize matching targets against the actual
  flattened and meshed boundary lengths as described below.
* Read each outline in the given order and close it. Reflect points and controls
  by `x -> -x` to obtain the opposite half when called for. Normalize every
  outline to positive signed area in numeric (x,y), reversing control order
  when reversing a cubic. Preserve each named edge and its semantic endpoints.
  Grain runs along material y on shells, sleeves and legs, and along x on band
  rectangles (circumferential stretch). Packing on the unified board uses
  `layout_2d`. If storage shifts local coordinates by `d=(dx,dy)`, add d to
  all handles and sewing marks and subtract `R(dx,-dy,0)` from placement
  translation. For a wrapped panel translate the wrap's material frame too,
  or preserve the unshifted frame as the current sleeve path does.
* Each named seam below gives the two paths in the **same correspondence order**.
  Emit `BoundaryRef { panel, side: Top, edge: Some(id), range: [0,1], reversed }`
  for each named edge, with `reversed` true if canonical winding runs opposite
  to the specified traversal. Put the first ref on each side in `a` or `b`,
  subsequent ones in `a_tail` or `b_tail`; use `reverse_b: false`. Split
  panel edges at fixed construction stations for stable IDs. On a partial
  edge, store ascending normalized arclength on that edge before reversal.
  Start at `DEFAULT_SEAM_STIFFNESS` (50,000 N/m²) and zero progress only if
  the caller explicitly requests staged sewing. By default, sew the specified
  spans fully. Each seam ID combines the block, seam name and side or ordinal.
* At each internal landmark where each side has cumulative lengths `lA,lB`,
  store `[lA/LA,lB/LB]` in `SeamSpec.notches`. Endpoints are implicit.
  Confirm all fractions strictly increase. For `allow_ease: false`, the
  compiler requires total lengths, and every corresponding notched span,
  to agree within `1e-8 * max(lengths)`. For congruent curved spans use
  translated, reflected or reversed copies with identical subdivisions.
  For a computed straight target against a curve, derive its width from the
  emitted boundary length and remesh the dependent panel. Re-check all affected
  boundaries before committing the draft. For deliberately eased spans,
  store the achieved ratio and retain the original 2D rest geometry.
* Reject nonfinite or invalid measurements, nonpositive or zero-width spans,
  out-of-order landmarks, intersecting outlines or invalid meshing. Use the
  existing constrained Delaunay path. Rebuild mesh, mass, sewing and
  arrangement caches after changes to draft geometry or dependent properties.

## Jacket and full jumpsuit upper body

### Shell and front opening

Draft two halves F (front) and Bk (back) at datum YS, with positive x pointing
away from centre on each half. Let `b=YS-YB`, `w=YS-YW`, `h=YS-YH`.
Use the following common stations and widths.

```text
n = clamp(0.085 bust, 0.060 s, 0.095 s)
p = 0.5 shoulders + 0.012 s
d = 0.045 s
u = clamp(0.93 b, d + 0.075 s, w - 0.035 s)
XU = max(1.12 bust / 4, p + 0.018 s)
XW = max(1.10 waist / 4, 0.94 XU)
XH = max(1.10 hip / 4, 0.96 XW)
NF = (0,0.085 s), NB = (0,0.024 s)
N = (n,0), S = (p,d), U = (XU,u)
A = (XW,w), Hs = (XH,h)
```

For lengths crop, waist and hip, the finished y stations are
`w - 0.07 s`, `w` and `h + 0.03 s`. For a coat use `length: knee`
(`YS - YK - 0.02`), or a longer `midi` or `ankle` station from
`Body::hem_y`. An explicit `length_cm` is from the shoulder. Default is hip.
The shell attaches to its hem band at `e = finished_y - band_depth`; for an
unbanded shell use the finished y. Require `e > u + 0.02 s`, `0 < n < p < XU`,
`d < u < w < h`, and `NFy < u`. Define the lower side as the path through
`U,A,Hs` with V cubics. Continue vertically below Hs, or trim the path at
`y=e` to get E, splitting the containing cubic. For a coat allow flare below
Hs by continuing as a straight line with `dx/dy=0.16`. Only emit stations
strictly before E.

On each half use `NF/NB -> N -> S -> U -> ... -> E -> (0,e) -> NF/NB`:

| Span | Equation |
|---|---|
| Neck `Ni -> N` | `C(Ni,(0.55 n,Niy),(n,0.55 Niy),N)` |
| Shoulder `N -> S` | Straight |
| Front armhole `S -> U` | `C(S,S+(-0.026 s,0.24 (u-d)),U+(-0.060 s,0),U)` |
| Back armhole `S -> U` | `C(S,S+(-0.013 s,0.23 (u-d)),U+(-0.041 s,0),U)` |
| Hem and front/back centre | Straight |

Make the back a full panel by joining the half and its reflection at x=0
and dropping the centre edge. Keep `neck_plus/minus` and `hem_plus/minus`
separately named. For the front, use separate mirrored halves for every
opening. Name the centre boundary `front_center`. The shell seams are
`F.N->S = Bk.N->S` and `F.U->E = Bk.U->E` on each side. For `closed` and
`zip`, sew `front_center` of both halves neckline to hem; `zip` records
the closure intent and compiles a closed zipper line. An `open` front leaves
those boundaries free. Any band extends the same closure policy at its
centre-front ends. Opening mechanics and zipper hardware are outside this draft.

### Set-in sleeve, two-piece split, and raglan

Set-in sleeve. Let `Lf,Lb` be front and back armhole lengths from S to U.
Use sleeve apex `P=(0,0)`, biceps level `c = 0.55 min(Lf,Lb)`, front
underarm `Df=(-af,c)` and back underarm `Db=(ab,c)`. On each side use the
cap `C(P,(0.52 Dx,0),(0.84 Dx,0.82 c),D)`. Solve `af,ab > 0` by
bracketed bisection so the cap lengths are `1.025 Lf` and `1.015 Lb`.
Length increases strictly with the horizontal scale of each cap; the limits
are c at zero width and infinity as width grows. Map apex to S and each
underarm to U in two seams, with `allow_ease: true`.

For either sleeve style take axial extension below the underarm
`m = f arm - 0.60 u - cuff_depth`, with `f=1` for long and `f=0.49`
for short. Require `m > 0.035 s`. For a set-in sleeve use
`z = min(0.30 (af+ab), max(0, (af+ab - 0.23 s)/2))`. Wrist endpoints
are `Qf = Df+(z,m)`, `Qb = Db+(-z,m)`. Close the sleeve in order
`P,Df,Qf,Qb,Db`, with straight edges below biceps. Sew Df to Qf against
Db to Qb in that order; those edges are mirror-congruent. The cuff joins
`Qf -> Qb` start to end. The proposed `two_piece` option divides this
same block along the straight line from P to `(Qf+Qb)/2`. Name and sew the
two copies from apex to wrist; the underarm and cap seam pairs are unchanged.
Use the two wrist segments as one continuous cuff interface. This produces
a split set-in sleeve with two longitudinal seams.

Raglan. On the front and back neck cubics find `Tf` at 0.80 and `Tb` at
0.70 of arclength from centre. Trim the respective shell necks at T and
replace the rest of each upper shell outline through S to U with the
straight diagonal `T -> U`. Remove both shoulder seams. Let
`F=len(Tf,U)`, `K=len(Tb,U)`, and let `nf,nb` be the lengths of the
removed neck portions `Tf->N`, `Tb->N`. The one-piece raglan sleeve is

```text
Pf=(0,0), Pc=(nf,0), Pb=(nf+nb,0)
width = max(0.32 s, 0.33 bust, nf+nb+0.06 s)
q = (width-nf-nb)/2
Df=(-q,sqrt(F^2-q^2)), Db=(nf+nb+q,sqrt(K^2-q^2))
z = min(0.30 width, max(0,(width-0.23 s)/2))
Qf=Df+(z,m), Qb=Db+(-z,m)
outline Pf -> Pc -> Pb -> Db -> Qb -> Qf -> Df -> Pf
```

Require `0<q<min(F,K)`. Both diagonal seams are exact by construction:
`F_shell.Tf->U = sleeve.Pf->Df` and
`Bk_shell.Tb->U = sleeve.Pb->Db`; `allow_ease: false`.
Use the same underarm pairing as for set-in. Register the sloped cuff from
Qf to Qb. In the collar chain, use `Pf->Pc` for the removed front neck
portion and `Pc->Pb` for the removed back portion. Rest length is preserved
across the transfer. The 2D shoulder shape and sleeve pitch still need drape
validation. This transfers the neck interface using straight segments, with
Hugo's diagonal pairing as the construction reference.

### Bands, stand and hood

Each attachable strip is the rectangle `(0,0),(L,0),(L,D),(0,D)`.
Cut one finished layer. For a measured host span of length l, set `L=r*l`.

| Strip | Host path and direction | r | Finished depth D |
|---|---|---:|---:|
| Rib cuff | Sleeve wrist from front-underarm end to back-underarm end | 0.85 | `0.055 s` |
| Rib hem | Each shell half-hem in traversal around the body | 0.90 | `0.055 s` |
| Rib neck band | Each neck interface in traversal around the neckline | 0.92 | `0.028 s` |
| Stand | Same neck path | 1 | `0.036 s` |
| Jacket waistband | Same hem path | 1 | `0.040 s` |
| Trouser waistband | Each leg panel's waist in traversal around the waist | 1 | `0.040 s` |

The collar traversal begins at plus front centre, then goes to the plus
shoulder (or sleeve), to back centre, to the minus shoulder (or sleeve), and
ends at minus front centre. Hem and waist go from plus front centre to plus
side, back centre, minus side and minus front centre. The strip's attach edge
is `y=0` from x=0 to L. Sew its ends to the adjacent strip ends, matching
attach to attach and free to free, with ease off. For the one-strip cuff
sew its two ends with the same rule. Close the front ends of jacket strips
only for `closed` and `zip`. Close the trouser waistband ends only where the
underlying waist closure is sewn. For eased seams, the host is side A (longer),
the strip side B (shorter); set `allow_ease: true` and match arclength
fractions or the corresponding chain landmarks. The target ratios correspond
to 17.6%, 11.1% and 8.7% extension of a flat cuff, hem and neck band if the
host keeps its original length. The solver can instead gather the host, or
spread strain across both, according to fabric stiffness and contact.
A rib label does not supply calibrated knit elasticity. Reuse the selected
material by default and record the material assumption.

The two hood panels each attach from front centre to back centre along
their side's neck chain. Let L be that side's compiled neck length,
`a=max(0.20 s,0.24 shoulders + 0.12 bust)` and `k=0.46 L`.
In hood-local coordinates outline `F=(0,0), R=(L,0), T=(k,-a)`.
Use a straight base F->R, crown
`C(R,(1.17 L,-0.57 a),(0.84 L,-a),T)`, and face edge
`C(T,(0.12 L,-0.98 a),(-0.10 L,-0.24 a),F)`.
Mirror for the opposite side. Sew the two crowns R->T and the two bases
F->R to their own neck chain, with ease off. The face edges remain free.
Reconcile both base lengths to the same symmetric target before cutting
the congruent crown pair. Allow crown room and face opening adjustment after
a test fit. Head circumference and head depth are absent from Body.

Jaeger's split sleeve and separate collar, Carlita's long shell and altered
front shaping, and GarmentCode's collar and armhole interfaces motivate
these compositions. Tailored front darts, facings, roll lines and sleeve
pitch shaping require additional measurements and draft rules.

## Trousers, shorts and cargo pockets

Draft four leg panels around the waist datum `YW`, using hip height `YH`, hip
joint `(xJ,YJ)`, knee `(xK,YK)` and ankle `(xA,YA)` (with `s = clamp(height / 1.75, 0.5, 1.5)`).
Motivated by `titan` / `charlie` (FreeSewing MIT) and `pants.py` (GarmentCode MIT),
where missing body measurements (thigh girth, front/back crotch extensions, knee
and ankle widths) are approximated from `W`, `H` and leg joint spacing:

```text
w_ease = W + 0.025 s
h_ease = H + 0.045 s
rise   = max(YW - YJ + 0.015 s, 0.22 s)
out_x  = h_ease / 4
cf_ext = 0.055 s + 0.04 h_ease   // front crotch extension
cb_ext = 0.085 s + 0.06 h_ease   // back crotch extension
knee_w = max(0.11 s, 0.19 H)
hem_w  = max(0.095 s, 0.16 H)    // widen for wide/cargo: max(0.13 s, 0.24 H)
```

For each leg (`left` / `right`), define vertical stations relative to `YW`:
* `y_waist = 0` (when `hem_band: waistband`, shift top down by `band_depth = 0.040 s`)
* `y_hip = YW - YH`
* `y_crotch = rise`
* `y_knee = YW - YK`
* `y_hem`:
  * `mini` / `shorts`: `rise + 0.09 s`
  * `knee`: `y_knee`
  * `midi` (cropped / culotte): `0.5 * (y_knee + (YW - YA))`
  * `ankle` / default `trousers`: `YW - YA`
  * explicit `length_cm`: clamp to `[rise + 0.04 s, YW - floor_y - 0.01]`

For the right front leg half (`+x` toward outseam, `-x` toward crotch centre):
* Waist corner inside `W_in = (0, y_waist)`, waist outseam `W_out = (w_ease / 4 + dart_intake, y_waist)` (optional `dart_intake = clamp((h_ease - w_ease) * 0.18, 0, 0.028)`).
* Hip outseam `H_out = (out_x, y_hip)`, crotch-level outseam `C_out = (out_x, y_crotch)`.
* Crotch fork `F_in = (-cf_ext, y_crotch)`, crotch J-curve `C((0, y_hip), (0, 0.65 * y_crotch + 0.35 * y_hip), (-0.45 * cf_ext, y_crotch), F_in)`.
* Below crotch: knee `K_in = (0.5 * out_x - knee_w / 2, y_knee)`, `K_out = (0.5 * out_x + knee_w / 2, y_knee)` (only emit stations above `y_hem`; trim at `y_hem` linearly between crotch and knee or knee and ankle), hem `B_in` and `B_out` of width `hem_w`.
* Back leg panel: raise centre-back waist by `+0.025 s` (`y_waist_back = y_waist - 0.025 s`, tilted toward outseam), shift back waist/hip outward by `+0.015 s` for seat ease, and use deeper back crotch J-curve from `(0, y_hip)` to `B_crotch = (-cb_ext, y_crotch)`.
* Mirror `x -> -x` for the opposite leg.

**Trouser seams:**
* Per leg: `front.inseam = back.inseam` (exact length; reconcile back inseam to match front inseam length at flattened boundary evaluation) and `front.outseam = back.outseam`.
* Crotch join (`front-left.center_front = front-right.center_front` and `back-left.center_back = back-right.center_back`), matching crotch-hook to waist in traversal order with `allow_ease: false`.
* Optional `hem_band: waistband` attaches along the four waist segments (`W_in -> W_out` mirrored) as documented in the strip table above.
* **Cargo pockets (`pockets: cargo`):** Two bellows-style rectangular patch pockets (`0.16 s x 0.19 s`), added via `InternalPath` stitching lines centred on each leg outseam or front thigh at `y = 0.5 * (y_crotch + y_knee)` (requires `y_hem >= y_crotch + 0.24 s`), laid flat `0.008 m` outside the thigh panel surface.

## Jumpsuit (full one-piece and bib overalls)

* **Full jumpsuit (`jumpsuit` with `wide_straps`, `short_sleeves` or `long_sleeves`):** Combines the Jacket upper shell (stopped at `e = w`, with `front_opening: closed | zip`) and the Trouser lower block (starting at `y_waist = 0` without separate waistband). Reconcile the bodice waist span (subtracting any waist darts) and trouser waist width (with back/front trouser dart intake) to the common waist target `w_ease`, and join front-to-front and back-to-back along the waist with `allow_ease: false`.
* **Bib overalls (`jumpsuit` default / `overalls` alias, motivated by `opal` FreeSewing MIT):** Replaces the upper back/sleeves with:
  * A trapezoidal chest bib extending upward from the trouser front waist by `h_bib = YW - (YB + 0.06 s)` (`top width = 0.65 * (XW_front * 2)`, `base width = w_ease / 2`), sewn seamlessly to the front trouser waist.
  * Two straight strap strips (`width = 0.032 s`, `length = (YS - YB) + (YS - YW) + 0.12 s`) sewn from the upper corners of the front bib over the shoulders to the back trouser waist corners (`±0.10 s` from centre back).
  * Optional chest bib patch pocket (`0.13 s x 0.11 s`) centred on the bib.

## Corset and cape

* **Corset (`corset`, motivated by `cathrin` FreeSewing MIT):**
  * 6 symmetric vertical princess panels per side (front centre, front side, back side, back centre — or 3 pairs mirrored across centre front) covering from `y_top = YB - 0.04 s` (underbust/overbust) to `y_bot = YW + 0.55 * (YW - YH)` (mid-hip).
  * Target reduced circumference at waist: `W_corset = 0.90 W` (negative ease, shared evenly across the vertical panel seams), transitioning smoothly to `0.98 B` at the top and `0.98 H` at the hip.
  * Adjacent vertical curves are shared identical `V(P, Q)` splines between panels so every inter-panel seam has exact length parity (`allow_ease: false`), using stiffer bending (`0.0005 N*m`) and low-stretch woven (`cotton`/`denim`/`leather`) presets by default so vertical panels hold form without collapsing.
* **Cape (`cape` / `cloak`, motivated by `lunetius` / `walburga` FreeSewing MIT):**
  * Draped circular/semi-circular panel (or mirrored front/back halves joined along the shoulder slope from neck radius `r_neck = max(0.065 s, 0.16 * bust / PI)` out to `r_outer = r_neck + length_drop` where `length_drop` maps `crop`/`waist`/`hip`/`knee`/`ankle`).
  * Cut as a single back half-annulus (`arc = 160 deg` when full circle, or shoulder-sewn front/back quadrants with `front_opening: open` down the center front and optional `collar: stand` around `r_neck`).
  * Arranged in 3D via a curved shoulder-drape wrap above `YS + 0.025 m` and outside `torso_z`, clearing the shoulders and arms.

## 3D placement and actual-mesh clearance contract

Implementing these blocks in Rust must respect two invariants uncovered in `src/garment_spec.rs` and `src/garment/seam.rs`:

1. **Flattened boundary parity (`allow_ease: false`):**
   `garment_spec::Body` + analytic cubic arclengths differ slightly from the piecewise-linear sampled contour produced by `garment/curves.rs` (`0.25 mm` chord tolerance), whereas the seam compiler rejects `allow_ease: false` seams whose sampled lengths differ beyond tolerance. Whenever a straight edge (a rib cuff, waistband, raglan diagonal, or hood base) sews `allow_ease: false` against a curved or composite edge, **measure the host's flattened sampled boundary length first** (via `garment/curves.rs` / `authoring::edge_length`) and set the mating straight edge length `L` from that measured length before running constrained Delaunay meshing.

2. **Actual posed `SurfaceMesh` clearance (not `Body` bounds alone):**
   `garment_spec::Body` compresses the body into `torso_z`, `profile` (5 cm vertical bands excluding `|x| > arm_x`), and joint centres `(xJ, YJ), (xK, YK), (xA, YA)`. It omits posed forearms/hands, flared calves/feet, and exact crotch/inner-thigh mesh triangles. Therefore:
   * Start sleeve panels wrapped cleanly around the `(shoulder, elbow)` axis using the `set_sleeve` / `vertices: Option<&[DVec3]>` clearance radius used by `src/garment_spec.rs`.
   * Start each trouser leg as two halves placed front (`+z` clear of knee/thigh vertex max `z + 0.025 m`) and back (`-z` clear of calf/buttock min `z - 0.025 m`) centred on the leg's `(xJ..xA)` axis, with the inner crotch fork separated horizontally by `±0.015 m` so left and right leg meshes never intersect at step 0.
   * Start cape / hooded pieces strictly above `shoulder_y + 0.025 m` and outside the actual posed vertex envelope.
   * **Verify every new archetype** against `crate::avatar::diagnostics::check_vbd_initialization` on the posed `SurfaceMesh` of both the 1.75 m mannequin and 1.61 m avatar proportions (plus `seam::audit::report` and a CPU VBD settle check) before declaring any `GarmentSpec v3` archetype ready.

## MIT attribution block for THIRD_PARTY_NOTICES.md

Append the following clean notice to `THIRD_PARTY_NOTICES.md` when porting formulas from the reference blocks into `src/garment_spec.rs`:

```markdown
## Parametric pattern references (GarmentSpec)

The parametric garment block constructions and drafting proportions in `src/garment_spec.rs`
draw on pattern-making formulas adapted in clean Rust from two MIT-licensed open-source projects:

- **FreeSewing** (`freesewing/freesewing`, MIT License, Copyright (c) 2022 Joost De Cock and
  contributors) — parametric block constructions studied for jackets/hoodies (`huey`), raglan
  sleeves (`hugo`), tailored coats (`jaeger`, `carlita`), trousers (`charlie`, `titan`),
  overalls (`opal`), corsetry (`cathrin`) and capes (`lunetius`, `walburga`).
- **GarmentCode** (`maria-korosteleva/GarmentCode`, MIT License, Copyright (c) 2024 Maria
  Korosteleva / ETH Zürich) — modular component interface and parametric garment program
  conventions (`bodice.py`, `sleeves.py`, `bands.py`, `collars.py`, `pants.py`, `godet.py`).

No upstream human body meshes (such as SMPL) or non-MIT datasets are included in FashionCraft.
```
