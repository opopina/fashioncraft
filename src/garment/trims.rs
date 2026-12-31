//! Nonphysical garment construction metadata in panel-local metres.
use glam::DVec2;
use serde::{Deserialize, Serialize};

/// A stable document identity and its owning panel. Paths contain material
/// coordinates rather than mesh vertices or transient boundary indices.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trim {
    pub id: String,
    pub panel_id: String,
    pub kind: TrimKind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum TrimKind {
    Button {
        center_m: DVec2,
        diameter_m: f64,
    },
    Buttonhole {
        start_m: DVec2,
        end_m: DVec2,
        width_m: f64,
    },
    Zipper {
        path_m: Vec<DVec2>,
        width_m: f64,
    },
    Topstitch {
        path_m: Vec<DVec2>,
        rows: u8,
        spacing_m: f64,
    },
    /// A round cord along a seam or an edge, drawn as a tube on the cloth's front face.
    Piping {
        path_m: Vec<DVec2>,
        diameter_m: f64,
    },
    /// A frayed cut edge: loose threads hanging off the cloth along `path_m` (a path just
    /// inside the edge), `length_m` long at most and `density_per_m` threads per metre of
    /// edge. Looks only: drawn in the 3D view, not simulated and not exported.
    Fray {
        path_m: Vec<DVec2>,
        length_m: f64,
        density_per_m: f64,
    },
    /// A rigid 3D object fixed on the cloth (a buckle, a badge, a carved button) opened from a
    /// mesh file. Its mesh is kept in metres in its own frame: X along the piece's material u
    /// axis, Z out of the front face, centred across and with its back at Z = 0. The origin
    /// sits on the front face at `center_m`; `turn_degrees` turns it about the face normal and
    /// `scale` sizes it.
    Object {
        name: String,
        center_m: DVec2,
        #[serde(default)]
        turn_degrees: f64,
        #[serde(default = "unit_scale")]
        scale: f64,
        vertices: Vec<[f32; 3]>,
        triangles: Vec<[u32; 3]>,
    },
}

fn unit_scale() -> f64 {
    1.
}

/// Lengths of fray threads, metres.
pub const FRAY_LENGTH_M: std::ops::RangeInclusive<f64> = 0.001..=0.05;
/// Fray threads per metre of edge.
pub const FRAY_DENSITY_PER_M: std::ops::RangeInclusive<f64> = 20.0..=2000.0;
/// Most threads one fray draws.
pub const MAX_FRAY_THREADS: usize = 8000;
/// How far inside the cut edge a fray's path runs, metres: the threads start on the cloth.
pub const FRAY_INSET_M: f64 = 0.001;

/// Most triangles an object trim may have.
pub const MAX_OBJECT_TRIANGLES: usize = 100_000;
/// Largest size of an object trim, metres.
pub const MAX_OBJECT_SIZE_M: f64 = 2.;

/// The largest extent of a mesh's vertices.
fn extent(vertices: &[[f32; 3]]) -> f64 {
    let (lo, hi) = vertices.iter().fold(
        (
            glam::DVec3::splat(f64::INFINITY),
            glam::DVec3::splat(f64::NEG_INFINITY),
        ),
        |(lo, hi), v| {
            let v = glam::Vec3::from_array(*v).as_dvec3();
            (lo.min(v), hi.max(v))
        },
    );
    (hi - lo).max_element().max(0.)
}

/// An object trim made from a mesh file's triangles, centred at `center_m` of a piece.
///
/// The thinnest of the mesh's three axes becomes the one out of the cloth (the axes turn
/// cyclically, so the object is not mirrored). The unit is guessed from its size, since mesh
/// files rarely say: larger than 30 units is millimetres, larger than 1 centimetres, otherwise
/// metres. The mesh is centred across and its back laid at Z = 0.
pub fn object_from_mesh(
    name: &str,
    mesh: &crate::avatar::SurfaceMesh,
    center_m: DVec2,
) -> Result<TrimKind, String> {
    use glam::DVec3;
    if mesh.triangles.is_empty() || mesh.triangles.len() > MAX_OBJECT_TRIANGLES {
        return Err(format!(
            "A trim object needs 1 to {MAX_OBJECT_TRIANGLES} triangles; this one has {}",
            mesh.triangles.len()
        ));
    }
    let (lo, hi) = mesh.vertices.iter().fold(
        (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY)),
        |(lo, hi), v| (lo.min(*v), hi.max(*v)),
    );
    let size = hi - lo;
    if !size.is_finite() || size.max_element() <= 0. {
        return Err("The trim object has no size".into());
    }
    let unit = if size.max_element() > 30. {
        0.001
    } else if size.max_element() > 1. {
        0.01
    } else {
        1.
    };
    // Turn the axes so the thinnest points out of the cloth.
    let thin = (0..3)
        .min_by(|a, b| size[*a].total_cmp(&size[*b]))
        .unwrap_or(2);
    let turn = |v: DVec3| match thin {
        0 => DVec3::new(v.y, v.z, v.x),
        1 => DVec3::new(v.z, v.x, v.y),
        _ => v,
    };
    let (lo, hi) = (turn(lo), turn(hi));
    let origin = DVec3::new(0.5 * (lo.x + hi.x), 0.5 * (lo.y + hi.y), lo.z);
    let vertices: Vec<[f32; 3]> = mesh
        .vertices
        .iter()
        .map(|v| ((turn(*v) - origin) * unit).as_vec3().to_array())
        .collect();
    let triangles = mesh.triangles.iter().map(|t| t.map(|i| i as u32)).collect();
    let kind = TrimKind::Object {
        name: name.chars().take(120).collect(),
        center_m,
        turn_degrees: 0.,
        scale: 1.,
        vertices,
        triangles,
    };
    Trim {
        id: "trim".into(),
        panel_id: "panel".into(),
        kind: kind.clone(),
    }
    .validate()?;
    Ok(kind)
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 80
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn point(p: DVec2) -> bool {
    p.is_finite() && p.abs().max_element() <= 1e6
}
fn size(v: f64) -> bool {
    v.is_finite() && (1e-6..=1e3).contains(&v)
}
fn path(points: &[DVec2]) -> bool {
    (2..=1024).contains(&points.len())
        && points.iter().copied().all(point)
        && points.windows(2).all(|p| p[0].distance(p[1]) >= 1e-6)
}

impl Trim {
    /// Checks representation only; document validation resolves the panel ID.
    pub fn validate(&self) -> Result<(), String> {
        if !valid_id(&self.id) || !valid_id(&self.panel_id) {
            return Err(
                "Trim and panel IDs must use 1–80 ASCII letters, digits, '_' or '-'".into(),
            );
        }
        let valid = match &self.kind {
            TrimKind::Button {
                center_m,
                diameter_m,
            } => point(*center_m) && size(*diameter_m),
            TrimKind::Buttonhole {
                start_m,
                end_m,
                width_m,
            } => path(&[*start_m, *end_m]) && size(*width_m),
            TrimKind::Zipper { path_m, width_m } => path(path_m) && size(*width_m),
            TrimKind::Topstitch {
                path_m,
                rows,
                spacing_m,
            } => path(path_m) && (1..=8).contains(rows) && size(*spacing_m),
            TrimKind::Piping { path_m, diameter_m } => path(path_m) && size(*diameter_m),
            TrimKind::Fray {
                path_m,
                length_m,
                density_per_m,
            } => {
                path(path_m)
                    && FRAY_LENGTH_M.contains(length_m)
                    && FRAY_DENSITY_PER_M.contains(density_per_m)
            }
            TrimKind::Object {
                name,
                center_m,
                turn_degrees,
                scale,
                vertices,
                triangles,
            } => {
                name.chars().count() <= 120
                    && point(*center_m)
                    && turn_degrees.is_finite()
                    && (0.01..=100.).contains(scale)
                    && (3..=3 * MAX_OBJECT_TRIANGLES).contains(&vertices.len())
                    && (1..=MAX_OBJECT_TRIANGLES).contains(&triangles.len())
                    && vertices.iter().flatten().all(|v| v.is_finite())
                    && triangles
                        .iter()
                        .flatten()
                        .all(|i| (*i as usize) < vertices.len())
                    && extent(vertices) * scale <= MAX_OBJECT_SIZE_M
            }
        };
        if !valid {
            return Err("Invalid trim geometry or dimensions".into());
        }
        Ok(())
    }
}

/// One coloured triangle of a trim's 3D look, linear RGB.
#[derive(Clone, Debug, PartialEq)]
pub struct TrimTriangle {
    pub points: [glam::DVec3; 3],
    pub color: [f32; 3],
}

/// How far trims sit off the cloth's front face, so they draw over it, metres.
pub const TRIM_LIFT_M: f64 = 0.0015;
const BUTTON_COLOR: [f32; 3] = [0.72, 0.66, 0.55];
const HOLE_COLOR: [f32; 3] = [0.12, 0.11, 0.1];
const THREAD_COLOR: [f32; 3] = [0.92, 0.84, 0.62];
const TAPE_COLOR: [f32; 3] = [0.05, 0.05, 0.06];
const TEETH_COLOR: [f32; 3] = [0.62, 0.62, 0.64];
const PIPING_COLOR: [f32; 3] = [0.08, 0.1, 0.2];
/// A brushed-brass look for object trims.
const OBJECT_COLOR: [f32; 3] = [0.7, 0.58, 0.34];
/// Sides of a piping tube's cross-section.
const PIPING_SIDES: usize = 8;

/// A point of the cloth at material coordinates `uv` of `panel`, now: where it is and the
/// unit normal of the front face there (away from the faces' winding normal).
pub(crate) fn surface_point(
    garment: &super::CompiledGarment,
    x: &[glam::DVec3],
    panel: &str,
    uv: DVec2,
) -> Option<(glam::DVec3, glam::DVec3)> {
    let terms = garment.material_point(panel, uv)?;
    let p: glam::DVec3 = terms.iter().map(|(v, w)| x[*v] * *w).sum();
    let vertices: Vec<usize> = terms.iter().map(|(v, _)| *v).collect();
    let t = garment
        .mesh
        .triangles
        .iter()
        .find(|t| vertices.iter().all(|v| t.vertices.contains(v)))?;
    let [a, b, c] = t.vertices.map(|i| x[i]);
    let n = (b - a).cross(c - a).normalize_or_zero();
    (n != glam::DVec3::ZERO).then_some((p, -n))
}

/// Like `surface_point`, with the direction of the piece's material u axis on the cloth there,
/// at right angles to the normal.
fn surface_frame(
    garment: &super::CompiledGarment,
    x: &[glam::DVec3],
    panel: &str,
    uv: DVec2,
) -> Option<(glam::DVec3, glam::DVec3, glam::DVec3)> {
    let (p, n) = surface_point(garment, x, panel, uv)?;
    let terms = garment.material_point(panel, uv)?;
    let vertices: Vec<usize> = terms.iter().map(|(v, _)| *v).collect();
    let t = garment
        .mesh
        .triangles
        .iter()
        .find(|t| vertices.iter().all(|v| t.vertices.contains(v)))?;
    let [a, b, c] = t.vertices;
    let m = glam::DMat2::from_cols(
        garment.mesh.uv[b] - garment.mesh.uv[a],
        garment.mesh.uv[c] - garment.mesh.uv[a],
    );
    let along = if m.determinant().abs() > 1e-18 {
        let k = m.inverse().col(0);
        (x[b] - x[a]) * k.x + (x[c] - x[a]) * k.y
    } else {
        glam::DVec3::ZERO
    };
    let along = (along - n * along.dot(n)).normalize_or_zero();
    let along = if along == glam::DVec3::ZERO {
        n.any_orthonormal_vector()
    } else {
        along
    };
    Some((p, n, along))
}

/// What the zippers on seams draw, as trims of the pieces they lie on: a tape with teeth along
/// each side of the seam (half the zipper's width each, so a closed zipper shows one tape) and
/// the slider where the closed share ends, along the seam's first side.
pub fn zipper_trims(template: &super::GarmentTemplate) -> Vec<Trim> {
    // The material path of one sewn boundary interval, walked in its seam direction.
    let path_of = |r: &super::seam::BoundaryRef| -> Option<Vec<DVec2>> {
        let polygon = template
            .panels
            .iter()
            .find(|p| p.id == r.panel)?
            .polygon
            .as_ref()?;
        let points = polygon.named_boundary(r.edge.as_deref()?)?;
        let mut path = sub_path(&points, r.range[0], r.range[1]);
        if r.reversed {
            path.reverse();
        }
        (path.len() >= 2).then_some(path)
    };
    let mut out = vec![];
    for (seam, zipper) in &template.seam_zippers {
        let Some(spec) = template.seams.iter().find(|s| &s.id == seam) else {
            continue;
        };
        let mut first_side = vec![];
        for (side, refs) in [("a", spec.side(false)), ("b", spec.side(true))] {
            for (k, r) in refs.enumerate() {
                let Some(path) = path_of(r) else {
                    continue;
                };
                out.push(Trim {
                    id: format!("zipper-{seam}-{side}{k}"),
                    panel_id: r.panel.clone(),
                    kind: TrimKind::Zipper {
                        path_m: path.clone(),
                        width_m: 0.5 * zipper.width_m,
                    },
                });
                if side == "a" {
                    first_side.push((r.panel.clone(), path));
                }
            }
        }
        // The slider sits where the closed share ends along the first side.
        let total: f64 = first_side.iter().map(|(_, p)| length(p)).sum();
        let mut left = zipper.closed * total;
        for (panel, path) in &first_side {
            let here = length(path);
            if left <= here + 1e-12 {
                if let Some(centre) = point_at(path, left) {
                    out.push(Trim {
                        id: format!("zipper-{seam}-slider"),
                        panel_id: panel.clone(),
                        kind: TrimKind::Button {
                            center_m: centre,
                            diameter_m: 1.4 * zipper.width_m,
                        },
                    });
                }
                break;
            }
            left -= here;
        }
    }
    out
}

fn length(path: &[DVec2]) -> f64 {
    path.windows(2).map(|w| w[0].distance(w[1])).sum()
}

/// The point `at` metres along `path`.
fn point_at(path: &[DVec2], at: f64) -> Option<DVec2> {
    let mut left = at.max(0.);
    for w in path.windows(2) {
        let d = w[0].distance(w[1]);
        if left <= d {
            return Some(w[0].lerp(w[1], if d > 0. { left / d } else { 0. }));
        }
        left -= d;
    }
    path.last().copied()
}

/// The part of `path` between the shares `from` and `to` of its length.
fn sub_path(path: &[DVec2], from: f64, to: f64) -> Vec<DVec2> {
    let total = length(path);
    let (a, b) = (from * total, to * total);
    let mut out = vec![];
    if let Some(p) = point_at(path, a) {
        out.push(p);
    }
    let mut walked = 0.;
    for w in path.windows(2) {
        walked += w[0].distance(w[1]);
        if walked > a + 1e-12 && walked < b - 1e-12 {
            out.push(w[1]);
        }
    }
    if let Some(p) = point_at(path, b) {
        out.push(p);
    }
    out.dedup_by(|p, q| p.distance(*q) < 1e-9);
    out
}

/// The 3D look of `trims` on the cloth at positions `x`: button discs with their holes,
/// stitched buttonholes, zipper tape and teeth, and topstitch dashes, all lying on the front
/// face. Trims on pieces that are not in `garment` are skipped.
pub fn trim_triangles(
    trims: &[Trim],
    garment: &super::CompiledGarment,
    x: &[glam::DVec3],
) -> Vec<TrimTriangle> {
    use glam::DVec3;
    let mut out = vec![];
    let mut tri = |points: [DVec3; 3], color: [f32; 3]| out.push(TrimTriangle { points, color });
    // A flat disc of `radius` facing along `n` at `centre`.
    let disc = |tri: &mut dyn FnMut([DVec3; 3], [f32; 3]),
                centre: DVec3,
                n: DVec3,
                radius: f64,
                color: [f32; 3]| {
        let u = n.any_orthonormal_vector();
        let v = n.cross(u);
        let k = 16;
        for i in 0..k {
            let (a0, a1) = (
                std::f64::consts::TAU * i as f64 / k as f64,
                std::f64::consts::TAU * (i + 1) as f64 / k as f64,
            );
            let p0 = centre + (u * a0.cos() + v * a0.sin()) * radius;
            let p1 = centre + (u * a1.cos() + v * a1.sin()) * radius;
            tri([centre, p0, p1], color);
        }
    };
    // A flat band of `width` from `a` to `b`, lying on the surface with normal `n`.
    let band = |tri: &mut dyn FnMut([DVec3; 3], [f32; 3]),
                a: DVec3,
                b: DVec3,
                n: DVec3,
                width: f64,
                color: [f32; 3]| {
        let side = (b - a).cross(n).normalize_or_zero() * (0.5 * width);
        tri([a - side, a + side, b + side], color);
        tri([a - side, b + side, b - side], color);
    };
    // Points along a material polyline, every `step` metres, with their surface normals.
    let walk = |panel: &str, path: &[DVec2], step: f64| {
        let mut samples = vec![];
        for w in path.windows(2) {
            let n = ((w[1] - w[0]).length() / step).ceil().max(1.) as usize;
            for k in 0..n {
                let uv = w[0].lerp(w[1], k as f64 / n as f64);
                if let Some(s) = surface_point(garment, x, panel, uv) {
                    samples.push(s);
                }
            }
        }
        if let Some(s) = path
            .last()
            .and_then(|p| surface_point(garment, x, panel, *p))
        {
            samples.push(s);
        }
        samples
    };
    let buttonholes: std::collections::HashMap<&str, (&str, DVec2, DVec2)> = trims
        .iter()
        .filter_map(|t| match &t.kind {
            TrimKind::Buttonhole { start_m, end_m, .. } => {
                Some((t.id.as_str(), (t.panel_id.as_str(), *start_m, *end_m)))
            }
            _ => None,
        })
        .collect();
    let fastened_holes: std::collections::HashSet<&str> = garment
        .seams
        .iter()
        .filter_map(|s| {
            s.id.strip_prefix("tack:")
                .and_then(|id| id.strip_prefix(super::template::FASTEN_PREFIX))
                .and_then(|rest| rest.split(':').nth(1))
        })
        .collect();
    let fastened_target = |button_id: &str| -> Option<(&str, DVec2)> {
        for s in &garment.seams {
            let Some(rest) =
                s.id.strip_prefix("tack:")
                    .and_then(|id| id.strip_prefix(super::template::FASTEN_PREFIX))
            else {
                continue;
            };
            let mut parts = rest.split(':');
            let (Some(btn), Some(hole)) = (parts.next(), parts.next()) else {
                continue;
            };
            if btn == button_id
                && let Some(&(h_panel, a, b)) = buttonholes.get(hole)
            {
                return Some((h_panel, (a + b) * 0.5));
            }
        }
        None
    };
    let mut frayed = vec![];
    for trim in trims {
        if !garment.panels.iter().any(|r| r.id == trim.panel_id) {
            continue;
        }
        let panel = trim.panel_id.as_str();
        match &trim.kind {
            TrimKind::Button {
                center_m,
                diameter_m,
            } => {
                let Some((mut p, mut n)) = surface_point(garment, x, panel, *center_m) else {
                    continue;
                };
                let (mut anchor_panel, mut anchor_uv) = (panel, *center_m);
                let mut lift = TRIM_LIFT_M + 0.0020;
                // Only project an inner-layer fastened button outward onto its overlying outer
                // buttonhole panel face (never pull an outer-layer button backward onto an
                // underlying buttonhole).
                if let Some((h_panel, h_uv)) = fastened_target(&trim.id)
                    && let Some((hp, mut hn)) = surface_point(garment, x, h_panel, h_uv)
                    && (hp - p).dot(n) > 0.0002
                    && hp.distance(p) < 0.06
                {
                    if hn.dot(n) < 0. {
                        hn = -hn;
                    }
                    anchor_panel = h_panel;
                    anchor_uv = h_uv;
                    p = hp;
                    n = hn;
                    lift = TRIM_LIFT_M + 0.0020;
                }
                let r = 0.5 * diameter_m;
                let mut crown = 0.0_f64;
                for ring_scale in [0.55, 1.05] {
                    let sr = r * ring_scale;
                    for i in 0..8 {
                        let th = std::f64::consts::TAU * i as f64 / 8.;
                        let off = DVec2::new(sr * th.cos(), sr * th.sin());
                        if let Some((sp, _)) =
                            surface_point(garment, x, anchor_panel, anchor_uv + off)
                            && sp.distance(p) <= r * 1.45
                        {
                            crown = crown.max((sp - p).dot(n));
                        }
                    }
                }
                crown = crown.clamp(0.0, 0.010);
                let top = p + n * (crown + lift);
                let bottom = top - n * 0.0010;
                disc(&mut tri, top, n, r, BUTTON_COLOR);
                disc(&mut tri, bottom, -n, r, BUTTON_COLOR);
                let u0 = n.any_orthonormal_vector() * r;
                let v0 = n.cross(u0);
                let rim_color = BUTTON_COLOR.map(|c| c * 0.78);
                for i in 0..16 {
                    let (a0, a1) = (
                        std::f64::consts::TAU * i as f64 / 16.,
                        std::f64::consts::TAU * (i + 1) as f64 / 16.,
                    );
                    let d0 = u0 * a0.cos() + v0 * a0.sin();
                    let d1 = u0 * a1.cos() + v0 * a1.sin();
                    tri([top + d0, bottom + d0, bottom + d1], rim_color);
                    tri([top + d0, bottom + d1, top + d1], rim_color);
                }
                // Four holes, a little above the face so they draw on it.
                let u = n.any_orthonormal_vector() * (0.15 * diameter_m);
                let v = n.cross(u);
                for h in [u, -u, v, -v] {
                    disc(
                        &mut tri,
                        top + h + n * 1e-4,
                        n,
                        0.06 * diameter_m,
                        HOLE_COLOR,
                    );
                }
            }
            TrimKind::Buttonhole {
                start_m,
                end_m,
                width_m,
            } => {
                // Fastened buttonholes stay concealed beneath the button disc (keeping only a
                // short central thread shank inside 22% of the slit span so stitched lips never
                // poke out sideways past the button rim).
                let (uv_a, uv_b) = if fastened_holes.contains(trim.id.as_str()) {
                    let mid = (*start_m + *end_m) * 0.5;
                    let half_vec = (*end_m - *start_m) * 0.11;
                    (mid - half_vec, mid + half_vec)
                } else {
                    (*start_m, *end_m)
                };
                let (Some((a, na)), Some((b, nb))) = (
                    surface_point(garment, x, panel, uv_a),
                    surface_point(garment, x, panel, uv_b),
                ) else {
                    continue;
                };
                let n = (na + nb).normalize_or_zero();
                let lift = n * TRIM_LIFT_M;
                let side = (b - a).cross(n).normalize_or_zero() * (0.5 * width_m);
                // Two stitched lips and the slit between them.
                band(
                    &mut tri,
                    a + lift + side,
                    b + lift + side,
                    n,
                    0.4 * width_m,
                    THREAD_COLOR,
                );
                band(
                    &mut tri,
                    a + lift - side,
                    b + lift - side,
                    n,
                    0.4 * width_m,
                    THREAD_COLOR,
                );
                band(&mut tri, a + lift, b + lift, n, 0.25 * width_m, HOLE_COLOR);
            }
            TrimKind::Zipper { path_m, width_m } => {
                let points = walk(panel, path_m, 0.002);
                for (k, w) in points.windows(2).enumerate() {
                    let n = (w[0].1 + w[1].1).normalize_or_zero();
                    let (a, b) = (w[0].0 + n * TRIM_LIFT_M, w[1].0 + n * TRIM_LIFT_M);
                    band(&mut tri, a, b, n, *width_m, TAPE_COLOR);
                    // Teeth alternate from each side across the middle of the tape.
                    let side = (b - a).cross(n).normalize_or_zero() * (0.25 * width_m);
                    let mid =
                        (a + b) * 0.5 + n * 2e-4 + if k % 2 == 0 { side } else { -side } * 0.4;
                    let along = (b - a) * 0.35;
                    band(
                        &mut tri,
                        mid - along,
                        mid + along,
                        n,
                        0.55 * width_m,
                        TEETH_COLOR,
                    );
                }
            }
            TrimKind::Piping { path_m, diameter_m } => {
                let r = 0.5 * diameter_m;
                let points = walk(panel, path_m, 0.003);
                // One ring of the tube around each sample, its centre a radius off the cloth.
                let rings: Vec<Vec<DVec3>> = (0..points.len())
                    .map(|k| {
                        let (p, n) = points[k];
                        let (prev, next) = (
                            points[k.saturating_sub(1)].0,
                            points[(k + 1).min(points.len() - 1)].0,
                        );
                        let t = (next - prev).normalize_or_zero();
                        let u = (n - t * n.dot(t)).normalize_or_zero();
                        let v = t.cross(u);
                        let centre = p + n * (r + TRIM_LIFT_M);
                        (0..PIPING_SIDES)
                            .map(|i| {
                                let a = std::f64::consts::TAU * i as f64 / PIPING_SIDES as f64;
                                centre + (u * a.cos() + v * a.sin()) * r
                            })
                            .collect()
                    })
                    .collect();
                for w in rings.windows(2) {
                    for i in 0..PIPING_SIDES {
                        let j = (i + 1) % PIPING_SIDES;
                        tri([w[0][i], w[1][i], w[1][j]], PIPING_COLOR);
                        tri([w[0][i], w[1][j], w[0][j]], PIPING_COLOR);
                    }
                }
            }
            TrimKind::Object {
                center_m,
                turn_degrees,
                scale,
                vertices,
                triangles,
                ..
            } => {
                let Some((p, n, along)) = surface_frame(garment, x, panel, *center_m) else {
                    continue;
                };
                let (sin, cos) = turn_degrees.to_radians().sin_cos();
                let across = n.cross(along);
                let (u, v) = (along * cos + across * sin, across * cos - along * sin);
                let origin = p + n * TRIM_LIFT_M;
                let place = |k: u32| {
                    let [a, b, c] = vertices[k as usize].map(f64::from);
                    origin + (u * a + v * b + n * c) * *scale
                };
                for t in triangles {
                    tri(t.map(place), OBJECT_COLOR);
                }
            }
            TrimKind::Fray { .. } => frayed.push(trim),
            TrimKind::Topstitch {
                path_m,
                rows,
                spacing_m,
            } => {
                let points = walk(panel, path_m, 0.0025);
                for row in 0..*rows {
                    let offset = (row as f64 - (*rows as f64 - 1.) * 0.5) * spacing_m;
                    for (k, w) in points.windows(2).enumerate() {
                        // Dashes: every other step.
                        if k % 2 == 1 {
                            continue;
                        }
                        let n = (w[0].1 + w[1].1).normalize_or_zero();
                        let side = (w[1].0 - w[0].0).cross(n).normalize_or_zero() * offset;
                        let lift = n * TRIM_LIFT_M;
                        band(
                            &mut tri,
                            w[0].0 + lift + side,
                            w[1].0 + lift + side,
                            n,
                            0.0007,
                            THREAD_COLOR,
                        );
                    }
                }
            }
        }
    }
    for trim in frayed {
        out.extend(fray_triangles(trim, garment, x, FRAY_COLOR));
    }
    out
}

/// Colour of fray threads drawn without their fabric's colour, linear RGB.
pub const FRAY_COLOR: [f32; 3] = [0.8, 0.77, 0.7];

/// Finds where material points fall in one piece's mesh, for points that follow each other
/// along a path: it tries the triangle found last, then those around it, before all of them.
struct Finder<'a> {
    garment: &'a super::CompiledGarment,
    triangles: std::ops::Range<usize>,
    /// Triangles at each vertex of the piece.
    around: std::collections::HashMap<usize, Vec<usize>>,
    last: Option<usize>,
}

impl<'a> Finder<'a> {
    fn new(garment: &'a super::CompiledGarment, panel: &str) -> Option<Self> {
        let range = garment.panels.iter().find(|r| r.id == panel)?;
        let mut around: std::collections::HashMap<usize, Vec<usize>> = Default::default();
        for t in range.triangles.clone() {
            for v in garment.mesh.triangles[t].vertices {
                around.entry(v).or_default().push(t);
            }
        }
        Some(Self {
            garment,
            triangles: range.triangles.clone(),
            around,
            last: None,
        })
    }

    /// Barycentric weights of `uv` in triangle `t`, when it is not degenerate.
    fn weights(&self, t: usize, uv: DVec2) -> Option<[f64; 3]> {
        let [a, b, c] = self.garment.mesh.triangles[t]
            .vertices
            .map(|v| self.garment.mesh.uv[v]);
        let (e0, e1, e2) = (b - a, c - a, uv - a);
        let det = e0.perp_dot(e1);
        (det.abs() >= 1e-18).then(|| {
            let wb = e2.perp_dot(e1) / det;
            let wc = e0.perp_dot(e2) / det;
            [1. - wb - wc, wb, wc]
        })
    }

    /// The triangle holding `uv` (else the nearest), its barycentric weights clamped into
    /// that triangle, and whether `uv` lies on the cloth.
    fn find(&mut self, uv: DVec2) -> Option<([usize; 3], [f64; 3], bool)> {
        let score = |w: &[f64; 3]| w.iter().copied().fold(f64::INFINITY, f64::min);
        let near: Vec<usize> = self.last.map_or(vec![], |t| {
            std::iter::once(t)
                .chain(
                    self.garment.mesh.triangles[t]
                        .vertices
                        .iter()
                        .flat_map(|v| self.around[v].iter().copied()),
                )
                .collect()
        });
        let holding = near
            .into_iter()
            .find_map(|t| Some((t, self.weights(t, uv)?)).filter(|(_, w)| score(w) >= -1e-9));
        let (t, w, inside) = match holding {
            Some((t, w)) => (t, w, true),
            None => {
                let mut best: Option<(f64, usize, [f64; 3])> = None;
                for t in self.triangles.clone() {
                    let Some(w) = self.weights(t, uv) else {
                        continue;
                    };
                    let s = score(&w);
                    if best.as_ref().is_none_or(|(b, ..)| s > *b) {
                        best = Some((s, t, w));
                    }
                }
                let (s, t, w) = best?;
                (t, w, s >= -1e-9)
            }
        };
        self.last = Some(t);
        let w = w.map(|x| x.max(0.));
        let sum: f64 = w.iter().sum();
        Some((
            self.garment.mesh.triangles[t].vertices,
            w.map(|x| x / sum),
            inside,
        ))
    }
}

/// A number in [0, 1) that depends only on `seed`, `k` and `salt`.
fn noise(seed: u64, k: u64, salt: u64) -> f64 {
    let mut z =
        seed ^ k.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ salt.wrapping_mul(0xD1B5_4A32_D192_ED03);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 11) as f64 / (1u64 << 53) as f64
}

/// The loose threads of a fray trim (other trims give none) on the cloth at positions `x`:
/// each starts on the trim's path, just inside the cut edge, and runs out across the edge in
/// the cloth's surface, drooping a little and curling off the face. Their spacing, length and
/// direction vary from thread to thread, the same way every time for the same trim. Drawn in
/// `color`, each thread a little lighter or darker; each is two thin crossed ribbons, so it
/// shows from any side.
pub fn fray_triangles(
    trim: &Trim,
    garment: &super::CompiledGarment,
    x: &[glam::DVec3],
    color: [f32; 3],
) -> Vec<TrimTriangle> {
    use glam::DVec3;
    let TrimKind::Fray {
        path_m,
        length_m,
        density_per_m,
    } = &trim.kind
    else {
        return vec![];
    };
    let panel = trim.panel_id.as_str();
    let lengths: Vec<f64> = path_m.windows(2).map(|w| w[0].distance(w[1])).collect();
    let total: f64 = lengths.iter().sum();
    if path_m.len() < 2 || total <= 0. || x.len() != garment.mesh.uv.len() {
        return vec![];
    }
    let seed = trim.id.bytes().fold(0xCBF2_9CE4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01B3)
    });
    let count = ((total * density_per_m).round() as usize).clamp(1, MAX_FRAY_THREADS);
    let spacing = total / count as f64;
    let Some(mut finder) = Finder::new(garment, panel) else {
        return vec![];
    };
    // The side of each stretch of the path the cloth is not on.
    let probe = 3. * FRAY_INSET_M;
    let outward: Vec<DVec2> = path_m
        .windows(2)
        .map(|w| {
            let mid = (w[0] + w[1]) * 0.5;
            let left = (w[1] - w[0]).normalize_or_zero().perp();
            let mut on = |d: DVec2| finder.find(mid + d * probe).is_some_and(|l| l.2);
            if on(left) && !on(-left) { -left } else { left }
        })
        .collect();
    let mut out = vec![];
    let (mut segment, mut start) = (0, 0.);
    for k in 0..count as u64 {
        let r = |salt| noise(seed, k, salt);
        let s = ((k as f64 + 0.5 + (r(1) - 0.5) * 0.7) * spacing).clamp(0., total);
        while segment + 1 < lengths.len() && start + lengths[segment] < s {
            start += lengths[segment];
            segment += 1;
        }
        let (a, b) = (path_m[segment], path_m[segment + 1]);
        let along2 = (b - a).normalize_or_zero();
        let uv = a + along2 * (s - start).clamp(0., lengths[segment]);
        let Some(([ia, ib, ic], w, _)) = finder.find(uv) else {
            continue;
        };
        let (ua, ub, uc) = (
            garment.mesh.uv[ia],
            garment.mesh.uv[ib],
            garment.mesh.uv[ic],
        );
        let m = glam::DMat2::from_cols(ub - ua, uc - ua);
        if m.determinant().abs() < 1e-18 {
            continue;
        }
        let inverse = m.inverse();
        // Material directions carried onto the cloth as it lies now.
        let carry = |d: DVec2| {
            let k = inverse * d;
            (x[ib] - x[ia]) * k.x + (x[ic] - x[ia]) * k.y
        };
        // The front face's normal, as the other trims use it.
        let front = -(x[ib] - x[ia]).cross(x[ic] - x[ia]).normalize_or_zero();
        let across = carry(outward[segment]).normalize_or_zero();
        let along = carry(along2).normalize_or_zero();
        if front == DVec3::ZERO || across == DVec3::ZERO {
            continue;
        }
        let p = x[ia] * w[0] + x[ib] * w[1] + x[ic] * w[2];
        let length = length_m * (0.45 + 0.55 * r(2));
        let sway = (r(3) - 0.5) * 0.8;
        let curl = (r(4) - 0.5) * 0.6;
        let droop = 0.1 + 0.4 * r(5);
        let first = (across + along * sway + front * curl).normalize_or_zero();
        let second = (first + DVec3::NEG_Y * droop + along * sway * 0.3).normalize_or_zero();
        let base = p + front * (0.5 * TRIM_LIFT_M);
        let points = [
            base,
            base + first * (0.5 * length),
            base + first * (0.5 * length) + second * (0.5 * length),
        ];
        let widths = [0.00045, 0.00038, 0.00025];
        let shade = (0.8 + 0.35 * r(6)) as f32;
        let thread = color.map(|c| (c * shade).min(1.));
        for i in 0..2 {
            let d = (points[i + 1] - points[i]).normalize_or_zero();
            for side in [d.cross(front).normalize_or_zero(), front] {
                let (s0, s1) = (side * (0.5 * widths[i]), side * (0.5 * widths[i + 1]));
                let (p0, p1) = (points[i], points[i + 1]);
                out.push(TrimTriangle {
                    points: [p0 - s0, p0 + s0, p1 + s1],
                    color: thread,
                });
                out.push(TrimTriangle {
                    points: [p0 - s0, p1 + s1, p1 - s1],
                    color: thread,
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::garment::{
        GarmentTemplate,
        template::{FASTEN_PREFIX, Tack, TackPoint},
    };
    use glam::DVec3;

    #[test]
    fn fastened_under_layer_button_renders_proud_of_outer_buttonhole_panel() {
        let mut t = GarmentTemplate::two_panel_demo();
        t.seams.clear();
        t.panels[0].placement.translation = DVec3::new(0.0, 0.60, 0.0);
        t.panels[1].placement.translation = DVec3::new(0.0, 0.60, 0.004);
        t.panels[1].placement.rotation_degrees = DVec3::ZERO;
        t.tacks.push(Tack {
            id: format!("{FASTEN_PREFIX}btn1:hole1:a"),
            a: TackPoint {
                panel: "left".into(),
                uv: DVec2::new(0.20, 0.30),
            },
            b: TackPoint {
                panel: "right".into(),
                uv: DVec2::new(0.20, 0.30),
            },
        });
        let garment = t.compile().unwrap();
        let trims = vec![
            Trim {
                id: "btn1".into(),
                panel_id: "left".into(),
                kind: TrimKind::Button {
                    center_m: DVec2::new(0.20, 0.30),
                    diameter_m: 0.022,
                },
            },
            Trim {
                id: "hole1".into(),
                panel_id: "right".into(),
                kind: TrimKind::Buttonhole {
                    start_m: DVec2::new(0.188, 0.30),
                    end_m: DVec2::new(0.212, 0.30),
                    width_m: 0.003,
                },
            },
        ];
        let both = trim_triangles(&trims, &garment, &garment.initial_state.x);
        // 16 top disc + 16 bottom disc + 32 rim + 64 (4 holes * 16) = 128 button triangles.
        assert!(both.len() > 128);
        for tri in &both[..128] {
            for pt in tri.points {
                assert!(
                    pt.z >= 0.004 + TRIM_LIFT_M + 0.001,
                    "button vertex sunk below outer buttonhole panel: z={}",
                    pt.z
                );
            }
        }
        // Fastened buttonhole stays concealed under the 22 mm button disc (`|x - 0.20| <= 0.004`).
        for tri in &both[128..] {
            for pt in tri.points {
                assert!(
                    (pt.x - 0.20).abs() <= 0.004,
                    "fastened buttonhole poked outside button disc: x={}",
                    pt.x
                );
            }
        }
    }

    #[test]
    fn outer_layer_fastened_button_never_projects_backward_and_unfastened_buttonhole_keeps_span() {
        let mut t = GarmentTemplate::two_panel_demo();
        t.seams.clear();
        t.panels[0].placement.translation = DVec3::new(0.0, 0.60, 0.0);
        t.panels[1].placement.translation = DVec3::new(0.0, 0.60, 0.004);
        t.panels[1].placement.rotation_degrees = DVec3::ZERO;
        t.tacks.push(Tack {
            id: format!("{FASTEN_PREFIX}btn2:hole2:a"),
            a: TackPoint {
                panel: "right".into(),
                uv: DVec2::new(0.20, 0.30),
            },
            b: TackPoint {
                panel: "left".into(),
                uv: DVec2::new(0.20, 0.30),
            },
        });
        let garment = t.compile().unwrap();
        let trims = vec![
            Trim {
                id: "btn2".into(),
                panel_id: "right".into(),
                kind: TrimKind::Button {
                    center_m: DVec2::new(0.20, 0.30),
                    diameter_m: 0.022,
                },
            },
            Trim {
                id: "hole2".into(),
                panel_id: "left".into(),
                kind: TrimKind::Buttonhole {
                    start_m: DVec2::new(0.188, 0.30),
                    end_m: DVec2::new(0.212, 0.30),
                    width_m: 0.003,
                },
            },
            Trim {
                id: "hole_open".into(),
                panel_id: "right".into(),
                kind: TrimKind::Buttonhole {
                    start_m: DVec2::new(0.188, 0.35),
                    end_m: DVec2::new(0.212, 0.35),
                    width_m: 0.003,
                },
            },
        ];
        let tris = trim_triangles(&trims, &garment, &garment.initial_state.x);
        for tri in &tris[..128] {
            for pt in tri.points {
                assert!(
                    pt.z >= 0.004 + TRIM_LIFT_M + 0.001,
                    "outer button projected backward onto under-layer hole: z={}",
                    pt.z
                );
            }
        }
        let open_span = tris
            .iter()
            .flat_map(|t| t.points)
            .filter(|pt| pt.z > 0.003 && (pt.y - 0.25).abs() < 0.05)
            .map(|pt| pt.x)
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| {
                (lo.min(x), hi.max(x))
            });
        assert!(
            open_span.1 - open_span.0 > 0.020,
            "unfastened buttonhole should keep full slit span, got {:?}",
            open_span
        );
    }
}
