//! Lagged, smoothed Coulomb friction for the VBD step (the IPC friction potential used by
//! Vertex Block Descent). Every contact that presses at the start of the step gives a normal
//! force magnitude λ, a contact normal n and barycentric weights w (positive on one side,
//! negative on the other), all frozen for the rest of the step; contacts that only appear
//! during the step get friction from the next one. The friction potential of a contact is
//!
//!   D(x) = μ λ f0(|P u|),  u = Σ w_i (x_i − x_i⁰),  P = I − n nᵀ,
//!
//! where x⁰ are the positions at the start of the step, so P u is the tangential slip of the
//! two sides over the step. f0(y) = y²/ε − y³/(3ε²) + ε/3 for y < ε and y beyond, with
//! ε = ε_v·dt: a slip slower than ε_v counts as sticking. Its gradient is the Coulomb force
//! μ λ (opposing the slip) once sliding, and its Hessian is positive semidefinite. Units: m,
//! N, J. μ is dimensionless: the scene's coefficient, or a fabric's own where it sets one
//! (see [`contact_friction`]).
use super::*;
use crate::ogc::potential::{Contact, Kind};

/// The avatar's skin as a friction partner: how moist it is, what a textile does on it, and
/// how the coefficient falls as the pressure rises. Textile-on-skin coefficients come from
/// Gerhardt et al. (2008, J. R. Soc. Interface 5:1317): on normally moist skin a textile
/// rubs at 0.46 ± 0.15 across their materials (nylon 0.37, cotton/polyester 0.43), and the
/// coefficient rose by about a quarter to a half between very dry and normally moist skin,
/// linearly with skin moisture; Derler & Gerhardt (2012, Tribol. Lett. 45:1) review wet skin
/// at roughly twice the dry coefficient, and dry skin's coefficient falling with contact
/// pressure. Inoue (2011, New Tribological Ways ch. 13) measured 26 subjects: skin–fabric
/// friction followed the skin's moisture, not the fabric's own coefficient on steel. For
/// fabrics, Carr et al. (1988, Text. Res. J. 58:129, via Ezazshahabi et al. 2015) found the
/// friction coefficient decreasing with the normal force per unit area, the usual textile
/// law `F = μ₀ N (p / p₀)^(n − 1)` with `n` below one; the reference pressure here is the
/// 5 g/cm² (490 Pa) Ezazshahabi et al. pressed their skin to the fabric with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkinFriction {
    /// Skin moisture, 0 very dry to 1 wet; 0.5 is normally moist skin.
    pub moisture: f64,
    /// Coefficient of a textile that sets none of its own, on normally moist skin.
    #[serde(
        default = "default_textile",
        skip_serializing_if = "is_default_textile"
    )]
    pub textile: f64,
    /// Load exponent `n`: 1 is Amontons (no pressure dependence); textiles on skin are
    /// below one, so the coefficient falls as the pressure rises above [`REFERENCE_PRESSURE_PA`].
    #[serde(
        default = "default_load_exponent",
        skip_serializing_if = "is_default_load_exponent"
    )]
    pub load_exponent: f64,
}
/// Mean textile-on-skin coefficient of Gerhardt et al. (2008).
pub const DEFAULT_TEXTILE_FRICTION: f64 = 0.46;
/// Load exponent of textile friction by default.
pub const DEFAULT_LOAD_EXPONENT: f64 = 0.85;
/// Pressure the coefficient is quoted at: 5 g/cm² (Ezazshahabi et al. 2015), in Pa.
pub const REFERENCE_PRESSURE_PA: f64 = 490.3;
fn default_textile() -> f64 {
    DEFAULT_TEXTILE_FRICTION
}
fn is_default_textile(v: &f64) -> bool {
    *v == DEFAULT_TEXTILE_FRICTION
}
fn default_load_exponent() -> f64 {
    DEFAULT_LOAD_EXPONENT
}
fn is_default_load_exponent(v: &f64) -> bool {
    *v == DEFAULT_LOAD_EXPONENT
}
impl Default for SkinFriction {
    fn default() -> Self {
        Self::normal()
    }
}
impl SkinFriction {
    /// Very dry skin (winter, after washing).
    pub fn dry() -> Self {
        Self::with_moisture(0.)
    }
    /// Normally moist skin, as the coefficients were measured.
    pub fn normal() -> Self {
        Self::with_moisture(0.5)
    }
    /// Sweating skin.
    pub fn moist() -> Self {
        Self::with_moisture(0.75)
    }
    /// Wet skin (rain, a swim).
    pub fn wet() -> Self {
        Self::with_moisture(1.)
    }
    pub fn with_moisture(moisture: f64) -> Self {
        Self {
            moisture,
            textile: DEFAULT_TEXTILE_FRICTION,
            load_exponent: DEFAULT_LOAD_EXPONENT,
        }
    }
    pub fn validate(&self) -> Result<(), String> {
        let within = |v: f64, lo: f64, hi: f64| v.is_finite() && (lo..=hi).contains(&v);
        if !within(self.moisture, 0., 1.) {
            return Err("Skin moisture must be between 0 and 1".into());
        }
        if !within(self.textile, 0., crate::model::MAX_FRICTION) {
            return Err(format!(
                "Textile-on-skin friction must be between 0 and {}",
                crate::model::MAX_FRICTION
            ));
        }
        if !within(self.load_exponent, 0.5, 1.) {
            return Err("The friction load exponent must be between 0.5 and 1".into());
        }
        Ok(())
    }
    /// What the skin's moisture does to a coefficient measured on normally moist skin:
    /// three quarters when very dry, up to twice when wet, linear in between.
    pub fn moisture_factor(&self) -> f64 {
        let m = self.moisture.clamp(0., 1.);
        if m <= 0.5 {
            0.75 + 0.5 * m
        } else {
            1. + 2. * (m - 0.5)
        }
    }
    /// What `pressure` (Pa) does to the coefficient: `(p / p₀)^(n − 1)`, held between a half
    /// and twice.
    pub fn load_factor(&self, pressure_pa: f64) -> f64 {
        if self.load_exponent >= 1. || pressure_pa.is_nan() || pressure_pa <= 0. {
            return 1.;
        }
        (pressure_pa / REFERENCE_PRESSURE_PA)
            .powf(self.load_exponent - 1.)
            .clamp(0.5, 2.)
    }
    /// The coefficient of a textile on this skin: the fabric's own on normally moist skin
    /// (`textile`, or the default), times the moisture, times the load factor at `pressure`
    /// (Pa; none skips it).
    pub fn coefficient(&self, textile: Option<f64>, pressure_pa: Option<f64>) -> f64 {
        textile.unwrap_or(self.textile)
            * self.moisture_factor()
            * pressure_pa.map_or(1., |p| self.load_factor(p))
    }
}

/// The solver's view of the skin: which fixed vertices are skin (the first `vertices` after
/// the cloth), each cloth vertex's fabric coefficient on skin, and each cloth vertex's area
/// (m²) to turn a normal force into a pressure.
pub struct SkinModel<'a> {
    pub settings: &'a SkinFriction,
    pub vertices: usize,
    pub fabric_textile: &'a [Option<f64>],
    pub vertex_area: &'a [f64],
}
impl SkinModel<'_> {
    /// Whether contact `c` is cloth on skin: one side cloth, the other side skin.
    fn on_skin(&self, c: &Contact, moving: usize) -> Option<(usize, usize)> {
        let first = sides(c);
        let is_skin = |v: usize| v >= moving && v - moving < self.vertices;
        let cloth = |vs: &[usize]| vs.iter().all(|v| *v < moving);
        let skin = |vs: &[usize]| vs.iter().all(|v| is_skin(*v));
        let (a, b) = (&c.vertices[..first], &c.vertices[first..c.count]);
        if cloth(a) && skin(b) {
            Some((0, first))
        } else if skin(a) && cloth(b) {
            Some((first, c.count))
        } else {
            None
        }
    }
    /// The coefficient of contact `c` on skin without its pressure, and the cloth side's
    /// area; none when it is not a skin contact.
    fn base(&self, c: &Contact, moving: usize) -> Option<(f64, f64)> {
        let (from, to) = self.on_skin(c, moving)?;
        let cloth = &c.vertices[from..to];
        let textile = cloth
            .iter()
            .filter_map(|v| self.fabric_textile.get(*v).copied().flatten())
            .reduce(f64::max);
        let area = cloth
            .iter()
            .map(|v| self.vertex_area.get(*v).copied().unwrap_or(0.))
            .sum::<f64>()
            / cloth.len() as f64;
        Some((self.settings.coefficient(textile, None), area))
    }
}

/// How many vertices make the first side of a contact: the point, or the first edge.
fn sides(c: &Contact) -> usize {
    match c.kind {
        Kind::EdgeEdge | Kind::EdgeEdgeInterior | Kind::SegmentSegment => 2,
        _ => 1,
    }
}

/// Slip speed (m/s) below which contacts stick; IPC's usual value.
pub const STICK_SPEED_M_S: f64 = 1e-3;

/// The frozen friction data of one contact.
#[derive(Clone, Debug)]
pub struct FrictionTerm {
    pub kind: Kind,
    pub vertices: [usize; 4],
    pub count: usize,
    pub weights: [f64; 4],
    pub normal: DVec3,
    /// μ λ, the sliding friction force (N).
    pub mu_lambda: f64,
    /// Σ w_i x_i⁰, so that u = Σ w_i x_i − anchor.
    pub anchor: DVec3,
    /// ε = ε_v·dt (m).
    pub eps: f64,
}

impl FrictionTerm {
    /// μ λ f0(|P u|) at positions `get(i)`.
    pub fn energy<S: Scalar>(&self, get: impl Fn(usize) -> [S; 3]) -> S {
        let mut u = self.anchor.to_array().map(|a| S::c(-a));
        for k in 0..self.count {
            let q = get(self.vertices[k]);
            for a in 0..3 {
                u[a] = u[a] + S::c(self.weights[k]) * q[a];
            }
        }
        let n = self.normal.to_array().map(S::c);
        let along = crate::math::dot(u, n);
        let t = std::array::from_fn::<S, 3, _>(|a| u[a] - n[a] * along);
        let s = crate::math::dot(t, t);
        let eps = self.eps;
        let f0 = if s.value() >= eps * eps {
            s.sqrt()
        } else if s.value() < 1e-30 {
            // The cubic term is negligible and its square root has no derivative at zero.
            s / S::c(eps) + S::c(eps / 3.)
        } else {
            s / S::c(eps) - s * s.sqrt() / S::c(3. * eps * eps) + S::c(eps / 3.)
        };
        S::c(self.mu_lambda) * f0
    }
}

/// Friction data for every contact of `contacts`, from the positions `x` at detection and the
/// positions `start` at the start of the step (fixed obstacles included). `None` for contacts
/// that push with no force, or when μ is zero. Contacts are independent, so they are computed
/// in parallel, in their order. Every contact takes the scene's μ.
pub fn friction_terms(
    contacts: &ContactSet,
    x: &[DVec3],
    start: &[DVec3],
    settings: &VbdSettings,
) -> Vec<Option<FrictionTerm>> {
    fabric_friction_terms(contacts, x, start, settings, &[])
}

/// The friction coefficient of contact `c`. `fabric` holds each cloth vertex's own
/// coefficient, none where its fabric takes the scene's (`scene`); vertices beyond it are
/// the avatar and the floor. A side of the contact takes the largest coefficient of its cloth
/// vertices: two pieces of cloth rub with the mean of their two sides, and cloth on the
/// avatar or the floor with its own.
pub fn contact_friction(c: &Contact, fabric: &[Option<f64>], scene: f64, moving: usize) -> f64 {
    let first = sides(c);
    let side = |vertices: &[usize]| {
        vertices
            .iter()
            .filter(|v| **v < moving)
            .map(|v| fabric.get(*v).copied().flatten().unwrap_or(scene))
            .reduce(f64::max)
    };
    match (
        side(&c.vertices[..first]),
        side(&c.vertices[first..c.count]),
    ) {
        (Some(a), Some(b)) => 0.5 * (a + b),
        (Some(a), None) | (None, Some(a)) => a,
        (None, None) => scene,
    }
}

/// [`friction_terms`] with each fabric's own coefficient (see [`contact_friction`]); an empty
/// `fabric` gives every contact the scene's.
pub fn fabric_friction_terms(
    contacts: &ContactSet,
    x: &[DVec3],
    start: &[DVec3],
    settings: &VbdSettings,
    fabric: &[Option<f64>],
) -> Vec<Option<FrictionTerm>> {
    skin_friction_terms(contacts, x, start, settings, fabric, None)
}

/// [`fabric_friction_terms`] with the avatar's `skin`, when the scene has one: cloth on skin
/// takes the skin's coefficient (see [`SkinFriction::coefficient`]) at the pressure its
/// normal force makes over the cloth's area; every other contact is as before.
pub fn skin_friction_terms(
    contacts: &ContactSet,
    x: &[DVec3],
    start: &[DVec3],
    settings: &VbdSettings,
    fabric: &[Option<f64>],
    skin: Option<&SkinModel>,
) -> Vec<Option<FrictionTerm>> {
    if settings.friction <= 0. && !fabric.iter().flatten().any(|mu| *mu > 0.) && skin.is_none() {
        return vec![];
    }
    let k = settings.contact.stiffness;
    let eps = STICK_SPEED_M_S * settings.dt;
    let moving = contacts.radii.len();
    // Most found pairs lie beyond the contact radius, where the energy and all its derivatives
    // are exactly zero: no push, no friction. One plain evaluation each tells, in one pass on
    // this thread; only the few that press (a few percent) are differentiated, in parallel.
    // A skin contact also carries the cloth side's area, for its pressure once λ is known.
    let pressing: Vec<(usize, f64, Option<f64>)> = contacts
        .contacts
        .iter()
        .enumerate()
        .filter_map(|(i, c)| {
            let (mu, area) = match skin.and_then(|s| s.base(c, moving)) {
                Some((mu, area)) => (mu, Some(area)),
                None if fabric.is_empty() => (settings.friction, None),
                None => (contact_friction(c, fabric, settings.friction, moving), None),
            };
            (mu > 0. && c.value(x, contacts.radius(i, settings.contact.radius), k) > 0.)
                .then_some((i, mu, area))
        })
        .collect();
    let mut terms = vec![None; contacts.contacts.len()];
    let found: Vec<_> = pressing
        .par_iter()
        .map(|&(i, mu, area)| {
            let c = &contacts.contacts[i];
            let r = contacts.radius(i, settings.contact.radius);
            let mut gradients = [DVec3::ZERO; 4];
            for (g, &v) in gradients.iter_mut().zip(&c.vertices[..c.count]) {
                *g = c.block(x, v, r, k).1;
            }
            let gradients = &gradients[..c.count];
            if gradients.iter().any(|g| !g.is_finite()) {
                return None;
            }
            // The first side: one point, or the first edge's two ends.
            let first = sides(c);
            let push: DVec3 = -gradients[..first].iter().copied().sum::<DVec3>();
            let lambda = push.length();
            // Also rejects NaN: only a real push carries friction.
            if lambda.is_nan() || lambda <= 1e-12 {
                return None;
            }
            let normal = push / lambda;
            let mu = match (skin, area) {
                (Some(s), Some(area)) if area > 0. => mu * s.settings.load_factor(lambda / area),
                _ => mu,
            };
            let mut weights = [0.; 4];
            let mut anchor = DVec3::ZERO;
            for j in 0..c.count {
                weights[j] = -gradients[j].dot(normal) / lambda;
                anchor += start[c.vertices[j]] * weights[j];
            }
            Some((
                i,
                FrictionTerm {
                    kind: c.kind,
                    vertices: c.vertices,
                    count: c.count,
                    weights,
                    normal,
                    mu_lambda: mu * lambda,
                    anchor,
                    eps,
                },
            ))
        })
        .collect();
    for (i, term) in found.into_iter().flatten() {
        terms[i] = Some(term);
    }
    terms
}
