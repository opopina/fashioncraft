//! Named material contours, holes and internal sewing paths.
use super::markings::{CornerTreatment, Notch};
use super::meshing::{self, MeshingSettings};
use crate::model::{Hinge, Material, Mesh, Triangle};
use glam::{DMat2, DVec2};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PolygonPattern {
    /// Counterclockwise in the numerical (u,v) plane; v is displayed downward.
    pub points: Vec<DVec2>,
    /// Name of the directed edge i -> (i+1)%n; names survive refinement.
    pub edges: Vec<String>,
    pub subdivisions: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meshing: Option<MeshingSettings>,
    /// Two cubic control points per named edge; absent entries are straight.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub curves: BTreeMap<String, [DVec2; 2]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holes: Vec<super::domain::Hole>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<super::domain::InternalLine>,
    /// Required length of each named boundary, keyed by the stable boundary
    /// identifier, in metres. A target is a 2D specification to compare against;
    /// it is never enforced while loading a document and never touches the 3D
    /// side. Empty maps serialise to nothing, so historical files are unchanged.
    #[serde(
        default,
        deserialize_with = "deserialize_target_lengths",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub target_lengths: BTreeMap<String, f64>,
    /// Per-boundary seam allowance in metres, keyed by the stable boundary id.
    /// Draft data only: the cutting contour is derived on demand and never enters
    /// the mesh, the masses or the solver. Empty maps serialise to nothing.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub seam_allowances: BTreeMap<String, f64>,
    /// Notches keyed by the stable boundary id, each with a position along the
    /// sampled arclength. Draft data only, like `seam_allowances`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub notches: BTreeMap<String, Vec<Notch>>,
    /// Per-corner seam-allowance finish keyed by the outgoing boundary edge id.
    /// Absent entries use [`CornerTreatment::Miter`]; empty maps serialize to nothing.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub corner_treatments: BTreeMap<String, CornerTreatment>,
}
/// Tolerant reader for stored targets. A hand-edited file can hold `null` (what a
/// non-finite float serialises to) or another unusable value. Those become `NaN`
/// so `target_length` ignores them and `target_diagnostics` reports them, instead
/// of failing the whole document load.
fn deserialize_target_lengths<'de, D>(deserializer: D) -> Result<BTreeMap<String, f64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    #[allow(dead_code)]
    enum Raw {
        Number(f64),
        Text(String),
        Bool(bool),
        List(Vec<Raw>),
        Map(BTreeMap<String, Raw>),
        Null,
    }
    Ok(BTreeMap::<String, Raw>::deserialize(deserializer)?
        .into_iter()
        .map(|(edge, raw)| {
            (
                edge,
                match raw {
                    Raw::Number(value) => value,
                    _ => f64::NAN,
                },
            )
        })
        .collect())
}
pub struct MeshedPolygon {
    pub mesh: Mesh,
    pub boundaries: BTreeMap<String, Vec<usize>>,
}
fn cross(a: DVec2, b: DVec2, c: DVec2) -> f64 {
    (b - a).perp_dot(c - a)
}
fn intersects(a: DVec2, b: DVec2, c: DVec2, d: DVec2) -> bool {
    let eps = 1e-12;
    if a.min(b).x > c.max(d).x + eps
        || c.min(d).x > a.max(b).x + eps
        || a.min(b).y > c.max(d).y + eps
        || c.min(d).y > a.max(b).y + eps
    {
        return false;
    }
    cross(a, b, c) * cross(a, b, d) <= eps * eps && cross(c, d, a) * cross(c, d, b) <= eps * eps
}
impl PolygonPattern {
    /// Structural outer-contour preconditions shared by `build` and by the
    /// public marking helpers. A hand-edited polygon can reach
    /// `cutting_contour`, `named_boundary` or `closed_boundary` without ever
    /// compiling, so those entrypoints must reject a mismatched point/edge list
    /// here rather than index it.
    pub(crate) fn validate_outer_structure(&self) -> Result<(), String> {
        let n = self.points.len();
        if !(3..=4096).contains(&n)
            || self.edges.len() != n
            || self.points.iter().any(|p| !p.is_finite())
        {
            return Err(
                "Polygon outline requires 3..=4096 finite points and one edge name per point"
                    .into(),
            );
        }
        Ok(())
    }

    pub fn edge_points(&self, i: usize) -> Result<Vec<DVec2>, String> {
        if !(3..=4096).contains(&self.points.len()) || self.edges.len() != self.points.len() {
            return Err(
                "Polygon outline requires 3..=4096 points and one edge name per point".into(),
            );
        }
        let a = *self
            .points
            .get(i)
            .ok_or_else(|| format!("Boundary edge {i} is outside the outline"))?;
        let b = self.points[(i + 1) % self.points.len()];
        let name = self
            .edges
            .get(i)
            .ok_or_else(|| format!("Boundary edge {i} has no name"))?;
        if let Some([c, d]) = self.curves.get(name) {
            super::curves::flatten([a, *c, *d, b], super::curves::FLATNESS_M)
        } else {
            Ok(vec![a, b])
        }
    }
    pub fn meshing_settings(&self) -> MeshingSettings {
        self.meshing.clone().unwrap_or_else(|| MeshingSettings {
            target_edge_m: 0.1 / 2.0_f64.powi(self.subdivisions as i32),
            ..Default::default()
        })
    }
    /// Stored target for a named boundary, when it is a usable specification.
    /// Unknown boundaries, non-finite values and non-positive values are treated
    /// as "no target", so a hand-edited file cannot leak a bad number into a
    /// readout or into geometry.
    pub fn target_length(&self, edge: &str) -> Option<f64> {
        if !self.edges.iter().any(|name| name == edge) {
            return None;
        }
        self.target_lengths
            .get(edge)
            .copied()
            .filter(|value| value.is_finite() && *value > 0.)
    }
    /// Reports every stored target that is not a usable specification: an
    /// unknown boundary, a non-finite value or a non-positive value. Readouts
    /// treat those entries as absent instead of trusting them.
    pub fn target_diagnostics(&self) -> Vec<String> {
        self.target_lengths
            .iter()
            .filter(|(edge, value)| {
                !self.edges.iter().any(|name| name == *edge) || !value.is_finite() || **value <= 0.
            })
            .map(|(edge, value)| format!("Ignored target length for boundary {edge}: {value}"))
            .collect()
    }
}
#[derive(Clone)]
pub(crate) struct PreparedPolygon {
    pub(crate) points: Vec<DVec2>,
    pub(crate) segments: Vec<String>,
    pub(crate) owners: Vec<usize>,
    pub(crate) edge_polylines: BTreeMap<String, Vec<DVec2>>,
    pub(crate) edge_subseg_ranges: BTreeMap<String, (usize, usize)>,
    pub(crate) settings: MeshingSettings,
}

impl PreparedPolygon {
    fn assemble(
        polygon: &PolygonPattern,
        edge_polylines: BTreeMap<String, Vec<DVec2>>,
        settings: MeshingSettings,
    ) -> Result<Self, String> {
        let mut points = vec![];
        let mut segments = vec![];
        let mut owners = vec![];
        let mut edge_subseg_ranges = BTreeMap::new();
        for (i, name) in polygon.edges.iter().enumerate() {
            let samples = edge_polylines
                .get(name)
                .ok_or_else(|| format!("Missing polyline for boundary edge {name}"))?;
            if samples.len() < 2 || samples.iter().any(|p| !p.is_finite()) {
                return Err(format!("Invalid polyline samples for boundary edge {name}"));
            }
            let start = points.len();
            for (j, p) in samples[..samples.len() - 1].iter().enumerate() {
                points.push(*p);
                segments.push(format!("@part_{i}_{j}"));
                owners.push(i);
            }
            let end = points.len();
            edge_subseg_ranges.insert(name.clone(), (start, end));
            if points.len() > 4096 {
                return Err("Contour subdivision budget exceeded".into());
            }
        }
        let n = points.len();
        let mut area = 0.0;
        for i in 0..n {
            let (a, b) = (points[i], points[(i + 1) % n]);
            area += a.perp_dot(b) * 0.5;
            if a.distance(b) < 1e-6 {
                return Err("Zero-length polygon edge".into());
            }
            for j in i + 1..n {
                if j == i + 1 || (i == 0 && j == n - 1) {
                    continue;
                }
                if intersects(a, b, points[j], points[(j + 1) % n]) {
                    return Err("Self-intersecting polygon".into());
                }
            }
        }
        if area <= 1e-8 {
            return Err("Polygon must have positive signed area in (u,v)".into());
        }
        super::domain::validate(polygon, &points)?;
        Ok(Self {
            points,
            segments,
            owners,
            edge_polylines,
            edge_subseg_ranges,
            settings,
        })
    }

    pub(crate) fn with_edge_polylines(
        &self,
        polygon: &PolygonPattern,
        overrides: &BTreeMap<String, Vec<DVec2>>,
    ) -> Result<PreparedPolygon, String> {
        let mut edge_polylines = BTreeMap::new();
        for name in &polygon.edges {
            let samples = overrides
                .get(name)
                .unwrap_or_else(|| &self.edge_polylines[name])
                .clone();
            edge_polylines.insert(name.clone(), samples);
        }
        Self::assemble(polygon, edge_polylines, self.settings.clone())
    }

    pub(crate) fn edge_chain_from_base(
        &self,
        edge_name: &str,
        base_boundaries: &BTreeMap<String, Vec<usize>>,
    ) -> Result<Vec<usize>, String> {
        let &(start, end) = self
            .edge_subseg_ranges
            .get(edge_name)
            .ok_or_else(|| format!("Unknown polygon boundary {edge_name}"))?;
        let mut chain = Vec::new();
        for seg in &self.segments[start..end] {
            let ids = base_boundaries
                .get(seg)
                .ok_or_else(|| format!("Missing contour segment {seg}"))?;
            if chain.is_empty() {
                chain.extend_from_slice(ids);
            } else {
                if chain.last() != ids.first() {
                    return Err("Disconnected curved boundary".into());
                }
                chain.extend_from_slice(&ids[1..]);
            }
        }
        Ok(chain)
    }

    pub(crate) fn triangulate_base(
        &self,
        polygon: &PolygonPattern,
        edge_stations: &BTreeMap<String, Vec<f64>>,
    ) -> Result<meshing::BaseTriangulation, String> {
        let mut seg_stations = vec![Vec::new(); self.segments.len()];
        let mut any_stations = false;
        for (edge_name, stations) in edge_stations {
            let Some(&(start, end)) = self.edge_subseg_ranges.get(edge_name) else {
                continue;
            };
            let Some(polyline) = self.edge_polylines.get(edge_name) else {
                continue;
            };
            let m = polyline.len().saturating_sub(1);
            if m == 0 || m != end - start {
                continue;
            }
            let mut cum = Vec::with_capacity(polyline.len());
            cum.push(0.0);
            for w in polyline.windows(2) {
                cum.push(*cum.last().unwrap() + w[0].distance(w[1]));
            }
            let total = *cum.last().unwrap();
            if total <= 1e-12 {
                continue;
            }
            for &s in stations {
                if !s.is_finite() || s <= 1e-7 || s >= 1.0 - 1e-7 {
                    continue;
                }
                let target = s * total;
                let j = cum
                    .partition_point(|d| *d <= target)
                    .saturating_sub(1)
                    .min(m - 1);
                let span = cum[j + 1] - cum[j];
                if span <= 1e-12 {
                    continue;
                }
                let local_t = (target - cum[j]) / span;
                if local_t > 1e-7 && local_t < 1.0 - 1e-7 {
                    seg_stations[start + j].push(local_t);
                    any_stations = true;
                }
            }
        }
        meshing::triangulate_base_with_stations(
            &self.points,
            &self.segments,
            &polygon.holes,
            &polygon.lines,
            &self.settings,
            any_stations.then_some(&seg_stations),
        )
    }

    pub(crate) fn finish(
        &self,
        polygon: &PolygonPattern,
        base: meshing::BaseTriangulation,
        m: &Material,
    ) -> Result<MeshedPolygon, String> {
        let meshing::TriangulatedContour {
            uv,
            faces,
            boundaries: parts,
        } = base.finish()?;
        let mut boundaries = BTreeMap::<String, Vec<usize>>::new();
        for (part, owner) in self.segments.iter().zip(&self.owners) {
            let chain = boundaries.entry(polygon.edges[*owner].clone()).or_default();
            let ids = &parts[part];
            if chain.is_empty() {
                chain.extend_from_slice(ids);
            } else {
                if chain.last() != ids.first() {
                    return Err("Disconnected curved boundary".into());
                }
                chain.extend_from_slice(&ids[1..]);
            }
        }
        for hole in &polygon.holes {
            for name in &hole.edges {
                boundaries.insert(name.clone(), parts[name].clone());
            }
        }
        for line in &polygon.lines {
            boundaries.insert(line.id.clone(), parts[&line.id].clone());
        }
        let count = uv.len();
        let mut mesh = Mesh {
            uv,
            triangles: vec![],
            hinges: vec![],
            rest_area: vec![0.0; count],
            masses: vec![0.0; count],
            pins: vec![None; count],
        };
        let mut edges = BTreeMap::<(usize, usize), (usize, f64)>::new();
        for vertices in faces {
            let rest = vertices.map(|i| mesh.uv[i]);
            let dm = DMat2::from_cols(rest[1] - rest[0], rest[2] - rest[0]);
            let area = dm.determinant() * 0.5;
            if area <= 1e-14 {
                return Err("Degenerate polygon triangle".into());
            }
            for i in vertices {
                mesh.rest_area[i] += area / 3.0;
            }
            let [a, b, c] = vertices;
            for (a, b, c) in [(a, b, c), (b, c, a), (c, a, b)] {
                let key = (a.min(b), a.max(b));
                if let Some((d, other_area)) = edges.remove(&key) {
                    let e = mesh.uv[b] - mesh.uv[a];
                    mesh.hinges.push(Hinge {
                        vertices: [a, b, c, d],
                        weight: 3.0 * e.length_squared() / (area + other_area),
                        across: DVec2::new(-e.y, e.x).normalize(),
                        material: 0,
                        rest_angle: 0.,
                    });
                } else {
                    edges.insert(key, (c, area));
                }
            }
            mesh.triangles.push(Triangle {
                vertices,
                rest,
                inv_dm: dm.inverse(),
                area,
                material: 0,
            });
        }
        for i in 0..count {
            mesh.masses[i] = mesh.rest_area[i] * m.density;
        }
        Ok(MeshedPolygon { mesh, boundaries })
    }
}

impl PolygonPattern {
    pub(crate) fn prepare(&self) -> Result<PreparedPolygon, String> {
        let n = self.points.len();
        if !(3..=4096).contains(&n)
            || self.edges.len() != n
            || self.subdivisions > 4
            || self.points.iter().any(|p| !p.is_finite())
        {
            return Err(
                "Polygon requires 3..4096 points, one edge name per point and 0..4 subdivisions"
                    .into(),
            );
        }
        let mut names = BTreeSet::new();
        for name in &self.edges {
            if name.is_empty()
                || name.len() > 80
                || !name
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
                || !names.insert(name)
            {
                return Err("Invalid/duplicate polygon edge name".into());
            }
        }
        if self
            .curves
            .iter()
            .any(|(name, points)| !names.contains(name) || points.iter().any(|p| !p.is_finite()))
        {
            return Err("Invalid Bézier edge name or control point".into());
        }
        self.validate_markings()?;
        let mut edge_polylines = BTreeMap::new();
        for i in 0..n {
            let samples = self.edge_points(i)?;
            edge_polylines.insert(self.edges[i].clone(), samples);
        }
        let settings = self.meshing_settings();
        settings.validate()?;
        PreparedPolygon::assemble(self, edge_polylines, settings)
    }

    pub fn build(&self, m: &Material) -> Result<MeshedPolygon, String> {
        m.validate()?;
        let prepared = self.prepare()?;
        let base = prepared.triangulate_base(self, &BTreeMap::new())?;
        prepared.finish(self, base, m)
    }
}
