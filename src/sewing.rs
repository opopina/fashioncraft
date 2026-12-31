//! The quiet sewing: how a garment whose seams start open is closed round the body.
//!
//! Pieces start flat or wrapped round the body with their seams apart, a shell's shoulder
//! seams 40 cm or more. A seam is a spring of [`crate::garment::seam::DEFAULT_SEAM_STIFFNESS`]
//! per metre of its length, so such a seam pulls with kilonewtons and the shell snaps shut in
//! two or three steps at 8 m/s; the momentum then whips the cloth across the body, and which
//! way the garment ends up turned or folded depends on whatever tipped it (its buttons, a
//! sleeve, the body moving). Lowering the stiffness by stages (a quarter, then 0.6: the
//! agent's ramp) or on a curve from a thousandth leaves the snap, since the pull grows with
//! the gap and the pieces keep the speed the closing gives them.
//!
//! Here the sewing is quasi-static for its first [`SEWING_S`]: the seams that start more than
//! [`OPEN_M`] apart begin at [`SOFT`] of their stiffness and rise to it on a geometric curve,
//! gravity rises from nothing with them, and after every step the cloth's velocities are dropped, so the seams draw the pieces together as a relaxation and no speed is kept to whip
//! them. Positions are solved as they always are, on the same implicit objective; nothing is
//! projected after a solve. The cloth is let go once the seams are at full stiffness and
//! shut, its speed its own again.
//!
//! The same cure the sibling engine rustle3d measured for its XPBD solver
//! (`docs/physics.md` §4 there, "The whip": velocities dropped every substep for the first
//! 0.6 s took the peak kinetic energy of a T-shirt's start from 0.91 J to 0.006 J and the first
//! frame's crossings to none on every template), and the counterpart of Blender's capped
//! sewing springs ("Max Sewing Force": unbounded, its manual says, they are unstable in the
//! first frames) and of Houdini Vellum's soft "Attraction Stiffness" on stitch constraints.
//! See `docs/sewing.md`.
use crate::{
    garment::{CompiledGarment, sdf_arrange::SEAM_RAMP_GAP_THRESHOLD_M},
    model::State,
    vbd::{VbdMetrics, VbdSettings, VbdSolver},
};
use glam::DVec3;
use std::sync::Arc;

/// How long the sewing is quiet and the open seams rise to their stiffness, seconds. rustle3d
/// sews for 0.6 s; here 0.6 s left a waistcoat put on open with its fronts flared at the sides
/// and its buttons 17 mm short, while 0.3 s keeps the whip of the first steps out and leaves
/// the rest of the closing to the cloth's own motion (the waistcoat's points within 1.4 cm, a
/// shirt's buttons within 2 mm).
pub const SEWING_S: f64 = 0.3;
/// The share of its stiffness an open seam starts at.
pub const SOFT: f64 = 1e-5;
/// A seam wider than this at the start is sewn quietly; the others keep their stiffness.
pub const OPEN_M: f64 = SEAM_RAMP_GAP_THRESHOLD_M;
/// A refresh of the solver's seams is worth it once their stiffness has risen this share.
const REFRESH: f64 = 0.1;
/// A seam setting a lively piece into the shell (a sleeve's head into its armhole) starts
/// rising this far into the sewing, so the shell is shut before the sleeves pull on it: as
/// a tailor sets the sleeves in last. Sewn with the rest, the sleeves pinned a bodice's
/// shoulder tips to the arms in a tenth of a second while the neck ends of its shoulder
/// seams were still 15 cm apart, and those hooked on the neck and rested 4 to 6 cm open.
const SLEEVES_FROM: f64 = 0.5;
/// Whether gravity rises from nothing with the sewing (rustle3d's "so pieces do not fall before
/// they are sewn"): it does (a waistcoat put on open hung its fronts 9 cm wide without the
/// ramp, 5 with it).
const GRAVITY_RAMP: bool = true;
/// Whether the sewing stays quiet past [`SEWING_S`] until every open seam is shut. It does not:
/// kept still until its side seams had closed against the body, a waistcoat put on open hung
/// its fronts apart and buttoned 22 mm short; let go at 0.6 s as rustle3d lets go, the whip of
/// the first steps is gone and the rest of the closing is the cloth's own.
const QUIET_UNTIL_SHUT: bool = false;
/// With [`QUIET_UNTIL_SHUT`], the sewing stays quiet past [`SEWING_S`] until every open seam is
/// within this, metres.
pub const CLOSED_M: f64 = 0.01;
/// The sewing is quiet at most this long, seconds, however open a seam stays.
pub const QUIET_MAX_S: f64 = 2. * SEWING_S;

/// A garment's seams closing quietly from `t0`.
pub struct Sewing {
    full: Arc<CompiledGarment>,
    t0: f64,
    /// Over how long the open seams rise to their stiffness, seconds.
    ramp_s: f64,
    /// The share of their stiffness at which the cloth is let go, 1 to keep it still until
    /// the seams are shut.
    free_from: f64,
    /// The seams sewn quietly: those that started open.
    open: Vec<bool>,
    /// The vertices that keep their speed meanwhile ([`lively_vertices`]).
    lively: Vec<bool>,
    /// The open seams that set a lively piece into the rest ([`SLEEVES_FROM`]).
    late: Vec<bool>,
    /// The share of their stiffness the solver's seams carry now, 1 once restored.
    scale: f64,
    /// Whether the solver has the full garment back.
    restored: bool,
}

/// The seams of `garment` that start open at `x`: wider than [`OPEN_M`], and not the buttons'
/// tacks, lacing or a lapel's roll, which hold from the first step, nor a seam that closes a
/// piece on itself (a sleeve's underarm seam, a tube round a limb): closing, it has no other
/// piece to whip, and sewn quietly after the shell had closed under the arm, its edges were
/// trapped between the arm and the torso and a suit's sleeve rested 10 cm open.
pub fn open_seams(garment: &CompiledGarment, x: &[DVec3]) -> Vec<bool> {
    garment
        .seams
        .iter()
        .zip(one_piece_seams(garment))
        .map(|(s, on_one_piece)| {
            !s.id.starts_with("tack:")
                && !s.is_lace()
                && !s.id.ends_with("-roll")
                && !on_one_piece
                && s.max_gap(x) > OPEN_M
        })
        .collect()
}

/// The panel each vertex of `garment` belongs to.
fn panel_of_vertices(garment: &CompiledGarment) -> Vec<Option<usize>> {
    let mut owner = vec![None; garment.mesh.uv.len()];
    for (i, p) in garment.panels.iter().enumerate() {
        for v in p.vertices.clone() {
            if let Some(o) = owner.get_mut(v) {
                *o = Some(i);
            }
        }
    }
    owner
}

/// Which seams of `garment` close a piece on itself: both sides on one panel.
fn one_piece_seams(garment: &CompiledGarment) -> Vec<bool> {
    let owner = panel_of_vertices(garment);
    let panel_of = |v: usize| owner.get(v).copied().flatten();
    garment
        .seams
        .iter()
        .map(|s| {
            !s.pairs.is_empty()
                && s.pairs.iter().all(|[a, b]| {
                    let (pa, pb) = (panel_of(a[0].0), panel_of(b[0].0));
                    pa.is_some() && pa == pb
                })
        })
        .collect()
}

/// The vertices that keep their speed while the sewing is quiet: those of a piece that
/// closes on itself with a seam that starts open (a sleeve round an arm). Its edges meet
/// under the arm only by swinging past the arm's underside, which cloth kept still cannot do
/// (a suit's set-in sleeve closed to 99 mm in six steps and rested there), while the shell
/// round it, kept still, is what the snap used to turn and fold.
fn lively_vertices(garment: &CompiledGarment, x: &[DVec3]) -> Vec<bool> {
    let owner = panel_of_vertices(garment);
    let mut lively_panel = vec![false; garment.panels.len()];
    for (s, one_piece) in garment.seams.iter().zip(one_piece_seams(garment)) {
        if one_piece
            && s.max_gap(x) > OPEN_M
            && let Some(Some(p)) = s.pairs.first().and_then(|[a, _]| owner.get(a[0].0))
        {
            lively_panel[*p] = true;
        }
    }
    owner
        .iter()
        .map(|o| o.is_some_and(|p| lively_panel[p]))
        .collect()
}

/// Among the `open` seams, those with one side on a lively piece and the other not: a
/// sleeve's head sewn into the shell's armhole.
fn late_seams(garment: &CompiledGarment, open: &[bool], lively: &[bool]) -> Vec<bool> {
    let is_lively = |v: usize| lively.get(v).copied().unwrap_or(false);
    garment
        .seams
        .iter()
        .zip(open)
        .map(|(s, open)| {
            *open
                && !s.pairs.is_empty()
                && s.pairs
                    .iter()
                    .all(|[a, b]| is_lively(a[0].0) != is_lively(b[0].0))
        })
        .collect()
}

impl Sewing {
    /// The sewing of `garment` from the cloth at `x` and time `t0`; `None` when no seam starts
    /// open, so there is nothing to sew quietly.
    pub fn start(garment: Arc<CompiledGarment>, x: &[DVec3], t0: f64) -> Option<Self> {
        Self::start_over(garment, x, t0, SEWING_S, 1.)
    }

    /// [`Self::start`] with the stiffness rising over `ramp_s` and the cloth let go once the
    /// open seams are at `free_from` of it (1: kept still until they are shut): a dressing
    /// sews over the body's whole motion and lets the cloth move with the body once the seams
    /// hold its weight.
    pub fn start_over(
        garment: Arc<CompiledGarment>,
        x: &[DVec3],
        t0: f64,
        ramp_s: f64,
        free_from: f64,
    ) -> Option<Self> {
        let open = open_seams(&garment, x);
        let lively = lively_vertices(&garment, x);
        let late = late_seams(&garment, &open, &lively);
        open.iter().any(|&b| b).then_some(Self {
            full: garment,
            t0,
            ramp_s: ramp_s.max(1e-3),
            free_from: free_from.clamp(SOFT, 1.),
            open,
            lively,
            late,
            scale: f64::NAN,
            restored: false,
        })
    }

    /// How many seams are sewn quietly.
    pub fn open_count(&self) -> usize {
        self.open.iter().filter(|&&b| b).count()
    }

    /// Which seams are sewn quietly: those that started open.
    pub fn open(&self) -> &[bool] {
        &self.open
    }

    /// The share of the sewing done at `t`, 0 to 1.
    pub fn progress(&self, t: f64) -> f64 {
        ((t - self.t0) / self.ramp_s).clamp(0., 1.)
    }

    /// Whether the sewing is quiet at `t` with the cloth at `x`: until the seams are at full
    /// stiffness and every open one is within [`CLOSED_M`], or [`QUIET_MAX_S`] has passed.
    pub fn quiet(&self, t: f64, x: &[DVec3]) -> bool {
        if t - self.t0 >= QUIET_MAX_S.max(self.ramp_s) {
            return false;
        }
        if self.free_from < 1. && self.scale_at(t) >= self.free_from {
            return false;
        }
        self.progress(t) < 1.
            || (QUIET_UNTIL_SHUT
                && self
                    .full
                    .seams
                    .iter()
                    .zip(&self.open)
                    .any(|(seam, open)| *open && seam.max_gap(x) > CLOSED_M))
    }

    /// Whether the sewing is over at `t` with the cloth at `x`: the seams at full stiffness
    /// and the cloth let go.
    pub fn done(&self, t: f64, x: &[DVec3]) -> bool {
        self.restored && !self.quiet(t, x)
    }

    /// The share of gravity the cloth feels at `t`: all of it (`GRAVITY_RAMP` false), or
    /// rising with the sewing.
    fn gravity_share(&self, t: f64) -> f64 {
        if GRAVITY_RAMP { self.progress(t) } else { 1. }
    }

    /// The share of their stiffness the open seams carry at `t`.
    pub fn scale_at(&self, t: f64) -> f64 {
        Self::curve(self.progress(t))
    }
    /// The share of its stiffness a late seam carries at `t`.
    fn late_scale_at(&self, t: f64) -> f64 {
        Self::curve(((self.progress(t) - SLEEVES_FROM) / (1. - SLEEVES_FROM)).max(0.))
    }
    fn curve(p: f64) -> f64 {
        if p >= 1. { 1. } else { SOFT.powf(1. - p) }
    }

    /// `self.full` with the open seams at `scale` of their stiffness.
    fn scaled(&self, scale: f64, late_scale: f64) -> Arc<CompiledGarment> {
        if scale >= 1. {
            return self.full.clone();
        }
        let mut g = (*self.full).clone();
        for ((seam, open), late) in g.seams.iter_mut().zip(&self.open).zip(&self.late) {
            if *open {
                let share = if *late { late_scale } else { scale };
                seam.stiffness = (seam.stiffness * share).max(1.);
            }
        }
        Arc::new(g)
    }

    /// Readies `solver` for the step from `t`: its seams at the stiffness of the moment and,
    /// from `base`, the settings of the step with gravity risen as far as the sewing has.
    pub fn prepare(
        &mut self,
        solver: &mut VbdSolver,
        t: f64,
        base: &VbdSettings,
    ) -> Result<VbdSettings, String> {
        let scale = self.scale_at(t);
        if scale >= 1. {
            if !self.restored {
                solver.set_garment(self.full.clone())?;
                self.restored = true;
                self.scale = 1.;
            }
        } else if self.scale.is_nan() || scale > self.scale * (1. + REFRESH) {
            solver.set_garment(self.scaled(scale, self.late_scale_at(t)))?;
            self.scale = scale;
        }
        Ok(VbdSettings {
            gravity: base.gravity * self.gravity_share(t),
            ..base.clone()
        })
    }

    /// Drops the cloth's speed after a step while the sewing is quiet, except the pieces
    /// closing on themselves ([`lively_vertices`]).
    pub fn finish(&self, state: &mut State) {
        if self.quiet(state.time, &state.x) {
            for (v, lively) in state.v.iter_mut().zip(&self.lively) {
                if !lively {
                    *v = DVec3::ZERO;
                }
            }
        }
    }

    /// One step of `solver` on `state` while sewing, with `base` as the step's settings.
    pub fn step(
        &mut self,
        solver: &mut VbdSolver,
        state: &mut State,
        base: &VbdSettings,
    ) -> Result<VbdMetrics, String> {
        let settings = self.prepare(solver, state.time, base)?;
        let metrics = solver.step(state, &settings, None)?;
        self.finish(state);
        Ok(metrics)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::garment::GarmentTemplate;

    /// The two-panel demo: two rectangles a hand apart in the air, sewn along their facing
    /// edges.
    fn two_panels() -> Arc<CompiledGarment> {
        Arc::new(GarmentTemplate::two_panel_demo().compile().unwrap())
    }

    /// Sewn quietly, two pieces a hand apart close without ever moving fast; sewn as they
    /// are, they snap together at metres per second.
    #[test]
    fn the_quiet_sewing_closes_a_seam_without_a_snap() {
        let garment = two_panels();
        let settings = VbdSettings {
            dt: 1. / 120.,
            iterations: 24,
            gravity: DVec3::ZERO,
            ..Default::default()
        };
        let seam = &garment.seams[0];
        assert!(seam.max_gap(&garment.initial_state.x) > OPEN_M);
        let run = |quiet: bool| -> (f64, f64, f64) {
            let mut state = garment.initial_state.clone();
            let mut solver = VbdSolver::new(garment.clone(), None, &state).unwrap();
            let mut sewing = quiet
                .then(|| Sewing::start(garment.clone(), &state.x, state.time))
                .flatten();
            let (mut fastest, mut widest_after) = (0f64, 0f64);
            while state.time < SEWING_S + 0.3 {
                let before = state.x.clone();
                match sewing.as_mut() {
                    Some(s) => s.step(&mut solver, &mut state, &settings).unwrap(),
                    None => solver.step(&mut state, &settings, None).unwrap(),
                };
                let moved = before
                    .iter()
                    .zip(&state.x)
                    .map(|(a, b)| a.distance(*b))
                    .fold(0., f64::max);
                fastest = fastest.max(moved / settings.dt);
                if state.time > SEWING_S {
                    widest_after = widest_after.max(seam.max_gap(&state.x));
                }
            }
            (fastest, seam.max_gap(&state.x), widest_after)
        };
        let (snap, closed_snap, _) = run(false);
        let (calm, closed_calm, after) = run(true);
        assert!(
            closed_snap < 0.005 && closed_calm < 0.005,
            "{closed_snap} {closed_calm}"
        );
        assert!(after < 0.01, "open again after the sewing: {after}");
        assert!(snap > 1., "the plain sewing is not a snap: {snap} m/s");
        assert!(calm < snap / 4., "quiet {calm} m/s against {snap}");
    }

    #[test]
    fn the_stiffness_rises_from_soft_to_full() {
        let garment = two_panels();
        let state = garment.initial_state.clone();
        let sewing = Sewing::start(garment.clone(), &state.x, 1.).unwrap();
        assert_eq!(sewing.scale_at(1.), SOFT);
        assert!((sewing.scale_at(1. + SEWING_S / 2.) - SOFT.sqrt()).abs() < 1e-12);
        assert_eq!(sewing.scale_at(1. + SEWING_S), 1.);
        assert_eq!(sewing.scale_at(5.), 1.);
    }

    #[test]
    fn only_an_open_seam_is_sewn_quietly() {
        let garment = two_panels();
        let mut x = garment.initial_state.x.clone();
        // The right panel brought onto the left's edge: the seam closed.
        for i in garment.panels[1].vertices.clone() {
            x[i] += DVec3::new(-0.08, 0., -0.03);
        }
        let seam = &garment.seams[0];
        assert_eq!(
            Sewing::start(garment.clone(), &x, 0.).is_some(),
            seam.max_gap(&x) > OPEN_M
        );
    }
}
