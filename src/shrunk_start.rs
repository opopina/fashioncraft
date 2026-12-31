//! A start round a shrunk body (#109): the pieces are placed and sewn round the avatar drawn
//! in toward its bones by a few centimetres, where the seams start a few centimetres open
//! instead of tens, and the body is grown back to its full shape under the cloth once the seams
//! are shut, pushing it out as the animation recorder moves a body (in steps no vertex travels
//! more than [`BODY_STEP_M`] in, below the contact radius, so the body never passes through the
//! cloth). Houdini Vellum's drape does the same ("Inflate Collisions": the collision object is
//! deflated and inflated over time when the material has a hard time wrapping round it).
//!
//! Only the start changes: the garment is measured on the full body (the 2D rest geometry is
//! the same), only its placement sees the shrunk one, and the body it ends on is the full one.
use crate::{
    avatar::SurfaceMesh,
    avatar_animation::{BODY_STEP_M, MIN_ITERATIONS, MIN_STEP_S},
    avatar_rig::Rig,
    garment::CompiledGarment,
    garment_spec::{self, Body, Compiled, GarmentSpec},
    model::State,
    vbd::{VbdSettings, VbdSolver},
};
use glam::DVec3;
use std::{collections::BTreeMap, sync::Arc};

/// How far the body is drawn in toward its bones, metres: the measured value (see
/// `docs/garment-spec.md`, "A start round a shrunk body").
pub const SHRINK_M: f64 = 0.03;
/// The most a body may be shrunk, metres.
pub const MAX_SHRINK_M: f64 = 0.10;
/// No part of the body comes nearer its bone than this, metres (fingers and wrists are
/// thinner than a shrink of a few centimetres).
pub const LEAST_RADIUS_M: f64 = 0.012;
/// A seam counts as shut, for going on to the growth, under this widest gap, metres.
pub const SHUT_M: f64 = 0.005;

/// The avatar's surface drawn in toward its bones by `shrink_m` metres, each vertex toward the
/// point of its bones it is skinned to (an arm toward its own axis, the torso toward the
/// spine), never nearer than [`LEAST_RADIUS_M`]. The joints are not surface vertices and stay
/// where they are. The rig is the avatar's own ([`Rig::new`]) at rest.
pub fn shrunk_body(
    surface: &SurfaceMesh,
    joints: &BTreeMap<String, DVec3>,
    shrink_m: f64,
) -> Result<SurfaceMesh, String> {
    let rig = Rig::new(joints, surface)?;
    let bones: Vec<(DVec3, DVec3)> = rig.bones.iter().map(|b| (b.head, b.tail)).collect();
    shrunk_with_rig(surface, &rig, &bones, shrink_m)
}

/// [`shrunk_body`] with the rig given, its bones' ends in `bones` (posed, for a posed surface).
pub fn shrunk_with_rig(
    surface: &SurfaceMesh,
    rig: &Rig,
    bones: &[(DVec3, DVec3)],
    shrink_m: f64,
) -> Result<SurfaceMesh, String> {
    if !shrink_m.is_finite() || shrink_m <= 0. || shrink_m > MAX_SHRINK_M {
        return Err(format!(
            "A body shrinks by 0 to {:.0} cm",
            MAX_SHRINK_M * 100.
        ));
    }
    if rig.weights.len() != surface.vertices.len() || bones.len() != rig.bones.len() {
        return Err("The rig does not fit this surface".into());
    }
    let closest = |p: DVec3, (a, b): (DVec3, DVec3)| -> DVec3 {
        let ab = b - a;
        let t = ((p - a).dot(ab) / ab.length_squared().max(1e-18)).clamp(0., 1.);
        a + ab * t
    };
    let vertices = surface
        .vertices
        .iter()
        .zip(&rig.weights)
        .map(|(&p, weights)| {
            let total: f64 = weights.iter().map(|(_, w)| w).sum();
            if total <= 0. {
                return p;
            }
            let axis = weights
                .iter()
                .map(|&(bone, w)| closest(p, bones[bone]) * w)
                .sum::<DVec3>()
                / total;
            let d = p - axis;
            let r = d.length();
            if r <= 1e-9 {
                return p;
            }
            let kept = (r - shrink_m).max(LEAST_RADIUS_M.min(r));
            axis + d * (kept / r)
        })
        .collect();
    let shrunk = SurfaceMesh {
        vertices,
        triangles: surface.triangles.clone(),
    };
    shrunk.validate()?;
    Ok(shrunk)
}

/// The body a garment is placed round when it starts shrunk: the full body's measurements (the
/// girths, heights and joints the rest geometry comes from) with the shrunk body's depth and
/// profile, which set where the pieces start.
pub fn start_body(
    full: &Body,
    shrunk: &SurfaceMesh,
    joints: &BTreeMap<String, DVec3>,
) -> Result<Body, String> {
    let s = Body::measure(shrunk, joints)?;
    Ok(Body {
        torso_z: s.torso_z,
        profile: s.profile,
        ..full.clone()
    })
}

/// A shrunk start: the body the garment is placed round and the body it ends on.
#[derive(Clone, Debug)]
pub struct ShrunkStart {
    pub shrunk: SurfaceMesh,
    pub full: SurfaceMesh,
    pub shrink_m: f64,
}

/// Compiles `spec` for the avatar `full` with the joints `joints`, measured on the full body
/// and placed round it shrunk by `shrink_m`.
pub fn compile(
    spec: &GarmentSpec,
    full: &SurfaceMesh,
    joints: &BTreeMap<String, DVec3>,
    shrink_m: f64,
) -> Result<(Compiled, ShrunkStart), String> {
    let body = Body::measure(full, joints)?;
    let shrunk = shrunk_body(full, joints, shrink_m)?;
    let start = start_body(&body, &shrunk, joints)?;
    let built = garment_spec::compile(spec, &start, Some(&shrunk.vertices))?;
    Ok((
        built,
        ShrunkStart {
            shrunk,
            full: full.clone(),
            shrink_m,
        },
    ))
}

/// What putting a garment on round a shrunk body did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Growth {
    /// The widest seam gap at the start, metres.
    pub open_at_start_m: f64,
    /// When every seam was under [`SHUT_M`] on the shrunk body, seconds from the start, if it
    /// happened within the sewing time.
    pub shut_at_s: Option<f64>,
    /// The fastest any vertex moved, metres per second, over the sewing and the growth.
    pub peak_speed_m_s: f64,
    /// Simulated seconds of sewing on the shrunk body, then of growth.
    pub sewn_s: f64,
    pub grown_s: f64,
    pub steps: usize,
    /// The widest seam gap when the body was full again, metres.
    pub open_at_end_m: f64,
}

/// Puts `garment` on round `start.shrunk`: `state` is its placement there. The seams close on
/// the shrunk body for at most `sew_s` seconds (less once every seam is under [`SHUT_M`]), then
/// the body grows to `start.full` over `grow_s` seconds, in steps no vertex of it moves more
/// than [`BODY_STEP_M`] in, the solver's obstacle refreshed before each. `progress` sees the
/// cloth after every step and returns false to stop early. Returns the solver, which ends on
/// the full body and can go on from there, and the figures.
pub fn put_on(
    garment: Arc<CompiledGarment>,
    start: &ShrunkStart,
    state: &mut State,
    settings: &VbdSettings,
    sew_s: f64,
    grow_s: f64,
    mut progress: impl FnMut(&State) -> bool,
) -> Result<(VbdSolver, Growth), String> {
    if !(sew_s.is_finite() && sew_s >= 0. && grow_s.is_finite() && grow_s > 0.) {
        return Err("A shrunk start sews for 0 s or more and grows over more than 0 s".into());
    }
    if start.shrunk.vertices.len() != start.full.vertices.len() {
        return Err("The shrunk body and the full body are different meshes".into());
    }
    let mut solver = VbdSolver::new(garment.clone(), Some(&start.shrunk), state)?;
    let mut report = Growth {
        open_at_start_m: garment.max_seam_gap(&state.x),
        ..Default::default()
    };
    let begun = state.time;
    let fastest = |state: &State, report: &mut Growth| {
        let speed = state.v.iter().map(|v| v.length()).fold(0., f64::max);
        report.peak_speed_m_s = report.peak_speed_m_s.max(speed);
    };
    // Sewing on the shrunk body.
    while state.time - begun < sew_s - 1e-9 {
        solver.step(state, settings, None)?;
        report.steps += 1;
        fastest(state, &mut report);
        if garment.max_seam_gap(&state.x) < SHUT_M {
            report.shut_at_s = Some(state.time - begun);
            break;
        }
        if !progress(state) {
            report.sewn_s = state.time - begun;
            return Ok((solver, report));
        }
    }
    report.sewn_s = state.time - begun;
    // Growth: the body blended from shrunk to full on a smooth curve, in steps that move no
    // vertex of it more than BODY_STEP_M.
    let grow_begun = state.time;
    let blend = |f: f64| -> Vec<DVec3> {
        start
            .shrunk
            .vertices
            .iter()
            .zip(&start.full.vertices)
            .map(|(a, b)| a.lerp(*b, f))
            .collect()
    };
    let curve = |t: f64| -> f64 {
        let u = (t / grow_s).clamp(0., 1.);
        u * u * (3. - 2. * u)
    };
    let mut body = start.shrunk.vertices.clone();
    while state.time - grow_begun < grow_s - 1e-9 {
        let now = state.time - grow_begun;
        let mut dt = settings.dt.min(grow_s - now);
        let mut next = blend(curve(now + dt));
        for _ in 0..8 {
            let moved = body
                .iter()
                .zip(&next)
                .map(|(a, b)| a.distance(*b))
                .fold(0., f64::max);
            if moved <= BODY_STEP_M || dt <= MIN_STEP_S {
                break;
            }
            dt = (dt * 0.9 * BODY_STEP_M / moved).max(MIN_STEP_S);
            next = blend(curve(now + dt));
        }
        let obstacle = SurfaceMesh {
            vertices: next,
            triangles: start.full.triangles.clone(),
        };
        solver.set_obstacle(&state.x, &obstacle)?;
        let step = VbdSettings {
            dt,
            iterations: ((settings.iterations as f64 * dt / settings.dt).ceil() as usize)
                .clamp(MIN_ITERATIONS, settings.iterations),
            ..settings.clone()
        };
        solver.step(state, &step, None)?;
        report.steps += 1;
        fastest(state, &mut report);
        body = obstacle.vertices;
        if !progress(state) {
            break;
        }
    }
    // The body is full again, exactly.
    solver.set_obstacle(&state.x, &start.full)?;
    report.grown_s = state.time - grow_begun;
    report.open_at_end_m = garment.max_seam_gap(&state.x);
    Ok((solver, report))
}
