//! Two-phase topological seam welding for `VbdSolver` and `GpuVbd`.
//!
//! Seams start separated in 3D and assemble under the existing penalty-spring objective
//! (Phase 1). Once an eligible seam's gap closes within [`seam_close_gap_m`] (scaled by local
//! seam edge length and contact radius, nominally [`WELD_CLOSE_GAP_M`]), its boundary edges
//! are conforming-split in 2D material coordinates and corresponding vertices are merged into
//! shared simulation degrees of freedom (Phase 2). Each split triangle retains its own
//! independent 2D rest shape (`Triangle.rest`, `inv_dm`, `area`), conserving rest area,
//! pre-shrink cut mass and linear momentum without any post-Newton position projection.
use crate::{
    avatar::SurfaceMesh,
    garment::{CompiledGarment, seam::CompiledSeam, template::CompiledLine},
    model::{Hinge, Mesh, State, Triangle},
    vbd::{Grab, VbdSettings, VbdSolver, grab::PatchAttachment},
};
use glam::{DMat2, DVec2, DVec3};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    sync::Arc,
};

/// Nominal reference probe gap (metres) used as fallback when no seam edges can be measured.
pub const WELD_CLOSE_GAP_M: f64 = 0.020;

/// Lower and upper safety clamps (metres) for [`seam_close_gap_m`].
const WELD_MIN_CLOSE_GAP_M: f64 = 0.003;
const WELD_MAX_CLOSE_GAP_M: f64 = 0.030;

/// Compute the median 2D material edge length (metres) along both sides of `seam`.
pub fn seam_characteristic_edge_m(garment: &CompiledGarment, seam: &CompiledSeam) -> f64 {
    let n = garment.mesh.uv.len();
    let mut seen: BTreeSet<(usize, usize)> = BTreeSet::new();
    let mut lengths = Vec::with_capacity(seam.pairs.len() * 2);
    for &[a, b] in &seam.pairs {
        for side in [a, b] {
            let (u, v) = (side[0].0, side[1].0);
            if u < n && v < n && u != v && seen.insert(edge_key(u, v)) {
                let len = garment.mesh.uv[u].distance(garment.mesh.uv[v]);
                if len.is_finite() && len > 1e-12 {
                    lengths.push(len);
                }
            }
        }
    }
    if lengths.is_empty() {
        return WELD_CLOSE_GAP_M;
    }
    lengths.sort_by(f64::total_cmp);
    lengths[lengths.len() / 2]
}

/// Adaptive seam-closing gap threshold (metres) scaled by local seam edge length and contact
/// radius, clamped to `[WELD_MIN_CLOSE_GAP_M, WELD_MAX_CLOSE_GAP_M]`.
pub fn seam_close_gap_m(
    garment: &CompiledGarment,
    seam: &CompiledSeam,
    contact_radius_m: f64,
) -> f64 {
    let r = if contact_radius_m.is_finite() {
        contact_radius_m.clamp(0.0005, 0.020)
    } else {
        0.003
    };
    let h = seam_characteristic_edge_m(garment, seam);
    ((0.75 * h).max(2.5 * r)).clamp(WELD_MIN_CLOSE_GAP_M, WELD_MAX_CLOSE_GAP_M)
}

/// Tight gap threshold (metres) below which Phase 2 welding commits immediately without waiting
/// for additional augmented Lagrangian (ALM) tightening iterations.
pub fn seam_tight_gap_m(contact_radius_m: f64) -> f64 {
    let r = if contact_radius_m.is_finite() {
        contact_radius_m.clamp(0.0005, 0.020)
    } else {
        0.003
    };
    (0.75 * r).clamp(0.0015, 0.0025)
}

/// Minimum parametric fraction from either edge endpoint before snapping a partner station to
/// that endpoint, preventing degenerate sliver sub-triangles during conforming splits.
const MIN_SPLIT_FRACTION: f64 = 0.05;

/// Snap tolerance (parametric) used for exact endpoint/duplicate vertex matching.
const EXACT_SNAP: f64 = 1e-6;

/// Minimum cooldown steps after an OGC validation failure before retrying the same seam.
const RETRY_COOLDOWN_STEPS: u64 = 15;

/// One split-mesh triangle prepared for seam-free 3D viewport shading and rims.
#[derive(Clone, Copy, Debug)]
pub struct WeldedRenderTriangle {
    /// Corner indices into [`WeldedRenderTopology::uv`] and [`WeldedRenderTopology::group`].
    pub corners: [usize; 3],
    /// Index into the author `CompiledGarment::mesh.triangles` (supplies material, visibility,
    /// face colors, flip flags, texture offsets and strain readout).
    pub author_face: usize,
    /// Whether this triangle's winding runs opposite the welded surface's coherent orientation.
    /// Used so smooth normals shared across welded seams do not cancel when joined panels had
    /// opposite raw face winding, while leaving front/back shader look flags untouched.
    pub flip_normal: bool,
}

/// Static split-mesh topology shared across frames while the welded seam set is unchanged.
#[derive(Clone, Debug)]
pub struct WeldedRenderTopology {
    pub uv: Vec<DVec2>,
    /// Maps each split corner `0..uv.len()` into [`WeldedRenderMesh::positions`].
    pub group: Vec<usize>,
    pub triangles: Vec<WeldedRenderTriangle>,
}

/// Tolerance (metres) used when classifying closed eligible seams for pure-geometry render
/// projection on reloaded drapes and recorded animation frames.
pub const RENDER_CLOSED_GAP_M: f64 = 5e-4;

/// Live welded surface passed to `render.rs` for crack-free shading and open-only fabric rims.
#[derive(Clone, Debug)]
pub struct WeldedRenderMesh {
    pub topology: Arc<WeldedRenderTopology>,
    pub positions: Vec<DVec3>,
}

/// Pure-geometry welded render projector constructed directly from a garment and a mask of
/// closed eligible seams, without building an OGC world or running physics.
#[derive(Clone, Debug)]
pub struct WeldedRenderProjector {
    seam_mask: Vec<bool>,
    topology: Arc<WeldedRenderTopology>,
    group_weights: Vec<Vec<(usize, f64)>>,
    author_vertices: usize,
}

impl WeldedRenderProjector {
    pub fn seam_mask(&self) -> &[bool] {
        &self.seam_mask
    }

    pub fn topology(&self) -> &Arc<WeldedRenderTopology> {
        &self.topology
    }

    pub fn project_mesh(&self, x: &[DVec3]) -> Option<WeldedRenderMesh> {
        if x.len() != self.author_vertices || x.iter().any(|p| !p.is_finite()) {
            return None;
        }
        let mut positions = Vec::with_capacity(self.group_weights.len());
        for weights in &self.group_weights {
            let mut sum = DVec3::ZERO;
            for &(v, w) in weights {
                sum += x[v] * w;
            }
            if !sum.is_finite() {
                return None;
            }
            positions.push(sum);
        }
        Some(WeldedRenderMesh {
            topology: self.topology.clone(),
            positions,
        })
    }
}

/// Mask of seams that are statically eligible for welding and already closed within
/// [`RENDER_CLOSED_GAP_M`] at author positions `x`.
pub fn closed_eligible_seam_mask(
    garment: &CompiledGarment,
    x: &[DVec3],
    unweldable: &BTreeSet<String>,
) -> Vec<bool> {
    if garment.seams.is_empty()
        || x.len() != garment.mesh.uv.len()
        || x.iter().any(|p| !p.is_finite())
    {
        return vec![false; garment.seams.len()];
    }
    let eligible = eligible_seams(garment, unweldable);
    garment
        .seams
        .iter()
        .zip(eligible)
        .map(|(seam, ok)| ok && seam.max_gap(x) <= RENDER_CLOSED_GAP_M)
        .collect()
}

/// Mapping between author garment DOFs (`0..author_vertices`) and welded solver DOFs
/// (`0..solver_vertices`).
#[derive(Clone, Debug)]
pub(crate) struct SeamWeldMap {
    pub author_vertices: usize,
    pub solver_vertices: usize,
    /// `0..author_vertices` -> solver DOF.
    pub author_to_solver: Vec<usize>,
    /// Added split vertices `(edge[0], edge[1], t)` -> solver DOF (for incremental state reuse).
    pub added_splits: Vec<([usize; 2], f64, usize)>,
    /// Solver DOF -> list of contributing author vertices and normalized weights (summing to 1).
    pub solver_author_weights: Vec<Vec<(usize, f64)>>,
    pub solver_pins: Vec<Option<DVec3>>,
    pub author_pins: Vec<Option<DVec3>>,
}

impl SeamWeldMap {
    /// Author vertex pairs that coincide or form split-edge T-junctions under this welded map
    /// (for example 3-way or 4-way seam corners like a trouser crotch) and therefore must be
    /// excluded from OGC contact checks when unwelding back to separate author DOFs.
    pub(crate) fn unweld_contact_exclusions(&self) -> Vec<[usize; 2]> {
        let mut author_members: Vec<Vec<usize>> = vec![Vec::new(); self.solver_vertices];
        for (v, &g) in self.author_to_solver.iter().enumerate() {
            if g < self.solver_vertices {
                author_members[g].push(v);
            }
        }
        let mut split_edges: Vec<Vec<[usize; 2]>> = vec![Vec::new(); self.solver_vertices];
        for &(edge, _t, g) in &self.added_splits {
            if g < self.solver_vertices {
                split_edges[g].push(edge);
            }
        }
        let mut out = Vec::new();
        for g in 0..self.solver_vertices {
            let members = &author_members[g];
            for i in 0..members.len() {
                for j in (i + 1)..members.len() {
                    let (u, v) = (members[i], members[j]);
                    out.push([u.min(v), u.max(v)]);
                }
            }
            let edges = &split_edges[g];
            for &u in members {
                for &[e0, e1] in edges {
                    if u != e0 {
                        out.push([u.min(e0), u.max(e0)]);
                    }
                    if u != e1 {
                        out.push([u.min(e1), u.max(e1)]);
                    }
                }
            }
            for i in 0..edges.len() {
                for j in (i + 1)..edges.len() {
                    for a in edges[i] {
                        for b in edges[j] {
                            if a != b {
                                out.push([a.min(b), a.max(b)]);
                            }
                        }
                    }
                }
            }
        }
        out
    }

    /// Remap a `Grab` from author vertex indices to welded solver vertex indices while keeping
    /// strictly ascending `patch` vertices and unit total weights.
    pub(crate) fn remap_grab(&self, grab: &Grab) -> Grab {
        let vertices = grab.vertices.map(|v| self.author_to_solver[v]);
        let mut by_solver: BTreeMap<usize, (DVec3, f64)> = BTreeMap::new();
        for a in &grab.patch {
            let g = self.author_to_solver[a.vertex];
            if self.solver_pins[g].is_some() {
                continue;
            }
            let entry = by_solver.entry(g).or_insert((DVec3::ZERO, 0.0));
            entry.0 += a.offset * a.weight;
            entry.1 += a.weight;
        }
        let total: f64 = by_solver.values().map(|(_, w)| *w).sum();
        let patch = if total > 1e-12 {
            by_solver
                .into_iter()
                .filter_map(|(vertex, (weighted_offset, weight))| {
                    let norm_w = weight / total;
                    (norm_w > 0.0).then_some(PatchAttachment {
                        vertex,
                        offset: weighted_offset / weight,
                        weight: norm_w,
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
        Grab {
            vertices,
            weights: grab.weights,
            target: grab.target,
            stiffness: grab.stiffness,
            patch,
        }
    }

    /// Reconstruct welded `State` directly from an externally updated author `State`.
    pub(crate) fn project_state(&self, author: &State) -> State {
        let mut x = vec![DVec3::ZERO; self.solver_vertices];
        let mut v = vec![DVec3::ZERO; self.solver_vertices];
        for (g, contributors) in self.solver_author_weights.iter().enumerate() {
            if let Some(pin) = self.solver_pins[g] {
                x[g] = pin;
                v[g] = DVec3::ZERO;
                continue;
            }
            let mut sum_x = DVec3::ZERO;
            let mut sum_v = DVec3::ZERO;
            let mut sum_w = 0.0;
            for &(i, w) in contributors {
                sum_x += author.x[i] * w;
                sum_v += author.v[i] * w;
                sum_w += w;
            }
            if sum_w > 0.0 {
                x[g] = sum_x / sum_w;
                v[g] = sum_v / sum_w;
            }
        }
        State {
            x,
            v,
            time: author.time,
        }
    }

    /// Write welded solver positions and velocities back to `author`.
    pub(crate) fn scatter_state(&self, solver: &State, author: &mut State) {
        for i in 0..self.author_vertices {
            if let Some(pin) = self.author_pins[i] {
                author.x[i] = pin;
                author.v[i] = DVec3::ZERO;
            } else {
                let g = self.author_to_solver[i];
                author.x[i] = solver.x[g];
                author.v[i] = solver.v[g];
            }
        }
        author.time = solver.time;
    }
}

/// Active welded simulation runtime managed by `VbdSolver`.
#[derive(Clone)]
pub(crate) struct WeldedRuntime {
    pub seam_mask: Vec<bool>,
    pub seam_count: usize,
    pub map: SeamWeldMap,
    pub state: State,
    pub inner: Box<VbdSolver>,
    pub render_topology: Arc<WeldedRenderTopology>,
    /// Previous step's welded state, retained so `sample_final_diagnostics` can audit exact
    /// welded DOFs without reconstructing a second state.
    pub last_previous: Option<State>,
    last_author_x: Vec<DVec3>,
    last_author_v: Vec<DVec3>,
    last_time: f64,
}

impl WeldedRuntime {
    pub(crate) fn matches_author(&self, author: &State) -> bool {
        author.time == self.last_time
            && author.x == self.last_author_x
            && author.v == self.last_author_v
    }

    pub(crate) fn sync_from_author(&mut self, author: &State) {
        if !self.matches_author(author) {
            self.state = self.map.project_state(author);
            self.last_previous = None;
            self.record_author(author);
        }
    }

    pub(crate) fn record_author(&mut self, author: &State) {
        self.last_author_x.clone_from(&author.x);
        self.last_author_v.clone_from(&author.v);
        self.last_time = author.time;
    }

    pub(crate) fn render_mesh(&self) -> WeldedRenderMesh {
        WeldedRenderMesh {
            topology: self.render_topology.clone(),
            positions: self.state.x.clone(),
        }
    }

    pub(crate) fn mass_and_momentum(&self) -> (f64, DVec3) {
        let mut total_mass = 0.0;
        let mut total_momentum = DVec3::ZERO;
        for (mass, vel) in self.inner.garment.mesh.masses.iter().zip(&self.state.v) {
            total_mass += *mass;
            total_momentum += *vel * *mass;
        }
        (total_mass, total_momentum)
    }
}

fn edge_key(a: usize, b: usize) -> (usize, usize) {
    (a.min(b), a.max(b))
}

fn find(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

/// Precompute static eligibility for each seam in `garment.seams`.
fn eligible_seams(garment: &CompiledGarment, unweldable: &BTreeSet<String>) -> Vec<bool> {
    let n = garment.mesh.uv.len();
    let mut edge_uses: HashMap<(usize, usize), usize> = HashMap::new();
    for t in &garment.mesh.triangles {
        let [a, b, c] = t.vertices;
        for (u, v) in [(a, b), (b, c), (c, a)] {
            *edge_uses.entry(edge_key(u, v)).or_default() += 1;
        }
    }
    let mut is_solid = vec![false; n];
    for group in &garment.solid {
        for &v in &group.vertices {
            if v < n {
                is_solid[v] = true;
            }
        }
    }
    let is_inert = |v: usize| garment.inert.get(v).copied().unwrap_or(false);
    let layer_of = |v: usize| garment.layers.get(v).copied().unwrap_or(0);

    garment
        .seams
        .iter()
        .map(|seam| {
            if seam.id.starts_with("tack:")
                || seam.pairs.len() < 2
                || !seam.torn.is_empty()
                || seam.partial
                || seam.breakable
                || unweldable.contains(&seam.id)
            {
                return false;
            }
            // Check every boundary edge referenced on either side has strictly 1 incident face
            // (internal-line seams have 2 incident faces on a side and would make 3-face edges).
            let side_valid = |side: [(usize, f64); 2]| -> bool {
                let [(a, wa), (b, wb)] = side;
                if a >= n || b >= n || is_solid[a] || is_solid[b] {
                    return false;
                }
                if wa > EXACT_SNAP && wb > EXACT_SNAP {
                    edge_uses.get(&edge_key(a, b)).copied().unwrap_or(0) == 1
                } else {
                    true
                }
            };
            let mut prev_vertices = [None::<usize>; 2];
            for &[a, b] in &seam.pairs {
                if !side_valid(a) || !side_valid(b) {
                    return false;
                }
                for (side_idx, &pt) in [a, b].iter().enumerate() {
                    let [(u, wu), (v, wv)] = pt;
                    let endpoint = if wv <= EXACT_SNAP {
                        Some(u)
                    } else if wu <= EXACT_SNAP {
                        Some(v)
                    } else {
                        None
                    };
                    if let (Some(prev), Some(curr)) = (prev_vertices[side_idx], endpoint)
                        && prev != curr
                        && let Some(&count) = edge_uses.get(&edge_key(prev, curr))
                        && count != 1
                    {
                        return false;
                    }
                    prev_vertices[side_idx] = endpoint;
                }
                // Check layer and inert compatibility across every linked endpoint/edge pair.
                let va = [a[0].0, a[1].0];
                let vb = [b[0].0, b[1].0];
                for &ua in &va {
                    for &ub in &vb {
                        if is_inert(ua) != is_inert(ub) {
                            return false;
                        }
                        if !garment.layers.is_empty() && layer_of(ua) != layer_of(ub) {
                            return false;
                        }
                    }
                }
                // Reject conflicting pin positions on exact endpoint-to-endpoint pairs.
                let endpoint_of = |pt: [(usize, f64); 2]| {
                    if pt[1].1 <= EXACT_SNAP {
                        Some(pt[0].0)
                    } else if pt[0].1 <= EXACT_SNAP {
                        Some(pt[1].0)
                    } else {
                        None
                    }
                };
                if let (Some(ua), Some(ub)) = (endpoint_of(a), endpoint_of(b))
                    && let (Some(pa), Some(pb)) = (garment.mesh.pins[ua], garment.mesh.pins[ub])
                    && pa.distance(pb) > 1e-9
                {
                    return false;
                }
            }
            true
        })
        .collect()
}

/// Extract the fixed obstacle mesh (if any) from `solver.world`.
fn obstacle_from_solver(solver: &VbdSolver) -> Option<SurfaceMesh> {
    let n_moving = solver.world.moving;
    let fixed_faces: Vec<[usize; 3]> = solver
        .world
        .topology
        .triangles
        .iter()
        .filter(|t| t.iter().all(|&v| v >= n_moving))
        .map(|t| t.map(|v| v - n_moving))
        .collect();
    (!solver.world.fixed.is_empty() && !fixed_faces.is_empty()).then(|| SurfaceMesh {
        vertices: solver.world.fixed.clone(),
        triangles: fixed_faces,
    })
}

#[derive(Clone, Copy)]
struct SplitAdded {
    edge: [usize; 2],
    t: f64,
}

#[derive(Clone)]
struct OrigHingeInfo {
    edge_ordered: [usize; 2],
    panel_c: usize,
    panel_d: usize,
    orig_c: usize,
    orig_d: usize,
    orig_weight: f64,
    orig_across: DVec2,
    rest_angle: f64,
    fold_strength: f64,
    material: usize,
}

/// Build a candidate `WeldedRuntime` transactionally from `author_garment`, merging every seam
/// marked `true` in `seam_mask`. Any geometric degeneracy, non-manifold edge, pin conflict, or
/// OGC `validate_start` failure returns `Err` cleanly with zero mutation to `parent`.
fn build_welded_runtime(
    parent: &VbdSolver,
    seam_mask: &[bool],
    author_state: &State,
    prev_runtime: Option<&WeldedRuntime>,
    contact_radius_m: f64,
) -> Result<WeldedRuntime, String> {
    let garment = &parent.garment;
    let n = garment.mesh.uv.len();
    if seam_mask.len() != garment.seams.len() || seam_mask.iter().all(|w| !*w) {
        return Err("No welded seams selected".into());
    }

    // Build panel lookup for every author vertex and triangle.
    let mut vertex_panel = vec![usize::MAX; n];
    let mut tri_panel = vec![usize::MAX; garment.mesh.triangles.len()];
    for (p_idx, range) in garment.panels.iter().enumerate() {
        for v in range.vertices.clone() {
            vertex_panel[v] = p_idx;
        }
        for t in range.triangles.clone() {
            tri_panel[t] = p_idx;
        }
    }

    // Directed-edge lookup on author triangles: (u, v) -> author triangle index.
    let mut dir_edge: HashMap<(usize, usize), usize> =
        HashMap::with_capacity(garment.mesh.triangles.len() * 3);
    for (ti, t) in garment.mesh.triangles.iter().enumerate() {
        let [a, b, c] = t.vertices;
        dir_edge.insert((a, b), ti);
        dir_edge.insert((b, c), ti);
        dir_edge.insert((c, a), ti);
    }

    let valid_edge_point = |p: [(usize, f64); 2]| {
        let [(a, wa), (b, wb)] = p;
        a < n
            && b < n
            && vertex_panel[a] != usize::MAX
            && vertex_panel[a] == vertex_panel[b]
            && (wb <= MIN_SPLIT_FRACTION
                || wa <= MIN_SPLIT_FRACTION
                || dir_edge.contains_key(&(a, b))
                || dir_edge.contains_key(&(b, a)))
    };

    // 1. Collect split stations along edges of welded seams, snapping within MIN_SPLIT_FRACTION
    //    so conforming boundary splits never introduce high-aspect sliver triangles.
    let mut splits: BTreeMap<(usize, usize), Vec<(f64, usize)>> = BTreeMap::new();
    let mut added: Vec<SplitAdded> = Vec::new();
    let mut locate = |p: [(usize, f64); 2]| -> usize {
        let [(a, wa), (b, wb)] = p;
        if wb <= MIN_SPLIT_FRACTION {
            return a;
        }
        if wa <= MIN_SPLIT_FRACTION {
            return b;
        }
        let key = edge_key(a, b);
        let t = if a < b { wb } else { wa };
        let list = splits.entry(key).or_default();
        if let Some((_, v)) = list
            .iter()
            .find(|(s, _)| (*s - t).abs() <= MIN_SPLIT_FRACTION)
        {
            return *v;
        }
        let v = n + added.len();
        added.push(SplitAdded {
            edge: [key.0, key.1],
            t,
        });
        list.push((t, v));
        v
    };

    let mut links: Vec<(usize, usize)> = Vec::new();
    for (si, seam) in garment.seams.iter().enumerate() {
        if !seam_mask[si] {
            continue;
        }
        for &[a, b] in &seam.pairs {
            if !valid_edge_point(a) || !valid_edge_point(b) {
                return Err(format!("Seam {} contains an unsplitable point", seam.id));
            }
            links.push((locate(a), locate(b)));
        }
    }

    // Track ordered vertex chains along every split original edge (lo -> hi).
    let mut split_chains: HashMap<(usize, usize), Vec<(f64, usize)>> = HashMap::new();
    for (edge, list) in &mut splits {
        list.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut chain = Vec::with_capacity(list.len() + 2);
        chain.push((0.0, edge.0));
        chain.extend(list.iter().copied());
        chain.push((1.0, edge.1));
        split_chains.insert(*edge, chain);
    }

    // 2. Split boundary triangles while preserving exact 2D shrunk/steamed rest coordinates.
    let mut tris: Vec<[usize; 3]> = Vec::with_capacity(garment.mesh.triangles.len() + added.len());
    let mut tri_rest: Vec<[DVec2; 3]> =
        Vec::with_capacity(garment.mesh.triangles.len() + added.len());
    let mut tri_mat: Vec<usize> = Vec::with_capacity(garment.mesh.triangles.len() + added.len());
    let mut tri_pressure: Vec<f64> = Vec::with_capacity(garment.mesh.triangles.len() + added.len());
    let mut tri_author_face: Vec<usize> =
        Vec::with_capacity(garment.mesh.triangles.len() + added.len());
    let mut tri_split_panel: Vec<usize> =
        Vec::with_capacity(garment.mesh.triangles.len() + added.len());
    for (ti, t) in garment.mesh.triangles.iter().enumerate() {
        tris.push(t.vertices);
        tri_rest.push(t.rest);
        tri_mat.push(t.material);
        tri_pressure.push(garment.pressure.get(ti).copied().unwrap_or(0.0));
        tri_author_face.push(ti);
        tri_split_panel.push(tri_panel[ti]);
    }

    for (&(lo, hi), list) in &splits {
        let mut from = lo;
        let mut t_from = 0.0_f64;
        for &(t_split, m) in list {
            let span = 1.0 - t_from;
            if span <= 1e-12 {
                return Err("Degenerate edge split span".into());
            }
            let alpha = ((t_split - t_from) / span).clamp(0.0, 1.0);
            for (u, v, frac) in [(from, hi, alpha), (hi, from, 1.0 - alpha)] {
                let Some(i) = dir_edge.remove(&(u, v)) else {
                    continue;
                };
                let t = tris[i];
                let k = (0..3).find(|k| t[*k] == u && t[(*k + 1) % 3] == v).unwrap();
                let k_next = (k + 1) % 3;
                let k_opp = (k + 2) % 3;
                let c = t[k_opp];
                let ru = tri_rest[i][k];
                let rv = tri_rest[i][k_next];
                let rc = tri_rest[i][k_opp];
                let rm = ru.lerp(rv, frac);

                let j = tris.len();
                tris[i] = [u, m, c];
                tri_rest[i] = [ru, rm, rc];

                tris.push([m, v, c]);
                tri_rest.push([rm, rv, rc]);
                tri_mat.push(tri_mat[i]);
                tri_pressure.push(tri_pressure[i]);
                tri_author_face.push(tri_author_face[i]);
                tri_split_panel.push(tri_split_panel[i]);

                dir_edge.insert((u, m), i);
                dir_edge.insert((m, c), i);
                dir_edge.insert((c, u), i);
                dir_edge.insert((m, v), j);
                dir_edge.insert((v, c), j);
                dir_edge.insert((c, m), j);
            }
            from = m;
            t_from = t_split;
        }
    }

    // Build pre-merge extended 2D material UVs (used for pre-shrink cut mass & rendering).
    let total = n + added.len();
    let mut ext_uv = Vec::with_capacity(total);
    ext_uv.extend_from_slice(&garment.mesh.uv);
    for a in &added {
        ext_uv.push(garment.mesh.uv[a.edge[0]].lerp(garment.mesh.uv[a.edge[1]], a.t));
    }

    // Build pre-merge extended 3D positions & velocities, reusing prior split positions when
    // upgrading from an existing welded runtime.
    let mut ext_x = Vec::with_capacity(total);
    let mut ext_v = Vec::with_capacity(total);
    ext_x.extend_from_slice(&author_state.x);
    ext_v.extend_from_slice(&author_state.v);
    for a in &added {
        let reused = prev_runtime.and_then(|rt| {
            rt.map
                .added_splits
                .iter()
                .find(|(e, t, _)| *e == a.edge && (*t - a.t).abs() <= EXACT_SNAP)
                .map(|(_, _, g)| (rt.state.x[*g], rt.state.v[*g]))
        });
        if let Some((px, pv)) = reused {
            ext_x.push(px);
            ext_v.push(pv);
        } else {
            ext_x.push(author_state.x[a.edge[0]].lerp(author_state.x[a.edge[1]], a.t));
            ext_v.push(author_state.v[a.edge[0]].lerp(author_state.v[a.edge[1]], a.t));
        }
    }

    // 3. Union-Find merge into canonical welded DOF IDs `0..groups`.
    let mut parent_uf: Vec<usize> = (0..total).collect();
    for (a, b) in links {
        let (ra, rb) = (find(&mut parent_uf, a), find(&mut parent_uf, b));
        if ra != rb {
            parent_uf[ra.max(rb)] = ra.min(rb);
        }
    }
    let mut root_to_group = vec![usize::MAX; total];
    let mut groups = 0usize;
    let group: Vec<usize> = (0..total)
        .map(|i| {
            let root = find(&mut parent_uf, i);
            if root_to_group[root] == usize::MAX {
                root_to_group[root] = groups;
                groups += 1;
            }
            root_to_group[root]
        })
        .collect();

    // Verify no triangle collapsed and compute pre-merge lumped cut masses & solver triangles.
    let mut ext_masses = vec![0.0_f64; total];
    let mut ext_rest_area = vec![0.0_f64; total];
    let mut welded_triangles = Vec::with_capacity(tris.len());
    let mut welded_edge_uses: HashMap<(usize, usize), usize> = HashMap::new();
    for (idx, t) in tris.iter().enumerate() {
        let gt = t.map(|v| group[v]);
        if gt[0] == gt[1] || gt[1] == gt[2] || gt[2] == gt[0] {
            return Err("Welding collapsed a triangle edge".into());
        }
        let rest = tri_rest[idx];
        let dm = DMat2::from_cols(rest[1] - rest[0], rest[2] - rest[0]);
        let area = 0.5 * dm.determinant().abs();
        if !area.is_finite() || area <= 1e-12 {
            return Err("Welding created a degenerate rest triangle".into());
        }
        let inv_dm = dm.inverse();
        if !inv_dm.is_finite() {
            return Err("Welding produced a singular inv_dm".into());
        }
        let density = garment.materials[tri_mat[idx]].density;
        let uv_tri = t.map(|v| ext_uv[v]);
        let cut_area = 0.5
            * (uv_tri[1] - uv_tri[0])
                .perp_dot(uv_tri[2] - uv_tri[0])
                .abs();
        for &v in t {
            ext_rest_area[v] += area / 3.0;
            ext_masses[v] += (cut_area * density) / 3.0;
        }
        for e in 0..3 {
            let count = welded_edge_uses
                .entry(edge_key(gt[e], gt[(e + 1) % 3]))
                .or_default();
            *count += 1;
            if *count > 2 {
                return Err("Welding would create a non-manifold edge (>2 incident faces)".into());
            }
        }
        welded_triangles.push(Triangle {
            vertices: gt,
            rest,
            inv_dm,
            area,
            material: tri_mat[idx],
        });
    }

    // Verify per-group consistency of pins, inert flags, and layers.
    let mut group_members = vec![Vec::new(); groups];
    for (v, &g) in group.iter().enumerate() {
        group_members[g].push(v);
    }
    let mut solver_pins = vec![None::<DVec3>; groups];
    let mut solver_inert = (!garment.inert.is_empty()).then(|| vec![false; groups]);
    let mut solver_layers = (!garment.layers.is_empty()).then(|| vec![0u32; groups]);
    let mut solver_rest_area = vec![0.0_f64; groups];
    let mut solver_masses = vec![0.0_f64; groups];
    let mut solver_uv = vec![DVec2::ZERO; groups];
    let mut solver_vertex_material = vec![0usize; groups];
    let mut x_solver = vec![DVec3::ZERO; groups];
    let mut v_solver = vec![DVec3::ZERO; groups];
    let mut solver_author_weights = vec![Vec::new(); groups];

    for g in 0..groups {
        let members = &group_members[g];
        let mut pin_pos: Option<DVec3> = None;
        let mut group_inert: Option<bool> = None;
        let mut group_layer: Option<u32> = None;
        let mut first_author_uv = None;
        let mut first_mat = None;
        let mut total_m = 0.0_f64;
        let mut total_area = 0.0_f64;
        let mut sum_mx = DVec3::ZERO;
        let mut sum_mv = DVec3::ZERO;
        let mut author_w: BTreeMap<usize, f64> = BTreeMap::new();

        for &k in members {
            let m = ext_masses[k];
            total_m += m;
            total_area += ext_rest_area[k];
            sum_mx += ext_x[k] * m;
            sum_mv += ext_v[k] * m;
            if k < n {
                if let Some(p) = garment.mesh.pins[k] {
                    if let Some(prev) = pin_pos {
                        if prev.distance(p) > 1e-9 {
                            return Err("Conflicting pin positions across welded seam".into());
                        }
                    } else {
                        pin_pos = Some(p);
                    }
                }
                if !garment.inert.is_empty() {
                    let in_k = garment.inert[k];
                    if group_inert.is_some_and(|prev| prev != in_k) {
                        return Err("Inert flag mismatch across welded seam".into());
                    }
                    group_inert = Some(in_k);
                }
                if !garment.layers.is_empty() {
                    let lay_k = garment.layers[k];
                    if group_layer.is_some_and(|prev| prev != lay_k) {
                        return Err("Layer mismatch across welded seam".into());
                    }
                    group_layer = Some(lay_k);
                }
                if first_author_uv.is_none() {
                    first_author_uv = Some(ext_uv[k]);
                    first_mat = Some(garment.vertex_material[k]);
                }
                *author_w.entry(k).or_default() += m.max(1e-18);
            } else {
                let sp = &added[k - n];
                let w0 = (1.0 - sp.t) * m.max(1e-18);
                let w1 = sp.t * m.max(1e-18);
                *author_w.entry(sp.edge[0]).or_default() += w0;
                *author_w.entry(sp.edge[1]).or_default() += w1;
            }
        }
        if total_m <= 0.0 || !total_m.is_finite() {
            return Err("Zero-mass welded vertex group".into());
        }
        solver_pins[g] = pin_pos;
        solver_masses[g] = total_m;
        solver_rest_area[g] = total_area;
        solver_uv[g] = first_author_uv.unwrap_or_else(|| ext_uv[members[0]]);
        solver_vertex_material[g] = first_mat.unwrap_or_else(|| {
            let sp = &added[members[0] - n];
            garment.vertex_material[sp.edge[0]]
        });
        if let (Some(dst), Some(v)) = (solver_inert.as_mut(), group_inert) {
            dst[g] = v;
        }
        if let (Some(dst), Some(l)) = (solver_layers.as_mut(), group_layer) {
            dst[g] = l;
        }
        if let Some(pin) = pin_pos {
            x_solver[g] = pin;
            v_solver[g] = DVec3::ZERO;
        } else {
            x_solver[g] = sum_mx / total_m;
            v_solver[g] = sum_mv / total_m;
        }
        let w_sum: f64 = author_w.values().sum();
        if w_sum > 0.0 {
            solver_author_weights[g] = author_w.into_iter().map(|(v, w)| (v, w / w_sum)).collect();
        }
    }

    // 4. Rebuild hinges: preserve interior panel hinges (including line folds) and
    //    cross-seam fold hinges (`seam_folds`), and add flat hinges on newly split internal edges.
    type PanelHingeInfoMap = HashMap<(usize, usize, usize), (f64, f64, [usize; 2])>;
    let mut panel_hinge_info: PanelHingeInfoMap = HashMap::new();
    let mut seam_fold_infos: Vec<OrigHingeInfo> = Vec::new();
    for h in &garment.mesh.hinges {
        let [a, b, c, d] = h.vertices;
        let (pa, pb, pc, pd) = (
            vertex_panel[a],
            vertex_panel[b],
            vertex_panel[c],
            vertex_panel[d],
        );
        if pc == usize::MAX || pd == usize::MAX {
            continue;
        }
        let ab_in_pc: Vec<f64> = garment.mesh.triangles[garment.panels[pc].triangles.clone()]
            .iter()
            .filter(|t| t.vertices.contains(&a) && t.vertices.contains(&b))
            .map(|t| t.area)
            .collect();
        let orig_uv_len2 = garment.mesh.uv[a].distance_squared(garment.mesh.uv[b]);
        if pa == pb && pa == pc && pa == pd && ab_in_pc.len() >= 2 {
            let (lo, hi) = edge_key(a, b);
            let areas: f64 = ab_in_pc.iter().sum();
            let fold_strength = if orig_uv_len2 > 1e-18 && areas > 1e-18 {
                h.weight * areas / (3.0 * orig_uv_len2)
            } else {
                1.0
            };
            panel_hinge_info.insert((pa, lo, hi), (h.rest_angle, fold_strength, [a, b]));
        } else {
            let area_a = ab_in_pc.first().copied().unwrap_or(0.0);
            let area_b = garment.mesh.triangles[garment.panels[pd].triangles.clone()]
                .iter()
                .filter(|t| t.vertices.contains(&d))
                .map(|t| t.area)
                .next()
                .unwrap_or(area_a);
            let areas = if area_a > 1e-18 {
                area_a + area_b
            } else {
                2.0 * area_b
            };
            let fold_strength = if orig_uv_len2 > 1e-18 && areas > 1e-18 {
                h.weight * areas / (3.0 * orig_uv_len2)
            } else {
                1.0
            };
            seam_fold_infos.push(OrigHingeInfo {
                edge_ordered: [a, b],
                panel_c: pc,
                panel_d: pd,
                orig_c: c,
                orig_d: d,
                orig_weight: h.weight,
                orig_across: h.across,
                rest_angle: h.rest_angle,
                fold_strength,
                material: h.material,
            });
        }
    }

    let mut hinges: Vec<Hinge> = Vec::with_capacity(garment.mesh.hinges.len() + added.len());
    let mut covered_hinge_edges: HashSet<(usize, usize)> = HashSet::new();
    // Same-panel interior hinges over split triangles.
    let mut inner_edge_tri: HashMap<(usize, usize, usize), (usize, usize)> = HashMap::new();
    for (ti, t) in tris.iter().enumerate() {
        let p = tri_split_panel[ti];
        for k in 0..3 {
            let (u, v, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
            let (lo, hi) = edge_key(u, v);
            if let Some((other_tri, d)) = inner_edge_tri.remove(&(p, lo, hi)) {
                // Arrange directed edge (ea, eb) matching original hinge orientation if known,
                // or CCW in `ti` (c on left, d on right).
                let ((ea, eb, cc, dd), rest_angle, fold_strength) =
                    if let Some(&(orig_rest, orig_strength, [oa, _ob])) =
                        panel_hinge_info.get(&(p, lo, hi))
                    {
                        if oa == u {
                            ((u, v, c, d), orig_rest, orig_strength)
                        } else {
                            ((v, u, d, c), orig_rest, orig_strength)
                        }
                    } else {
                        ((u, v, c, d), 0.0, 1.0)
                    };
                let gv = [ea, eb, cc, dd].map(|idx| group[idx]);
                if gv[0] == gv[1]
                    || gv[0] == gv[2]
                    || gv[0] == gv[3]
                    || gv[1] == gv[2]
                    || gv[1] == gv[3]
                    || gv[2] == gv[3]
                {
                    continue;
                }
                let area_sum = welded_triangles[ti].area + welded_triangles[other_tri].area;
                let uv_edge = ext_uv[eb] - ext_uv[ea];
                let len2 = uv_edge.length_squared();
                if len2 > 1e-18 && area_sum > 1e-18 {
                    covered_hinge_edges.insert(edge_key(gv[0], gv[1]));
                    hinges.push(Hinge {
                        vertices: gv,
                        weight: 3.0 * len2 / area_sum * fold_strength,
                        across: DVec2::new(-uv_edge.y, uv_edge.x).normalize(),
                        material: welded_triangles[ti].material,
                        rest_angle,
                    });
                }
            } else {
                inner_edge_tri.insert((p, lo, hi), (ti, c));
            }
        }
    }

    // Cross-seam fold hinges (explicit `seam_folds` first, then flat rest hinges on every normal
    // welded seam edge so seams curve continuously instead of folding like zero-stiffness creases).
    #[derive(Clone, Copy)]
    struct WeldedEdgeFace {
        panel: usize,
        tri: usize,
        opp: usize,
        u: usize,
        v: usize,
    }
    let mut boundary_by_panel_edge: HashMap<(usize, usize, usize), (usize, usize)> = HashMap::new();
    let mut face_by_welded_edge: BTreeMap<(usize, usize), Vec<WeldedEdgeFace>> = BTreeMap::new();
    for (ti, t) in tris.iter().enumerate() {
        let p = tri_split_panel[ti];
        for k in 0..3 {
            let (u, v, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
            boundary_by_panel_edge.insert((p, u, v), (ti, c));
            let (gu, gv) = (group[u], group[v]);
            face_by_welded_edge
                .entry(edge_key(gu, gv))
                .or_default()
                .push(WeldedEdgeFace {
                    panel: p,
                    tri: ti,
                    opp: group[c],
                    u,
                    v,
                });
        }
    }

    for sf in &seam_fold_infos {
        let [pa, pb] = sf.edge_ordered;
        let key = edge_key(pa, pb);
        let chain: Vec<usize> = if let Some(ch) = split_chains.get(&key) {
            let mut verts: Vec<usize> = ch.iter().map(|(_, v)| *v).collect();
            if pa != key.0 {
                verts.reverse();
            }
            verts
        } else {
            vec![pa, pb]
        };
        for w in chain.windows(2) {
            let (u, v) = (w[0], w[1]);
            let Some(&(ta, ca)) = boundary_by_panel_edge.get(&(sf.panel_c, u, v)) else {
                continue;
            };
            let (gu, gv) = (group[u], group[v]);
            let Some(other) = face_by_welded_edge.get(&edge_key(gu, gv)).and_then(|list| {
                list.iter()
                    .find(|f| {
                        f.panel == sf.panel_d
                            && f.tri != ta
                            && (sf.panel_c != sf.panel_d
                                || f.opp == group[sf.orig_d]
                                || f.opp != group[sf.orig_c])
                    })
                    .copied()
            }) else {
                // Unwelded cross-seam fold: keep original hinge mapped through welded DOFs.
                let verts = [gu, gv, group[ca], group[sf.orig_d]];
                if verts[0] != verts[1]
                    && verts[0] != verts[2]
                    && verts[0] != verts[3]
                    && verts[1] != verts[2]
                    && verts[1] != verts[3]
                    && verts[2] != verts[3]
                {
                    covered_hinge_edges.insert(edge_key(verts[0], verts[1]));
                    hinges.push(Hinge {
                        vertices: verts,
                        weight: sf.orig_weight,
                        across: sf.orig_across,
                        material: sf.material,
                        rest_angle: sf.rest_angle,
                    });
                }
                continue;
            };
            let verts = [gu, gv, group[ca], other.opp];
            if verts[0] == verts[1]
                || verts[0] == verts[2]
                || verts[0] == verts[3]
                || verts[1] == verts[2]
                || verts[1] == verts[3]
                || verts[2] == verts[3]
            {
                continue;
            }
            let uv_edge = ext_uv[v] - ext_uv[u];
            let len2 = uv_edge.length_squared();
            let area_sum = welded_triangles[ta].area + welded_triangles[other.tri].area;
            if len2 > 1e-18 && area_sum > 1e-18 {
                covered_hinge_edges.insert(edge_key(verts[0], verts[1]));
                hinges.push(Hinge {
                    vertices: verts,
                    weight: 3.0 * len2 / area_sum * sf.fold_strength,
                    across: DVec2::new(-uv_edge.y, uv_edge.x).normalize(),
                    material: sf.material,
                    rest_angle: sf.rest_angle,
                });
            }
        }
    }

    // Continuous flat bending hinges (`rest_angle = 0.0`) across all normal welded seam edges
    // not already governed by an interior panel hinge or explicit `SeamFold`.
    let bend_sum = |m: usize| garment.materials[m].bend_warp + garment.materials[m].bend_weft;
    for (&(gu, gv), faces) in &face_by_welded_edge {
        if covered_hinge_edges.contains(&(gu, gv)) || faces.len() != 2 {
            continue;
        }
        let (fa, fb) = (faces[0], faces[1]);
        if fa.tri == fb.tri {
            continue;
        }
        let verts = [gu, gv, fa.opp, fb.opp];
        if verts[0] == verts[1]
            || verts[0] == verts[2]
            || verts[0] == verts[3]
            || verts[1] == verts[2]
            || verts[1] == verts[3]
            || verts[2] == verts[3]
        {
            continue;
        }
        let mat_a = welded_triangles[fa.tri].material;
        let mat_b = welded_triangles[fb.tri].material;
        let (material, ref_face) = if bend_sum(mat_a) <= bend_sum(mat_b) {
            (mat_a, fa)
        } else {
            (mat_b, fb)
        };
        let len_a = ext_uv[fa.v].distance(ext_uv[fa.u]);
        let len_b = ext_uv[fb.v].distance(ext_uv[fb.u]);
        let len_avg = 0.5 * (len_a + len_b);
        let len2 = len_avg * len_avg;
        let ref_uv = ext_uv[ref_face.v] - ext_uv[ref_face.u];
        let area_sum = welded_triangles[fa.tri].area + welded_triangles[fb.tri].area;
        if len2 > 1e-18 && ref_uv.length_squared() > 1e-18 && area_sum > 1e-18 {
            hinges.push(Hinge {
                vertices: verts,
                weight: 3.0 * len2 / area_sum,
                across: DVec2::new(-ref_uv.y, ref_uv.x).normalize(),
                material,
                rest_angle: 0.0,
            });
        }
    }

    // 5. Remap (and subdivide where split) elastic/tape/puckering lines.
    let mut lines: Vec<CompiledLine> = Vec::with_capacity(garment.lines.len());
    for line in &garment.lines {
        let [a, b] = line.vertices;
        let key = edge_key(a, b);
        if let Some(ch) = split_chains.get(&key) {
            let mut items = ch.clone();
            if a != key.0 {
                items.reverse();
                for item in &mut items {
                    item.0 = 1.0 - item.0;
                }
            }
            for seg in items.windows(2) {
                let dt = seg[1].0 - seg[0].0;
                let (ga, gb) = (group[seg[0].1], group[seg[1].1]);
                if ga != gb && dt > 1e-12 {
                    lines.push(CompiledLine {
                        vertices: [ga, gb],
                        rest: line.rest * dt,
                        stiffness: line.stiffness / dt,
                    });
                }
            }
        } else {
            let (ga, gb) = (group[a], group[b]);
            if ga != gb {
                lines.push(CompiledLine {
                    vertices: [ga, gb],
                    rest: line.rest,
                    stiffness: line.stiffness,
                });
            }
        }
    }

    // 6. Remap remaining unwelded seams & tacks onto welded DOFs.
    let mut unwelded_seams = Vec::new();
    let remap_point = |terms: &[(usize, f64)]| -> Vec<(usize, f64)> {
        let mut combined = BTreeMap::<usize, f64>::new();
        for &(v, w) in terms {
            *combined.entry(group[v]).or_default() += w;
        }
        combined
            .into_iter()
            .filter(|(_, c)| c.abs() > 1e-15)
            .collect()
    };
    let remap_guide =
        |guides: &[crate::garment::seam::StitchGuide]| -> Vec<crate::garment::seam::StitchGuide> {
            let remap_ep = |ep: [(usize, f64); 2]| -> [(usize, f64); 2] {
                let g0 = group[ep[0].0];
                let g1 = group[ep[1].0];
                if g0 == g1 {
                    [(g0, 1.0), (g0, 0.0)]
                } else {
                    [(g0, ep[0].1), (g1, ep[1].1)]
                }
            };
            guides
                .iter()
                .map(|g| [remap_ep(g[0]), remap_ep(g[1])])
                .collect()
        };
    for (si, seam) in garment.seams.iter().enumerate() {
        if seam_mask[si] {
            continue;
        }
        let mut remapped = seam.clone();
        remapped.guides = remap_guide(&seam.guides);
        remapped.pairs = remap_guide(&seam.pairs);
        remapped.samples = seam
            .samples
            .iter()
            .filter_map(|s| {
                let terms = remap_point(&s.point.terms);
                (!terms.is_empty()).then_some(crate::garment::seam::StitchSample {
                    point: crate::garment::seam::StitchPoint { terms },
                    weight_m: s.weight_m,
                    span: s.span,
                })
            })
            .collect();
        remapped.probes = seam
            .probes
            .iter()
            .filter_map(|p| {
                let terms = remap_point(&p.terms);
                (!terms.is_empty()).then_some(crate::garment::seam::StitchPoint { terms })
            })
            .collect();
        remapped.torn = seam
            .torn
            .iter()
            .filter_map(|p| {
                let terms = remap_point(&p.terms);
                (!terms.is_empty()).then_some(crate::garment::seam::StitchPoint { terms })
            })
            .collect();
        if !remapped.samples.is_empty() && !remapped.probes.is_empty() {
            remapped.validate(groups)?;
            unwelded_seams.push(remapped);
        }
    }

    let base_garment = CompiledGarment {
        mesh: Mesh {
            uv: solver_uv,
            triangles: welded_triangles,
            hinges,
            rest_area: solver_rest_area,
            masses: solver_masses,
            pins: solver_pins.clone(),
        },
        initial_state: State {
            x: Vec::new(),
            v: Vec::new(),
            time: 0.0,
        },
        arrangement_positions: Vec::new(),
        legacy_pins: solver_pins.clone(),
        authored_holds: vec![false; groups],
        inert: solver_inert.unwrap_or_default(),
        layers: solver_layers.unwrap_or_default(),
        solid: Vec::new(),
        pressure: if garment.pressure.is_empty() {
            Vec::new()
        } else {
            tri_pressure
        },
        lines,
        materials: garment.materials.clone(),
        vertex_material: solver_vertex_material,
        seams: unwelded_seams,
        panels: Vec::new(),
        warnings: Vec::new(),
    };

    // 7. Build candidate solver (runs `OgcWorld::new` + `OgcWorld::validate_start`!).
    let obstacle = obstacle_from_solver(parent);
    let build_candidate = |x_cand: Vec<DVec3>,
                           mut garment_cand: CompiledGarment|
     -> Result<(State, VbdSolver), String> {
        for (idx, t) in tris.iter().enumerate() {
            let old_n = (ext_x[t[1]] - ext_x[t[0]]).cross(ext_x[t[2]] - ext_x[t[0]]);
            let gt = garment_cand.mesh.triangles[idx].vertices;
            let new_n = (x_cand[gt[1]] - x_cand[gt[0]]).cross(x_cand[gt[2]] - x_cand[gt[0]]);
            if !new_n.is_finite()
                || new_n.length_squared() < 1e-22
                || (old_n.length_squared() >= 1e-22 && old_n.dot(new_n) <= 0.0)
            {
                return Err("Welding flipped or degenerated a 3D face".into());
            }
        }
        let welded_state = State {
            x: x_cand.clone(),
            v: v_solver.clone(),
            time: author_state.time,
        };
        garment_cand.initial_state = welded_state.clone();
        garment_cand.arrangement_positions = x_cand;
        let mut inner = VbdSolver::new(Arc::new(garment_cand), obstacle.as_ref(), &welded_state)?;
        inner.world.cpu_kernel = parent.world.cpu_kernel;
        inner.world.directional_bounds = parent.world.directional_bounds;
        inner.world.experimental_interior_edges = parent.world.experimental_interior_edges;
        inner.world.experimental_primitive_distances =
            parent.world.experimental_primitive_distances;
        inner.seam_block_sweeps = parent.seam_block_sweeps;
        inner.unweldable_seams = parent.unweldable_seams.clone();
        inner.alm_blocked_seams = parent.alm_blocked_seams.clone();
        inner.alm_override = !inner.garment.seams.is_empty();
        Ok((welded_state, inner))
    };

    let (welded_state, inner) = match build_candidate(x_solver.clone(), base_garment.clone()) {
        Ok(built) => built,
        Err(first_err) => {
            let Some(obs) = obstacle.as_ref() else {
                return Err(first_err);
            };
            let Some(x_lifted) = lift_merged_seam_vertices_off_obstacle(
                &x_solver,
                &ext_x,
                &group_members,
                &solver_pins,
                obs,
                contact_radius_m,
            ) else {
                return Err(first_err);
            };
            build_candidate(x_lifted, base_garment).map_err(|_| first_err)?
        }
    };

    // 8. Compute coherent per-panel normal orientation for smooth render normals across seams.
    let panel_flip =
        compute_panel_normal_flips(garment.panels.len().max(1), &tris, &tri_split_panel, &group);

    let render_triangles = tris
        .iter()
        .enumerate()
        .map(|(i, corners)| WeldedRenderTriangle {
            corners: *corners,
            author_face: tri_author_face[i],
            flip_normal: panel_flip[tri_split_panel[i]],
        })
        .collect();
    let render_topology = Arc::new(WeldedRenderTopology {
        uv: ext_uv,
        group: group.clone(),
        triangles: render_triangles,
    });

    let added_splits = added
        .iter()
        .enumerate()
        .map(|(k, a)| (a.edge, a.t, group[n + k]))
        .collect();
    let map = SeamWeldMap {
        author_vertices: n,
        solver_vertices: groups,
        author_to_solver: group[..n].to_vec(),
        added_splits,
        solver_author_weights,
        solver_pins: inner.garment.mesh.pins.clone(),
        author_pins: garment.mesh.pins.clone(),
    };
    let seam_count = seam_mask.iter().filter(|w| **w).count();
    let mut runtime = WeldedRuntime {
        seam_mask: seam_mask.to_vec(),
        seam_count,
        map,
        state: welded_state,
        inner: Box::new(inner),
        render_topology,
        last_previous: None,
        last_author_x: Vec::new(),
        last_author_v: Vec::new(),
        last_time: f64::NAN,
    };
    runtime.record_author(author_state);
    Ok(runtime)
}

fn compute_panel_normal_flips(
    n_panels: usize,
    tris: &[[usize; 3]],
    tri_split_panel: &[usize],
    group: &[usize],
) -> Vec<bool> {
    let mut panel_runs: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
    for (ti, t) in tris.iter().enumerate() {
        let k = tri_split_panel[ti];
        for i in 0..3 {
            panel_runs
                .entry((group[t[i]], group[t[(i + 1) % 3]]))
                .or_default()
                .push(k);
        }
    }
    let mut agree: BTreeMap<(usize, usize), i64> = BTreeMap::new();
    for ((a, b), panels) in &panel_runs {
        for k in panels {
            for j in panel_runs.get(&(*b, *a)).into_iter().flatten() {
                if j != k {
                    *agree.entry((*k, *j)).or_default() += 1;
                }
            }
            for j in panels {
                if j != k {
                    *agree.entry((*k, *j)).or_default() -= 1;
                }
            }
        }
    }
    let mut panel_flip = vec![false; n_panels];
    let mut seen = vec![false; n_panels];
    for start in 0..n_panels {
        if seen[start] {
            continue;
        }
        seen[start] = true;
        let mut stack = vec![start];
        while let Some(k) = stack.pop() {
            for (&(_, j), &votes) in agree.range((k, 0)..=(k, usize::MAX)) {
                if votes != 0 && !seen[j] {
                    seen[j] = true;
                    panel_flip[j] = panel_flip[k] != (votes < 0);
                    stack.push(j);
                }
            }
        }
    }
    panel_flip
}

/// Build a pure-geometry [`WeldedRenderProjector`] for seams marked `true` in `seam_mask`,
/// without constructing an OGC contact world or running a physics step.
pub fn build_welded_render_projector(
    garment: &CompiledGarment,
    seam_mask: &[bool],
) -> Option<WeldedRenderProjector> {
    let n = garment.mesh.uv.len();
    if n == 0 || seam_mask.len() != garment.seams.len() || seam_mask.iter().all(|w| !*w) {
        return None;
    }

    let mut vertex_panel = vec![usize::MAX; n];
    let mut tri_panel = vec![usize::MAX; garment.mesh.triangles.len()];
    for (p_idx, range) in garment.panels.iter().enumerate() {
        for v in range.vertices.clone() {
            vertex_panel[v] = p_idx;
        }
        for t in range.triangles.clone() {
            tri_panel[t] = p_idx;
        }
    }

    let mut dir_edge: HashMap<(usize, usize), usize> =
        HashMap::with_capacity(garment.mesh.triangles.len() * 3);
    for (ti, t) in garment.mesh.triangles.iter().enumerate() {
        let [a, b, c] = t.vertices;
        dir_edge.insert((a, b), ti);
        dir_edge.insert((b, c), ti);
        dir_edge.insert((c, a), ti);
    }

    let valid_edge_point = |p: [(usize, f64); 2]| {
        let [(a, wa), (b, wb)] = p;
        a < n
            && b < n
            && vertex_panel[a] != usize::MAX
            && vertex_panel[a] == vertex_panel[b]
            && (wb <= MIN_SPLIT_FRACTION
                || wa <= MIN_SPLIT_FRACTION
                || dir_edge.contains_key(&(a, b))
                || dir_edge.contains_key(&(b, a)))
    };

    let mut splits: BTreeMap<(usize, usize), Vec<(f64, usize)>> = BTreeMap::new();
    let mut added: Vec<SplitAdded> = Vec::new();
    let mut locate = |p: [(usize, f64); 2]| -> usize {
        let [(a, wa), (b, wb)] = p;
        if wb <= MIN_SPLIT_FRACTION {
            return a;
        }
        if wa <= MIN_SPLIT_FRACTION {
            return b;
        }
        let key = edge_key(a, b);
        let t = if a < b { wb } else { wa };
        let list = splits.entry(key).or_default();
        if let Some((_, v)) = list
            .iter()
            .find(|(s, _)| (*s - t).abs() <= MIN_SPLIT_FRACTION)
        {
            return *v;
        }
        let v = n + added.len();
        added.push(SplitAdded {
            edge: [key.0, key.1],
            t,
        });
        list.push((t, v));
        v
    };

    let mut links: Vec<(usize, usize)> = Vec::new();
    for (si, seam) in garment.seams.iter().enumerate() {
        if !seam_mask[si] {
            continue;
        }
        for &[a, b] in &seam.pairs {
            if !valid_edge_point(a) || !valid_edge_point(b) {
                return None;
            }
            links.push((locate(a), locate(b)));
        }
    }
    for list in splits.values_mut() {
        list.sort_by(|a, b| a.0.total_cmp(&b.0));
    }

    let mut tris: Vec<[usize; 3]> = Vec::with_capacity(garment.mesh.triangles.len() + added.len());
    let mut tri_mat: Vec<usize> = Vec::with_capacity(garment.mesh.triangles.len() + added.len());
    let mut tri_author_face: Vec<usize> =
        Vec::with_capacity(garment.mesh.triangles.len() + added.len());
    let mut tri_split_panel: Vec<usize> =
        Vec::with_capacity(garment.mesh.triangles.len() + added.len());
    for (ti, t) in garment.mesh.triangles.iter().enumerate() {
        if tri_panel[ti] == usize::MAX {
            return None;
        }
        tris.push(t.vertices);
        tri_mat.push(t.material);
        tri_author_face.push(ti);
        tri_split_panel.push(tri_panel[ti]);
    }

    for (&(lo, hi), list) in &splits {
        let mut from = lo;
        let mut t_from = 0.0_f64;
        for &(t_split, m) in list {
            let span = 1.0 - t_from;
            if span <= 1e-12 {
                return None;
            }
            for (u, v) in [(from, hi), (hi, from)] {
                let Some(i) = dir_edge.remove(&(u, v)) else {
                    continue;
                };
                let t = tris[i];
                let k = (0..3).find(|k| t[*k] == u && t[(*k + 1) % 3] == v)?;
                let c = t[(k + 2) % 3];
                let j = tris.len();
                tris[i] = [u, m, c];
                tris.push([m, v, c]);
                tri_mat.push(tri_mat[i]);
                tri_author_face.push(tri_author_face[i]);
                tri_split_panel.push(tri_split_panel[i]);

                dir_edge.insert((u, m), i);
                dir_edge.insert((m, c), i);
                dir_edge.insert((c, u), i);
                dir_edge.insert((m, v), j);
                dir_edge.insert((v, c), j);
                dir_edge.insert((c, m), j);
            }
            from = m;
            t_from = t_split;
        }
    }

    let total = n + added.len();
    let mut ext_uv = Vec::with_capacity(total);
    ext_uv.extend_from_slice(&garment.mesh.uv);
    for a in &added {
        ext_uv.push(garment.mesh.uv[a.edge[0]].lerp(garment.mesh.uv[a.edge[1]], a.t));
    }

    let mut parent_uf: Vec<usize> = (0..total).collect();
    for (a, b) in links {
        let (ra, rb) = (find(&mut parent_uf, a), find(&mut parent_uf, b));
        if ra != rb {
            parent_uf[ra.max(rb)] = ra.min(rb);
        }
    }
    let mut root_to_group = vec![usize::MAX; total];
    let mut groups = 0usize;
    let group: Vec<usize> = (0..total)
        .map(|i| {
            let root = find(&mut parent_uf, i);
            if root_to_group[root] == usize::MAX {
                root_to_group[root] = groups;
                groups += 1;
            }
            root_to_group[root]
        })
        .collect();

    let mut ext_masses = vec![0.0_f64; total];
    let mut welded_edge_uses: HashMap<(usize, usize), usize> = HashMap::new();
    for (idx, t) in tris.iter().enumerate() {
        let gt = t.map(|v| group[v]);
        if gt[0] == gt[1] || gt[1] == gt[2] || gt[2] == gt[0] {
            return None;
        }
        let density = garment.materials[tri_mat[idx]].density;
        let uv_tri = t.map(|v| ext_uv[v]);
        let cut_area = 0.5
            * (uv_tri[1] - uv_tri[0])
                .perp_dot(uv_tri[2] - uv_tri[0])
                .abs();
        let share = (cut_area * density) / 3.0;
        for &v in t {
            ext_masses[v] += share;
        }
        for e in 0..3 {
            let count = welded_edge_uses
                .entry(edge_key(gt[e], gt[(e + 1) % 3]))
                .or_default();
            *count += 1;
            if *count > 2 {
                return None;
            }
        }
    }

    let mut group_members = vec![Vec::new(); groups];
    for (v, &g) in group.iter().enumerate() {
        group_members[g].push(v);
    }
    let mut group_weights = vec![Vec::new(); groups];
    for (g, members) in group_members.iter().enumerate() {
        let mut author_w: BTreeMap<usize, f64> = BTreeMap::new();
        for &k in members {
            let m = ext_masses[k].max(1e-18);
            if k < n {
                *author_w.entry(k).or_default() += m;
            } else {
                let sp = &added[k - n];
                *author_w.entry(sp.edge[0]).or_default() += (1.0 - sp.t) * m;
                *author_w.entry(sp.edge[1]).or_default() += sp.t * m;
            }
        }
        let w_sum: f64 = author_w.values().sum();
        if w_sum <= 0.0 || !w_sum.is_finite() {
            return None;
        }
        group_weights[g] = author_w.into_iter().map(|(v, w)| (v, w / w_sum)).collect();
    }

    let panel_flip =
        compute_panel_normal_flips(garment.panels.len().max(1), &tris, &tri_split_panel, &group);
    let render_triangles = tris
        .into_iter()
        .enumerate()
        .map(|(i, corners)| WeldedRenderTriangle {
            corners,
            author_face: tri_author_face[i],
            flip_normal: panel_flip[tri_split_panel[i]],
        })
        .collect();
    let topology = Arc::new(WeldedRenderTopology {
        uv: ext_uv,
        group,
        triangles: render_triangles,
    });

    Some(WeldedRenderProjector {
        seam_mask: seam_mask.to_vec(),
        topology,
        group_weights,
        author_vertices: n,
    })
}

/// When a merged seam lies on the exterior side of a convex obstacle (`d > 0` for all merged
/// members with consistent obstacle normals), its straight chord midpoint can dip slightly below
/// the surface by sagitta `g^2 / (8 R)`. Lift only those same-side merged vertices outside the
/// skin by a margin scaled to `contact_radius_m` and the local member spread so transactional
/// `OgcWorld::validate_start` can re-verify separation.
fn lift_merged_seam_vertices_off_obstacle(
    x_solver: &[DVec3],
    ext_x: &[DVec3],
    group_members: &[Vec<usize>],
    solver_pins: &[Option<DVec3>],
    obstacle: &SurfaceMesh,
    contact_radius_m: f64,
) -> Option<Vec<DVec3>> {
    let r = if contact_radius_m.is_finite() {
        contact_radius_m.clamp(0.0005, 0.020)
    } else {
        0.003
    };
    let collider = crate::avatar::MeshCollider::new(Arc::new(obstacle.clone()), 1.0).ok()?;
    let mut x_lifted = x_solver.to_vec();
    let mut any_lifted = false;
    for (g, members) in group_members.iter().enumerate() {
        if members.len() <= 1 || solver_pins[g].is_some() {
            continue;
        }
        let mut min_d = f64::INFINITY;
        let mut first_normal: Option<DVec3> = None;
        let mut same_exterior_side = true;
        let mut member_spread = 0.0_f64;
        for (idx_a, &k) in members.iter().enumerate() {
            let p = ext_x[k];
            for &m_other in &members[idx_a + 1..] {
                member_spread = member_spread.max(p.distance(ext_x[m_other]));
            }
            let d = collider.signed_distance(p);
            if !d.is_finite() || d <= 0.0 {
                same_exterior_side = false;
                break;
            }
            let (_, _, n) = collider.nearest_point(p);
            if !n.is_finite() || n.length_squared() < 1e-12 {
                same_exterior_side = false;
                break;
            }
            let n_unit = n.normalize();
            if let Some(n0) = first_normal {
                if n0.dot(n_unit) <= 0.3 {
                    same_exterior_side = false;
                    break;
                }
            } else {
                first_normal = Some(n_unit);
            }
            min_d = min_d.min(d);
        }
        if !same_exterior_side {
            continue;
        }
        let margin = min_d.clamp(0.5 * r, 1.5 * r);
        let max_lift = (0.5 * member_spread).max(r).min(2.5 * r);
        let lifted = collider.lift_outside(x_solver[g], margin);
        let shift = lifted.distance(x_solver[g]);
        if lifted.is_finite() && shift > 1e-9 && shift <= max_lift {
            x_lifted[g] = lifted;
            any_lifted = true;
        }
    }
    any_lifted.then_some(x_lifted)
}

impl VbdSolver {
    /// Update bounded leaky augmented Lagrangian (ALM) dual multipliers for eligible unwelded
    /// seams so high-tension seams close within `~1-2 mm` before topological welding without
    /// increasing local Hessian stiffness. Backs off when OGC movement bounds actively clip a
    /// seam vertex or when a seam is beyond near-field range.
    pub(crate) fn update_seam_alm(
        &mut self,
        x: &[DVec3],
        vertex_truncated: &[bool],
        settings: &VbdSettings,
    ) {
        let active = settings.weld_seams || self.alm_override;
        if !active || self.garment.seams.is_empty() {
            for s in &mut self.stitches {
                s.alm_shift = DVec3::ZERO;
            }
            return;
        }
        let eligible = eligible_seams(&self.garment, &self.unweldable_seams);
        let seam_count = self.garment.seams.len();
        let dt_scale = (settings.dt * 60.0).clamp(0.1, 1.0);
        let leak = 0.98_f64.powf(dt_scale);
        let gain = 0.45 * dt_scale;
        let mut close_gaps = Vec::with_capacity(seam_count);
        let mut engage_outer = Vec::with_capacity(seam_count);
        let mut max_gaps = Vec::with_capacity(seam_count);
        let mut limits = Vec::with_capacity(seam_count);
        for seam in &self.garment.seams {
            let cg = seam_close_gap_m(&self.garment, seam, settings.contact.radius);
            close_gaps.push(cg);
            engage_outer.push((2.0 * cg).clamp(0.020, 0.045));
            max_gaps.push(seam.max_gap(x));
            limits.push((1.5 * cg).clamp(0.006, 0.025));
        }
        for s in &mut self.stitches {
            let si = s.seam_index;
            if si >= seam_count || !eligible[si] {
                s.alm_shift = DVec3::ZERO;
                continue;
            }
            if max_gaps[si] >= engage_outer[si] {
                s.alm_shift *= 0.5;
                continue;
            }
            let blocked = self.weld_step_counter
                < self.weld_retry_after.get(si).copied().unwrap_or(0)
                || self.alm_blocked_seams.contains(&self.garment.seams[si].id);
            let any_truncated = s
                .terms
                .iter()
                .any(|&(v, _)| vertex_truncated.get(v).copied().unwrap_or(false));
            if blocked || any_truncated {
                s.alm_shift *= 0.5;
                continue;
            }
            let gap: DVec3 = s.terms.iter().map(|&(v, w)| x[v] * w).sum();
            if !gap.is_finite() {
                s.alm_shift = DVec3::ZERO;
                continue;
            }
            let w_engage = ((engage_outer[si] - max_gaps[si])
                / (engage_outer[si] - close_gaps[si]).max(1e-9))
            .clamp(0.0, 1.0);
            let next = s.alm_shift * leak + gap * (gain * w_engage);
            let limit = limits[si];
            let len = next.length();
            s.alm_shift = if !len.is_finite() {
                DVec3::ZERO
            } else if len > limit {
                next * (limit / len)
            } else {
                next
            };
        }
    }

    /// Clear any active welded runtime while transferring its merged corner and split-edge
    /// T-junction exclusions to the outer `OgcWorld` so subsequent unwelded steps do not fail
    /// OGC separation on coincident multi-seam corners.
    pub(crate) fn clear_welded(&mut self) -> bool {
        if let Some(prev_rt) = self.welded.take() {
            self.world
                .extend_excluded(prev_rt.map.unweld_contact_exclusions());
            true
        } else {
            false
        }
    }

    /// Update `self.welded` for the current `settings.weld_seams` flag and `state`, transitioning
    /// any newly closed statically eligible seam into shared solver degrees of freedom when
    /// transactional OGC validation accepts it.
    pub(crate) fn update_seam_welds(&mut self, state: &State, settings: &VbdSettings) {
        let n = self.garment.mesh.uv.len();
        if state.x.len() != n
            || state.v.len() != n
            || !state.time.is_finite()
            || state.x.iter().chain(&state.v).any(|p| !p.is_finite())
        {
            return;
        }
        if !settings.weld_seams {
            if self.clear_welded() {
                self.weld_retry_after.fill(0);
            }
            self.alm_blocked_seams.clear();
            self.weld_close_steps.fill(0);
            self.weld_last_gap.fill(f64::INFINITY);
            if !self.alm_override {
                for s in &mut self.stitches {
                    s.alm_shift = DVec3::ZERO;
                }
            }
            return;
        }
        if self.garment.seams.is_empty() {
            return;
        }
        self.weld_step_counter = self.weld_step_counter.saturating_add(1);
        let seam_count = self.garment.seams.len();
        if self.weld_retry_after.len() != seam_count {
            self.weld_retry_after.resize(seam_count, 0);
        }
        if self.weld_close_steps.len() != seam_count {
            self.weld_close_steps.resize(seam_count, 0);
        }
        if self.weld_last_gap.len() != seam_count {
            self.weld_last_gap.resize(seam_count, f64::INFINITY);
        }

        let eligible = eligible_seams(&self.garment, &self.unweldable_seams);
        let close_gaps: Vec<f64> = self
            .garment
            .seams
            .iter()
            .map(|seam| seam_close_gap_m(&self.garment, seam, settings.contact.radius))
            .collect();
        let tight_gap = seam_tight_gap_m(settings.contact.radius);
        // Handle external state edits/resets or newly marked unweldable seams cleanly.
        let mut need_rebuild_existing = false;
        let mut reset_detected = false;
        if let Some(rt) = &mut self.welded {
            if !rt.matches_author(state) {
                let torn_open = (0..seam_count).any(|si| {
                    rt.seam_mask[si]
                        && self.garment.seams[si].max_gap(&state.x) > 2.0 * close_gaps[si]
                });
                if torn_open {
                    reset_detected = true;
                } else {
                    rt.sync_from_author(state);
                }
            }
            if !reset_detected {
                for (si, (&was_welded, &is_eligible)) in
                    rt.seam_mask.iter().zip(&eligible).enumerate()
                {
                    let _ = si;
                    if was_welded && !is_eligible {
                        need_rebuild_existing = true;
                    }
                }
            }
        }
        if reset_detected {
            self.welded = None;
            self.weld_retry_after.fill(0);
            self.alm_blocked_seams.clear();
            self.weld_close_steps.fill(0);
            self.weld_last_gap.fill(f64::INFINITY);
            for s in &mut self.stitches {
                s.alm_shift = DVec3::ZERO;
            }
        } else if need_rebuild_existing {
            let mut reduced_mask = self.welded.as_ref().unwrap().seam_mask.clone();
            for (flag, &is_eligible) in reduced_mask.iter_mut().zip(&eligible) {
                if !is_eligible {
                    *flag = false;
                }
            }
            if reduced_mask.iter().any(|w| *w) {
                match build_welded_runtime(
                    self,
                    &reduced_mask,
                    state,
                    self.welded.as_ref(),
                    settings.contact.radius,
                ) {
                    Ok(mut rt) => {
                        rt.record_author(state);
                        self.welded = Some(rt);
                    }
                    Err(_) => {
                        self.clear_welded();
                    }
                }
            } else {
                self.clear_welded();
            }
        }

        let current_mask = self
            .welded
            .as_ref()
            .map_or_else(|| vec![false; seam_count], |rt| rt.seam_mask.clone());

        let mut ready = Vec::new();
        for si in 0..seam_count {
            if !eligible[si]
                || current_mask[si]
                || self.weld_step_counter < self.weld_retry_after[si]
            {
                continue;
            }
            let gap = self.garment.seams[si].max_gap(&state.x);
            if gap <= tight_gap {
                ready.push(si);
            } else if gap <= close_gaps[si] {
                self.weld_close_steps[si] = self.weld_close_steps[si].saturating_add(1);
                let prev = self.weld_last_gap[si];
                self.weld_last_gap[si] = gap;
                if self.weld_close_steps[si] >= 12
                    && (gap >= 0.97 * prev || self.weld_close_steps[si] >= 24)
                {
                    ready.push(si);
                }
            } else {
                self.weld_close_steps[si] = 0;
                self.weld_last_gap[si] = f64::INFINITY;
            }
        }

        if !ready.is_empty() {
            // Fast path: weld all newly closed seams in one rebuild.
            let mut combined = current_mask.clone();
            for &si in &ready {
                combined[si] = true;
            }
            if let Ok(mut rt) = build_welded_runtime(
                self,
                &combined,
                state,
                self.welded.as_ref(),
                settings.contact.radius,
            ) {
                rt.record_author(state);
                self.welded = Some(rt);
            } else if ready.len() == 1 {
                self.weld_retry_after[ready[0]] =
                    self.weld_step_counter.saturating_add(RETRY_COOLDOWN_STEPS);
            } else {
                // Fallback: try seams individually when a single obstacle-pinched seam blocks the batch.
                let mut accepted_mask = current_mask;
                for si in ready {
                    let mut trial = accepted_mask.clone();
                    trial[si] = true;
                    if let Ok(mut rt) = build_welded_runtime(
                        self,
                        &trial,
                        state,
                        self.welded.as_ref(),
                        settings.contact.radius,
                    ) {
                        accepted_mask = trial;
                        rt.record_author(state);
                        self.welded = Some(rt);
                    } else {
                        self.weld_retry_after[si] =
                            self.weld_step_counter.saturating_add(RETRY_COOLDOWN_STEPS);
                    }
                }
            }
        }
        self.alm_blocked_seams = (0..seam_count)
            .filter(|&si| self.weld_step_counter < self.weld_retry_after[si])
            .map(|si| self.garment.seams[si].id.clone())
            .collect();
        if let Some(rt) = &mut self.welded {
            rt.inner.alm_blocked_seams = self.alm_blocked_seams.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::garment::{
        GarmentTemplate,
        seam::{BoundaryRef, SeamSpec, Side},
        template::Placement,
    };
    use crate::model::Pattern;
    use glam::{DMat3, DQuat};

    fn test_pair(initial_gap: f64) -> (Arc<CompiledGarment>, SurfaceMesh) {
        let mut t = GarmentTemplate::two_panel_demo();
        t.seams.clear();
        t.panels[0].pins.clear();
        t.panels[0].pattern = Pattern {
            width: 0.10,
            height: 0.10,
            nx: 4,
            ny: 3,
        };
        t.panels[0].placement = Placement {
            translation: DVec3::new(-0.10 - 0.5 * initial_gap, 1.0, 0.0),
            rotation_degrees: DVec3::ZERO,
        };
        t.panels[1].pins.clear();
        t.panels[1].pattern = Pattern {
            width: 0.10,
            height: 0.10,
            nx: 6,
            ny: 7,
        };
        t.panels[1].placement = Placement {
            translation: DVec3::new(0.5 * initial_gap, 1.0, 0.0),
            rotation_degrees: DVec3::ZERO,
        };
        let r = |panel: &str, side| BoundaryRef {
            reversed: false,
            panel: panel.into(),
            side,
            edge: None,
            range: [0.0, 1.0],
        };
        t.seams.push(SeamSpec {
            id: "middle".into(),
            a: r(&t.panels[0].id, Side::Right),
            b: r(&t.panels[1].id, Side::Left),
            a_tail: vec![],
            b_tail: vec![],
            reverse_b: true,
            notches: vec![],
            stiffness: 50_000.0,
            allow_ease: false,
        });
        let floor = SurfaceMesh {
            vertices: vec![
                DVec3::new(50.0, -50.0, 50.0),
                DVec3::new(51.0, -50.0, 50.0),
                DVec3::new(50.0, -50.0, 51.0),
            ],
            triangles: vec![[0, 1, 2]],
        };
        (Arc::new(t.compile().unwrap()), floor)
    }

    #[test]
    fn build_welded_runtime_conserves_mass_and_momentum_for_nonuniform_velocity() {
        let (garment, floor) = test_pair(0.002);
        let mut state = garment.initial_state.clone();
        for (v, p) in state.x.iter().enumerate() {
            state.v[v] =
                DVec3::new(0.05, -0.03, 0.07) + DVec3::new(0.01, -0.02, 0.015) * (p.y - 1.0);
        }
        let mass_before: f64 = garment.mesh.masses.iter().sum();
        let momentum_before: DVec3 = garment
            .mesh
            .masses
            .iter()
            .zip(&state.v)
            .map(|(m, v)| *v * *m)
            .sum();

        let solver = VbdSolver::new(garment, Some(&floor), &state).unwrap();
        let rt = build_welded_runtime(&solver, &[true], &state, None, 0.003).unwrap();
        let (mass_after, momentum_after) = rt.mass_and_momentum();

        assert!(
            (mass_after - mass_before).abs() <= 1e-12 * mass_before,
            "mass before={mass_before}, after={mass_after}"
        );
        assert!(
            (momentum_after - momentum_before).length() <= 1e-12 * momentum_before.length(),
            "momentum before={momentum_before:?}, after={momentum_after:?}"
        );
    }

    #[test]
    fn welded_energy_and_forces_match_finite_differences_and_are_so3_objective() {
        let (garment, floor) = test_pair(0.002);
        let mut state = garment.initial_state.clone();
        let solver = VbdSolver::new(garment, Some(&floor), &state).unwrap();
        let mut rt = build_welded_runtime(&solver, &[true], &state, None, 0.003).unwrap();

        // Deform in 3D (in-plane stretch + out-of-plane ripple) so membrane and bending act on
        // merged seam vertices, conforming split vertices, and interior vertices alike.
        for (v, p) in rt.state.x.iter_mut().enumerate() {
            p.x *= 1.04;
            p.y += 0.003 * (v % 3) as f64;
            p.z += 0.004 * ((v % 5) as f64 - 2.0);
        }
        let settings = VbdSettings {
            dt: 1.0 / 120.0,
            iterations: 16,
            gravity: DVec3::ZERO,
            damping: 0.0,
            weld_seams: false,
            ..Default::default()
        };
        let contacts = rt
            .inner
            .world
            .clone()
            .detect(
                &rt.inner.world.positions(&rt.state.x),
                2.0 * settings.contact.radius,
                &settings.contact,
            )
            .unwrap();

        let all_vertices: Vec<usize> = (0..rt.state.x.len()).collect();
        let forces = rt
            .inner
            .audit_vertex_forces(&rt.state, &settings, &contacts, None, &all_vertices)
            .unwrap();
        let e0 = rt
            .inner
            .audit_energy(&rt.state, &settings, &contacts, None)
            .unwrap()
            .potential_j();
        assert!(forces.iter().map(|f| f.length()).fold(0.0, f64::max) > 1e-3);

        let h = 1e-7;
        let mut max_err = 0.0_f64;
        for &v in &all_vertices {
            for (axis, f_comp) in forces[v].to_array().into_iter().enumerate() {
                let mut plus = rt.state.clone();
                let mut minus = rt.state.clone();
                plus.x[v][axis] += h;
                minus.x[v][axis] -= h;
                let ep = rt
                    .inner
                    .audit_energy(&plus, &settings, &contacts, None)
                    .unwrap()
                    .potential_j();
                let em = rt
                    .inner
                    .audit_energy(&minus, &settings, &contacts, None)
                    .unwrap()
                    .potential_j();
                let fd_force = -(ep - em) / (2.0 * h);
                max_err = max_err.max((f_comp - fd_force).abs());
            }
        }
        assert!(
            max_err < 1e-5,
            "finite-difference force mismatch on welded mesh: {max_err}"
        );

        // Rigid SO(3) rotation + translation invariance of exact welded energy & forces.
        let rmat = DMat3::from_quat(DQuat::from_axis_angle(
            DVec3::new(0.3, 0.8, -0.5).normalize(),
            0.7,
        ));
        let shift = DVec3::new(-1.2, 0.4, 0.9);
        let mut rot_state = rt.state.clone();
        for x in &mut rot_state.x {
            *x = rmat * *x + shift;
        }
        for v in &mut rot_state.v {
            *v = rmat * *v;
        }
        let rot_contacts = rt
            .inner
            .world
            .clone()
            .detect(
                &rt.inner.world.positions(&rot_state.x),
                2.0 * settings.contact.radius,
                &settings.contact,
            )
            .unwrap();
        let e_rot = rt
            .inner
            .audit_energy(&rot_state, &settings, &rot_contacts, None)
            .unwrap()
            .potential_j();
        assert!(
            (e_rot - e0).abs() < 1e-12 * e0.abs().max(1.0),
            "welded energy not SO(3) invariant: e0={e0}, e_rot={e_rot}"
        );
        let f_rot = rt
            .inner
            .audit_vertex_forces(&rot_state, &settings, &rot_contacts, None, &all_vertices)
            .unwrap();
        let max_f_err = forces
            .iter()
            .zip(&f_rot)
            .map(|(fb, fr)| (*fr - rmat * *fb).length())
            .fold(0.0, f64::max);
        assert!(
            max_f_err < 1e-9,
            "welded forces not SO(3) equivariant: max_err={max_f_err}"
        );
        let _ = &mut state;
    }

    #[test]
    fn build_welded_runtime_lifts_convex_obstacle_sagitta_safely() {
        let mut template = GarmentTemplate::two_panel_demo();
        template.seams.clear();
        for (idx, tx) in [-0.105, 0.005].into_iter().enumerate() {
            template.panels[idx].pins.clear();
            template.panels[idx].pattern = Pattern {
                width: 0.10,
                height: 0.10,
                nx: 4,
                ny: 4,
            };
            template.panels[idx].placement = Placement {
                translation: DVec3::new(tx, 1.0, 0.0),
                rotation_degrees: DVec3::ZERO,
            };
        }
        let r = |panel: &str, side, range: [f64; 2]| BoundaryRef {
            reversed: false,
            panel: panel.into(),
            side,
            edge: None,
            range,
        };
        template.seams.push(SeamSpec {
            id: "middle".into(),
            a: r(&template.panels[0].id, Side::Right, [0.0, 1.0]),
            b: r(&template.panels[1].id, Side::Left, [0.0, 1.0]),
            a_tail: vec![],
            b_tail: vec![],
            reverse_b: true,
            notches: vec![],
            stiffness: 50_000.0,
            allow_ease: false,
        });
        let garment = Arc::new(template.compile().unwrap());
        let ridge = SurfaceMesh {
            vertices: vec![
                DVec3::new(-0.04, 0.85, -0.008),
                DVec3::new(0.0, 0.85, 0.0002),
                DVec3::new(0.0, 1.05, 0.0002),
                DVec3::new(-0.04, 1.05, -0.008),
                DVec3::new(0.04, 0.85, -0.008),
                DVec3::new(0.04, 1.05, -0.008),
            ],
            triangles: vec![[0, 1, 2], [0, 2, 3], [1, 4, 5], [1, 5, 2]],
        };
        let state = garment.initial_state.clone();
        let solver = VbdSolver::new(garment, Some(&ridge), &state).unwrap();
        let rt = build_welded_runtime(&solver, &[true], &state, None, 0.003)
            .expect("sagitta helper should lift same-side midpoint cleanly above convex ridge");
        assert!(rt.state.x.iter().all(|p| p.x.abs() > 1e-6 || p.z > 0.0002));
    }
}
