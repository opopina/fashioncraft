//! Soft mannequin: a thin layer of soft tissue over the avatar's surface, pressed by the
//! cloth and pressing back.
//!
//! The avatar stays the solver's fixed obstacle. Between two cloth steps this module moves
//! its surface vertices a little, from the contact forces the cloth put on them at the end of
//! the last step, and hands the moved surface back through `VbdSolver::set_obstacle`, as a
//! posed body is moved. The cloth never sees a moving vertex inside its own step; the
//! coupling is staggered, one step late, and bounded (see [`SoftBody::step`]).
//!
//! The tissue is a particle system over the surface vertices, in the manner of Blender's
//! soft bodies (goal springs with painted strength, edge springs, damping) and of Jakobsen's
//! relaxation (soft distance constraints solved by projection), with a rigid shape-matching
//! cluster for each breast after Müller et al. (2005), so that a cup lifts the breast as a
//! whole and not only dents the vertices it presses. Per surface vertex `i`, with area `A_i`
//! (a third of its triangles'), tissue depth `t_i` (m) and modulus `E_i` (Pa):
//!
//! - a local indentation spring (a Winkler foundation) of stiffness `k_w = E_i A_i / t_i`
//!   (N/m) toward the vertex's goal, stiffening as the indentation nears half the depth,
//!   `k_w / (1 − s)²` with `s = |x − g| / (η t_i)`, `η = 0.5`, because a confined, nearly
//!   incompressible tissue cannot be squeezed to nothing;
//! - for a vertex of a breast cluster, its goal is the cluster's best rigid fit of the rest
//!   shape to the members' positions (mass-weighted shape matching), so the breast moves as
//!   one, and an attachment spring toward its posed rest position: the cluster hangs on
//!   `ω² M` in all, `M` its tissue mass and `ω = 2π f` with `f` the breast's free-vibration
//!   frequency (4 Hz by default, the resonant frequency reported by breast biomechanics),
//!   shared out toward the chest wall by each vertex's mobility (one at the apex, zero at
//!   the base);
//! - viscous damping `c = 2 ζ sqrt((k_w + k_a) m_i)` on the velocity relative to the goal,
//!   `ζ = 0.5` by default (the damping ratio of mass–spring–damper breast models);
//! - soft distance constraints along the surface edges, relaxed by projection with inverse
//!   masses (rigid vertices have none), keeping the skin coherent;
//! - the cloth's contact force on the vertex, averaged over the tissue's response time
//!   (viscous creep, 50 ms by default), so one step's impulse does not dent it at once.
//!
//! The posed surface is the rest shape, taken as the body's own gravity equilibrium: gravity
//! enters no equation, only inertia does when the body moves (the goal moves, the tissue
//! lags). Masses are `ρ A_i t_i` with `ρ = 1000 kg/m³`. The diagonal springs and damping are
//! integrated implicitly (unconditionally stable); the cluster fit and edge constraints are
//! lagged one step. The tissue depths, moduli and regions of [`TissueMap::estimate`] are
//! geometric estimates from joint landmarks and literature ranges, not measurements of any
//! person, and the layer is a surface model: no volume, no internal structure, no
//! self-contact of the tissue.
use crate::avatar::SurfaceMesh;
use glam::{DMat3, DQuat, DVec3};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Tissue density, kg/m³ (fat about 920, gland about 1050).
pub const TISSUE_DENSITY: f64 = 1000.;
/// Share of the tissue depth an indentation may use before the spring stiffens without bound.
const COMPRESSION_LIMIT: f64 = 0.5;
/// Breast depth (m) and modulus (Pa) at the apex: a composite of fat (0.5–3 kPa) and gland
/// (2–10 kPa), 3 kPa, over about 40 mm of tissue.
const BREAST: (f64, f64) = (0.04, 3_000.);
/// Belly: abdominal fat and wall, 25 mm at 10 kPa.
const BELLY: (f64, f64) = (0.025, 10_000.);
/// Buttocks: 30 mm at 10 kPa.
const BUTTOCK: (f64, f64) = (0.03, 10_000.);
/// Thighs: 15 mm at 20 kPa (lower-limb effective moduli 10–90 kPa).
const THIGH: (f64, f64) = (0.015, 20_000.);
/// Upper arms: 10 mm at 20 kPa.
const UPPER_ARM: (f64, f64) = (0.01, 20_000.);

/// What lies under a surface vertex.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tissue {
    /// Bone close under the skin (or a prop, the floor): the vertex does not move.
    Rigid,
    Breast,
    Belly,
    Buttock,
    Thigh,
    UpperArm,
}

/// Depth, modulus and mobility of the tissue under every avatar vertex.
#[derive(Clone, Debug, PartialEq)]
pub struct TissueMap {
    pub tissue: Vec<Tissue>,
    /// Soft layer depth under the vertex, m; zero for rigid vertices.
    pub thickness_m: Vec<f64>,
    /// Effective Young's modulus of the layer, Pa.
    pub modulus_pa: Vec<f64>,
    /// How free of the chest wall a cluster vertex is, 0 at the base to 1 at the apex: the
    /// less, the more of the cluster's attachment it carries. Zero outside clusters.
    pub mobility: Vec<f64>,
    /// The shape-matching cluster of the vertex (a breast), if any.
    pub cluster: Vec<Option<usize>>,
    pub clusters: usize,
}

/// A region's bid for a vertex: tissue, weight, (thickness, modulus), mobility, cluster.
type Candidate = (Tissue, f64, (f64, f64), f64, Option<usize>);

impl TissueMap {
    /// A map of `n` rigid vertices: the body as it was, nothing moves.
    pub fn rigid(n: usize) -> Self {
        Self {
            tissue: vec![Tissue::Rigid; n],
            thickness_m: vec![0.; n],
            modulus_pa: vec![0.; n],
            mobility: vec![0.; n],
            cluster: vec![None; n],
            clusters: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.tissue.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tissue.is_empty()
    }

    /// How many vertices can move at all.
    pub fn soft_vertices(&self) -> usize {
        self.tissue.iter().filter(|t| **t != Tissue::Rigid).count()
    }

    /// The map of `surface` from its joint `landmarks` (the avatar's, posed as the surface
    /// is): the breasts on the front of the chest between the lower ribs and the
    /// collarbones, either side of the sternum; the belly on the front between the hips and
    /// the lower ribs; the buttocks behind the pelvis; the thighs and upper arms around their
    /// bones. Everything else is rigid. Regions fade over a couple of centimetres so the
    /// depth goes to zero at their edges. Needs the pelvis, spine, neck, clavicle, shoulder,
    /// elbow, upper-leg and knee joints.
    pub fn estimate(
        surface: &SurfaceMesh,
        landmarks: &BTreeMap<String, DVec3>,
    ) -> Result<Self, String> {
        let joint = |id: &str| {
            landmarks
                .get(id)
                .copied()
                .ok_or_else(|| format!("The avatar lacks the joint {id}"))
        };
        let pelvis = joint("joint-pelvis")?;
        let chest = joint("joint-spine-1")?;
        let ribs = joint("joint-spine-2")?;
        let neck = joint("joint-neck")?;
        let clavicle = [joint("joint-l-clavicle")?, joint("joint-r-clavicle")?];
        let shoulder = [joint("joint-l-shoulder")?, joint("joint-r-shoulder")?];
        let elbow = [joint("joint-l-elbow")?, joint("joint-r-elbow")?];
        let hip = [joint("joint-l-upper-leg")?, joint("joint-r-upper-leg")?];
        let knee = [joint("joint-l-knee")?, joint("joint-r-knee")?];
        let height = neck.y - pelvis.y;
        if !(0.2..=1.5).contains(&height) {
            return Err("The avatar's spine is not between 0.2 and 1.5 m long".into());
        }
        // Lengths scale with the torso: these are for a 1.75 m body (spine about 0.54 m).
        let s = height / 0.543;
        let axis = DVec3::new(pelvis.x, 0., pelvis.z);
        let clavicle_y = 0.5 * (clavicle[0].y + clavicle[1].y);
        let half_width = 0.5 * (shoulder[0].x - shoulder[1].x).abs();
        // The breasts: from a little above the lower ribs to just under the collarbones.
        let breast_lo = ribs.y + 0.3 * (chest.y - ribs.y);
        let breast_hi = clavicle_y - 0.03 * s;
        let hip_y = 0.5 * (hip[0].y + hip[1].y);
        let n = surface.vertices.len();
        let mut map = Self::rigid(n);
        let smooth = |x: f64, from: f64, to: f64| -> f64 {
            let t = ((x - from) / (to - from)).clamp(0., 1.);
            t * t * (3. - 2. * t)
        };
        // Inside [lo, hi], fading over `edge` at both ends.
        let band = |x: f64, lo: f64, hi: f64, edge: f64| -> f64 {
            smooth(x, lo, lo + edge) * (1. - smooth(x, hi - edge, hi))
        };
        let segment = |p: DVec3, a: DVec3, b: DVec3| -> (f64, f64) {
            let d = b - a;
            let l2 = d.length_squared();
            let t = if l2 > 0. {
                ((p - a).dot(d) / l2).clamp(0., 1.)
            } else {
                0.
            };
            ((p - (a + d * t)).length(), t)
        };
        let fade = 0.02 * s;
        for (i, p) in surface.vertices.iter().enumerate() {
            let front = p.z - axis.z;
            let side = p.x - axis.x;
            let mut best: Option<Candidate> = None;
            let mut consider = |tissue: Tissue,
                                w: f64,
                                layer: (f64, f64),
                                mobility: f64,
                                cluster: Option<usize>| {
                if w > 1e-3 && best.is_none_or(|b| w > b.1) {
                    best = Some((tissue, w, layer, mobility, cluster));
                }
            };
            // Breasts: front of the chest, either side of the sternum, inside the shoulders.
            {
                let w = band(p.y, breast_lo, breast_hi, fade)
                    * smooth(front, 0.02 * s, 0.06 * s)
                    * band(side.abs(), 0.012 * s, half_width - 0.05 * s, 0.03 * s);
                if w > 0. {
                    let cluster = Some(usize::from(side < 0.));
                    consider(Tissue::Breast, w, BREAST, w, cluster);
                }
            }
            // Belly: front, between the hips and the lower ribs.
            {
                let w = band(p.y, hip_y + 0.02 * s, ribs.y, fade)
                    * smooth(front, 0.02 * s, 0.05 * s)
                    * (1. - smooth(side.abs(), 0.12 * s, 0.16 * s));
                consider(Tissue::Belly, w, BELLY, 0., None);
            }
            // Buttocks: behind the pelvis, down to the top of the thighs.
            {
                let w = band(p.y, hip_y - 0.12 * s, pelvis.y + 0.02 * s, fade)
                    * smooth(-front, 0.02 * s, 0.05 * s)
                    * (1. - smooth(side.abs(), 0.16 * s, 0.2 * s));
                consider(Tissue::Buttock, w, BUTTOCK, 0., None);
            }
            // Thighs and upper arms: around the bone, away from the joints.
            for k in 0..2 {
                let (d, t) = segment(*p, hip[k], knee[k]);
                let w = (1. - smooth(d, 0.1 * s, 0.14 * s)) * band(t, 0.1, 0.85, 0.15);
                consider(Tissue::Thigh, w, THIGH, 0., None);
                let (d, t) = segment(*p, shoulder[k], elbow[k]);
                // Outside the shoulder joint, so the chest wall under the armpit is not arm.
                let outward = smooth(
                    (p.x - axis.x).abs(),
                    (shoulder[k].x - axis.x).abs() - 0.04 * s,
                    (shoulder[k].x - axis.x).abs() - 0.01 * s,
                );
                let w = (1. - smooth(d, 0.06 * s, 0.09 * s)) * band(t, 0.15, 0.85, 0.15) * outward;
                consider(Tissue::UpperArm, w, UPPER_ARM, 0., None);
            }
            if let Some((tissue, w, (depth, modulus), mobility, cluster)) = best {
                map.tissue[i] = tissue;
                map.thickness_m[i] = depth * w;
                map.modulus_pa[i] = modulus;
                map.mobility[i] = mobility;
                map.cluster[i] = cluster;
            }
        }
        map.clusters = 2;
        Ok(map)
    }

    fn validate(&self, n: usize) -> Result<(), String> {
        if self.tissue.len() != n
            || self.thickness_m.len() != n
            || self.modulus_pa.len() != n
            || self.mobility.len() != n
            || self.cluster.len() != n
        {
            return Err("The tissue map does not match the avatar".into());
        }
        for i in 0..n {
            let rigid = self.tissue[i] == Tissue::Rigid;
            let t = self.thickness_m[i];
            let e = self.modulus_pa[i];
            let m = self.mobility[i];
            if !t.is_finite()
                || !e.is_finite()
                || !m.is_finite()
                || t < 0.
                || e < 0.
                || !(0.0..=1.0).contains(&m)
                || (!rigid && (t <= 0. || e <= 0.))
                || self.cluster[i].is_some_and(|c| c >= self.clusters)
            {
                return Err(format!("Invalid tissue at vertex {i}"));
            }
        }
        Ok(())
    }
}

/// How the soft tissue answers; saved with the simulation settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoftBodySettings {
    /// Compliance scale: 1 keeps the estimated moduli, 2 makes every tissue twice as soft.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub softness: f64,
    /// Free-vibration frequency of a breast on its chest wall, Hz.
    #[serde(
        default = "default_frequency",
        skip_serializing_if = "is_default_frequency"
    )]
    pub breast_frequency_hz: f64,
    /// Damping ratio of the tissue's motion toward its goal; 1 is critical.
    #[serde(
        default = "default_damping",
        skip_serializing_if = "is_default_damping"
    )]
    pub damping_ratio: f64,
    /// Furthest a surface vertex moves in one step, m. It also never moves more than 0.45 of
    /// its gap to the cloth, so the cloth is pushed and never crossed.
    #[serde(
        default = "default_max_step",
        skip_serializing_if = "is_default_max_step"
    )]
    pub max_step_m: f64,
    /// Time constant, s, of the tissue's response to the contact force: the force it
    /// answers is the cloth's, averaged over about this long (viscous creep), so the
    /// impulse of a landing or of one step's contact refresh does not dent it at once.
    #[serde(
        default = "default_response",
        skip_serializing_if = "is_default_response"
    )]
    pub response_s: f64,
}
pub const DEFAULT_RESPONSE_S: f64 = 0.1;
fn default_response() -> f64 {
    DEFAULT_RESPONSE_S
}
fn is_default_response(v: &f64) -> bool {
    *v == DEFAULT_RESPONSE_S
}
fn one() -> f64 {
    1.
}
fn is_one(v: &f64) -> bool {
    *v == 1.
}
pub const DEFAULT_BREAST_FREQUENCY_HZ: f64 = 4.;
fn default_frequency() -> f64 {
    DEFAULT_BREAST_FREQUENCY_HZ
}
fn is_default_frequency(v: &f64) -> bool {
    *v == DEFAULT_BREAST_FREQUENCY_HZ
}
pub const DEFAULT_DAMPING_RATIO: f64 = 0.5;
fn default_damping() -> f64 {
    DEFAULT_DAMPING_RATIO
}
fn is_default_damping(v: &f64) -> bool {
    *v == DEFAULT_DAMPING_RATIO
}
pub const DEFAULT_MAX_STEP_M: f64 = 0.0002;
fn default_max_step() -> f64 {
    DEFAULT_MAX_STEP_M
}
fn is_default_max_step(v: &f64) -> bool {
    *v == DEFAULT_MAX_STEP_M
}
impl Default for SoftBodySettings {
    fn default() -> Self {
        Self {
            softness: 1.,
            breast_frequency_hz: DEFAULT_BREAST_FREQUENCY_HZ,
            damping_ratio: DEFAULT_DAMPING_RATIO,
            max_step_m: DEFAULT_MAX_STEP_M,
            response_s: DEFAULT_RESPONSE_S,
        }
    }
}
impl SoftBodySettings {
    pub fn validate(&self) -> Result<(), String> {
        let within = |v: f64, lo: f64, hi: f64| v.is_finite() && (lo..=hi).contains(&v);
        if !within(self.softness, 0.1, 10.) {
            return Err("Tissue softness must be between 0.1 and 10".into());
        }
        if !within(self.breast_frequency_hz, 0.5, 20.) {
            return Err("Breast frequency must be between 0.5 and 20 Hz".into());
        }
        if !within(self.damping_ratio, 0.05, 5.) {
            return Err("Tissue damping ratio must be between 0.05 and 5".into());
        }
        if !within(self.max_step_m, 1e-5, 0.005) {
            return Err("Tissue step must be between 0.01 and 5 mm".into());
        }
        if !within(self.response_s, 0., 1.) {
            return Err("Tissue response time must be between 0 and 1 s".into());
        }
        Ok(())
    }
}

/// A breast: the vertices matched as one rigid shape.
#[derive(Clone, Debug)]
struct Cluster {
    members: Vec<usize>,
    /// Shape-matching weight of each member (mass times mobility).
    weights: Vec<f64>,
    /// The rotation found last, the next fit's starting point.
    rotation: DQuat,
}

/// The soft tissue over an obstacle (the avatar, its props, the floor).
#[derive(Clone, Debug)]
pub struct SoftBody {
    settings: SoftBodySettings,
    /// Posed rest positions of every obstacle vertex: the goal.
    goal: Vec<DVec3>,
    /// Where the goal was before the last `set_goal`, to know how fast it moves.
    goal_velocity: Vec<DVec3>,
    x: Vec<DVec3>,
    v: Vec<DVec3>,
    /// The contact force the tissue answers: the cloth's, averaged over `response_s`.
    load: Vec<DVec3>,
    /// Vertices that can move: all with a positive inverse mass.
    active: Vec<usize>,
    inv_mass: Vec<f64>,
    /// Indentation spring (N/m), its depth limit `η t` (m) and attachment spring (N/m).
    k_w: Vec<f64>,
    limit: Vec<f64>,
    k_a: Vec<f64>,
    damping: Vec<f64>,
    mobility: Vec<f64>,
    cluster: Vec<Option<usize>>,
    clusters: Vec<Cluster>,
    /// Surface edges with at least one soft end, with their rest lengths.
    edges: Vec<(usize, usize, f64)>,
    /// Each soft vertex's soft neighbours along those edges, for spreading the load.
    neighbours: Vec<Vec<usize>>,
    /// Vertices that were never rigid: the tissue map's length.
    mapped: usize,
    /// Largest move of any vertex in the last step, m.
    pub last_motion_m: f64,
}

impl SoftBody {
    /// The tissue of `obstacle` as `map` describes its first vertices (the avatar's); the
    /// rest (props, the floor) are rigid.
    pub fn new(
        obstacle: &SurfaceMesh,
        map: &TissueMap,
        settings: &SoftBodySettings,
    ) -> Result<Self, String> {
        settings.validate()?;
        obstacle.validate()?;
        let n = obstacle.vertices.len();
        if map.len() > n {
            return Err("The tissue map has more vertices than the obstacle".into());
        }
        map.validate(map.len())?;
        let mut area = vec![0.; n];
        for t in &obstacle.triangles {
            let [a, b, c] = t.map(|i| obstacle.vertices[i]);
            let third = (b - a).cross(c - a).length() / 6.;
            for i in t {
                area[*i] += third;
            }
        }
        let omega = std::f64::consts::TAU * settings.breast_frequency_hz;
        let mut inv_mass = vec![0.; n];
        let mut k_w = vec![0.; n];
        let mut limit = vec![0.; n];
        let mut k_a = vec![0.; n];
        let mut damping = vec![0.; n];
        let mut mobility = vec![0.; n];
        let mut cluster = vec![None; n];
        let mut active = Vec::new();
        for i in 0..map.len() {
            if map.tissue[i] == Tissue::Rigid || area[i] <= 0. {
                continue;
            }
            let t = map.thickness_m[i] * settings.softness.sqrt();
            let e = map.modulus_pa[i] / settings.softness.sqrt();
            let m = TISSUE_DENSITY * area[i] * t;
            if m <= 0. {
                continue;
            }
            inv_mass[i] = 1. / m;
            k_w[i] = e * area[i] / t;
            limit[i] = COMPRESSION_LIMIT * t;
            mobility[i] = map.mobility[i];
            if map.cluster[i].is_some() && map.mobility[i] > 0. {
                cluster[i] = map.cluster[i];
            }
            active.push(i);
        }
        // Each cluster hangs on an attachment of ω² M in all, M its tissue mass, shared out
        // toward its base: a vertex's share grows as its mobility falls, the apex keeping a
        // fifth of a base vertex's. The cluster's translation then has the frequency f.
        for c in 0..map.clusters {
            let members: Vec<usize> = active
                .iter()
                .copied()
                .filter(|&i| cluster[i] == Some(c))
                .collect();
            let mass: f64 = members.iter().map(|&i| 1. / inv_mass[i]).sum();
            let shares: f64 = members.iter().map(|&i| 1.2 - mobility[i]).sum();
            if shares <= 0. {
                continue;
            }
            for &i in &members {
                k_a[i] = omega * omega * mass * (1.2 - mobility[i]) / shares;
            }
        }
        for &i in &active {
            damping[i] = 2. * settings.damping_ratio * ((k_w[i] + k_a[i]) / inv_mass[i]).sqrt();
        }
        let mut clusters: Vec<Cluster> = (0..map.clusters)
            .map(|_| Cluster {
                members: vec![],
                weights: vec![],
                rotation: DQuat::IDENTITY,
            })
            .collect();
        for &i in &active {
            if let Some(c) = cluster[i] {
                clusters[c].members.push(i);
                clusters[c].weights.push(1. / inv_mass[i]);
            }
        }
        let mut edges = std::collections::BTreeSet::new();
        for t in &obstacle.triangles {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                if inv_mass[a] > 0. || inv_mass[b] > 0. {
                    edges.insert((a.min(b), a.max(b)));
                }
            }
        }
        let edges: Vec<(usize, usize, f64)> = edges
            .into_iter()
            .map(|(a, b)| (a, b, obstacle.vertices[a].distance(obstacle.vertices[b])))
            .collect();
        let mut neighbours = vec![vec![]; n];
        for &(a, b, _) in &edges {
            if inv_mass[a] > 0. && inv_mass[b] > 0. {
                neighbours[a].push(b);
                neighbours[b].push(a);
            }
        }
        Ok(Self {
            settings: settings.clone(),
            goal: obstacle.vertices.clone(),
            goal_velocity: vec![DVec3::ZERO; n],
            x: obstacle.vertices.clone(),
            v: vec![DVec3::ZERO; n],
            load: vec![DVec3::ZERO; n],
            active,
            inv_mass,
            k_w,
            limit,
            k_a,
            damping,
            mobility,
            cluster,
            clusters,
            edges,
            neighbours,
            mapped: map.len(),
            last_motion_m: 0.,
        })
    }

    /// The obstacle's vertices now: the goal, plus the tissue's displacement.
    pub fn positions(&self) -> &[DVec3] {
        &self.x
    }

    /// The tissue's displacement from its goal, per vertex.
    pub fn displacement(&self, i: usize) -> DVec3 {
        self.x[i] - self.goal[i]
    }

    /// How many obstacle vertices the tissue map covered (the avatar's own).
    pub fn mapped(&self) -> usize {
        self.mapped
    }

    /// How many vertices can move.
    pub fn soft_vertices(&self) -> usize {
        self.active.len()
    }

    /// The posed body moved (a pose change, a take): the goal of every vertex moves to
    /// `goal`, over `dt` seconds (zero: at once, with no inherited speed), and the tissue
    /// keeps its displacement from it. Refused when the vertex count differs.
    pub fn set_goal(&mut self, goal: &[DVec3], dt: f64) -> Result<(), String> {
        if goal.len() != self.goal.len() || goal.iter().any(|p| !p.is_finite()) {
            return Err("New obstacle geometry does not match the soft body".into());
        }
        for (i, &g) in goal.iter().enumerate() {
            let delta = g - self.goal[i];
            self.goal_velocity[i] = if dt > 0. { delta / dt } else { DVec3::ZERO };
            self.x[i] += delta;
            self.goal[i] = g;
        }
        // The skin's rest lengths are the posed body's.
        for (a, b, rest) in &mut self.edges {
            *rest = goal[*a].distance(goal[*b]);
        }
        Ok(())
    }

    pub fn settings(&self) -> &SoftBodySettings {
        &self.settings
    }

    /// The obstacle as it is now, with `triangles` (the obstacle's own).
    pub fn surface(&self, triangles: &[[usize; 3]]) -> SurfaceMesh {
        SurfaceMesh {
            vertices: self.x.clone(),
            triangles: triangles.to_vec(),
        }
    }

    /// The tissue back at rest on its goal, still.
    pub fn reset(&mut self) {
        self.x.clone_from(&self.goal);
        self.v.iter_mut().for_each(|v| *v = DVec3::ZERO);
        self.load.iter_mut().for_each(|v| *v = DVec3::ZERO);
        self.goal_velocity.iter_mut().for_each(|v| *v = DVec3::ZERO);
        for c in &mut self.clusters {
            c.rotation = DQuat::IDENTITY;
        }
        self.last_motion_m = 0.;
    }

    /// One step of `dt` seconds under `force` (N) on every vertex and `gap` (m), each
    /// vertex's distance to the nearest cloth (infinite when none is near). Returns the
    /// largest move of any vertex. A vertex moves at most `max_step_m` and at most 0.45 of its
    /// gap, as the cloth's own movement bounds allow: both sides together cover less than
    /// the gap, so the cloth is pushed, never crossed.
    pub fn step(&mut self, force: &[DVec3], gap: &[f64], dt: f64) -> Result<f64, String> {
        let n = self.x.len();
        if force.len() != n || gap.len() != n || !dt.is_finite() || dt <= 0. {
            return Err("Soft body step: forces or gaps do not match the obstacle".into());
        }
        if force.iter().any(|f| !f.is_finite()) {
            return Err("Soft body step: non-finite contact force".into());
        }
        // A load on one vertex spreads through the depth of the tissue to its neighbours
        // (a layer carries a point load over about its depth): each pass hands half of every
        // vertex's force to its neighbours, in equal shares, keeping the total.
        let mut spread: Vec<DVec3> = force.to_vec();
        for _ in 0..2 {
            let given: Vec<DVec3> = self
                .active
                .iter()
                .map(|&i| {
                    let d = self.neighbours[i].len();
                    if d == 0 {
                        DVec3::ZERO
                    } else {
                        spread[i] * (0.5 / d as f64)
                    }
                })
                .collect();
            let mut next = spread.clone();
            for (k, &i) in self.active.iter().enumerate() {
                if given[k] == DVec3::ZERO {
                    continue;
                }
                next[i] -= given[k] * self.neighbours[i].len() as f64;
                for &j in &self.neighbours[i] {
                    next[j] += given[k];
                }
            }
            spread = next;
        }
        // The force the tissue answers follows the cloth's with a lag of `response_s`.
        let blend = if self.settings.response_s > 0. {
            (dt / self.settings.response_s).min(1.)
        } else {
            1.
        };
        for &i in &self.active {
            let load = self.load[i];
            self.load[i] = load + (spread[i] - load) * blend;
        }
        // Where each cluster's rest shape fits its members now (lagged one step).
        let mut fits = Vec::with_capacity(self.clusters.len());
        for c in &mut self.clusters {
            fits.push(fit_cluster(c, &self.x, &self.goal));
        }
        let before = self.x.clone();
        // Implicit update of every soft vertex: springs and damping on the diagonal.
        for &i in &self.active {
            let m = 1. / self.inv_mass[i];
            let rest = self.goal[i];
            let goal = match self.cluster[i].and_then(|c| fits[c]) {
                Some((centre, rest_centre, rotation)) => centre + rotation * (rest - rest_centre),
                None => rest,
            };
            let dent = (self.x[i] - goal).length();
            let s = (dent / self.limit[i]).clamp(0., 0.9);
            let kw = self.k_w[i] / ((1. - s) * (1. - s));
            let ka = self.k_a[i];
            let c = self.damping[i];
            let relative = self.v[i] - self.goal_velocity[i];
            // Damping acts on the velocity relative to the moving goal: the goal's share is a
            // known force.
            let f = self.load[i] + goal * kw + rest * ka + self.goal_velocity[i] * c;
            let denominator = 1. + dt * c / m + dt * dt * (kw + ka) / m;
            let x = (self.x[i]
                + (relative + self.goal_velocity[i]) * dt
                + f * (dt * dt / m)
                + self.x[i] * (dt * c / m))
                / denominator;
            self.x[i] = x;
        }
        // Soft distance constraints along the skin, by projection (Jakobsen), half the
        // deviation per pass.
        for _ in 0..2 {
            for &(a, b, rest) in &self.edges {
                let (wa, wb) = (self.inv_mass[a], self.inv_mass[b]);
                let total = wa + wb;
                if total <= 0. {
                    continue;
                }
                let delta = self.x[b] - self.x[a];
                let length = delta.length();
                if length <= 1e-12 {
                    continue;
                }
                let correction = delta * (0.5 * (length - rest) / (length * total));
                self.x[a] += correction * wa;
                self.x[b] -= correction * wb;
            }
        }
        // Bounded motion: never more than the step, never more than 0.45 of the gap, and
        // never further from the goal than the tissue allows.
        let mut largest: f64 = 0.;
        for &i in &self.active {
            let allowed = self.settings.max_step_m.min(0.45 * gap[i]).max(0.);
            let mut moved = self.x[i] - before[i];
            let distance = moved.length();
            if distance > allowed {
                moved *= allowed / distance;
            }
            let mut x = before[i] + moved;
            let reach = self.limit[i] * 2. + self.mobility[i] * 0.06;
            let offset = x - self.goal[i];
            if offset.length() > reach {
                x = self.goal[i] + offset * (reach / offset.length());
            }
            if !x.is_finite() {
                return Err("Soft body step: non-finite position".into());
            }
            self.v[i] = (x - before[i]) / dt;
            largest = largest.max(x.distance(before[i]));
            self.x[i] = x;
        }
        self.goal_velocity.iter_mut().for_each(|v| *v = DVec3::ZERO);
        self.last_motion_m = largest;
        Ok(largest)
    }
}

/// The rigid fit (centre, rest centre, rotation) of a cluster's rest shape (its members'
/// `goal`) to their positions `x`, by shape matching: the weighted centroids and the
/// rotational part of the covariance, extracted iteratively (Müller et al., 2016) from the
/// rotation found last. None without members.
fn fit_cluster(c: &mut Cluster, x: &[DVec3], goal: &[DVec3]) -> Option<(DVec3, DVec3, DQuat)> {
    let total: f64 = c.weights.iter().sum();
    if total <= 0. {
        return None;
    }
    let weighted = |p: &[DVec3]| {
        c.members
            .iter()
            .zip(&c.weights)
            .map(|(&i, &w)| p[i] * w)
            .sum::<DVec3>()
            / total
    };
    let centre = weighted(x);
    let rest_centre = weighted(goal);
    // A = Σ w (x − centre)(r − rest_centre)ᵀ, columns being the rest axes' images.
    let mut a = DMat3::ZERO;
    for (&i, &w) in c.members.iter().zip(&c.weights) {
        let p = x[i] - centre;
        let q = goal[i] - rest_centre;
        a += DMat3::from_cols(p * q.x, p * q.y, p * q.z) * w;
    }
    let mut q = c.rotation;
    for _ in 0..12 {
        let r = DMat3::from_quat(q);
        let mut omega = DVec3::ZERO;
        let mut scale = 0.;
        for k in 0..3 {
            omega += r.col(k).cross(a.col(k));
            scale += r.col(k).dot(a.col(k));
        }
        omega /= scale.abs() + 1e-9;
        let w = omega.length();
        if w < 1e-9 {
            break;
        }
        q = (DQuat::from_axis_angle(omega / w, w) * q).normalize();
    }
    if !q.is_finite() {
        q = DQuat::IDENTITY;
    }
    c.rotation = q;
    Some((centre, rest_centre, q))
}
