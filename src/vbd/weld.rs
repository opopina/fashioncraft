//! Welded seams (#108): once a seam has closed and stayed closed, the vertex pairs its stitches
//! join are merged into one solver degree of freedom, one position with the group's mass, as
//! Houdini Vellum's stitch-to-weld switch and rustle3d's welds do. The garment's mesh, rest
//! geometry, UV layout and export are untouched: the merge lives in the solver, and a seam
//! whose stiffness or cap changes, or a new solver, starts unwelded again.
//!
//! Only pairs whose two points are mesh vertices can be merged without touching the mesh: the
//! engine's own drafted garments, whose two sides of a seam are subdivided alike, have such a
//! pair at every partition point, while an eased seam (a sleeve cap) has none and stays a
//! stitched spring. Which pairs a seam may weld is decided once, when the solver starts, so the
//! colouring can be made on the groups every allowed weld would make.
use super::*;
use std::collections::BTreeMap;

/// A seam counts as shut when every probe gap is under this (metres) …
pub const WELD_GAP_M: f64 = 0.001;
/// … for this many consecutive committed steps.
pub const WELD_STEPS: usize = 3;

/// The solver's welds: which vertex stands for which, and what each seam has done.
#[derive(Clone, Debug, Default)]
pub(crate) struct Welds {
    /// Every vertex's representative: itself unless welded to a lower one.
    pub rep: Vec<usize>,
    /// For each representative, the other vertices of its group (sorted); empty elsewhere.
    pub members: Vec<Vec<usize>>,
    /// Vertices joined by a triangle, hinge or line of the mesh (sorted): two of them never
    /// share a group, or the element would collapse.
    joined: Vec<Vec<usize>>,
    /// Per seam: the vertex pairs it may weld (both points mesh vertices, neither pinned, not
    /// joined by an element, eligible for export welding).
    pub eligible: Vec<Vec<[usize; 2]>>,
    /// Per seam: consecutive committed steps with every probe gap under [`WELD_GAP_M`].
    pub shut_for: Vec<usize>,
    /// Per seam: welded.
    pub welded: Vec<bool>,
    /// Per stitch: its terms cancel under the welds (every vertex welded to its partner with
    /// the same weight), so it adds nothing and is skipped.
    pub skipped: Vec<bool>,
    /// Bumped whenever the groups change: the GPU rebuilds its resident terms, the solver its
    /// merged adjacency.
    pub generation: u64,
    any: bool,
    /// Whether shut seams are welded at all (`VbdSolver::set_welding`).
    enabled: bool,
}

impl Welds {
    /// No welds yet, with each seam's eligible pairs decided.
    pub fn new(garment: &CompiledGarment, stitches: &[Stitch]) -> Self {
        let n = garment.mesh.uv.len();
        let mut joined: Vec<Vec<usize>> = vec![Vec::new(); n];
        let mut join = |ids: &[usize]| {
            for a in ids {
                for b in ids {
                    if a != b {
                        joined[*a].push(*b);
                    }
                }
            }
        };
        for t in &garment.mesh.triangles {
            join(&t.vertices);
        }
        for h in &garment.mesh.hinges {
            join(&h.vertices);
        }
        for l in &garment.lines {
            join(&l.vertices);
        }
        for list in &mut joined {
            list.sort_unstable();
            list.dedup();
        }
        let vertex_of = |side: &[(usize, f64); 2]| -> Option<usize> {
            side.iter()
                .find(|(_, w)| (*w - 1.).abs() <= 1e-9)
                .map(|(v, _)| *v)
        };
        let eligible = garment
            .seams
            .iter()
            .map(|seam| {
                let mut pairs: Vec<[usize; 2]> = seam
                    .weld_pairs()
                    .iter()
                    .filter_map(|[a, b]| Some([vertex_of(a)?, vertex_of(b)?]))
                    .filter(|[a, b]| {
                        a != b
                            && garment.mesh.pins[*a].is_none()
                            && garment.mesh.pins[*b].is_none()
                            && joined[*a].binary_search(b).is_err()
                    })
                    .map(|[a, b]| [a.min(b), a.max(b)])
                    .collect();
                pairs.sort_unstable();
                pairs.dedup();
                pairs
            })
            .collect();
        Self {
            rep: (0..n).collect(),
            members: vec![Vec::new(); n],
            joined,
            eligible,
            shut_for: vec![0; garment.seams.len()],
            welded: vec![false; garment.seams.len()],
            skipped: vec![false; stitches.len()],
            generation: 0,
            any: false,
            enabled: false,
        }
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// Turns welding on or off; off unwelds every seam. Returns whether the groups changed.
    pub fn set_enabled(&mut self, enabled: bool, stitches: &[Stitch]) -> bool {
        self.enabled = enabled;
        if enabled || !self.welded.iter().any(|w| *w) {
            return false;
        }
        self.welded.fill(false);
        self.shut_for.fill(0);
        let n = self.rep.len();
        self.rep = (0..n).collect();
        self.members = vec![Vec::new(); n];
        self.skipped = vec![false; stitches.len()];
        self.any = false;
        self.generation += 1;
        true
    }

    /// Whether any seam is welded.
    pub fn any(&self) -> bool {
        self.any
    }

    /// Whether `v` is a welded member standing aside for its representative.
    pub fn is_member(&self, v: usize) -> bool {
        self.rep.get(v).is_some_and(|r| *r != v)
    }

    /// The vertices of `v`'s group besides `v` (for a representative, its members; for an
    /// unwelded vertex, none).
    pub fn others(&self, v: usize) -> &[usize] {
        self.members.get(v).map_or(&[], Vec::as_slice)
    }

    /// Counts a committed state: seams shut for [`WELD_STEPS`] steps are welded. Returns
    /// whether the groups changed.
    pub fn observe(&mut self, garment: &CompiledGarment, x: &[DVec3], stitches: &[Stitch]) -> bool {
        if !self.enabled {
            return false;
        }
        let mut changed = false;
        for (i, seam) in garment.seams.iter().enumerate() {
            if self.welded[i] || self.eligible[i].is_empty() {
                continue;
            }
            let shut = seam.probes.iter().all(|p| p.gap(x).length() <= WELD_GAP_M);
            self.shut_for[i] = if shut { self.shut_for[i] + 1 } else { 0 };
            if self.shut_for[i] >= WELD_STEPS {
                self.welded[i] = true;
                changed = true;
            }
        }
        if changed {
            self.rebuild(garment, stitches);
        }
        changed
    }

    /// Unwelds seams whose stiffness or cap differ between `old` and `new` (a ramp running on
    /// them). Returns whether the groups changed.
    pub fn unweld_changed(
        &mut self,
        old: &CompiledGarment,
        new: &CompiledGarment,
        stitches: &[Stitch],
    ) -> bool {
        let mut changed = false;
        for (i, (a, b)) in old.seams.iter().zip(&new.seams).enumerate() {
            if self.welded[i]
                && (a.stiffness != b.stiffness || a.cap_gap_m.to_bits() != b.cap_gap_m.to_bits())
            {
                self.welded[i] = false;
                self.shut_for[i] = 0;
                changed = true;
            }
        }
        if changed {
            self.rebuild(new, stitches);
        }
        changed
    }

    /// The groups from the welded seams' eligible pairs (union-find, the lowest vertex the
    /// representative; a pair that would put two vertices of one element in a group is left
    /// out), and the stitches they cancel.
    fn rebuild(&mut self, garment: &CompiledGarment, stitches: &[Stitch]) {
        let n = garment.mesh.uv.len();
        let mut parent: Vec<usize> = (0..n).collect();
        let mut group: Vec<Vec<usize>> = (0..n).map(|v| vec![v]).collect();
        fn root(parent: &mut [usize], mut i: usize) -> usize {
            while parent[i] != i {
                parent[i] = parent[parent[i]];
                i = parent[i];
            }
            i
        }
        for (i, pairs) in self.eligible.iter().enumerate() {
            if !self.welded[i] {
                continue;
            }
            for [a, b] in pairs {
                let (ra, rb) = (root(&mut parent, *a), root(&mut parent, *b));
                if ra == rb {
                    continue;
                }
                let collapses = group[ra].iter().any(|p| {
                    group[rb]
                        .iter()
                        .any(|q| self.joined[*p].binary_search(q).is_ok())
                });
                if collapses {
                    continue;
                }
                let (keep, drop) = (ra.min(rb), ra.max(rb));
                parent[drop] = keep;
                let moved = std::mem::take(&mut group[drop]);
                group[keep].extend(moved);
            }
        }
        self.rep = (0..n).map(|v| root(&mut parent, v)).collect();
        self.members = vec![Vec::new(); n];
        for v in 0..n {
            let r = self.rep[v];
            if r != v {
                self.members[r].push(v);
            }
        }
        self.skipped = stitches
            .iter()
            .map(|s| {
                let mut sum = BTreeMap::<usize, f64>::new();
                for (v, w) in &s.terms {
                    *sum.entry(self.rep[*v]).or_default() += w;
                }
                sum.values().all(|w| w.abs() < 1e-9)
            })
            .collect();
        self.any =
            self.welded.iter().any(|w| *w) && self.rep.iter().enumerate().any(|(v, r)| v != *r);
        self.generation += 1;
    }

    /// The welded groups, each sorted with its representative first.
    pub fn groups(&self) -> Vec<Vec<usize>> {
        (0..self.rep.len())
            .filter(|&v| !self.members[v].is_empty())
            .map(|v| {
                std::iter::once(v)
                    .chain(self.members[v].iter().copied())
                    .collect()
            })
            .collect()
    }

    pub fn welded_seams(&self) -> usize {
        self.welded.iter().filter(|w| **w).count()
    }

    pub fn welded_vertices(&self) -> usize {
        self.rep.iter().enumerate().filter(|(v, r)| v != *r).count()
    }
}
