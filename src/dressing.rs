//! Dressing: the avatar raises its arms while a garment is placed and sewn round it, then
//! lowers them with the cloth following.
//!
//! Cloth that belongs in the armpit, a two-piece sleeve's under sleeve or a jacket's side
//! body, has nowhere to start on a rigid body with the arms hanging: the gap between the
//! upper arm and the torso is a few millimetres at the arm root, and the OGC contact barrier
//! needs every piece separated from the body before the first step. With the upper arms held
//! [`crate::garment_spec::DRESSING_ARMS_DEGREES`] out the armpit is open, the pieces start
//! round the raised arm, the seams close over [`HOLD_S`], and the arms come down over
//! [`LOWER_S`] as the animation recorder moves a body: in steps no vertex of it travels more
//! than [`crate::avatar_animation::BODY_STEP_M`] in, below the contact radius, so the body
//! pushes the cloth and never passes through it. Seams starting open are sewn quietly
//! (`crate::sewing`), so the shell closes round the body instead of snapping shut.
//!
//! Only the start changes: the garment's rest geometry, seams and the body it ends up on are
//! the same as when it is put on the body as it stands.
use crate::{
    avatar::{MeshCollider, SurfaceMesh, diagnostics::check_vbd_initialization},
    avatar_animation::{
        self, AvatarAnimation, BODY_STEP_M, MIN_ITERATIONS, MIN_STEP_S, PoseKey, Recorder,
    },
    avatar_rig::{Pose, Rig},
    garment::{CompiledGarment, GarmentTemplate, sdf_arrange},
    garment_spec::{self, Body, Compiled, GarmentSpec},
    model::State,
    sewing::Sewing,
    shrunk_start::{SHUT_M, shrunk_with_rig, start_body},
    vbd::{VbdSettings, VbdSolver},
};
use glam::DVec3;
use std::{collections::BTreeMap, sync::Arc};

/// How long the arms stay raised after the start, seconds: they come down at once, while
/// the seams are still closing under their cap (held up until the seams were shut, the
/// sleeves drawing the armholes up round the raised arms carried the body 10 to 20 cm up the
/// torso, and the arms coming down left it there).
pub const HOLD_S: f64 = 0.2;
/// The most a seam that starts open pulls until it shuts, newtons: the seams close over the
/// first half second and the sleeves follow the arms down without hoisting the body. Six
/// newtons on pieces of a hundred grams close 40 cm in a tenth of a second; it is a cap, not
/// a calm.
pub const PULL_CAP_N: f64 = 6.;
/// Under this gap a capped seam is at its own stiffness for good.
const CAP_RELEASE_M: f64 = 0.01;
/// How long the arms take to come down, seconds.
pub const LOWER_S: f64 = 1.6;
/// Frames a dressing's take keeps per second: the recorder keeps one copy of the cloth per
/// frame and nothing reads them back.
const TAKE_FPS: f64 = 5.;

/// How a garment is put on: the pose the body holds while it is placed and sewn, the pose it
/// ends in, and the times.
#[derive(Clone, Debug, PartialEq)]
pub struct Dressing {
    /// The body's pose while the garment is placed and the seams close.
    pub raised: Pose,
    /// The pose the body comes to rest in, the one the project keeps.
    pub target: Pose,
    pub hold_s: f64,
    pub lower_s: f64,
}

/// The upper arm's angle out from the side in `pose`, degrees: between the bone and straight
/// down, in the plane across the body (0 hanging, 90 level with the shoulder).
pub fn arm_out_degrees(rig: &Rig, pose: &Pose, side: char) -> Result<f64, String> {
    let (head, tail) = arm_bone(rig, pose, &format!("upper_arm.{side}"))?;
    let d = tail - head;
    Ok(d.x.abs().atan2(-d.y).to_degrees())
}

/// The ends of the bone `name` (both halves of a split bone) in `pose`.
fn arm_bone(rig: &Rig, pose: &Pose, name: &str) -> Result<(DVec3, DVec3), String> {
    let (first, last) = rig
        .bone_span(name)
        .ok_or_else(|| format!("This avatar's skeleton has no {name}"))?;
    let bones = rig.posed_bones(pose);
    Ok((bones[first].0, bones[last].1))
}

/// The arms' shoulder and elbow joints and the wrists in `pose`, left then right as
/// [`Body::arms`] holds them.
pub fn arm_joints(rig: &Rig, pose: &Pose) -> Result<([[DVec3; 2]; 2], [DVec3; 2]), String> {
    let mut arms = [[DVec3::ZERO; 2]; 2];
    let mut wrists = [DVec3::ZERO; 2];
    for (k, side) in ['L', 'R'].into_iter().enumerate() {
        let (shoulder, elbow) = arm_bone(rig, pose, &format!("upper_arm.{side}"))?;
        let (_, wrist) = arm_bone(rig, pose, &format!("forearm.{side}"))?;
        arms[k] = [shoulder, elbow];
        wrists[k] = wrist;
    }
    Ok((arms, wrists))
}

impl Dressing {
    /// The body resting in `target` dressed with its upper arms raised `degrees` out from the
    /// sides (each arm already out that far stays), turning each upper arm about its z axis.
    pub fn arms_raised(rig: &Rig, target: &Pose, degrees: f64) -> Result<Self, String> {
        let mut raised = target.clone();
        for side in ['L', 'R'] {
            let name = format!("upper_arm.{side}");
            let now = arm_out_degrees(rig, target, side)?;
            if now >= degrees - 1. {
                continue;
            }
            let base = target.0.get(&name).copied().unwrap_or([0.; 3]);
            // Which way about z raises the arm is the rig's: both are tried.
            let mut best: Option<(Pose, f64)> = None;
            for sign in [1., -1.] {
                let mut trial = raised.clone();
                let mut angles = base;
                angles[2] = base[2] + sign * (degrees - now);
                trial.0.insert(name.clone(), angles);
                let off = (arm_out_degrees(rig, &trial, side)? - degrees).abs();
                if best.as_ref().is_none_or(|(_, e)| off < *e) {
                    best = Some((trial, off));
                }
            }
            let (trial, off) = best.unwrap();
            if off > 5. {
                return Err(format!(
                    "The {side} upper arm cannot be raised to {degrees:.0}° about its z axis \
                     (it came {off:.0}° off)"
                ));
            }
            raised = trial;
        }
        Ok(Self {
            raised,
            target: target.clone(),
            hold_s: HOLD_S,
            lower_s: LOWER_S,
        })
    }

    /// The body's motion: held raised, then down to the target pose.
    pub fn animation(&self) -> AvatarAnimation {
        let lower_s = self.lower_s;
        let hold_s = self.hold_s;
        let mut a = AvatarAnimation::starting_at(self.raised.clone());
        a.fps = TAKE_FPS;
        a.keys.push(PoseKey {
            time_s: hold_s,
            pose: self.raised.clone(),
        });
        a.keys.push(PoseKey {
            time_s: hold_s + lower_s,
            pose: self.target.clone(),
        });
        a
    }

    /// From the first step to the arms at rest, seconds.
    pub fn duration(&self) -> f64 {
        self.animation().duration()
    }
}

/// A garment compiled for a body, and how it is put on.
pub struct Dressed {
    pub built: Compiled,
    /// How the body moves while it is put on; `None` when it starts on the body as it stands.
    pub dressing: Option<Dressing>,
    /// The body's surface the garment starts round: the raised pose, or `target`'s, or that
    /// pose shrunk toward its bones (`shrunk`).
    pub start: SurfaceMesh,
    /// When the garment starts round the raised body shrunk toward its bones
    /// (`compile_shrunk`): the raised body at its full size, and the shrink, metres.
    pub shrunk: Option<(SurfaceMesh, f64)>,
}

/// What a shrunk dressing did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShrunkDressing {
    /// The widest seam at the start, metres.
    pub open_at_start_m: f64,
    /// Seconds of sewing on the still, shrunk body before it moved, and whether every seam
    /// was under [`SHUT_M`] by then.
    pub sewn_s: f64,
    pub shut: bool,
    /// The fastest any vertex moved, metres per second, over the sewing and the motion.
    pub peak_speed_m_s: f64,
    /// The widest seam when the body was full and at rest, metres.
    pub open_at_end_m: f64,
}

/// [`compile`] for a garment put on with the arms raised to `degrees` round the body
/// shrunk toward its bones by `shrink_m` (`crate::shrunk_start`, #109): measured on the
/// body at rest, placed round the raised, shrunk body, so a sleeve's tube starts nearly
/// closed round a shrunk arm and the shell a few centimetres off the torso.
pub fn compile_shrunk(
    spec: &GarmentSpec,
    rest: &SurfaceMesh,
    joints: &BTreeMap<String, DVec3>,
    rig: &Rig,
    target: &Pose,
    degrees: f64,
    shrink_m: f64,
) -> Result<Dressed, String> {
    let body = Body::measure(rest, joints)?;
    let dressing = Dressing::arms_raised(rig, target, degrees)?;
    let raised = rig.posed(rest, &dressing.raised);
    let bones = rig.posed_bones(&dressing.raised);
    let small = shrunk_with_rig(&raised, rig, &bones, shrink_m)?;
    let (arms, wrists) = arm_joints(rig, &dressing.raised)?;
    let start = start_body(&body.with_arms(arms, wrists), &small, joints)?;
    let built = garment_spec::compile(spec, &start, Some(&small.vertices))?;
    Ok(Dressed {
        built,
        dressing: Some(dressing),
        start: small,
        shrunk: Some((raised, shrink_m)),
    })
}

/// [`compile`] for a garment placed round the body as it stands, shrunk toward its bones by
/// `shrink_m` (`crate::shrunk_start::compile`), without raising the arms: a two-piece
/// sleeve's under sleeve may start clear beside a shrunk arm where it cannot beside the
/// full one.
pub fn compile_shrunk_standing(
    spec: &GarmentSpec,
    rest: &SurfaceMesh,
    joints: &BTreeMap<String, DVec3>,
    shrink_m: f64,
) -> Result<Dressed, String> {
    let (built, start) = crate::shrunk_start::compile(spec, rest, joints, shrink_m)?;
    Ok(Dressed {
        built,
        dressing: None,
        start: start.shrunk,
        shrunk: Some((start.full, shrink_m)),
    })
}

/// Puts a garment compiled by [`compile_shrunk_standing`] on: sewn quietly on the still,
/// shrunk body, then on until every seam is shut or twice the quiet time has passed, then
/// the body grown back over `grow_s` seconds with nothing else moving
/// (`crate::shrunk_start::put_on`). Returns the cloth on the full body and the figures.
pub fn run_shrunk_standing(
    garment: Arc<CompiledGarment>,
    dressed: &Dressed,
    mut state: State,
    settings: &VbdSettings,
    grow_s: f64,
    mut progress: impl FnMut(&State) -> bool,
) -> Result<(State, ShrunkDressing), String> {
    let Some((full, shrink_m)) = &dressed.shrunk else {
        return Err(
            "run_shrunk_standing takes a garment compiled by compile_shrunk_standing".into(),
        );
    };
    let mut report = ShrunkDressing {
        open_at_start_m: garment.max_seam_gap(&state.x),
        ..Default::default()
    };
    let mut solver = VbdSolver::new(garment.clone(), Some(&dressed.start), &state)?;
    let begun = state.time;
    let mut sewing = Sewing::start(garment.clone(), &state.x, state.time);
    let most = 2. * crate::sewing::SEWING_S;
    loop {
        let shut = garment.max_seam_gap(&state.x) < SHUT_M;
        let quiet = sewing
            .as_ref()
            .is_some_and(|s| !s.done(state.time, &state.x));
        if (shut && !quiet) || state.time - begun >= most - 1e-9 {
            report.shut = shut;
            break;
        }
        match sewing.as_mut() {
            Some(s) => s.step(&mut solver, &mut state, settings)?,
            None => solver.step(&mut state, settings, None)?,
        };
        let speed = state.v.iter().map(|v| v.length()).fold(0., f64::max);
        report.peak_speed_m_s = report.peak_speed_m_s.max(speed);
        if !progress(&state) {
            report.sewn_s = state.time - begun;
            return Ok((state, report));
        }
    }
    report.sewn_s = state.time - begun;
    let start = crate::shrunk_start::ShrunkStart {
        shrunk: dressed.start.clone(),
        full: full.clone(),
        shrink_m: *shrink_m,
    };
    let (_, growth) =
        crate::shrunk_start::put_on(garment, &start, &mut state, settings, 0., grow_s, progress)?;
    report.peak_speed_m_s = report.peak_speed_m_s.max(growth.peak_speed_m_s);
    report.open_at_end_m = growth.open_at_end_m;
    Ok((state, report))
}

/// Puts a garment compiled by [`compile_shrunk`] on: `state` is its start round the raised,
/// shrunk body. The seams close quietly on the still body (`crate::sewing`) and the sleeves'
/// tubes shut round the shrunk arms; then the body grows to its full size and the arms come
/// down together, in steps no vertex of the body moves more than [`BODY_STEP_M`] in, the
/// solver's obstacle refreshed before each, so the body pushes the cloth out and never
/// passes through it. Returns the cloth and the body at rest, as [`run`] does, with the
/// figures.
#[allow(clippy::too_many_arguments)]
pub fn run_shrunk(
    template: &GarmentTemplate,
    garment: Arc<CompiledGarment>,
    rig: &Rig,
    rest: &SurfaceMesh,
    dressed: &Dressed,
    mut state: State,
    settings: &VbdSettings,
    sew_still: bool,
    mut progress: impl FnMut(&State) -> bool,
) -> Result<(State, SurfaceMesh, ShrunkDressing), String> {
    let (dressing, (_, shrink_m)) = match (&dressed.dressing, &dressed.shrunk) {
        (Some(d), Some(s)) => (d, s),
        _ => return Err("run_shrunk takes a garment compiled by compile_shrunk".into()),
    };
    let shrink_m = *shrink_m;
    let mut report = ShrunkDressing {
        open_at_start_m: garment.max_seam_gap(&state.x),
        ..Default::default()
    };
    let fastest = |state: &State, report: &mut ShrunkDressing| {
        let speed = state.v.iter().map(|v| v.length()).fold(0., f64::max);
        report.peak_speed_m_s = report.peak_speed_m_s.max(speed);
    };
    // The sewing on the still, shrunk body (`sew_still`): quietly, then on until every seam
    // is shut or twice the quiet time has passed. Otherwise the seams pull under the
    // dressing's cap while the body moves, as `run` has them.
    let mut solver = VbdSolver::new(garment.clone(), Some(&dressed.start), &state)?;
    let begun = state.time;
    let mut sewing = if sew_still {
        Sewing::start(garment.clone(), &state.x, state.time)
    } else {
        None
    };
    let most = if sew_still {
        2. * crate::sewing::SEWING_S
    } else {
        0.
    };
    let base: Vec<f64> = garment.seams.iter().map(|s| s.stiffness).collect();
    let mut capped = if sew_still {
        vec![false; garment.seams.len()]
    } else {
        crate::sewing::open_seams(&garment, &state.x)
    };
    let mut last_scales: Option<Vec<f64>> = None;
    loop {
        let shut = garment.max_seam_gap(&state.x) < SHUT_M;
        let quiet = sewing
            .as_ref()
            .is_some_and(|s| !s.done(state.time, &state.x));
        if (shut && !quiet) || state.time - begun >= most - 1e-9 {
            report.shut = shut;
            break;
        }
        match sewing.as_mut() {
            Some(s) => s.step(&mut solver, &mut state, settings)?,
            None => solver.step(&mut state, settings, None)?,
        };
        fastest(&state, &mut report);
        if !progress(&state) {
            report.sewn_s = state.time - begun;
            return Ok((state, dressed.start.clone(), report));
        }
    }
    report.sewn_s = state.time - begun;
    // The body grows and the arms come down together, over the dressing's lowering time.
    let animation = dressing.animation();
    let lower_s = dressing.lower_s;
    let moved_begun = state.time;
    let smooth = |u: f64| u * u * (3. - 2. * u);
    let body_at = |u: f64| -> Result<SurfaceMesh, String> {
        let u = u.clamp(0., 1.);
        let pose = animation.pose_at(dressing.hold_s + u * lower_s);
        let full = rig.posed(rest, &pose);
        let bones = rig.posed_bones(&pose);
        let small = shrunk_with_rig(&full, rig, &bones, shrink_m)?;
        let g = smooth(u);
        Ok(SurfaceMesh {
            vertices: small
                .vertices
                .iter()
                .zip(&full.vertices)
                .map(|(a, b)| a.lerp(*b, g))
                .collect(),
            triangles: full.triangles,
        })
    };
    let mut body = dressed.start.clone();
    while state.time - moved_begun < lower_s - 1e-9 {
        let now = state.time - moved_begun;
        let mut dt = settings.dt.min(lower_s - now);
        let mut next = body_at((now + dt) / lower_s)?;
        for _ in 0..8 {
            let moved = body
                .vertices
                .iter()
                .zip(&next.vertices)
                .map(|(a, b)| a.distance(*b))
                .fold(0., f64::max);
            if moved <= BODY_STEP_M || dt <= MIN_STEP_S {
                break;
            }
            dt = (dt * 0.9 * BODY_STEP_M / moved).max(MIN_STEP_S);
            next = body_at((now + dt) / lower_s)?;
        }
        solver.set_obstacle(&state.x, &next)?;
        if capped.iter().any(|&b| b) {
            let scales: Vec<f64> = garment
                .seams
                .iter()
                .zip(capped.iter_mut())
                .enumerate()
                .map(|(i, (seam, on))| {
                    if !*on {
                        return 1.;
                    }
                    let gap = seam.max_gap(&state.x);
                    if gap < CAP_RELEASE_M {
                        *on = false;
                        return 1.;
                    }
                    (PULL_CAP_N / (base[i] * seam.measure() * gap)).min(1.)
                })
                .collect();
            let changed = last_scales.as_ref().is_none_or(|last| {
                scales
                    .iter()
                    .zip(last)
                    .any(|(n, l)| (n - l).abs() > 0.1 * l.max(1e-9) || (*n >= 1.) != (*l >= 1.))
            });
            if changed {
                let scaled = if scales.iter().all(|s| *s >= 1.) {
                    garment.clone()
                } else {
                    let mut g = (*garment).clone();
                    for (seam, (scale, b)) in g.seams.iter_mut().zip(scales.iter().zip(&base)) {
                        seam.stiffness = (b * scale).max(1.);
                    }
                    Arc::new(g)
                };
                solver.set_garment(scaled)?;
                last_scales = Some(scales);
            }
        }
        let step = VbdSettings {
            dt,
            iterations: ((settings.iterations as f64 * dt / settings.dt).ceil() as usize)
                .clamp(MIN_ITERATIONS, settings.iterations),
            ..settings.clone()
        };
        solver.step(&mut state, &step, None)?;
        fastest(&state, &mut report);
        body = next;
        if !progress(&state) {
            break;
        }
    }
    // The body is full and at rest, exactly; the cloth separated from it where a moving
    // limb caught it, as after the plain dressing.
    let body = rig.posed(rest, &dressing.target);
    solver.set_obstacle(&state.x, &body)?;
    report.open_at_end_m = garment.max_seam_gap(&state.x);
    let collider = MeshCollider::new(Arc::new(body.clone()), 1.)?;
    if let Err(e) = check_vbd_initialization(garment.clone(), &body, &state) {
        eprintln!("shrunk dressing: {e}");
        let outcome = sdf_arrange::separate_for_ogc(
            template,
            &garment,
            &mut state,
            Some(&collider),
            &[],
            sdf_arrange::ArrangeOptions::from_contact_radius(settings.contact.radius),
        )?;
        if !outcome.cleared {
            return Err(
                "The dressed garment ends caught in the body and cannot be separated".into(),
            );
        }
    }
    Ok((state, body, report))
}

/// Compiles `spec` for the avatar whose surface at rest is `rest` with the joints `joints`,
/// resting in `target` (`rig` poses it; `None` for an avatar that cannot be posed). A garment
/// that is dressed with the arms raised ([`garment_spec::dressing_degrees`]) is measured on
/// the body at rest and placed round it with the arms up.
pub fn compile(
    spec: &GarmentSpec,
    rest: &SurfaceMesh,
    joints: &BTreeMap<String, DVec3>,
    rig: Option<&Rig>,
    target: &Pose,
) -> Result<Dressed, String> {
    let body = Body::measure(rest, joints)?;
    match (garment_spec::dressing_degrees(spec), rig) {
        (Some(degrees), Some(rig)) => {
            let dressing = Dressing::arms_raised(rig, target, degrees)?;
            let start = rig.posed(rest, &dressing.raised);
            let (arms, wrists) = arm_joints(rig, &dressing.raised)?;
            let built =
                garment_spec::compile(spec, &body.with_arms(arms, wrists), Some(&start.vertices))?;
            Ok(Dressed {
                built,
                dressing: Some(dressing),
                start,
                shrunk: None,
            })
        }
        (Some(_), None) => Err(format!(
            "A {} is put on with the arms raised, and this avatar cannot be posed",
            spec.kind.word()
        )),
        (None, _) => {
            let start = match rig {
                Some(rig) if !target.is_empty() => rig.posed(rest, target),
                _ => rest.clone(),
            };
            let built = garment_spec::compile(spec, &body, Some(&start.vertices))?;
            Ok(Dressed {
                built,
                dressing: None,
                start,
                shrunk: None,
            })
        }
    }
}

/// Puts `garment` on, on the CPU: `state` is its start round the body raised as `dressing`
/// says, `rig` and `rest` the body. The open seams close under their pull cap while the arms
/// come down. After every step `progress` sees the cloth and returns false to stop early.
/// Returns the cloth and the body's surface where they stopped, the body in `dressing.target`
/// when it ran to the end, the cloth separated from it where a moving limb caught a hem.
#[allow(clippy::too_many_arguments)]
pub fn run(
    template: &GarmentTemplate,
    garment: Arc<CompiledGarment>,
    rig: Rig,
    rest: &SurfaceMesh,
    dressing: &Dressing,
    state: State,
    settings: &VbdSettings,
    mut progress: impl FnMut(&State) -> bool,
) -> Result<(State, SurfaceMesh), String> {
    let recorder = Recorder::on_rig(rig, rest.clone(), &dressing.raised, &dressing.animation())?;
    let start = recorder.obstacle_now();
    // The seams that start open are sewn quietly (`crate::sewing`) while the body moves.
    let full = garment.clone();
    // The seams that start open pull with at most [`PULL_CAP_N`] each until they shut, the
    // arms coming down meanwhile (Blender's "Max Sewing Force" on a seam, `docs/sewing.md`).
    // The quiet sewing of `crate::sewing` does not combine with a moving body: held still or
    // slowed while an arm came down, the cloth could not slip out of the pinch between the
    // arm and the torso and the arm came down through its under sleeve; sewn still with the
    // arms up and then let go, the body jumped 15 to 20 cm up the torso at 2 m/s to where a
    // jacket sits with the arms raised, and stayed. Capped, the seams close while the body
    // moves and the sleeves follow the arms down without hoisting the body.
    let base: Vec<f64> = full.seams.iter().map(|s| s.stiffness).collect();
    let mut capped = crate::sewing::open_seams(&full, &state.x);
    let mut last_scales: Option<Vec<f64>> = None;
    let (recorder, state) = avatar_animation::run_stepping(
        garment,
        &start,
        state,
        recorder,
        settings,
        |solver, state, step| {
            if capped.iter().any(|&b| b) {
                let scales: Vec<f64> = full
                    .seams
                    .iter()
                    .zip(capped.iter_mut())
                    .enumerate()
                    .map(|(i, (seam, on))| {
                        if !*on {
                            return 1.;
                        }
                        let gap = seam.max_gap(&state.x);
                        if gap < CAP_RELEASE_M {
                            *on = false;
                            return 1.;
                        }
                        (PULL_CAP_N / (base[i] * seam.measure() * gap)).min(1.)
                    })
                    .collect();
                // Refreshed when a seam's stiffness has moved a tenth, or is released.
                let changed = last_scales.as_ref().is_none_or(|last| {
                    scales
                        .iter()
                        .zip(last)
                        .any(|(n, l)| (n - l).abs() > 0.1 * l.max(1e-9) || (*n >= 1.) != (*l >= 1.))
                });
                if changed {
                    let garment = if scales.iter().all(|s| *s >= 1.) {
                        full.clone()
                    } else {
                        let mut g = (*full).clone();
                        for (seam, (scale, b)) in g.seams.iter_mut().zip(scales.iter().zip(&base)) {
                            seam.stiffness = (b * scale).max(1.);
                        }
                        Arc::new(g)
                    };
                    solver.set_garment(garment)?;
                    last_scales = Some(scales);
                }
            }
            solver.step(state, step, None)?;
            Ok(())
        },
        |_, state| progress(state),
    )?;
    // The body moved under the cloth: where a moving hand or arm has caught a hem, the cloth
    // is separated from the body it ends on (3D starting positions only, as after an edit),
    // so a solver can start on it.
    let body = recorder.obstacle_now();
    let mut state = state;
    let collider = MeshCollider::new(Arc::new(body.clone()), 1.)?;
    if let Err(e) = check_vbd_initialization(full.clone(), &body, &state) {
        // Where the faces named are now (the solver names them by index).
        let now: Vec<String> = e
            .split(|c: char| !c.is_ascii_digit())
            .filter_map(|w| w.parse::<usize>().ok())
            .filter_map(|f| full.mesh.triangles.get(f).map(|t| (f, t)))
            .map(|(f, t)| {
                let c = t.vertices.iter().map(|v| state.x[*v]).sum::<DVec3>() / 3.;
                format!(
                    "face {f} now at x {:.1} y {:.1} z {:.1} cm",
                    c.x * 100.,
                    c.y * 100.,
                    c.z * 100.
                )
            })
            .collect();
        eprintln!("dressing: {e}; {}", now.join(", "));
        let report = sdf_arrange::separate_for_ogc(
            template,
            &full,
            &mut state,
            Some(&collider),
            &[],
            sdf_arrange::ArrangeOptions::from_contact_radius(settings.contact.radius),
        )?;
        if !report.cleared {
            return Err(
                "The dressed garment ends caught in the body and cannot be separated".into(),
            );
        }
    }
    Ok((state, body))
}
