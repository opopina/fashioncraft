# Soft mannequin and skin friction

**Status, 26 December 2026:** implemented on `feature/soft-mannequin`, CPU and hybrid GPU,
off by default. Two independent additions to the fitting backend (VBD + OGC):

1. **Soft tissue on the avatar** (`src/soft_body.rs`): the breasts, belly, buttocks, thighs
   and upper arms dent under tight cloth, and a cup lifts a breast as a whole. The avatar
   stays the solver's fixed obstacle; its surface is moved a little between cloth steps by a
   particle system that answers the cloth's contact forces. Enabled by
   `VbdSettings::soft_body` (Simulation › Soft body, `cloth-fit --soft-body`, the agent's
   `simulation_settings` `soft_body`).
2. **Skin friction** (`src/vbd/friction.rs`): cloth on the avatar rubs with measured
   textile-on-skin coefficients, scaled by the skin's moisture and by the contact pressure,
   while cloth on cloth and on the floor keep the existing coefficients. Enabled by
   `VbdSettings::skin` (Simulation › Skin: Dry, Normal, Moist, Wet; `cloth-fit --skin`; the
   agent's `skin`). A fabric may set its own coefficient on skin
   (`FabricProperties::skin_friction`).

Without these settings every document simulates as before, bit for bit: the settings are
optional fields that older documents and `run.json` files read as absent.

## Why a staggered coupling

OGC guarantees non-intersection from a separated state for the cloth, treating the avatar as
fixed geometry inside a step ([ogc.md](ogc.md)). Making avatar vertices moving unknowns of
the VBD solve would change the contact topology, the colouring, the candidate cache, the GPU
packing and the directional regions at once, with no benefit for the quasi-static dressing
that lingerie fit needs. The existing kinematic path (`VbdSolver::set_obstacle`, the one a
posed or animated body already takes, with `OgcWorld::set_fixed` refitting every bound and
dropping cached candidates) moves the body between steps and pushes the cloth through the
barrier. The soft tissue uses that path and nothing else in the solver changes.

Per accepted step, in this order:

1. The cloth takes its step against the body as it is (CPU `VbdSolver::step` or
   `GpuVbd::step`). The solver now keeps the contact set the step ended with
   (`VbdSolver::last_contacts`).
2. `VbdSolver::obstacle_loads` evaluates, at the cloth's final positions and with that
   contact set, the force on every obstacle vertex (the negative gradient of the OGC contact
   energies and of the lagged friction energies with respect to that vertex; only pressing
   contacts contribute) and the vertex's gap, the smallest distance of the contacts it takes
   part in (the same point–plane, point–line and line–line distances the energies use).
   Every contact energy depends on position differences only, so the forces on the obstacle
   are the exact reaction of the forces on the cloth; `tests/soft_mannequin.rs` checks that a
   settled sheet's weight is carried by the slab under it.
3. `SoftBody::step` moves the tissue (below), each vertex by at most `max_step_m` (0.2 mm
   by default) and at most 0.45 of its gap.
4. If anything moved by more than 0.1 µm, `set_obstacle` hands the moved body back. The next
   step starts with a fresh detection and fresh movement bounds.

**Non-crossing argument.** Within a step the cloth moves at most 0.45 of its distance to the
nearest primitive (OGC's bound at the last detection). Between steps the body moves each
vertex at most 0.45 of that vertex's smallest contact distance, measured after the cloth
moved. A face's points are convex combinations of its corners, so a face moves at most as far
as its furthest corner. A pair that is in the contact set is therefore still separated after
both moves (0.45 + 0.45 < 1 of its gap); a pair that is not in the set was farther than the
query radius (at least two contact radii, 6 mm by default) at detection and cannot be reached
by 0.2 mm of body motion plus the cloth's own bounded motion. The invariant is checked by
`the_slab_under_cloth_dents_and_never_crosses_it`. It covers the pairs OGC covers: excluded
sewn pairs and pre-existing intersections are outside it, as they are for the cloth.

**Limit of the stagger.** The cloth never sees the body move inside its step. When the tissue
retreats, the cloth falls onto it and lands with an impulse; when it springs back, it lifts
the cloth. With a 0.5 mm step and a 50 ms response the loads on a 50 kg/m² sheet oscillated
and averaged 37 % above its weight (the cloth kept clipping at its bounds, residuals of
0.3–1 N instead of 1e-14); with the chosen 0.2 mm step and 0.1 s response the average is
within 2 % and the dent is steady (`tests/soft_mannequin.rs`, measured on 26 December). The
price is speed: tissue under cloth moves at most 12 mm/s, so a 15 mm lift takes about a
second of simulated time, and a bouncing breast under a moving body is slowed to that rate
wherever cloth is near. Free tissue (no cloth within the query radius) is only limited by
`max_step_m`.

## The tissue model

`SoftBody` is a particle system over the obstacle's surface vertices, after Blender's soft
bodies (goal springs with painted strength, edge springs, damping; the manual's
*Soft Body › Goal*, *Edges* and *Forces* pages were read in the Blender manual repository),
Jakobsen's *Advanced Character Physics* (GDC 2001: projection of distance constraints with
inverse masses, soft constraints, velocities from positions) and Müller et al.'s shape
matching (SIGGRAPH 2005; rotation extracted iteratively as in Müller et al. 2016) for the
breasts. Per vertex `i` with area `A_i` (a third of its triangles'), tissue depth `t_i` and
modulus `E_i`:

| Term | Form | Units | Note |
|---|---|---|---|
| Mass | `m = ρ A t`, `ρ = 1000 kg/m³` | kg | fat ≈ 920, gland ≈ 1050 |
| Indentation spring (Winkler foundation) | `k_w = E A / t`, toward the goal | N/m | stiffens as `k_w / (1 − s)²`, `s = |x − g| / (0.5 t)`, capped at `s = 0.9`: confined, nearly incompressible tissue cannot be squeezed away |
| Breast attachment | `Σ k_a = ω² M` over a cluster, `ω = 2π f` | N/m | `f = 4 Hz` by default; shared toward the chest wall as `1.2 − mobility` |
| Damping | `c = 2 ζ √((k_w + k_a) m)`, on the velocity relative to the goal | N·s/m | `ζ = 0.5` by default |
| Skin coherence | distance constraints on surface edges, relaxed by projection, two passes of half the deviation | – | rest lengths follow the posed body |
| Load | the cloth's contact force, spread twice over the 1-ring (half to the neighbours) and low-passed with time constant `response_s` | N | a layer carries a point load over about its depth; 0.1 s by default |

The goal of a vertex is its posed rest position; for a breast vertex it is the cluster's best
rigid fit of the rest shape to the members' current positions (mass-weighted), so a push on
the lower cup moves the whole cluster, resisted by the attachment `ω² M` and by the
indentation springs only locally. The indentation springs, attachment and damping are
integrated implicitly per vertex (diagonal, unconditionally stable); the cluster fit and the
edge constraints lag one step. Velocities are recovered from the positions after the bounds
are applied, as in Jakobsen. The posed body is taken as the tissue's own gravity equilibrium:
gravity enters no equation; inertia does when the body moves (the goal moves, the tissue
lags), so a bouncing breast comes from the goal's motion, not from a gravity term.

Measured on the hemisphere fixture (6 cm radius, 4 Hz, 5 N up on its lower half): the apex,
pressed by nothing, rises 5–7 mm; its upper pole rises more than 1 mm; without the cluster
the same push dents the pressed vertices and the upper pole stays within 0.2 mm; released,
the breast returns to within 0.1 mm. `F / (ω² M)` for that fixture is 17.8 mm; the fit lands
at 0.4–1.2 of it because the indentation springs of the base vertices and the skin
constraints also resist (the test asserts that window; it is a model, not a calibration).

### Tissue map

`TissueMap::estimate` labels every avatar vertex from the joint landmarks shipped with the
avatar (`measurements.json`, the 104-joint Anny set or the 25 estimated joints), on the rest
shape, so the map is per vertex and valid in every pose. Regions fade over about 2 cm (scaled
with the spine's length) so depth goes to zero at their edges:

| Tissue | Where | Depth | Modulus |
|---|---|---|---|
| Breast (two clusters) | front of the chest, from a little above the lower ribs to 3 cm under the collarbones, 1.2 cm either side of the sternum, inside the shoulders; mobility rises with the region weight | 40 mm | 3 kPa |
| Belly | front, between 2 cm above the hips and the lower ribs, within 12–16 cm of the midline | 25 mm | 10 kPa |
| Buttocks | behind the pelvis, from 12 cm below the hips to 2 cm above the pelvis joint | 30 mm | 10 kPa |
| Thighs | within 10–14 cm of the hip–knee segment, away from its ends | 15 mm | 20 kPa |
| Upper arms | within 6–9 cm of the shoulder–elbow segment, outside the shoulder joint | 10 mm | 20 kPa |
| Everything else | shins, forearms, hands, feet, head, sternum, spine, collarbones | 0 (rigid) | – |

The moduli sit inside the ranges of Tyurin et al. (2023, Table 1: skin 200–3000 kPa,
adipose tissue 0.5–25 kPa, muscle 0.75–6 kPa), of the breast literature (fat 0.4–3 kPa,
gland 2–45 kPa depending on the measurement) and of in-vivo lower-limb indentation
(effective moduli 10–90 kPa). They are **authored estimates** for a layer model, not
measurements of any person, and the depths are nominal: the bundled mannequin's regions were
checked only for plausibility (`the_mannequin_gets_breasts_belly_buttocks_and_rigid_bone`:
breasts on the front of the chest split left/right, belly in front, buttocks behind, bone
rigid; about 15 % of the vertices soft). A map is only estimated when an avatar ships or can
estimate joint landmarks; otherwise the body stays rigid and `cloth-fit` says so. There is
no painted per-vertex override yet; `softness` scales every region.

## Skin friction

`SkinFriction { moisture, textile, load_exponent }` gives cloth-on-skin contacts their
coefficient:

```
μ = μ_textile × moisture_factor × (p / p₀)^(n − 1)
```

- `μ_textile`: the fabric's `skin_friction` on normally moist skin, else the skin's
  `textile` default, **0.46**: the mean over the textiles of Gerhardt et al. (2008,
  *J. R. Soc. Interface* 5:1317), measured on human skin; their nylon (0.37) and
  cotton/polyester (0.43) values are set on the matching presets (`fabrics.rs`), the other
  presets take the mean.
- `moisture_factor`: 0.75 at moisture 0 (very dry), 1 at 0.5 (normally moist, as measured),
  2 at 1 (wet), linear in between. Gerhardt et al. found the coefficient 26–43 % higher on
  normally moist than on very dry skin, linear in skin moisture; Derler & Gerhardt (2012,
  *Tribol. Lett.* 45:1) review wet skin at roughly twice the dry coefficient and skin
  hydration as the main cause of the scatter in the literature. Inoue (2011, *New
  Tribological Ways* ch. 13; the chapter shipped as a PDF) measured 26 subjects: skin–fabric
  friction followed the skin's moisture, not the fabric's own coefficient on the steel
  contactor (which ranged 0.13–0.27 for her knits and wovens, and 0.42 ± 0.19 for bare skin).
- `(p / p₀)^(n − 1)`: the usual textile law with the coefficient falling as the pressure
  rises; `n = 0.85` by default, `p₀ = 490 Pa` (the 5 g/cm² Ezazshahabi et al. 2015 pressed
  sheep skin to woven fabrics with in the paper shipped as a PDF; Carr et al. 1988, cited
  there, found static and dynamic fabric friction decreasing with normal force per unit
  area). The factor is held between ½ and 2 so a feather-light sheet does not become glue;
  `n = 1` turns the law off. The pressure is the contact's normal force over the cloth side's
  rest area. Ezazshahabi's own result, that friction varies with the rubbing direction over
  the weave (highest along the warp, lowest along the weft, a second-order Fourier fit), is
  **not** modelled: the coefficient is isotropic.
- Tyurin et al. (2023, *E3S Web Conf.* 420:09014, shipped as a PDF) measured a cotton
  tricot on silicone body segments under rotation at 0.13–0.63 depending on speed and wrap
  angle; that range brackets the values here but their Euler-formula coefficients are not
  used directly.

Which contacts are skin: a contact with cloth on one side and obstacle vertices in the first
`VbdSolver::set_skin_vertices` on the other (the avatar's own vertices, `FittingScene::
avatar_vertices`; props and the floor are not skin). The coefficient is chosen before the
normal force is known and the load factor applied once λ is, inside the same lagged friction
term as before: the GPU kernels are unchanged, `μλ` reaches them as it did.

`tests/skin_friction.rs` checks the formula (moisture, load, clamps, validation) and the
sliding block on a 30° skin-covered slope: 0.46 and a fabric's own 0.2 give the analytic
acceleration within 5 %, wet skin (0.92) holds the patch, a floor that is not skin keeps the
scene's coefficient, and a 0.2 kg/m² patch at 1.7 Pa is held by the load law's upper clamp.
Settings round-trip through JSON and old settings read without the fields.

## Where it is wired

| Place | What |
|---|---|
| `vbd.rs` | `VbdSettings::{soft_body, skin}`; `VbdSolver::{last_contacts, obstacle_loads, set_skin_vertices}`; vertex areas and fabric skin coefficients at construction; `VbdMetrics::tissue_motion_m` |
| `gpu_vbd.rs` | stores the final contact set like the CPU step |
| `vbd/friction.rs` | `SkinFriction`, `SkinModel`, `skin_friction_terms` |
| `model.rs`, `garment/template.rs`, `fabrics.rs` | `skin_friction: Option<f64>` on `Material`, `FabricProperties` and the presets |
| `fitting.rs` | `FittingScene::{avatar_vertices, tissue}` from the rest surface and sidecar landmarks at compile |
| `atelier/worker.rs` | the tissue beside the cached solver: made or dropped as the settings ask, re-goaled when the pose changes, stepped after every accepted step; `Done::avatar` carries the dented body |
| `atelier.rs`, `atelier/chrome.rs` | the dented body is drawn in place of the rigid one (the animation's posed avatar still wins while the timeline shows one) |
| `atelier/environment_ui.rs` | Simulation › Skin (None, Dry, Normal, Moist, Wet) and Soft body (with softness) |
| `agent_base.rs` | `simulation_settings` `skin` and `soft_body` |
| `bin/cloth-fit.rs` | `--skin`, `--soft-body`; `run.json` reports `soft_body` |
| `avatar_animation.rs` | `run_stepping_soft`: a take recorded with soft tissue dents and lifts along the motion; the take file still stores the cloth alone, so playback poses the body rigid |

## Limitations

- A surface layer: no volume conservation, no internal structure, no tissue self-contact,
  no contact between tissue and props. Depths and moduli are estimates (above).
- The coupling is explicit and one step late; tissue under cloth moves at most 12 mm/s.
  Bitwise reproducibility holds for a given settings and thread count as before; the
  tissue's loads are summed from parallel contact evaluations in a fixed order.
- A tissue step that fails (non-finite force or position) is reported and stops the
  simulation like a refused cloth step; the cloth's own step was already committed.
- `set_obstacle` after a tissue move drops the CPU candidate cache and gives the fixed
  geometry a new identity, as a pose change does: every step with moving tissue rebuilds
  the broad phase, and on the GPU the step reads back after every sweep while the body
  moves (`take_fixed_moved`). Settled tissue (moves under 0.1 µm) costs nothing extra.
- Recorded takes store the cloth only; the soft body's dents are not in the point cache.
- The body-comfort pressure map and the arrangement tools use the rigid collider.
- Friction on skin is isotropic and static/dynamic alike (the lagged IPC-style potential
  as before); no stick–slip, no weave direction, no temperature or humidity of the air, no
  stiction increase with dwell time.
- Changing a tissue setting rebuilds the tissue from the rigid pose (dents are lost and
  return over the following steps).
