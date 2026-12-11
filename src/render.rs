//! A depth-buffered wgpu viewport. CPU FEM is entirely independent of this module.
use crate::{
    avatar::SurfaceMesh,
    contact::{Collider, Sphere},
    energy,
    garment::seam::CompiledSeam,
    model::{Material, Mesh, State},
    project::Project,
};
use eframe::{egui, egui_wgpu::RenderState, wgpu};
use glam::{Mat4, Vec3};

pub mod appearance;
pub mod bvh;
mod environment;
mod fabric_maps;
mod graphics;
pub mod path_trace;
use crate::garment::appearance::MapSlot;
use fabric_maps::LayerKind;
pub use graphics::{GraphicDraw, GraphicImage};

/// A fabric texture's images: its colours, then its maps in [`MapSlot::ALL`] order (normal,
/// roughness, metalness, opacity, displacement, occlusion).
pub type FabricImages<'a> = [Option<&'a GraphicImage>; 1 + MapSlot::ALL.len()];

/// Index in [`FabricImages`] of one of a texture's maps.
pub fn image_index(slot: MapSlot) -> usize {
    1 + MapSlot::ALL.iter().position(|s| *s == slot).unwrap_or(0)
}

pub struct DrawModel<'a> {
    pub marked_faces: Option<&'a std::collections::BTreeSet<usize>>,
    pub mesh: &'a Mesh,
    pub state: &'a State,
    pub materials: &'a [Material],
    pub optics: Option<&'a [Option<crate::garment::appearance::FabricAppearance>]>,
    pub sphere: Option<&'a Sphere>,
    pub avatar: Option<&'a SurfaceMesh>,
    pub collider: Option<&'a dyn Collider>,
    pub seams: &'a [CompiledSeam],
    /// Trims (buttons, buttonholes, zippers, topstitching) as coloured triangles.
    pub trims: &'a [crate::garment::trims::TrimTriangle],
    /// Prints and logos lying on the cloth, drawn over it with their images.
    pub graphics: &'a [GraphicDraw<'a>],
    /// Images of each material's fabric texture, by material index: its colours, then its
    /// maps in [`MapSlot::ALL`] order (none where it has none).
    pub fabric_images: &'a [FabricImages<'a>],
    /// The avatar's skin and parts (eyes, hair…), when it has a look and it is shown.
    pub avatar_look: Option<AvatarLookDraw<'a>>,
    pub display: DisplayOptions<'a>,
}

/// How the avatar looks beyond its colour: a skin image over its first triangles, and parts
/// drawn with it.
#[derive(Clone, Copy)]
pub struct AvatarLookDraw<'a> {
    /// The skin and the texture coordinates of the avatar's first triangles' corners (image
    /// space: v down); further triangles (props) keep the avatar colour.
    pub skin: Option<(&'a GraphicImage, &'a [[[f32; 2]; 3]])>,
    pub parts: &'a [AvatarPartDraw<'a>],
    /// Changes whenever the skin, the parts or their positions do.
    pub key: u64,
}

/// A part of the avatar's look, already where the avatar is.
#[derive(Clone, Copy)]
pub struct AvatarPartDraw<'a> {
    pub image: &'a GraphicImage,
    pub vertices: &'a [Vec3],
    pub triangles: &'a [[u32; 3]],
    /// Texture coordinates of each triangle's corners (image space: v down).
    pub uvs: &'a [[[f32; 2]; 3]],
    /// Drawn only where the image is opaque.
    pub cutout: bool,
}

/// Roughness of the avatar's skin and parts.
const SKIN_ROUGHNESS: f32 = 0.55;

/// Viewport display choices that never change the scene: which cloth triangles are shown,
/// per-triangle colours, the avatar colour and the strain-map range.
#[derive(Clone, Copy, Debug)]
pub struct DisplayOptions<'a> {
    /// Per-triangle visibility (hidden garment, isolated selection); `None` shows them all.
    pub visible_faces: Option<&'a [bool]>,
    /// Per-triangle base colour replacing the fabric colour (random piece colours, state
    /// tints); fit maps and issue marks still take precedence.
    pub face_colors: Option<&'a [Option<[f32; 3]>]>,
    /// Per-triangle flipped front face (the piece's normal is flipped): its front and back
    /// colours swap sides.
    pub flipped_faces: Option<&'a [bool]>,
    /// Avatar body colour, linear RGB.
    pub avatar_color: [f32; 3],
    /// Strain that reaches the strain map's last colour, as a fraction (0.2 = 20 %).
    pub strain_max: f64,
    /// Blend smoothly between the eight colours instead of showing discrete bands.
    pub strain_gradient: bool,
    /// What the strain map measures.
    pub strain_mode: StrainMode,
    /// Technical-flat rendering: plain garment colour and depth-tested outline and silhouette
    /// lines.
    pub schematic: Option<Schematic>,
    /// Contact map reach beyond the fabric's half thickness, in metres: cloth resting on a
    /// contact shell (a few millimetres off the skin) still counts as touching.
    pub contact_tolerance_m: f64,
    /// Draw the garment see-through, blended over the avatar (Garment style › Translucent).
    pub translucent: bool,
    /// Per-triangle texture position (piece's texture offset, material metres); `None` is
    /// zero everywhere.
    pub texture_offsets: Option<&'a [glam::DVec2]>,
    /// Per-vertex avatar colour (linear RGB), one per avatar vertex, replacing its colour and
    /// skin (the body comfort map); `None` draws the avatar as usual.
    pub avatar_vertex_colors: Option<&'a [[f32; 3]]>,
    /// Draw the garment as an X-ray wireframe over the avatar (Body comfort view).
    pub xray: Option<XrayOptions<'a>>,
    /// Conforming-welded surface mesh used when closed seams share DOFs in the solver.
    pub welded: Option<&'a crate::vbd::WeldedRenderMesh>,
}

/// The X-ray garment of the body comfort view: a cool ghost of the cloth with its triangle
/// edges, seen through to the avatar, and the construction lines that raise stress.
#[derive(Clone, Copy, Debug)]
pub struct XrayOptions<'a> {
    /// Wire opacity, 0–0.8; the ghost fill is 15 % of it and back faces half.
    pub opacity: f32,
    /// Draw seams, elastic and tape lines and free edges (straps, hems) as crisp ink lines.
    pub construction_lines: bool,
    /// Elastic and tape lines of the garment, drawn as construction lines.
    pub lines: &'a [crate::garment::template::CompiledLine],
}

/// What the strain map measures.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StrainMode {
    /// Deformation |stretch − 1| against one range for every fabric.
    Global,
    /// Estimated fibre tension (the fabric's tension modulus × elongation, in its most loaded
    /// direction) as a fraction of `reference_n_per_m`: 1 means that fabric reached the limit.
    /// A stiff fabric reaches it with little stretch, a supple one needs much more.
    Fabric { reference_n_per_m: f64 },
    /// Pressure the garment puts on the avatar where it touches it, from [`membrane_pressure`],
    /// against `max_pa`; zero where it does not touch.
    Pressure { max_pa: f64 },
}

/// Technical-flat ("schematic") rendering options.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Schematic {
    /// Plain garment colour, linear RGB.
    pub garment_color: [f32; 3],
    /// Line colour, linear RGB.
    pub line_color: [f32; 3],
    /// Line width on screen, in pixels.
    pub line_px: f32,
    /// Lines where the surface turns away from the viewer (outline against the background and
    /// folds).
    pub silhouette: bool,
    /// Free cloth edges: hems, necklines and both sides of every seam.
    pub outlines: bool,
}

/// Fit-map value of one triangle and the value at which the map saturates. `stretch` is the
/// warp and weft stretch from [`energy::stretches`].
pub fn fit_value(
    stretch: [f64; 2],
    material: &Material,
    mode: StrainMode,
    global_max: f64,
) -> (f64, f64) {
    match mode {
        StrainMode::Global => (
            stretch.iter().map(|s| (s - 1.).abs()).fold(0., f64::max),
            global_max,
        ),
        StrainMode::Fabric { reference_n_per_m } => {
            let [warp, weft] = fibre_tension(stretch, material);
            (warp.max(weft) / reference_n_per_m.max(1e-9), 1.)
        }
        // Pressure needs the surface's shape and the contact: see `membrane_pressure`.
        StrainMode::Pressure { max_pa } => (0., max_pa),
    }
}

/// Pressure, in Pa, that a stretched piece of cloth resting on a body puts on it: each fibre's
/// tension times the surface's curvature along that fibre (p = T·κ, summed over warp and
/// weft), the load a curved membrane passes to what it lies on. `normals` are the triangle's
/// corner normals (smoothed over the mesh). A flat or slack triangle gives zero.
pub fn membrane_pressure(
    x: &[glam::DVec3],
    t: &crate::model::Triangle,
    material: &Material,
    normals: [glam::DVec3; 3],
) -> f64 {
    use glam::{DMat2, DVec2};
    let frame = energy::fiber_frame(x, t, material);
    if !frame.valid {
        return 0.;
    }
    let tension = fibre_tension(frame.stretch, material);
    if tension == [0.; 2] {
        return 0.;
    }
    let [a, b, c] = t.vertices.map(|i| x[i]);
    let (e1, e2) = (b - a, c - a);
    let normal = e1.cross(e2);
    if normal.length_squared() < 1e-24 {
        return 0.;
    }
    let u = e1.normalize();
    let v = normal.normalize().cross(u);
    let flat = |d: glam::DVec3| DVec2::new(d.dot(u), d.dot(v));
    // Shape operator in the triangle's plane: how the normal turns per unit of distance.
    let edges = DMat2::from_cols(flat(e1), flat(e2));
    if edges.determinant().abs() < 1e-18 {
        return 0.;
    }
    let turns = DMat2::from_cols(flat(normals[1] - normals[0]), flat(normals[2] - normals[0]));
    let shape = turns * edges.inverse();
    let curvature = |fibre: glam::DVec3| {
        let d = flat(fibre).normalize_or_zero();
        d.dot(shape * d).abs()
    };
    tension[0] * curvature(frame.warp) + tension[1] * curvature(frame.weft)
}

/// Estimated tension in N/m along warp and weft: the fabric's tension modulus times the
/// elongation (zero when the direction is not stretched).
pub fn fibre_tension(stretch: [f64; 2], material: &Material) -> [f64; 2] {
    [
        material.warp * (stretch[0] - 1.).max(0.),
        material.weft * (stretch[1] - 1.).max(0.),
    ]
}

/// The X-ray ghost's colour (linear RGB), a cool light grey-blue.
const XRAY_GHOST: [f32; 3] = [0.62, 0.72, 0.86];
/// Construction-line inks (linear RGB) and widths (px): seams white, elastic and tape a pale
/// cyan, free edges a dimmer, thinner blue-white.
const XRAY_SEAM_INK: [f32; 3] = [1.0, 1.0, 1.0];
const XRAY_ELASTIC_INK: [f32; 3] = [0.70, 0.95, 1.0];
const XRAY_EDGE_INK: [f32; 3] = [0.72, 0.80, 0.92];
const XRAY_LINE_PX: f32 = 1.6;
const XRAY_EDGE_PX: f32 = 1.0;

/// Default avatar colour, a light skin tone, linear RGB.
pub const AVATAR_COLOR: [f32; 3] = [0.95, 0.68, 0.55];
/// The neutral grey the avatar can be shown in instead, linear RGB.
pub const AVATAR_GREY: [f32; 3] = [0.46, 0.47, 0.49];
/// Default strain-map maximum: 20 % (stretched to 120 % of the rest length).
pub const STRAIN_MAX: f64 = 0.2;

impl Default for DisplayOptions<'_> {
    fn default() -> Self {
        Self {
            visible_faces: None,
            face_colors: None,
            flipped_faces: None,
            avatar_color: AVATAR_COLOR,
            strain_max: STRAIN_MAX,
            strain_gradient: true,
            strain_mode: StrainMode::Global,
            schematic: None,
            contact_tolerance_m: 0.,
            translucent: false,
            texture_offsets: None,
            avatar_vertex_colors: None,
            xray: None,
            welded: None,
        }
    }
}

/// The body comfort ramp: pressure (kPa) at each stop for a 0–8 kPa scale, and the stop's
/// sRGB colour. Equal CIELAB steps from deep teal to red, lightness peaking at 4 kPa.
pub const COMFORT_STOPS: [(f64, [u8; 3]); 9] = [
    (0.0, [0x1a, 0x3a, 0x52]),
    (0.5, [0x1d, 0x61, 0x72]),
    (1.0, [0x2d, 0x89, 0x7f]),
    (2.0, [0x53, 0xaf, 0x6b]),
    (3.0, [0x95, 0xc5, 0x53]),
    (4.0, [0xdd, 0xcd, 0x3f]),
    (5.0, [0xf3, 0x99, 0x33]),
    (6.5, [0xe4, 0x59, 0x2b]),
    (8.0, [0xb8, 0x1d, 0x22]),
];
/// The scale the stops are given for, kPa.
pub const COMFORT_STOPS_MAX_KPA: f64 = 8.0;
/// Below this pressure (kPa) the avatar keeps its own colour, softly desaturated…
pub const COMFORT_TOUCH_KPA: f64 = 0.05;
/// …blending into the ramp up to this one.
pub const COMFORT_RAMP_KPA: f64 = 0.15;

fn srgb_channel_to_linear(v: u8) -> f32 {
    let s = f32::from(v) / 255.;
    if s <= 0.04045 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

/// The comfort ramp at `kpa` on a 0–`max_kpa` scale, linear RGB: the stops spaced by
/// `max_kpa / 8`, blended linearly in linear RGB; past the last stop stays red.
pub fn comfort_ramp(kpa: f64, max_kpa: f64) -> [f32; 3] {
    let scale = if max_kpa.is_finite() && max_kpa > 0. {
        max_kpa / COMFORT_STOPS_MAX_KPA
    } else {
        1.
    };
    let kpa = if kpa.is_finite() { kpa.max(0.) } else { 0. };
    let linear = |c: [u8; 3]| c.map(srgb_channel_to_linear);
    let last = COMFORT_STOPS.len() - 1;
    if kpa >= COMFORT_STOPS[last].0 * scale {
        return linear(COMFORT_STOPS[last].1);
    }
    let k = COMFORT_STOPS
        .windows(2)
        .position(|w| kpa < w[1].0 * scale)
        .unwrap_or(last - 1);
    let (a, b) = (COMFORT_STOPS[k], COMFORT_STOPS[k + 1]);
    let f = ((kpa - a.0 * scale) / ((b.0 - a.0) * scale)).clamp(0., 1.) as f32;
    let (ca, cb) = (linear(a.1), linear(b.1));
    [0, 1, 2].map(|i| ca[i] + (cb[i] - ca[i]) * f)
}

/// The avatar's colour under `kpa` of contact pressure, linear RGB: its own colour `base`
/// softly desaturated where nothing presses (below 0.05 kPa), so arms, face and unloaded
/// anatomy stay legible, blending into [`comfort_ramp`] over 0.05–0.15 kPa.
pub fn comfort_color(kpa: f64, max_kpa: f64, base: [f32; 3]) -> [f32; 3] {
    let luminance = 0.2126 * base[0] + 0.7152 * base[1] + 0.0722 * base[2];
    let quiet = base.map(|c| 0.45 * c + 0.55 * luminance);
    let kpa = if kpa.is_finite() { kpa.max(0.) } else { 0. };
    if kpa <= COMFORT_TOUCH_KPA {
        return quiet;
    }
    let ramp = comfort_ramp(kpa, max_kpa);
    if kpa >= COMFORT_RAMP_KPA {
        return ramp;
    }
    let t = ((kpa - COMFORT_TOUCH_KPA) / (COMFORT_RAMP_KPA - COMFORT_TOUCH_KPA)).clamp(0., 1.);
    let t = (t * t * (3. - 2. * t)) as f32;
    [0, 1, 2].map(|i| quiet[i] + (ramp[i] - quiet[i]) * t)
}

/// Fit-map colour of a strain value: one of the eight bands, or a blend between neighbouring
/// colours along the 0..`max` range. Past `max` stays the last colour.
pub fn strain_color(strain: f64, max: f64, gradient: bool) -> [f32; 3] {
    if !gradient {
        return STRAIN_BANDS[strain_band(strain, max)];
    }
    if !strain.is_finite() || !max.is_finite() || max <= 0. {
        return STRAIN_BANDS[0];
    }
    let last = STRAIN_BANDS.len() - 1;
    let t = (strain / max).clamp(0., 1.) * last as f64;
    let i = (t.floor() as usize).min(last - 1);
    let f = (t - i as f64) as f32;
    let [a, b] = [STRAIN_BANDS[i], STRAIN_BANDS[i + 1]];
    [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * f)
}

/// Line segments of the technical-flat view, in world space: free cloth edges (an edge used by
/// one visible triangle) and silhouette edges (shared by a triangle facing the viewer and one
/// facing away).
pub fn schematic_lines(
    mesh: &Mesh,
    state: &State,
    visible: Option<&[bool]>,
    camera: &Camera,
    schematic: Schematic,
) -> Vec<[Vec3; 2]> {
    let eye = camera.eye();
    let facing = |t: &crate::model::Triangle| {
        let p = t.vertices.map(|i| state.x[i].as_vec3());
        let n = (p[1] - p[0]).cross(p[2] - p[0]);
        let toward = if camera.orthographic {
            camera.direction()
        } else {
            eye - (p[0] + p[1] + p[2]) / 3.
        };
        n.dot(toward) >= 0.
    };
    let mut edges: std::collections::HashMap<(usize, usize), (usize, bool, bool)> =
        std::collections::HashMap::new();
    for (face, t) in mesh.triangles.iter().enumerate() {
        if visible.is_some_and(|shown| !shown.get(face).copied().unwrap_or(true)) {
            continue;
        }
        let front = facing(t);
        for k in 0..3 {
            let (a, b) = (t.vertices[k], t.vertices[(k + 1) % 3]);
            let key = (a.min(b), a.max(b));
            let entry = edges.entry(key).or_insert((0, false, false));
            entry.0 += 1;
            if front {
                entry.1 = true;
            } else {
                entry.2 = true;
            }
        }
    }
    edges
        .into_iter()
        .filter(|(_, (count, front, back))| {
            (schematic.outlines && *count == 1)
                || (schematic.silhouette && *count >= 2 && *front && *back)
        })
        .map(|((a, b), _)| [state.x[a].as_vec3(), state.x[b].as_vec3()])
        .collect()
}

/// The strain map's eight colours, from no strain (blue) to the maximum and beyond (red), in
/// linear RGB. As bands they make a value readable against the legend.
pub const STRAIN_BANDS: [[f32; 3]; 8] = [
    [0.05, 0.17, 0.62],
    [0.03, 0.33, 0.75],
    [0.02, 0.52, 0.55],
    [0.10, 0.60, 0.18],
    [0.45, 0.68, 0.06],
    [0.90, 0.68, 0.04],
    [0.92, 0.33, 0.03],
    [0.80, 0.05, 0.04],
];

/// Band of a strain value (|stretch − 1|, a fraction) for a map saturating at `max`: eight
/// equal steps from 0 to `max`; anything at or past `max` is the last band.
pub fn strain_band(strain: f64, max: f64) -> usize {
    if !strain.is_finite() || !max.is_finite() || max <= 0. {
        return 0;
    }
    ((strain / max * STRAIN_BANDS.len() as f64).floor().max(0.) as usize)
        .min(STRAIN_BANDS.len() - 1)
}

/// Position (4), normal (3), colour (3) and wire flag (1), barycentric (3), roughness (1), back
/// colour (3), material coordinates along warp and weft in metres (2), weave kind, thread
/// spacing and contrast (3), fabric texture coordinates, layer (-1 for none) and relief in
/// metres (4), normal-map and roughness-map layers (-1 for none) (2), metalness-, opacity-,
/// displacement- and occlusion-map layers (4), metalness and displacement height in metres
/// and two spare floats (4).
pub(crate) const VERTEX_FLOATS: usize = 37;

/// What a cloth triangle shows besides its colour: the back colour, the material coordinates
/// of its corners (warp, weft) and the weave parameters.
#[derive(Clone, Copy)]
struct Surface {
    back: [f32; 3],
    uv: [[f32; 2]; 3],
    weave: [f32; 3],
    /// Fabric texture coordinates of the corners (one repeat spans [0,1]).
    map_uv: [[f32; 2]; 3],
    /// Texture layer (-1 for none), relief height in metres, and the normal-map and
    /// roughness-map layers (-1 for none).
    map: [f32; 4],
    /// Metalness-, opacity-, displacement- and occlusion-map layers (-1 for none).
    extra: [f32; 4],
    /// Metalness (where no map gives it), displacement height in metres, spare.
    params: [f32; 4],
}

impl Surface {
    /// No back colour of its own, no weave and no texture.
    fn plain(color: [f32; 3]) -> Self {
        Self {
            back: color,
            uv: [[0.; 2]; 3],
            weave: [0.; 3],
            map_uv: [[0.; 2]; 3],
            map: [-1., 0., -1., -1.],
            extra: [-1.; 4],
            params: [0.; 4],
        }
    }
}

/// A face of a fabric that looks thick, kept to draw the rim along its free edges.
#[derive(Clone, Copy)]
struct ThickFace {
    groups: [usize; 3],
    flip_normal: bool,
    /// Offset of the front face from the simulated surface along the smooth normal, m.
    towards_front: f32,
    color: [f32; 3],
    roughness: f32,
    look: Option<Surface>,
}

/// Smooth normals of a triangle soup over `vertices`.
fn smooth_normals(
    vertices: &[Vec3],
    triangles: impl Iterator<Item = [usize; 3]> + Clone,
) -> Vec<Vec3> {
    let mut normals = vec![Vec3::ZERO; vertices.len()];
    for t in triangles {
        let p = t.map(|i| vertices[i]);
        let n = (p[1] - p[0]).cross(p[2] - p[0]);
        for i in t {
            normals[i] += n;
        }
    }
    for n in &mut normals {
        *n = n.normalize_or_zero();
    }
    normals
}

/// The avatar's vertex floats: its body (with the skin where it has one) and its look's parts.
fn avatar_vertices(
    avatar: &SurfaceMesh,
    look: Option<AvatarLookDraw<'_>>,
    layers: &[Option<u32>],
    color: [f32; 3],
    vertex_colors: Option<&[[f32; 3]]>,
) -> Vec<f32> {
    let mut out = Vec::<f32>::new();
    // A corner: position, normal, colour, no wireframe, roughness, back colour, no weave, and
    // the image's texture coordinates and layer (-1 for none; relief -1 cuts out clear texels).
    let mut corner = |p: Vec3, n: Vec3, color: [f32; 3], roughness: f32, map: [f32; 4]| {
        out.extend_from_slice(&p.extend(1.).to_array());
        out.extend_from_slice(&n.to_array());
        out.extend_from_slice(&color);
        out.extend_from_slice(&[0., 0., 0., 0., roughness]);
        out.extend_from_slice(&color);
        out.extend_from_slice(&[0.; 5]);
        out.extend_from_slice(&map);
        out.extend_from_slice(&[-1.; 6]);
        out.extend_from_slice(&[0.; 4]);
    };
    let vertices: Vec<Vec3> = avatar.vertices.iter().map(|v| v.as_vec3()).collect();
    let normals = smooth_normals(&vertices, avatar.triangles.iter().copied());
    // Per-vertex colours (a map) replace the skin; they must cover every vertex.
    let vertex_colors = vertex_colors.filter(|c| c.len() == avatar.vertices.len());
    let skin = look
        .and_then(|l| l.skin)
        .zip(layers.first().copied().flatten())
        .filter(|_| vertex_colors.is_none());
    for (k, t) in avatar.triangles.iter().enumerate() {
        let uv = skin.and_then(|((_, uvs), layer)| Some((uvs.get(k)?, layer)));
        for (c, i) in t.iter().enumerate() {
            if let Some(colors) = vertex_colors {
                corner(
                    vertices[*i],
                    normals[*i],
                    colors[*i],
                    -1.,
                    [0., 0., -1., 0.],
                );
                continue;
            }
            match uv {
                Some((uv, layer)) => corner(
                    vertices[*i],
                    normals[*i],
                    [1.; 3],
                    SKIN_ROUGHNESS,
                    [uv[c][0], uv[c][1], layer as f32, 0.],
                ),
                None => corner(vertices[*i], normals[*i], color, -1., [0., 0., -1., 0.]),
            }
        }
    }
    let Some(look) = look else { return out };
    for (part, layer) in look.parts.iter().zip(layers.iter().skip(1)) {
        let Some(layer) = layer else { continue };
        let n = part.vertices.len() as u32;
        let triangles = part
            .triangles
            .iter()
            .filter(|t| t.iter().all(|i| *i < n))
            .map(|t| t.map(|i| i as usize));
        let normals = smooth_normals(part.vertices, triangles.clone());
        for (t, uv) in triangles.zip(part.uvs) {
            for (c, i) in t.iter().enumerate() {
                corner(
                    part.vertices[*i],
                    normals[*i],
                    [1.; 3],
                    SKIN_ROUGHNESS,
                    [
                        uv[c][0],
                        uv[c][1],
                        *layer as f32,
                        if part.cutout { -1. } else { 0. },
                    ],
                );
            }
        }
    }
    out
}

fn cloth_surface(
    appearance: Option<&crate::garment::appearance::FabricAppearance>,
    marked: bool,
    contact: bool,
    fit_map: Option<[f32; 3]>,
    base: Option<[f32; 3]>,
) -> ([f32; 3], f32) {
    if marked {
        return ([1.0, 0.23, 0.10], -1.);
    }
    if contact {
        return ([1.0, 0.2, 0.25], -1.);
    }
    if let Some(color) = fit_map {
        return (color, -1.);
    }
    if let Some(color) = base {
        return (color, -1.);
    }
    appearance.map_or(([0.91, 0.92, 0.94], -1.), |a| {
        (a.linear_color(), a.roughness as f32)
    })
}

/// The front colour and the rest of a cloth face's look: its back colour (the two swap on a
/// flipped piece), its corners' material coordinates turned into warp and weft, the fabric's
/// weave, and its texture when it has one on `layer`.
fn face_surface(
    appearance: &crate::garment::appearance::FabricAppearance,
    grain_degrees: f64,
    uv: [glam::DVec2; 3],
    flipped: bool,
    layers: [Option<u32>; 1 + MapSlot::ALL.len()],
    texture_offset: glam::DVec2,
) -> ([f32; 3], Surface) {
    let layer = layers[0];
    let (front, back) = (appearance.linear_color(), appearance.linear_back_color());
    let (sin, cos) = grain_degrees.to_radians().sin_cos();
    let warp_weft = uv.map(|p| glam::DVec2::new(p.x * cos + p.y * sin, -p.x * sin + p.y * cos));
    let texture = appearance.texture.as_ref().zip(layer);
    let detail = |slot: MapSlot| layers[image_index(slot)].map_or(-1., |l| l as f32);
    (
        if flipped { back } else { front },
        Surface {
            back: if flipped { front } else { back },
            uv: warp_weft.map(|p| p.as_vec2().to_array()),
            weave: appearance.weave_parameters(),
            // The image moved across the piece by its texture position; the weave stays.
            map_uv: texture.map_or([[0.; 2]; 3], |(t, _)| {
                uv.map(|p| {
                    let p = p - texture_offset;
                    let along = glam::DVec2::new(p.x * cos + p.y * sin, -p.x * sin + p.y * cos);
                    t.image_uv(along).as_vec2().to_array()
                })
            }),
            map: texture.map_or([-1., 0., -1., -1.], |(t, layer)| {
                [
                    layer as f32,
                    (t.relief_mm / 1000.) as f32,
                    detail(MapSlot::Normal),
                    detail(MapSlot::Roughness),
                ]
            }),
            extra: texture.map_or([-1.; 4], |_| {
                [
                    detail(MapSlot::Metalness),
                    detail(MapSlot::Opacity),
                    detail(MapSlot::Displacement),
                    detail(MapSlot::Occlusion),
                ]
            }),
            params: [
                appearance.metalness as f32,
                texture.map_or(0., |(t, _)| (t.displacement_mm / 1000.) as f32),
                0.,
                0.,
            ],
        },
    )
}

struct Timers {
    query: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    read: wgpu::Buffer,
}

/// Default vertical field of view of the perspective projection, in degrees. The
/// orthographic framing uses the same value so switching projection keeps the size.
pub const DEFAULT_FOV_DEGREES: f32 = 45.;
/// Vertical field of view a camera accepts, in degrees.
pub const FOV_RANGE_DEGREES: std::ops::RangeInclusive<f32> = 10.0..=120.0;
const NEAR: f32 = 0.01;
const FAR: f32 = 100.;
const MIN_DISTANCE: f32 = 0.15;
const MAX_DISTANCE: f32 = 30.;
/// Orbit distances the camera accepts, metres.
pub const DISTANCE_RANGE: std::ops::RangeInclusive<f32> = MIN_DISTANCE..=MAX_DISTANCE;
/// Orbit sensitivity: radians of rotation per pixel of pointer drag.
const ORBIT_RADIANS_PER_PIXEL: f32 = 0.008;
/// Orbit stops exactly at the poles. [`Camera::up`] stays defined there, so the
/// Top and Bottom presets are exact instead of a near-pole approximation.
const MAX_PITCH: f32 = std::f32::consts::FRAC_PI_2;

/// Canonical viewing directions offered by the 3D view bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresetView {
    Isometric,
    Front,
    Back,
    Left,
    Right,
    Top,
    Bottom,
    /// Halfway between Front and Left.
    ThreeQuarterLeft,
    /// Halfway between Front and Right.
    ThreeQuarterRight,
}
impl PresetView {
    /// Every preset, in the order the view bar shows them.
    pub const ALL: [Self; 9] = [
        Self::Isometric,
        Self::Front,
        Self::ThreeQuarterLeft,
        Self::ThreeQuarterRight,
        Self::Back,
        Self::Left,
        Self::Right,
        Self::Top,
        Self::Bottom,
    ];
    /// Short control label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Isometric => "Iso",
            Self::Front => "Front",
            Self::Back => "Back",
            Self::Left => "Left",
            Self::Right => "Right",
            Self::Top => "Top",
            Self::Bottom => "Bottom",
            Self::ThreeQuarterLeft => "3/4 left",
            Self::ThreeQuarterRight => "3/4 right",
        }
    }
    /// Unit direction from the target towards the eye.
    pub fn direction(self) -> Vec3 {
        match self {
            Self::Isometric => Vec3::ONE.normalize(),
            Self::Front => Vec3::Z,
            Self::Back => Vec3::NEG_Z,
            Self::Left => Vec3::NEG_X,
            Self::Right => Vec3::X,
            Self::Top => Vec3::Y,
            Self::Bottom => Vec3::NEG_Y,
            Self::ThreeQuarterLeft => Vec3::new(-1., 0., 1.).normalize(),
            Self::ThreeQuarterRight => Vec3::new(1., 0., 1.).normalize(),
        }
    }
    /// Yaw and pitch that produce [`Self::direction`], exact at the poles.
    pub fn angles(self) -> (f32, f32) {
        let d = self.direction();
        (d.x.atan2(d.z), d.y.clamp(-1., 1.).asin())
    }
}
/// A camera pose the view bar can come back to.
#[derive(Clone, Copy)]
pub struct CameraPose {
    yaw: f32,
    pitch: f32,
    distance: f32,
    target: Vec3,
    orthographic: bool,
    fov_degrees: f32,
}
/// Orbit camera for the 3D viewport.
///
/// Every field is public on purpose. The authoring adapters write the orbit
/// fields directly, and the view-history fields must stay reachable from the
/// binary targets: `cloth-fit` includes `atelier.rs` in the *bin* crate but links
/// `render` from this *library* crate, so `pub(crate)` would not cross that
/// boundary. Treat the history fields as internal state and use
/// [`Camera::save_pose`], [`Camera::restore_pose`] and [`Camera::request_frame`]
/// instead of writing them, and prefer [`Camera::new`] over a bare literal.
pub struct Camera {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub target: Vec3,
    /// Orthographic projection matched to the perspective framing at the target.
    pub orthographic: bool,
    /// Vertical field of view in degrees; sizes the orthographic view as well.
    /// Values outside [`FOV_RANGE_DEGREES`] are clamped when used.
    pub fov_degrees: f32,
    /// Pose remembered by the view bar's Restore button.
    pub saved: Option<CameraPose>,
    /// Bounding sphere the next viewport interaction pass should frame. The
    /// request waits because the viewport rectangle is only known once the
    /// canvas has been allocated.
    pub pending_frame: Option<(Vec3, f32)>,
}
impl Default for Camera {
    fn default() -> Self {
        Self {
            yaw: 0.55,
            pitch: 0.4,
            distance: 2.5,
            target: Vec3::new(0.0, 0.4, 0.0),
            orthographic: false,
            fov_degrees: DEFAULT_FOV_DEGREES,
            saved: None,
            pending_frame: None,
        }
    }
}
impl Camera {
    /// Build a camera from its orbit fields; the view history starts empty.
    /// Equivalent to `Camera { yaw, pitch, distance, target, ..Default::default() }`.
    pub fn new(yaw: f32, pitch: f32, distance: f32, target: Vec3) -> Self {
        Self {
            yaw,
            pitch,
            distance,
            target,
            ..Default::default()
        }
    }
    /// Half-height of the view volume per unit of camera distance.
    fn half_tan(&self) -> f32 {
        (self.fov_radians() * 0.5).tan()
    }
    /// The field of view actually used, clamped to [`FOV_RANGE_DEGREES`], in radians.
    pub fn fov_radians(&self) -> f32 {
        let degrees = if self.fov_degrees.is_finite() {
            self.fov_degrees
        } else {
            DEFAULT_FOV_DEGREES
        };
        degrees
            .clamp(*FOV_RANGE_DEGREES.start(), *FOV_RANGE_DEGREES.end())
            .to_radians()
    }
    fn pose(&self) -> CameraPose {
        CameraPose {
            yaw: self.yaw,
            pitch: self.pitch,
            distance: self.distance,
            target: self.target,
            orthographic: self.orthographic,
            fov_degrees: self.fov_degrees,
        }
    }
    fn set_pose(&mut self, pose: CameraPose) {
        self.yaw = pose.yaw;
        self.pitch = pose.pitch;
        self.distance = pose.distance;
        self.target = pose.target;
        self.orthographic = pose.orthographic;
        self.fov_degrees = pose.fov_degrees;
    }
    /// Unit vector from the target towards the eye.
    pub fn direction(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        Vec3::new(sy * cp, sp, cy * cp)
    }
    pub fn eye(&self) -> Vec3 {
        self.target + self.distance * self.direction()
    }
    /// View direction, from the eye towards the target.
    pub fn forward(&self) -> Vec3 {
        -self.direction()
    }
    /// Camera up: world Y made perpendicular to the view direction. The value is
    /// continuous across the poles, so Top and Bottom never degenerate.
    pub fn up(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        Vec3::new(-sp * sy, cp, -sp * cy)
    }
    /// Screen-right vector, matching the rendered image.
    pub fn right(&self) -> Vec3 {
        self.forward().cross(self.up()).normalize_or_zero()
    }
    pub fn matrix(&self, aspect: f32) -> Mat4 {
        // WebGPU uses a [0,1] depth range and Y-up NDC on every backend.
        let view = glam::camera::rh::view::look_at_mat4(self.eye(), self.target, self.up());
        let projection = if self.orthographic {
            // Match the perspective framing at the target plane so switching
            // projection keeps the same apparent size.
            let half = self.distance * self.half_tan();
            glam::camera::rh::proj::directx::orthographic(
                -half * aspect,
                half * aspect,
                -half,
                half,
                NEAR,
                FAR,
            )
        } else {
            glam::camera::rh::proj::directx::perspective(self.fov_radians(), aspect, NEAR, FAR)
        };
        projection * view
    }
    /// Project a world point into window coordinates; `None` behind the camera.
    pub fn project(&self, world: Vec3, rect: egui::Rect) -> Option<egui::Pos2> {
        let width = rect.width().max(1.);
        let height = rect.height().max(1.);
        let clip = self.matrix(width / height) * world.extend(1.);
        if clip.w <= 1e-6 {
            return None;
        }
        let ndc = clip.truncate() / clip.w;
        Some(egui::pos2(
            rect.left() + (ndc.x * 0.5 + 0.5) * width,
            rect.top() + (0.5 - ndc.y * 0.5) * height,
        ))
    }
    /// Orbit by a pointer drag in pixels.
    pub fn orbit_by(&mut self, delta: egui::Vec2) {
        self.yaw -= delta.x * ORBIT_RADIANS_PER_PIXEL;
        self.pitch = (self.pitch + delta.y * ORBIT_RADIANS_PER_PIXEL).clamp(-MAX_PITCH, MAX_PITCH);
    }
    /// Pan so the scene follows the pointer: the world point under the pointer
    /// moves with it, at the target plane's exact scale.
    pub fn pan_by(&mut self, delta: egui::Vec2, rect: egui::Rect) {
        let world_per_pixel = 2. * self.distance * self.half_tan() / rect.height().max(1.);
        self.target += (self.right() * -delta.x + self.up() * delta.y) * world_per_pixel;
    }
    /// Multiply the camera distance, clamped to the working range.
    pub fn zoom(&mut self, factor: f32) {
        // `!(factor > 0.)` rejected NaN as well as non-positive factors; spell
        // that out rather than negating a partial-order comparison.
        if factor <= 0. || factor.is_nan() {
            return;
        }
        self.distance = (self.distance * factor).clamp(MIN_DISTANCE, MAX_DISTANCE);
    }
    /// Zoom while keeping the world point under the cursor exactly in place.
    pub fn zoom_at(&mut self, cursor: egui::Pos2, rect: egui::Rect, factor: f32) {
        if factor <= 0. || factor.is_nan() {
            return;
        }
        let anchor = self.focal_point(cursor, rect);
        let distance = (self.distance * factor).clamp(MIN_DISTANCE, MAX_DISTANCE);
        let scale = distance / self.distance;
        self.target = anchor + (self.target - anchor) * scale;
        self.distance = distance;
    }
    /// Intersection of the cursor ray with the focal plane through the target.
    fn focal_point(&self, cursor: egui::Pos2, rect: egui::Rect) -> Vec3 {
        let (origin, direction) = self.ray(cursor, rect);
        // `ray` is f64 for picking precision; the camera itself is f32.
        let (origin, direction) = (origin.as_vec3(), direction.as_vec3());
        let forward = self.forward();
        let denominator = direction.dot(forward);
        if denominator.abs() < 1e-6 {
            return self.target;
        }
        origin + direction * ((self.target - origin).dot(forward) / denominator)
    }
    /// Wheel zoom towards the cursor when it is over the viewport.
    fn wheel_zoom(&mut self, response: &egui::Response) {
        if !response.hovered() {
            return;
        }
        let scroll = response.ctx.input(|i| i.smooth_scroll_delta.y);
        if scroll == 0. {
            return;
        }
        let factor = (-scroll * 0.002).exp();
        match response.hover_pos() {
            Some(cursor) => self.zoom_at(cursor, response.rect, factor),
            None => self.zoom(factor),
        }
    }
    /// Ask the next interaction pass to frame this bounding sphere.
    pub fn request_frame(&mut self, center: Vec3, radius: f32) {
        self.pending_frame = Some((center, radius));
    }
    /// Apply a pending frame request with the real viewport rectangle.
    pub fn apply_pending_frame(&mut self, rect: egui::Rect) -> bool {
        match self.pending_frame.take() {
            Some((center, radius)) => {
                self.frame_in(center, radius, rect);
                true
            }
            None => false,
        }
    }
    /// Frame a bounding sphere, keeping the current orbit direction and fitting
    /// both viewport axes.
    pub fn frame_in(&mut self, center: Vec3, radius: f32, rect: egui::Rect) {
        self.save_pose();
        self.target = center;
        let aspect = (rect.width() / rect.height().max(1.)).max(1e-3);
        let half_v = self.fov_radians() * 0.5;
        let half_h = (half_v.tan() * aspect).atan();
        let half = half_v.min(half_h);
        self.distance = (radius.max(1e-3) * 1.2 / half.sin()).clamp(MIN_DISTANCE, MAX_DISTANCE);
    }
    /// Frame a bounding sphere without a viewport; assumes a square viewport.
    pub fn frame(&mut self, center: Vec3, radius: f32) {
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(1.));
        self.frame_in(center, radius, rect);
    }
    /// Point the camera along a canonical direction, keeping target and distance.
    pub fn apply_preset(&mut self, view: PresetView) {
        self.save_pose();
        let (yaw, pitch) = view.angles();
        self.yaw = yaw;
        self.pitch = pitch;
    }
    /// Toggle between the matched perspective and orthographic projections.
    pub fn toggle_projection(&mut self) {
        self.orthographic = !self.orthographic;
    }
    /// Return to the default framing while keeping the projection mode.
    pub fn reset_view(&mut self) {
        let default = Self::default();
        self.yaw = default.yaw;
        self.pitch = default.pitch;
        self.distance = default.distance;
        self.target = default.target;
    }
    /// Remember the current pose for [`Self::restore_pose`].
    pub fn save_pose(&mut self) {
        self.saved = Some(self.pose());
    }
    pub fn has_saved_pose(&self) -> bool {
        self.saved.is_some()
    }
    /// Swap the current pose with the remembered one, so Restore toggles.
    pub fn restore_pose(&mut self) -> bool {
        match self.saved.take() {
            Some(saved) => {
                self.saved = Some(self.pose());
                self.set_pose(saved);
                true
            }
            None => false,
        }
    }
    pub fn interact(&mut self, response: &egui::Response) {
        self.apply_pending_frame(response.rect);
        let delta = response.ctx.input(|i| i.pointer.delta());
        if response.dragged_by(egui::PointerButton::Primary) {
            self.orbit_by(delta);
        }
        if response.dragged_by(egui::PointerButton::Secondary)
            || response.dragged_by(egui::PointerButton::Middle)
        {
            self.pan_by(delta, response.rect);
        }
        self.wheel_zoom(response);
        if response.double_clicked() {
            self.reset_view();
        }
    }
    pub fn garment_interact(&mut self, response: &egui::Response) {
        self.apply_pending_frame(response.rect);
        let delta = response.ctx.input(|i| i.pointer.delta());
        if response.dragged_by(egui::PointerButton::Secondary) {
            self.orbit_by(delta);
        }
        if response.dragged_by(egui::PointerButton::Middle) {
            self.pan_by(delta, response.rect);
        }
        self.wheel_zoom(response);
    }
    pub fn ray(&self, position: egui::Pos2, rect: egui::Rect) -> (glam::DVec3, glam::DVec3) {
        let inv = self.matrix(rect.width() / rect.height()).inverse();
        let u = 2. * (position.x - rect.left()) / rect.width() - 1.;
        let v = 1. - 2. * (position.y - rect.top()) / rect.height();
        let a = inv * glam::Vec4::new(u, v, 0., 1.);
        let b = inv * glam::Vec4::new(u, v, 1., 1.);
        let origin = (a.truncate() / a.w).as_dvec3();
        let far = (b.truncate() / b.w).as_dvec3();
        (origin, (far - origin).normalize())
    }
}

/// Scale a requested render-target size uniformly to fit within `max` per axis while
/// preserving its aspect ratio. Degenerate dimensions are clamped to `1..=max`.
fn clamp_target_size(requested: [u32; 2], max: u32) -> [u32; 2] {
    let max = max.max(1);
    let [w, h] = [requested[0].max(1), requested[1].max(1)];
    let largest = w.max(h);
    if largest <= max {
        return [w, h];
    }
    let scale = max as f64 / largest as f64;
    [
        ((w as f64 * scale).round() as u32).clamp(1, max),
        ((h as f64 * scale).round() as u32).clamp(1, max),
    ]
}

pub struct Viewport {
    pub appearance: appearance::Appearance,
    supports_msaa4: bool,
    samples: u32,
    msaa_color: Option<wgpu::TextureView>,
    environment: environment::Environment,
    render_state: RenderState,
    pipeline: wgpu::RenderPipeline,
    color: wgpu::TextureView,
    color_texture: wgpu::Texture,
    depth: wgpu::TextureView,
    size: [u32; 2],
    texture_id: egui::TextureId,
    vertices: wgpu::Buffer,
    capacity: u64,
    timers: Option<Timers>,
    view_uniform: wgpu::Buffer,
    view_bind: wgpu::BindGroup,
    /// The see-through garment pipeline and its camera binding, built on first use.
    translucent: Option<(wgpu::RenderPipeline, wgpu::BindGroup)>,
    /// The X-ray garment pipelines (blended, and construction lines behind the body) and
    /// their camera bindings, built on first use.
    xray: Option<XrayPipelines>,
    avatar_buffer: Option<wgpu::Buffer>,
    /// What the avatar buffer was built from: its surface, colour, look, the look's layers and
    /// a hash of its per-vertex colours (0 for none).
    avatar_key: AvatarKey,
    avatar_count: u32,
    graphics: graphics::GraphicLayer,
    fabric_maps: fabric_maps::FabricMaps,
    /// Keep the next drawn frame's scene for the photoreal render.
    trace_request: bool,
    trace_scene: Option<path_trace::TraceScene>,
    /// Body comfort field of the garment on the avatar, across completed steps. Evaluated only
    /// while the body comfort view is on.
    pub comfort: crate::body_comfort::ComfortTracker,
    /// The comfort map's avatar colours: the report generation, scale and avatar colour they
    /// were made for.
    comfort_colors: Option<(ComfortColorsKey, std::sync::Arc<[[f32; 3]]>)>,
}

type AvatarKey = (usize, usize, [u32; 3], u64, Vec<Option<u32>>, u64);
/// Report generation, scale bits and avatar colour bits of the comfort map's colours.
type ComfortColorsKey = (u64, u64, [u32; 3]);

struct XrayPipelines {
    blended: wgpu::RenderPipeline,
    blended_view: wgpu::BindGroup,
    hidden: wgpu::RenderPipeline,
    hidden_view: wgpu::BindGroup,
}

/// The X-ray garment: the same vertices as the scene's mesh pipeline, drawn as a cool ghost
/// with crisp triangle edges (params.z: opacity; back faces half), or, for construction lines
/// (params.w = 1), as flat ink with alpha params.z. `fs_xray_hidden` draws the lines where the
/// body hides them, at 35 %.
const XRAY_WGSL: &str = r#"
struct View {
    projection: mat4x4f,
    eye: vec4f,
    light: vec4f,
    ambient: vec4f,
};
@group(0) @binding(0) var<uniform> view: View;
struct XrayOut {
    @builtin(position) position: vec4f,
    @location(0) normal: vec3f,
    @location(1) color: vec4f,
    @location(2) bary: vec3f,
    @location(3) world: vec3f,
    @location(4) params: vec4f,
};
@vertex
fn vs_xray(@location(0) clip: vec4f, @location(1) normal: vec3f, @location(2) color: vec4f,
           @location(3) bary: vec3f, @location(11) params: vec4f) -> XrayOut {
    var out: XrayOut;
    out.position = view.projection * clip;
    out.world = clip.xyz;
    out.normal = normal;
    out.color = color;
    out.bary = bary;
    out.params = params;
    return out;
}
fn xray(in: XrayOut, front: bool) -> vec4f {
    let d = max(fwidth(in.bary), vec3f(0.00001));
    let e = smoothstep(vec3f(0.0), d * 1.1, in.bary);
    let edge = 1.0 - min(e.x, min(e.y, e.z));
    let opacity = clamp(in.params.z, 0.0, 1.0);
    if in.params.w > 0.5 {
        return vec4f(in.color.rgb, opacity);
    }
    let to_eye = view.eye.xyz - in.world * view.eye.w;
    let v = to_eye / max(length(to_eye), 0.000001);
    let n = in.normal / max(length(in.normal), 0.000001);
    let rim = 1.0 - abs(dot(n, v));
    let fill = opacity * (0.15 + 0.3 * rim * rim * rim);
    var alpha = mix(fill, opacity, edge);
    if !front {
        alpha = alpha * 0.5;
    }
    return vec4f(mix(in.color.rgb, vec3f(0.97, 0.99, 1.0), edge), alpha);
}
@fragment
fn fs_xray(in: XrayOut, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    return xray(in, front);
}
@fragment
fn fs_xray_hidden(in: XrayOut, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let c = xray(in, front);
    return vec4f(c.rgb, c.a * 0.35);
}
"#;

/// A hash of per-vertex colours, so a new map refreshes the avatar buffer.
fn colors_hash(colors: Option<&[[f32; 3]]>) -> u64 {
    let Some(colors) = colors else { return 0 };
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for c in colors {
        for v in c {
            h ^= u64::from(v.to_bits());
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    (h ^ colors.len() as u64) | 1
}

impl Viewport {
    /// The X-ray pipelines for `samples`: blended over the scene without writing depth, and
    /// the hidden-line pass drawn whatever the depth.
    fn xray_pipelines(
        device: &wgpu::Device,
        samples: u32,
        view_uniform: &wgpu::Buffer,
    ) -> XrayPipelines {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("xray-garment"),
            source: wgpu::ShaderSource::Wgsl(XRAY_WGSL.into()),
        });
        let attrs = wgpu::vertex_attr_array![0=>Float32x4,1=>Float32x3,2=>Float32x4,3=>Float32x3,4=>Float32,5=>Float32x3,6=>Float32x2,7=>Float32x3,8=>Float32x4,9=>Float32x2,10=>Float32x4,11=>Float32x4];
        let pipeline = |hidden: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(if hidden {
                    "xray-hidden-lines"
                } else {
                    "xray-garment"
                }),
                layout: None,
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_xray"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: (VERTEX_FLOATS * std::mem::size_of::<f32>()) as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &attrs,
                    })],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(if hidden { "fs_xray_hidden" } else { "fs_xray" }),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(if hidden {
                        wgpu::CompareFunction::Always
                    } else {
                        wgpu::CompareFunction::Less
                    }),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: samples,
                    ..Default::default()
                },
                multiview_mask: None,
                cache: None,
            })
        };
        let bind = |pipeline: &wgpu::RenderPipeline| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("camera (x-ray garment)"),
                layout: &pipeline.get_bind_group_layout(0),
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: view_uniform.as_entire_binding(),
                }],
            })
        };
        let (blended, hidden) = (pipeline(false), pipeline(true));
        XrayPipelines {
            blended_view: bind(&blended),
            hidden_view: bind(&hidden),
            blended,
            hidden,
        }
    }

    /// The comfort map's avatar colours for the last comfort report, on a 0–`max_kpa` scale
    /// over the avatar colour `base` (linear RGB); remade only when one of them changes.
    pub fn comfort_colors(
        &mut self,
        max_kpa: f64,
        base: [f32; 3],
    ) -> Option<std::sync::Arc<[[f32; 3]]>> {
        let report = self.comfort.report()?;
        let key = (report.generation, max_kpa.to_bits(), base.map(f32::to_bits));
        if let Some((k, colors)) = &self.comfort_colors
            && *k == key
        {
            return Some(colors.clone());
        }
        let colors: std::sync::Arc<[[f32; 3]]> = report
            .pressure_pa
            .iter()
            .map(|p| comfort_color(p / crate::body_comfort::PA_PER_KPA, max_kpa, base))
            .collect();
        self.comfort_colors = Some((key, colors.clone()));
        Some(colors)
    }

    fn target(device: &wgpu::Device, size: [u32; 2], depth: bool, samples: u32) -> wgpu::Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some(if depth { "cloth-depth" } else { "cloth-color" }),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: samples,
            dimension: wgpu::TextureDimension::D2,
            format: if depth {
                wgpu::TextureFormat::Depth32Float
            } else {
                wgpu::TextureFormat::Rgba8Unorm
            },
            usage: if depth || samples > 1 {
                wgpu::TextureUsages::RENDER_ATTACHMENT
            } else {
                wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC
            },
            view_formats: &[],
        })
    }
    /// The scene's mesh pipeline; `translucent` blends what it draws over the scene without
    /// writing depth (the see-through garment style).
    fn mesh_pipeline(
        device: &wgpu::Device,
        samples: u32,
        translucent: bool,
    ) -> wgpu::RenderPipeline {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("cloth-lit-wireframe"),
            source: wgpu::ShaderSource::Wgsl(include_str!("cloth.wgsl").into()),
        });
        let attrs = wgpu::vertex_attr_array![0=>Float32x4,1=>Float32x3,2=>Float32x4,3=>Float32x3,4=>Float32,5=>Float32x3,6=>Float32x2,7=>Float32x3,8=>Float32x4,9=>Float32x2,10=>Float32x4,11=>Float32x4];
        // Cut-out edges (hair, lace) resolve to partial coverage across the samples instead of
        // a one-pixel stipple; WebGPU allows it only when multisampling. The shader keeps the
        // exact cut-offs otherwise.
        let alpha_to_coverage = !translucent && samples > 1;
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(if translucent {
                "cloth-viewport-translucent"
            } else {
                "cloth-viewport"
            }),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: (VERTEX_FLOATS * std::mem::size_of::<f32>()) as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &attrs,
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some(if translucent {
                    "fs_translucent"
                } else {
                    "fs_main"
                }),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: &[("ALPHA_TO_COVERAGE", f64::from(u8::from(alpha_to_coverage)))],
                    ..Default::default()
                },
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: translucent.then_some(wgpu::BlendState::ALPHA_BLENDING),
                    // Opaque draws output a coverage in alpha (alpha to coverage); the target
                    // keeps the opaque alpha of its clear and backdrop, so the viewport image
                    // and captures stay opaque.
                    write_mask: if translucent {
                        wgpu::ColorWrites::ALL
                    } else {
                        wgpu::ColorWrites::COLOR
                    },
                })],
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(!translucent),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: samples,
                alpha_to_coverage_enabled: alpha_to_coverage,
                ..Default::default()
            },
            multiview_mask: None,
            cache: None,
        })
    }
    pub fn supports_msaa4(&self) -> bool {
        self.supports_msaa4
    }
    pub fn new(render_state: RenderState) -> Self {
        let device = &render_state.device;
        let supports_msaa4 = [
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureFormat::Depth32Float,
        ]
        .into_iter()
        .all(|format| {
            render_state
                .adapter
                .get_texture_format_features(format)
                .flags
                .sample_count_supported(4)
        });
        let appearance = appearance::Appearance::default();
        let samples = appearance.samples(supports_msaa4);
        let pipeline = Self::mesh_pipeline(device, samples, false);
        let environment = environment::Environment::new(device, samples);
        let msaa_color = (samples > 1)
            .then(|| Self::target(device, [1, 1], false, samples).create_view(&Default::default()));
        let color_texture = Self::target(device, [1, 1], false, 1);
        let view_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("camera matrix"),
            size: 112,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let view_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("camera"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: view_uniform.as_entire_binding(),
            }],
        });
        let color = color_texture.create_view(&Default::default());
        let depth = Self::target(device, [1, 1], true, samples).create_view(&Default::default());
        let texture_id = render_state.renderer.write().register_native_texture(
            device,
            &color,
            wgpu::FilterMode::Linear,
        );
        let graphics = graphics::GraphicLayer::new(device, samples, &view_uniform);
        let fabric_maps = fabric_maps::FabricMaps::new(
            device,
            &render_state.queue,
            &pipeline.get_bind_group_layout(1),
        );
        let capacity = 1024;
        let vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("viewport-vertices"),
            size: capacity,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            appearance,
            supports_msaa4,
            samples,
            msaa_color,
            environment,
            render_state,
            pipeline,
            color,
            color_texture,
            depth,
            size: [1, 1],
            texture_id,
            vertices,
            capacity,
            timers: None,
            view_uniform,
            view_bind,
            translucent: None,
            xray: None,
            avatar_buffer: None,
            avatar_key: (0, 0, [0; 3], 0, vec![], 0),
            avatar_count: 0,
            graphics,
            fabric_maps,
            trace_request: false,
            trace_scene: None,
            comfort: Default::default(),
            comfort_colors: None,
        }
    }
    /// Keep the scene of the next frame drawn, for [`Viewport::take_trace_scene`].
    pub fn request_trace_scene(&mut self) {
        self.trace_request = true;
    }
    /// The scene kept from the last frame drawn after [`Viewport::request_trace_scene`].
    pub fn take_trace_scene(&mut self) -> Option<path_trace::TraceScene> {
        self.trace_scene.take()
    }
    /// Pixels of the last frame drawn.
    pub fn size(&self) -> [u32; 2] {
        self.size
    }
    /// The GPU the viewport draws with, to open other devices on it.
    pub fn adapter(&self) -> wgpu::Adapter {
        self.render_state.adapter.clone()
    }
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        size: [u32; 2],
        camera: &Camera,
        mesh: &Mesh,
        state: &State,
        p: &Project,
        wire: bool,
        heat: bool,
        contacts: bool,
    ) -> egui::TextureId {
        self.draw_scene(
            size,
            camera,
            DrawModel {
                marked_faces: None,
                mesh,
                state,
                materials: std::slice::from_ref(&p.material),
                optics: None,
                sphere: p.sphere.as_ref(),
                avatar: None,
                collider: p.sphere.as_ref().map(|s| s as &dyn Collider),
                seams: &[],
                trims: &[],
                graphics: &[],
                fabric_images: &[],
                avatar_look: None,
                display: DisplayOptions::default(),
            },
            wire,
            heat,
            contacts,
        )
    }
    pub fn draw_scene(
        &mut self,
        size: [u32; 2],
        camera: &Camera,
        model: DrawModel<'_>,
        wire: bool,
        heat: bool,
        contacts: bool,
    ) -> egui::TextureId {
        let DrawModel {
            marked_faces,
            mesh,
            state,
            materials,
            optics,
            sphere,
            avatar,
            collider,
            seams,
            trims,
            graphics,
            fabric_images,
            avatar_look,
            display,
        } = model;
        let device = &self.render_state.device;
        let requested = size;
        let max = device.limits().max_texture_dimension_2d.min(4096);
        let size = clamp_target_size(requested, max);
        let samples = self.appearance.samples(self.supports_msaa4);
        if samples != self.samples {
            self.pipeline = Self::mesh_pipeline(device, samples, false);
            self.translucent = None;
            self.xray = None;
            // Auto pipeline layouts are exclusive: rebuild the matching bind group.
            self.view_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("camera"),
                layout: &self.pipeline.get_bind_group_layout(0),
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.view_uniform.as_entire_binding(),
                }],
            });
            self.environment = environment::Environment::new(device, samples);
            self.graphics = graphics::GraphicLayer::new(device, samples, &self.view_uniform);
            self.fabric_maps
                .rebind(device, &self.pipeline.get_bind_group_layout(1));
        }
        if size != self.size || samples != self.samples {
            self.color_texture = Self::target(device, size, false, 1);
            self.color = self.color_texture.create_view(&Default::default());
            self.depth = Self::target(device, size, true, samples).create_view(&Default::default());
            self.msaa_color = (samples > 1).then(|| {
                Self::target(device, size, false, samples).create_view(&Default::default())
            });
            self.size = size;
            self.samples = samples;
            // A new target starts uninitialised (Direct3D 12 places it in a heap that is not
            // zeroed), and with multisampling it is only ever a resolve target: the D3D12 debug
            // layer reported it as used before initialisation (#1422) on a Windows VM. Clear it
            // once here.
            let mut clear = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("cloth-color-clear"),
            });
            clear.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("cloth-color-clear"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.color,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            self.render_state.queue.submit([clear.finish()]);
            self.render_state
                .renderer
                .write()
                .update_egui_texture_from_wgpu_texture(
                    device,
                    &self.color,
                    wgpu::FilterMode::Linear,
                    self.texture_id,
                );
        }
        // Compute projection aspect from the pre-clamp requested size so the rendered
        // image matches `Camera::project(..., rect)` 1:1 without integer-rounding drift.
        let aspect = requested[0].max(1) as f32 / requested[1].max(1) as f32;
        let matrix = camera.matrix(aspect);
        self.render_state.queue.write_buffer(
            &self.view_uniform,
            0,
            bytemuck::cast_slice(&matrix.to_cols_array()),
        );
        let eye = if camera.orthographic {
            camera.direction().extend(0.)
        } else {
            camera.eye().extend(1.)
        };
        self.render_state.queue.write_buffer(
            &self.view_uniform,
            64,
            bytemuck::cast_slice(&eye.to_array()),
        );
        self.render_state.queue.write_buffer(
            &self.view_uniform,
            80,
            bytemuck::cast_slice(&self.appearance.lighting.uniform()),
        );
        self.environment.update(
            &self.render_state.queue,
            matrix,
            &self.appearance,
            avatar,
            state,
        );
        // Each fabric's images, stored the way the shader reads them; the avatar's images go
        // in the same array, after the fabrics'.
        let stored: Vec<[Option<(&GraphicImage, LayerKind)>; 7]> = fabric_images
            .iter()
            .enumerate()
            .map(|(material, images)| {
                let texture = optics
                    .and_then(|o| o.get(material)?.as_ref())
                    .and_then(|a| a.texture.as_ref());
                let flip = texture.is_some_and(|t| t.normal_directx);
                let gloss = texture.is_some_and(|t| t.roughness_is_glossiness);
                std::array::from_fn(|k| {
                    let kind = match k {
                        0 => LayerKind::Color,
                        _ if k == image_index(MapSlot::Normal) && flip => LayerKind::FlipGreen,
                        _ if k == image_index(MapSlot::Roughness) && gloss => LayerKind::Invert,
                        _ => LayerKind::Data,
                    };
                    images[k].map(|image| (image, kind))
                })
            })
            .collect();
        // Cut-out parts (hair, eyebrows, eyelashes) keep their coverage in the mipmaps.
        let look_images: Vec<[Option<(&GraphicImage, LayerKind)>; 7]> = avatar_look
            .iter()
            .flat_map(|look| {
                std::iter::once(look.skin.map(|(image, _)| (image, LayerKind::Color))).chain(
                    look.parts.iter().map(|p| {
                        let kind = if p.cutout {
                            LayerKind::Cutout
                        } else {
                            LayerKind::Color
                        };
                        Some((p.image, kind))
                    }),
                )
            })
            .map(|image| {
                let mut all = [None; 7];
                all[0] = image;
                all
            })
            .collect();
        let mut layers = self.fabric_maps.update(
            device,
            &self.render_state.queue,
            &self.pipeline.get_bind_group_layout(1),
            &[stored.as_slice(), &look_images].concat(),
        );
        let look_layers: Vec<Option<u32>> = layers
            .split_off(fabric_images.len().min(layers.len()))
            .into_iter()
            .map(|l| l[0])
            .collect();
        let mut data = Vec::<f32>::new();
        let author_pos: Vec<Vec3> = state.x.iter().map(|p| p.as_vec3()).collect();
        let (pos, render_count): (Vec<Vec3>, usize) = match display.welded {
            Some(w) => (
                w.positions.iter().map(|p| p.as_vec3()).collect(),
                w.topology.triangles.len(),
            ),
            None => (author_pos.clone(), mesh.triangles.len()),
        };
        let render_face = |rf: usize| -> (usize, [usize; 3], [glam::DVec2; 3], bool) {
            if let Some(w) = display.welded {
                let tri = &w.topology.triangles[rf];
                (
                    tri.author_face,
                    tri.corners.map(|c| w.topology.group[c]),
                    tri.corners.map(|c| w.topology.uv[c]),
                    tri.flip_normal,
                )
            } else {
                let t = &mesh.triangles[rf];
                (rf, t.vertices, t.vertices.map(|i| mesh.uv[i]), false)
            }
        };
        // Smooth normals for strain pressure (indexed by author vertex) and for shading/rims
        // (indexed by welded group when welded, or author vertex otherwise).
        let mut author_smooth =
            if heat && matches!(display.strain_mode, StrainMode::Pressure { .. }) {
                let mut s = vec![Vec3::ZERO; author_pos.len()];
                for t in &mesh.triangles {
                    let p = t.vertices.map(|i| author_pos[i]);
                    let n = (p[1] - p[0]).cross(p[2] - p[0]);
                    for i in t.vertices {
                        s[i] += n;
                    }
                }
                for n in &mut s {
                    *n = n.normalize_or_zero();
                }
                s
            } else {
                Vec::new()
            };
        let mut smooth = vec![Vec3::ZERO; pos.len()];
        for rf in 0..render_count {
            let (_, groups, _, flip_normal) = render_face(rf);
            let p = groups.map(|i| pos[i]);
            let mut n = (p[1] - p[0]).cross(p[2] - p[0]);
            if flip_normal {
                n = -n;
            }
            for i in groups {
                smooth[i] += n;
            }
        }
        for n in &mut smooth {
            *n = n.normalize_or_zero();
        }
        if author_smooth.is_empty() && display.welded.is_none() {
            author_smooth = smooth.clone();
        }
        // Vertices emitted so far, read once the garment's faces and rims are in.
        let emitted = std::cell::Cell::new(0_u32);
        let mut triangle = |points: [Vec3; 3],
                            color: [f32; 3],
                            wire: bool,
                            normals: Option<[Vec3; 3]>,
                            roughness: f32,
                            surface: Option<Surface>| {
            let normal = (points[1] - points[0])
                .cross(points[2] - points[0])
                .normalize_or_zero();
            if normal.length_squared() < 0.5 {
                return;
            }
            for (i, p) in points.into_iter().enumerate() {
                data.extend_from_slice(&p.extend(1.0).to_array());
                data.extend_from_slice(&normals.map_or(normal, |n| n[i]).to_array());
                data.extend_from_slice(&color);
                data.push(if wire { 1.0 } else { 0.0 });
                data.extend_from_slice(&[
                    if i == 0 { 1.0 } else { 0.0 },
                    if i == 1 { 1.0 } else { 0.0 },
                    if i == 2 { 1.0 } else { 0.0 },
                ]);
                data.push(roughness);
                let surface = surface.unwrap_or(Surface::plain(color));
                data.extend_from_slice(&surface.back);
                data.extend_from_slice(&surface.uv[i]);
                data.extend_from_slice(&surface.weave);
                data.extend_from_slice(&surface.map_uv[i]);
                data.extend_from_slice(&surface.map);
                data.extend_from_slice(&surface.extra);
                data.extend_from_slice(&surface.params);
            }
            emitted.set(emitted.get() + 3);
        };
        let mut rims: Vec<ThickFace> = vec![];
        for rf in 0..render_count {
            let (face, groups, face_uv, flip_normal) = render_face(rf);
            if display
                .visible_faces
                .is_some_and(|shown| !shown.get(face).copied().unwrap_or(true))
            {
                continue;
            }
            let t = &mesh.triangles[face];
            let points = groups.map(|i| pos[i]);
            let normals = groups.map(|i| if flip_normal { -smooth[i] } else { smooth[i] });
            // The X-ray garment: a cool ghost with its triangle edges, no thickness or look.
            if let Some(xray) = display.xray {
                triangle(
                    points,
                    XRAY_GHOST,
                    true,
                    Some(normals),
                    -1.,
                    Some(Surface {
                        params: [0., 0., xray.opacity.clamp(0., 1.), 0.],
                        ..Surface::plain(XRAY_GHOST)
                    }),
                );
                continue;
            }
            let material = &materials[t.material];
            let (strain, strain_max) = match display.strain_mode {
                _ if !heat => (0., 1.),
                StrainMode::Pressure { max_pa } => {
                    let touching = collider.is_some_and(|s| {
                        t.vertices.iter().any(|i| {
                            s.penetration(
                                state.x[*i],
                                material.thickness + 2. * display.contact_tolerance_m.max(0.),
                            ) > 0.0
                        })
                    });
                    let pressure = if touching {
                        membrane_pressure(
                            &state.x,
                            t,
                            material,
                            t.vertices.map(|i| author_smooth[i].as_dvec3()),
                        )
                    } else {
                        0.
                    };
                    (pressure, max_pa)
                }
                mode => fit_value(
                    energy::stretches(&state.x, t, material),
                    material,
                    mode,
                    display.strain_max,
                ),
            };
            let contact = contacts
                && collider.is_some_and(|s| {
                    t.vertices.iter().any(|i| {
                        s.penetration(
                            state.x[*i],
                            material.thickness + 2. * display.contact_tolerance_m.max(0.),
                        ) > 0.0
                    })
                });
            let appearance = optics
                .and_then(|values| values.get(t.material))
                .and_then(Option::as_ref);
            let (color, roughness) = cloth_surface(
                appearance,
                marked_faces.is_some_and(|faces| faces.contains(&face)),
                contact,
                heat.then(|| strain_color(strain, strain_max, display.strain_gradient)),
                // The technical view is one flat colour; otherwise piece colours and tints apply.
                display.schematic.map(|s| s.garment_color).or(display
                    .face_colors
                    .and_then(|colors| colors.get(face).copied().flatten())),
            );
            // A fabric's own look (not a diagnostic colour): its back face, flipped pieces
            // swapping the two, and its weave along the grain.
            let flipped = display
                .flipped_faces
                .is_some_and(|f| f.get(face).copied().unwrap_or(false));
            let surface = (roughness >= 0.).then(|| {
                face_surface(
                    appearance.expect("custom optics have an appearance"),
                    material.grain_degrees,
                    face_uv,
                    flipped,
                    layers.get(t.material).copied().unwrap_or([None; 7]),
                    display
                        .texture_offsets
                        .and_then(|o| o.get(face).copied())
                        .unwrap_or_default(),
                )
            });
            let front_color = surface.map_or(color, |(front, _)| front);
            // A fabric that looks thick: its faces sit half the thickness either side of the
            // simulated surface, the front one towards the front.
            let half = surface
                .and(appearance)
                .map_or(0., |a| (a.render_thickness_mm / 2000.) as f32);
            if half > 0. {
                let towards_front = if flipped { half } else { -half };
                for side in [1., -1.] {
                    triangle(
                        [0, 1, 2].map(|k| points[k] + normals[k] * (towards_front * side)),
                        front_color,
                        wire,
                        Some(normals),
                        roughness,
                        surface.map(|(_, s)| s),
                    );
                }
                rims.push(ThickFace {
                    groups,
                    flip_normal,
                    towards_front,
                    color: front_color,
                    roughness,
                    look: surface.map(|(_, s)| s),
                });
            } else {
                triangle(
                    points,
                    front_color,
                    wire,
                    Some(normals),
                    roughness,
                    surface.map(|(_, s)| s),
                );
            }
        }
        // The rim of thick fabrics: a band joining their two faces along each free edge.
        emit_thick_rims(&pos, &smooth, &rims, &mut triangle);
        let ghost_end = emitted.get();
        // The X-ray view's construction lines: seams, elastic and tape lines and free edges
        // (straps, hems, necklines) as constant-width ink over a dark halo.
        let construction = display.xray.filter(|x| x.construction_lines);
        if let Some(xray) = construction {
            let eye = camera.eye();
            let world_per_px = |p: Vec3| {
                let depth = if camera.orthographic {
                    camera.distance
                } else {
                    p.distance(eye)
                };
                2. * depth * (camera.fov_radians() * 0.5).tan() / size[1].max(1) as f32
            };
            let mut ribbon = |a: Vec3, b: Vec3, px: f32, color: [f32; 3], alpha: f32| {
                let mid = (a + b) * 0.5;
                let toward = if camera.orthographic {
                    camera.direction()
                } else {
                    (eye - mid).normalize_or_zero()
                };
                let lift = toward * world_per_px(mid) * 2.;
                let side = (b - a).cross(toward).normalize_or_zero() * world_per_px(mid) * px * 0.5;
                let (a, b) = (a + lift, b + lift);
                let look = Some(Surface {
                    params: [0., 0., alpha, 1.],
                    ..Surface::plain(color)
                });
                let n = Some([toward; 3]);
                triangle([a - side, a + side, b + side], color, false, n, -1., look);
                triangle([a - side, b + side, b - side], color, false, n, -1., look);
            };
            let mut segments: Vec<([Vec3; 2], f32, [f32; 3])> = Vec::new();
            let mut edges = std::collections::HashMap::<(usize, usize), u32>::new();
            for rf in 0..render_count {
                let (face, v, _, _) = render_face(rf);
                if display
                    .visible_faces
                    .is_some_and(|shown| !shown.get(face).copied().unwrap_or(true))
                {
                    continue;
                }
                for e in 0..3 {
                    let (a, b) = (v[e], v[(e + 1) % 3]);
                    *edges.entry((a.min(b), a.max(b))).or_insert(0) += 1;
                }
            }
            for (&(a, b), &count) in &edges {
                if count == 1 {
                    segments.push(([pos[a], pos[b]], XRAY_EDGE_PX, XRAY_EDGE_INK));
                }
            }
            for line in xray.lines {
                let [a, b] = line.vertices;
                if let (Some(a), Some(b)) = (state.x.get(a), state.x.get(b)) {
                    segments.push(([a.as_vec3(), b.as_vec3()], XRAY_LINE_PX, XRAY_ELASTIC_INK));
                }
            }
            for seam in seams {
                for side in [1.0, -1.0] {
                    let points: Vec<Vec3> = seam
                        .probes
                        .iter()
                        .map(|p| {
                            p.terms
                                .iter()
                                .filter(|(_, w)| w.signum() == side)
                                .map(|(i, w)| state.x[*i] * w.abs())
                                .sum::<glam::DVec3>()
                                .as_vec3()
                        })
                        .collect();
                    for pair in points.windows(2) {
                        segments.push(([pair[0], pair[1]], XRAY_LINE_PX, XRAY_SEAM_INK));
                    }
                }
            }
            for &([a, b], px, _) in &segments {
                ribbon(a, b, px + 2., [0.02, 0.03, 0.05], 0.45);
            }
            for &([a, b], px, color) in &segments {
                ribbon(a, b, px, color, 1.);
            }
        }
        // Everything before this point is the garment (faces and thick rims, or the X-ray
        // ghost and its construction lines).
        let garment_vertices = emitted.get();
        if let Some(schematic) = display.schematic {
            let eye = camera.eye();
            let world_per_px = |p: Vec3| {
                let depth = if camera.orthographic {
                    camera.distance
                } else {
                    p.distance(eye)
                };
                2. * depth * (camera.fov_radians() * 0.5).tan() / size[1].max(1) as f32
            };
            for [a, b] in schematic_lines(mesh, state, display.visible_faces, camera, schematic) {
                let mid = (a + b) * 0.5;
                let toward = if camera.orthographic {
                    camera.direction()
                } else {
                    (eye - mid).normalize_or_zero()
                };
                // Lift the ribbon a little towards the viewer so it wins the depth test against
                // the cloth it lies on, and give it a constant on-screen width.
                let lift = toward * world_per_px(mid) * 2.;
                let side = (b - a).cross(toward).normalize_or_zero()
                    * world_per_px(mid)
                    * schematic.line_px
                    * 0.5;
                let (a, b) = (a + lift, b + lift);
                let n = Some([toward; 3]);
                triangle(
                    [a - side, a + side, b + side],
                    schematic.line_color,
                    false,
                    n,
                    -1.,
                    None,
                );
                triangle(
                    [a - side, b + side, b - side],
                    schematic.line_color,
                    false,
                    n,
                    -1.,
                    None,
                );
            }
        }
        let trims_start = emitted.get();
        for t in trims {
            triangle(
                t.points.map(|p| p.as_vec3()),
                t.color,
                false,
                None,
                0.45,
                None,
            );
        }
        let trims_end = emitted.get();
        // The X-ray view's construction lines already show the seams.
        for seam in seams.iter().filter(|_| construction.is_none()) {
            for side in [1.0, -1.0] {
                let points: Vec<_> = seam
                    .probes
                    .iter()
                    .map(|p| {
                        p.terms
                            .iter()
                            .filter(|(_, w)| w.signum() == side)
                            .map(|(i, w)| state.x[*i] * w.abs())
                            .sum::<glam::DVec3>()
                            .as_vec3()
                    })
                    .collect();
                for pair in points.windows(2) {
                    let [a, b] = [pair[0], pair[1]];
                    let d = (b - a).cross(Vec3::Z).normalize_or_zero() * 0.0013;
                    triangle(
                        [a - d, a + d, b + d],
                        [1.0, 0.72, 0.22],
                        false,
                        None,
                        -1.,
                        None,
                    );
                    triangle(
                        [a - d, b + d, b - d],
                        [1.0, 0.72, 0.22],
                        false,
                        None,
                        -1.,
                        None,
                    );
                }
            }
        }
        if let Some(s) = sphere {
            let point = |i: usize, j: usize| {
                let theta = std::f32::consts::TAU * i as f32 / 40.0;
                let phi = std::f32::consts::PI * j as f32 / 20.0;
                s.center.as_vec3()
                    + s.radius as f32
                        * Vec3::new(phi.sin() * theta.cos(), phi.cos(), phi.sin() * theta.sin())
            };
            for j in 0..20 {
                for i in 0..40 {
                    let [a, b, c, d] = [
                        point(i, j),
                        point(i + 1, j),
                        point(i, j + 1),
                        point(i + 1, j + 1),
                    ];
                    triangle([a, c, b], [0.38, 0.4, 0.46], false, None, -1., None);
                    triangle([b, c, d], [0.38, 0.4, 0.46], false, None, -1., None);
                }
            }
        }
        // Static avatar stays resident; camera transforms now happen in WGSL.
        if let Some(avatar) = avatar {
            let key = (
                avatar.vertices.as_ptr() as usize,
                avatar.triangles.as_ptr() as usize,
                display.avatar_color.map(f32::to_bits),
                avatar_look.map_or(0, |l| l.key),
                look_layers.clone(),
                colors_hash(display.avatar_vertex_colors),
            );
            if key != self.avatar_key {
                use wgpu::util::DeviceExt;
                let body = avatar_vertices(
                    avatar,
                    avatar_look,
                    &look_layers,
                    display.avatar_color,
                    display.avatar_vertex_colors,
                );
                self.avatar_count = (body.len() / VERTEX_FLOATS) as u32;
                self.avatar_key = key;
                self.avatar_buffer = Some(device.create_buffer_init(
                    &wgpu::util::BufferInitDescriptor {
                        label: Some("static avatar"),
                        contents: bytemuck::cast_slice(&body),
                        usage: wgpu::BufferUsages::VERTEX,
                    },
                ));
            }
        } else {
            self.avatar_count = 0;
            self.avatar_key = (0, 0, [0; 3], 0, vec![], 0);
            self.avatar_buffer = None;
        }
        if std::mem::take(&mut self.trace_request) {
            // The garment and its trims, the avatar and the prints: no diagnostic lines.
            let at = |v: u32| v as usize * VERTEX_FLOATS;
            let mut vertices = data[..at(garment_vertices)].to_vec();
            vertices.extend_from_slice(&data[at(trims_start)..at(trims_end)]);
            if let Some(avatar) = avatar {
                vertices.extend(avatar_vertices(
                    avatar,
                    avatar_look,
                    &look_layers,
                    display.avatar_color,
                    None,
                ));
            }
            let mut scene = path_trace::TraceScene {
                vertices,
                layers: self.fabric_maps.layers().to_vec(),
                camera: path_trace::TraceCamera::from_camera(camera),
                lighting: self.appearance.lighting.uniform(),
                look: self.appearance.clone(),
                ground_y: if avatar.is_some() { -0.005 } else { -0.4 },
            };
            scene.add_prints(graphics);
            self.trace_scene = Some(scene);
        }
        let bytes = bytemuck::cast_slice(&data);
        if bytes.len() as u64 > self.capacity {
            self.capacity = (bytes.len() as u64).next_power_of_two();
            self.vertices = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("viewport-vertices"),
                size: self.capacity,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        self.render_state
            .queue
            .write_buffer(&self.vertices, 0, bytes);
        // Prints follow the weave and relief of the fabric they lie on.
        let looks: Vec<Vec<Option<Surface>>> = graphics
            .iter()
            .map(|draw| {
                draw.triangles
                    .iter()
                    .map(|t| {
                        let appearance = optics.and_then(|v| v.get(t.fabric)?.as_ref())?;
                        let grain = materials.get(t.fabric)?.grain_degrees;
                        let layers = layers.get(t.fabric).copied().unwrap_or([None; 7]);
                        Some(
                            face_surface(
                                appearance,
                                grain,
                                t.material,
                                false,
                                layers,
                                glam::DVec2::ZERO,
                            )
                            .1,
                        )
                    })
                    .collect()
            })
            .collect();
        let maps = self
            .fabric_maps
            .bind_for(device, &self.graphics.maps_layout());
        self.graphics
            .prepare(device, &self.render_state.queue, graphics, &looks, maps);
        if display.xray.is_some() && self.xray.is_none() {
            self.xray = Some(Self::xray_pipelines(
                device,
                self.samples,
                &self.view_uniform,
            ));
        }
        let translucent_maps = if display.translucent && display.xray.is_none() {
            let (pipeline, _) = self.translucent.get_or_insert_with(|| {
                let pipeline = Self::mesh_pipeline(device, self.samples, true);
                let view = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("camera (translucent garment)"),
                    layout: &pipeline.get_bind_group_layout(0),
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: self.view_uniform.as_entire_binding(),
                    }],
                });
                (pipeline, view)
            });
            let layout = pipeline.get_bind_group_layout(1);
            Some(self.fabric_maps.bind_for(device, &layout))
        } else {
            None
        };
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("cloth-viewport"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("cloth-viewport"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: self.msaa_color.as_ref().unwrap_or(&self.color),
                    depth_slice: None,
                    resolve_target: self.msaa_color.as_ref().map(|_| &self.color),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: self
                    .timers
                    .as_ref()
                    .map(|t| wgpu::RenderPassTimestampWrites {
                        query_set: &t.query,
                        beginning_of_pass_write_index: Some(0),
                        end_of_pass_write_index: Some(1),
                    }),
                ..Default::default()
            });
            pass.set_pipeline(&self.environment.pipeline);
            pass.set_bind_group(0, &self.environment.bind, &[]);
            pass.draw(0..3, 0..1);
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.view_bind, &[]);
            pass.set_bind_group(1, &self.fabric_maps.bind, &[]);
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            // A see-through garment goes last, over everything else; the rest stays opaque.
            let see_through = if display.xray.is_some() {
                garment_vertices
            } else {
                translucent_maps.as_ref().map_or(0, |_| garment_vertices)
            };
            pass.draw(see_through..(data.len() / VERTEX_FLOATS) as u32, 0..1);
            if let Some(body) = &self.avatar_buffer {
                pass.set_vertex_buffer(0, body.slice(..));
                pass.draw(0..self.avatar_count, 0..1);
            }
            if let (Some((pipeline, view)), Some(maps)) = (&self.translucent, &translucent_maps)
                && see_through > 0
            {
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, view, &[]);
                pass.set_bind_group(1, maps, &[]);
                pass.set_vertex_buffer(0, self.vertices.slice(..));
                pass.draw(0..see_through, 0..1);
            }
            // The X-ray ghost over the avatar's depth, then its construction lines: faintly
            // where the body hides them, fully where it does not.
            if let Some(x) = self.xray.as_ref().filter(|_| display.xray.is_some()) {
                pass.set_vertex_buffer(0, self.vertices.slice(..));
                pass.set_pipeline(&x.blended);
                pass.set_bind_group(0, &x.blended_view, &[]);
                pass.draw(0..ghost_end, 0..1);
                if garment_vertices > ghost_end {
                    pass.set_pipeline(&x.hidden);
                    pass.set_bind_group(0, &x.hidden_view, &[]);
                    pass.draw(ghost_end..garment_vertices, 0..1);
                    pass.set_pipeline(&x.blended);
                    pass.set_bind_group(0, &x.blended_view, &[]);
                    pass.draw(ghost_end..garment_vertices, 0..1);
                }
            }
            self.graphics.draw(&mut pass);
        }
        if let Some(t) = &self.timers {
            encoder.resolve_query_set(&t.query, 0..2, &t.resolve, 0);
            encoder.copy_buffer_to_buffer(&t.resolve, 0, &t.read, 0, 16);
        }
        self.render_state.queue.submit([encoder.finish()]);
        self.texture_id
    }
    pub fn enable_timing(&mut self) -> bool {
        let d = &self.render_state.device;
        if !d.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return false;
        }
        self.timers = Some(Timers {
            query: d.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("viewport-timestamps"),
                ty: wgpu::QueryType::Timestamp,
                count: 2,
            }),
            resolve: d.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: 16,
                usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            }),
            read: d.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: 16,
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
        });
        true
    }
    pub fn gpu_time_ms(&self) -> Result<Option<f64>, String> {
        let Some(t) = &self.timers else {
            return Ok(None);
        };
        let bytes = read_buffer(&self.render_state.device, &t.read)?;
        let start = u64::from_le_bytes(bytes[0..8].try_into().unwrap());
        let end = u64::from_le_bytes(bytes[8..16].try_into().unwrap());
        Ok(Some(
            end.wrapping_sub(start) as f64 * self.render_state.queue.get_timestamp_period() as f64
                / 1e6,
        ))
    }
    /// The last drawn frame, RGBA rows top to bottom, and its size: the 3D view as
    /// [`Self::draw_scene`] left it, whether or not the window shows it.
    pub fn pixels(&self) -> Result<(Vec<u8>, [u32; 2]), String> {
        let row = (self.size[0] * 4).div_ceil(256) * 256;
        let d = &self.render_state.device;
        let buffer = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("viewport-image"),
            size: row as u64 * self.size[1] as u64,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = d.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.color_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            wgpu::Extent3d {
                width: self.size[0],
                height: self.size[1],
                depth_or_array_layers: 1,
            },
        );
        self.render_state.queue.submit([encoder.finish()]);
        let data = read_buffer(d, &buffer)?;
        let pixels: Vec<_> = data
            .chunks_exact(row as usize)
            .flat_map(|r| r[..(self.size[0] * 4) as usize].iter().copied())
            .collect();
        Ok((pixels, self.size))
    }
    pub fn capture(&self, path: &std::path::Path) -> Result<(), String> {
        let (pixels, [width, height]) = self.pixels()?;
        image::save_buffer(path, &pixels, width, height, image::ColorType::Rgba8)
            .map_err(|e| e.to_string())
    }
}
fn read_buffer(device: &wgpu::Device, buffer: &wgpu::Buffer) -> Result<Vec<u8>, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    buffer.map_async(wgpu::MapMode::Read, .., move |r| {
        let _ = tx.send(r);
    });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|e| e.to_string())?;
    rx.recv()
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    let data = buffer
        .get_mapped_range(..)
        .map_err(|e| e.to_string())?
        .to_vec();
    buffer.unmap();
    Ok(data)
}

/// Emit a watertight two-quad crowned bevel band along every free boundary edge of `rims`.
///
/// Keyed undirected for degree counting while preserving directed edge vertices `(u, v)`, and
/// averaging outward directions per boundary vertex so adjacent bevel quads share bit-identical
/// `top`/`mid`/`bot` vertices around curves and 90-degree corners with uniform outward winding.
fn emit_thick_rims(
    pos: &[Vec3],
    smooth: &[Vec3],
    rims: &[ThickFace],
    triangle: &mut impl FnMut([Vec3; 3], [f32; 3], bool, Option<[Vec3; 3]>, f32, Option<Surface>),
) {
    let mut edges = std::collections::HashMap::<(usize, usize), (u32, usize, usize, usize)>::new();
    for (k, thick) in rims.iter().enumerate() {
        let v = thick.groups;
        for e in 0..3 {
            let (u, w) = (v[e], v[(e + 1) % 3]);
            edges.entry((u.min(w), u.max(w))).or_insert((0, k, u, w)).0 += 1;
        }
    }
    let mut free: Vec<(usize, usize, usize, Vec3)> = Vec::new();
    let mut vertex_outward = std::collections::HashMap::<usize, Vec3>::new();
    for &(count, k, u, v_vert) in edges.values() {
        if count != 1 {
            continue;
        }
        let thick = rims[k];
        let tri_verts = thick.groups;
        let normal_at = |i: usize| {
            if thick.flip_normal {
                -smooth[i]
            } else {
                smooth[i]
            }
        };
        let third = tri_verts
            .into_iter()
            .find(|&i| i != u && i != v_vert)
            .unwrap_or(u);
        let (pu, pv) = (pos[u], pos[v_vert]);
        let mut outward = (pv - pu)
            .cross(normal_at(u) + normal_at(v_vert))
            .normalize_or_zero();
        if outward.dot(pos[third] - pu) > 0. {
            outward = -outward;
        }
        if outward.length_squared() < 1e-6 {
            continue;
        }
        *vertex_outward.entry(u).or_insert(Vec3::ZERO) += outward;
        *vertex_outward.entry(v_vert).or_insert(Vec3::ZERO) += outward;
        free.push((k, u, v_vert, outward));
    }
    free.sort_unstable_by_key(|&(k, u, v_vert, _)| (k, u.min(v_vert), u.max(v_vert)));
    for (k, mut u, mut v_vert, edge_outward) in free {
        let ThickFace {
            groups: v,
            flip_normal,
            towards_front,
            color: rim_color,
            roughness,
            look,
        } = rims[k];
        let corner = |i: usize| v.iter().position(|&c| c == i).unwrap_or(0);
        let (mut cu, mut cv) = (corner(u), corner(v_vert));
        let mut nu = vertex_outward
            .get(&u)
            .copied()
            .unwrap_or(edge_outward)
            .normalize_or_zero();
        if nu.length_squared() < 0.5 {
            nu = edge_outward;
        }
        let mut nv = vertex_outward
            .get(&v_vert)
            .copied()
            .unwrap_or(edge_outward)
            .normalize_or_zero();
        if nv.length_squared() < 0.5 {
            nv = edge_outward;
        }
        let normal_at = |i: usize| if flip_normal { -smooth[i] } else { smooth[i] };
        let top = |i: usize| pos[i] + normal_at(i) * towards_front;
        let bot = |i: usize| pos[i] - normal_at(i) * towards_front;
        let mid = |i: usize, ni: Vec3| pos[i] + ni * (towards_front.abs() * 0.90);
        if (top(v_vert) - top(u))
            .cross(mid(u, nu) - top(u))
            .dot(edge_outward)
            < 0.
        {
            std::mem::swap(&mut u, &mut v_vert);
            std::mem::swap(&mut cu, &mut cv);
            std::mem::swap(&mut nu, &mut nv);
        }
        let mid_u = mid(u, nu);
        let mid_v = mid(v_vert, nv);
        let rim_shade = rim_color.map(|c| c * 0.58);
        let rim = |corners: [usize; 3]| {
            look.map(|s| Surface {
                back: rim_shade,
                uv: corners.map(|c| s.uv[c]),
                map_uv: corners.map(|c| s.map_uv[c]),
                ..s
            })
        };
        triangle(
            [top(u), top(v_vert), mid_v],
            rim_shade,
            false,
            Some([nu, nv, nv]),
            roughness,
            rim([cu, cv, cv]),
        );
        triangle(
            [top(u), mid_v, mid_u],
            rim_shade,
            false,
            Some([nu, nv, nu]),
            roughness,
            rim([cu, cv, cu]),
        );
        triangle(
            [mid_u, mid_v, bot(v_vert)],
            rim_shade,
            false,
            Some([nu, nv, nv]),
            roughness,
            rim([cu, cv, cv]),
        );
        triangle(
            [mid_u, bot(v_vert), bot(u)],
            rim_shade,
            false,
            Some([nu, nv, nu]),
            roughness,
            rim([cu, cv, cu]),
        );
    }
}
impl Drop for Viewport {
    fn drop(&mut self) {
        self.render_state
            .renderer
            .write()
            .free_texture(&self.texture_id);
    }
}

/// Camera navigation is pure math: these tests need no GPU and no window.
#[cfg(test)]
mod tests {
    use super::*;

    fn viewport(width: f32, height: f32) -> egui::Rect {
        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::new(width, height))
    }

    fn close(actual: f32, expected: f32, tolerance: f32, what: &str) {
        assert!(
            (actual - expected).abs() <= tolerance,
            "{what}: {actual} vs {expected}"
        );
    }

    /// World point under a window position, on the focal plane through the
    /// target. This is the inverse of `Camera::project` for that plane.
    fn unproject(camera: &Camera, position: egui::Pos2, rect: egui::Rect) -> Vec3 {
        let (origin, direction) = camera.ray(position, rect);
        let (origin, direction) = (origin.as_vec3(), direction.as_vec3());
        let forward = camera.forward();
        let denominator = direction.dot(forward);
        assert!(
            denominator.abs() > 1e-6,
            "cursor ray parallel to the view axis"
        );
        origin + direction * ((camera.target - origin).dot(forward) / denominator)
    }

    #[test]
    fn presets_point_along_their_canonical_direction() {
        for preset in PresetView::ALL {
            let mut camera = Camera::default();
            let (distance, target) = (camera.distance, camera.target);
            camera.apply_preset(preset);
            let expected = preset.direction();
            let actual = camera.direction();
            assert!(
                (actual - expected).length() < 1e-5,
                "{}: {actual:?} vs {expected:?}",
                preset.label()
            );
            close(camera.distance, distance, 0., preset.label());
            assert!(
                (camera.target - target).length() == 0.,
                "{}",
                preset.label()
            );
        }
    }

    #[test]
    fn up_is_defined_and_perpendicular_at_every_preset() {
        for preset in PresetView::ALL {
            let mut camera = Camera::default();
            camera.apply_preset(preset);
            let up = camera.up();
            close(up.length(), 1., 1e-5, preset.label());
            assert!(
                up.dot(camera.direction()).abs() < 1e-5,
                "{} up is not perpendicular to the view direction",
                preset.label()
            );
            assert!(
                camera.right().length() > 0.99,
                "{} has a degenerate right vector",
                preset.label()
            );
            for orthographic in [false, true] {
                camera.orthographic = orthographic;
                assert!(
                    camera.matrix(1.6).is_finite(),
                    "{} ({orthographic}) produced a non-finite matrix",
                    preset.label()
                );
            }
        }
    }

    #[test]
    fn screen_and_world_round_trip_in_both_projections() {
        let rect = viewport(1280., 720.);
        for orthographic in [false, true] {
            let camera = Camera {
                orthographic,
                ..Default::default()
            };
            let focal = camera.target;
            for world in [
                focal,
                focal + camera.right() * 0.3 + camera.up() * 0.2,
                focal - camera.right() * 0.4 - camera.up() * 0.1,
            ] {
                let screen = camera.project(world, rect).expect("in front of the camera");
                let back = unproject(&camera, screen, rect);
                assert!(
                    (back - world).length() < 1e-3,
                    "{orthographic}: {world:?} -> {screen:?} -> {back:?}"
                );
            }
        }
    }

    #[test]
    fn zoom_keeps_the_world_point_under_the_cursor() {
        let rect = viewport(1200., 700.);
        for orthographic in [false, true] {
            let mut camera = Camera {
                orthographic,
                ..Default::default()
            };
            let cursor = egui::pos2(
                rect.left() + 0.18 * rect.width(),
                rect.top() + 0.72 * rect.height(),
            );
            let anchor = unproject(&camera, cursor, rect);
            let before = camera.project(anchor, rect).unwrap();
            let (yaw, pitch) = (camera.yaw, camera.pitch);
            camera.zoom_at(cursor, rect, 0.5);
            close(
                camera.distance,
                Camera::default().distance * 0.5,
                1e-5,
                "distance",
            );
            let after = camera.project(anchor, rect).unwrap();
            assert!(
                (after - before).length() < 0.05,
                "{orthographic}: anchor moved from {before:?} to {after:?}"
            );
            close(camera.yaw, yaw, 0., "yaw");
            close(camera.pitch, pitch, 0., "pitch");
        }
    }

    #[test]
    fn zoom_towards_the_centre_only_changes_the_distance() {
        let rect = viewport(900., 600.);
        let mut camera = Camera::default();
        let target = camera.target;
        let centre = camera.project(target, rect).unwrap();
        camera.zoom_at(rect.center(), rect, 2.);
        println!("centre drift: {:?}", (camera.target - target).length());
        // The centre ray is the view axis, so the target may only drift by the
        // f32 inverse-projection noise, and never along the screen plane.
        assert!((camera.target - target).length() < 1e-3);
        let after = camera.project(target, rect).unwrap();
        assert!((after - centre).length() < 0.05, "{after:?} vs {centre:?}");
        close(
            camera.distance,
            Camera::default().distance * 2.,
            1e-5,
            "distance",
        );
    }

    #[test]
    fn zoom_clamps_and_keeps_the_anchor() {
        let rect = viewport(800., 800.);
        let cursor = egui::pos2(rect.left() + 40., rect.top() + 660.);
        let mut camera = Camera::default();
        let anchor = unproject(&camera, cursor, rect);
        camera.zoom_at(cursor, rect, 1e6);
        close(camera.distance, MAX_DISTANCE, 1e-6, "clamped out");
        let projected = camera.project(anchor, rect).unwrap();
        assert!((projected - cursor).length() < 0.05, "{projected:?}");
        let mut camera = Camera::default();
        let anchor = unproject(&camera, cursor, rect);
        camera.zoom_at(cursor, rect, 1e-6);
        close(camera.distance, MIN_DISTANCE, 1e-6, "clamped in");
        let projected = camera.project(anchor, rect).unwrap();
        assert!((projected - cursor).length() < 0.05, "{projected:?}");
        // A non-positive factor is not a zoom and must not flip the distance.
        camera.zoom_at(cursor, rect, -1.);
        close(camera.distance, MIN_DISTANCE, 1e-6, "distance unchanged");
        camera.zoom(-4.);
        close(camera.distance, MIN_DISTANCE, 1e-6, "distance unchanged");
    }

    #[test]
    fn pan_moves_the_scene_with_the_pointer_pixel_for_pixel() {
        let rect = viewport(1000., 800.);
        let mut camera = Camera::default();
        let world = camera.target + camera.right() * 0.25 - camera.up() * 0.15;
        let delta = egui::Vec2::new(37., -21.);
        let before = camera.project(world, rect).unwrap();
        camera.pan_by(delta, rect);
        let after = camera.project(world, rect).unwrap();
        assert!(
            (after - before - delta).length() < 0.05,
            "moved {:?} instead of {delta:?}",
            after - before
        );
    }

    #[test]
    fn orbit_clamps_at_the_poles_and_keeps_the_model_upright_below_them() {
        let mut camera = Camera::default();
        camera.orbit_by(egui::Vec2::new(0., 100_000.));
        close(camera.pitch, MAX_PITCH, 1e-6, "pitch");
        camera.orbit_by(egui::Vec2::new(0., -200_000.));
        close(camera.pitch, -MAX_PITCH, 1e-6, "pitch");
        // Below the poles the camera up stays the world Y axis on screen.
        let mut camera = Camera::default();
        camera.orbit_by(egui::Vec2::new(20., 10.));
        close(camera.up().y, camera.pitch.cos(), 1e-5, "up.y");
        assert!(camera.up().y > 0., "model flipped after a small orbit");
        // The poles themselves are still upright and finite.
        for pitch in [MAX_PITCH, -MAX_PITCH] {
            camera.pitch = pitch;
            assert!(camera.up().y.abs() < 1e-5, "pole up is not horizontal");
            assert!(camera.right().length() > 0.99);
        }
    }

    #[test]
    fn field_of_view_scales_both_projections_and_is_clamped() {
        let rect = viewport(1000., 1000.);
        let offset = |camera: &Camera| {
            let p = camera.target + camera.up() * 0.1;
            (camera.project(p, rect).unwrap().y - rect.center().y).abs()
        };
        let mut camera = Camera::default();
        let wide = offset(&camera);
        camera.fov_degrees = 22.5;
        let narrow = offset(&camera);
        // Halving the angle roughly doubles the on-screen size (tan(22.5°/2) vs tan(45°/2)).
        let expected = (45f32.to_radians() * 0.5).tan() / (22.5f32.to_radians() * 0.5).tan();
        close(narrow / wide, expected, 0.01, "perspective zoom");
        camera.orthographic = true;
        let ortho_narrow = offset(&camera);
        close(
            ortho_narrow,
            narrow,
            0.5,
            "orthographic follows the same field of view",
        );
        camera.fov_degrees = 500.;
        close(
            camera.fov_radians().to_degrees(),
            120.,
            1e-4,
            "clamped high",
        );
        camera.fov_degrees = f32::NAN;
        close(
            camera.fov_radians().to_degrees(),
            DEFAULT_FOV_DEGREES,
            1e-4,
            "NaN falls back",
        );
    }

    #[test]
    fn three_quarter_views_sit_between_front_and_the_sides() {
        let front = PresetView::Front.direction();
        for (view, side) in [
            (PresetView::ThreeQuarterLeft, PresetView::Left),
            (PresetView::ThreeQuarterRight, PresetView::Right),
        ] {
            let d = view.direction();
            close(d.length(), 1., 1e-6, "unit direction");
            close(
                d.angle_between(front),
                45f32.to_radians(),
                1e-5,
                "45° from the front",
            );
            close(
                d.angle_between(side.direction()),
                45f32.to_radians(),
                1e-5,
                "45° from the side",
            );
        }
        assert_eq!(PresetView::ALL.len(), 9);
    }

    #[test]
    fn restore_brings_back_the_field_of_view() {
        let mut camera = Camera::default();
        camera.save_pose();
        camera.fov_degrees = 70.;
        assert!(camera.restore_pose());
        close(
            camera.fov_degrees,
            DEFAULT_FOV_DEGREES,
            1e-6,
            "restored field of view",
        );
    }

    #[test]
    fn orthographic_matches_the_perspective_scale_at_the_focal_plane() {
        let rect = viewport(1024., 768.);
        let mut camera = Camera::default();
        let focal_half_height = camera.distance * (camera.fov_radians() * 0.5).tan();
        let top = camera.target + camera.up() * focal_half_height;
        let perspective_top = camera.project(top, rect).unwrap();
        close(perspective_top.y, rect.top(), 0.01, "perspective framing");
        camera.orthographic = true;
        let orthographic_top = camera.project(top, rect).unwrap();
        close(orthographic_top.y, rect.top(), 0.01, "orthographic framing");
        let centre = camera.project(camera.target, rect).unwrap();
        close(centre.x, rect.center().x, 0.01, "target stays centred");
        close(centre.y, rect.center().y, 0.01, "target stays centred");
    }

    #[test]
    fn orthographic_projects_parallel_lines_onto_the_same_screen_point() {
        let rect = viewport(900., 700.);
        let mut camera = Camera {
            orthographic: true,
            ..Default::default()
        };
        let lateral = camera.right() * 0.2;
        let near = camera.target + lateral - camera.forward() * 0.4;
        let far = camera.target + lateral + camera.forward() * 0.4;
        let a = camera.project(near, rect).unwrap();
        let b = camera.project(far, rect).unwrap();
        assert!(
            (a - b).length() < 0.01,
            "orthographic is not parallel: {a:?} vs {b:?}"
        );
        // Perspective is not: the same offset shrinks with depth.
        camera.orthographic = false;
        let a = camera.project(near, rect).unwrap();
        let b = camera.project(far, rect).unwrap();
        assert!((a.x - b.x).abs() > 1., "perspective should foreshorten");
    }

    #[test]
    fn frame_fits_the_bounding_sphere_in_both_projections() {
        let rect = viewport(900., 600.);
        let center = Vec3::new(0.1, 0.9, -0.2);
        let radius = 0.6;
        for orthographic in [false, true] {
            let mut camera = Camera {
                orthographic,
                ..Default::default()
            };
            camera.frame_in(center, radius, rect);
            assert!((camera.target - center).length() < 1e-6);
            for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
                for sign in [1., -1.] {
                    let extreme = center + axis * (sign * radius);
                    let screen = camera.project(extreme, rect).unwrap();
                    assert!(
                        rect.contains(screen),
                        "{orthographic}: {screen:?} outside {rect:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn pending_frame_waits_for_the_viewport_rectangle() {
        let mut camera = Camera::default();
        let rect = viewport(400., 900.);
        camera.request_frame(Vec3::new(0., 1., 0.), 0.5);
        assert!(camera.apply_pending_frame(rect));
        assert!(
            !camera.apply_pending_frame(rect),
            "the request is consumed once"
        );
        // A narrow viewport needs more distance than a square one.
        let mut square = Camera::default();
        square.frame(Vec3::new(0., 1., 0.), 0.5);
        assert!(camera.distance > square.distance);
    }

    #[test]
    fn presets_and_frames_can_be_undone_with_restore() {
        let mut camera = Camera::default();
        let original = (camera.yaw, camera.pitch, camera.distance, camera.target);
        camera.apply_preset(PresetView::Top);
        assert!(camera.has_saved_pose());
        let (yaw, pitch) = PresetView::Top.angles();
        close(camera.yaw, yaw, 1e-6, "yaw");
        close(camera.pitch, pitch, 1e-6, "pitch");
        assert!(camera.restore_pose());
        close(camera.yaw, original.0, 0., "restored yaw");
        close(camera.pitch, original.1, 0., "restored pitch");
        close(camera.distance, original.2, 0., "restored distance");
        assert!((camera.target - original.3).length() == 0.);
        // Restore toggles back to the preset it replaced.
        assert!(camera.restore_pose());
        close(camera.pitch, pitch, 1e-6, "toggled pitch");
        assert!(!Camera::default().restore_pose(), "nothing saved yet");
    }

    #[test]
    fn reset_view_keeps_the_projection_mode() {
        let mut camera = Camera::default();
        camera.apply_preset(PresetView::Bottom);
        camera.toggle_projection();
        camera.frame_in(Vec3::new(1., 1., 1.), 2., viewport(800., 600.));
        camera.reset_view();
        let default = Camera::default();
        close(camera.yaw, default.yaw, 0., "yaw");
        close(camera.distance, default.distance, 0., "distance");
        assert!(
            camera.orthographic,
            "the projection choice survives a reset"
        );
    }
    #[test]
    fn diagnostic_overlays_keep_precedence_over_custom_optics() {
        let optics = crate::garment::appearance::FabricAppearance {
            color_srgb: [255, 0, 0],
            roughness: 0.3,
            ..Default::default()
        };
        assert_eq!(
            cloth_surface(None, false, false, None, None),
            ([0.91, 0.92, 0.94], -1.)
        );
        assert_eq!(
            cloth_surface(Some(&optics), false, false, None, None),
            ([1., 0., 0.], 0.3)
        );
        assert_eq!(
            cloth_surface(Some(&optics), true, true, Some(STRAIN_BANDS[7]), None),
            ([1., 0.23, 0.10], -1.)
        );
        assert_eq!(
            cloth_surface(Some(&optics), false, true, Some(STRAIN_BANDS[7]), None),
            ([1., 0.2, 0.25], -1.)
        );
        assert_eq!(
            cloth_surface(Some(&optics), false, false, Some(STRAIN_BANDS[7]), None).1,
            -1.
        );
    }
    #[test]
    fn piece_colours_replace_the_fabric_but_not_the_fit_map() {
        let optics = crate::garment::appearance::FabricAppearance {
            color_srgb: [255, 0, 0],
            roughness: 0.3,
            ..Default::default()
        };
        let tint = Some([0.2, 0.4, 0.9]);
        assert_eq!(
            cloth_surface(Some(&optics), false, false, None, tint),
            ([0.2, 0.4, 0.9], -1.)
        );
        assert_eq!(
            cloth_surface(Some(&optics), false, false, Some(STRAIN_BANDS[0]), tint).0,
            STRAIN_BANDS[0]
        );
    }
    #[test]
    fn strain_bands_split_the_range_in_eight_equal_steps() {
        assert_eq!(strain_band(0.0, 0.1), 0);
        assert_eq!(strain_band(0.0124, 0.1), 0);
        assert_eq!(strain_band(0.0126, 0.1), 1);
        assert_eq!(strain_band(0.05, 0.1), 4);
        assert_eq!(strain_band(0.0999, 0.1), 7);
        assert_eq!(
            strain_band(0.5, 0.1),
            7,
            "past the maximum stays in the last band"
        );
        assert_eq!(strain_band(0.05, 0.2), 2, "a wider range lowers the band");
        assert_eq!(strain_band(f64::NAN, 0.1), 0);
        assert_eq!(strain_band(0.05, 0.0), 0);
    }
    #[test]
    fn schematic_lines_trace_free_edges_and_folds() {
        use crate::model::{Mesh, State, Triangle};
        use glam::{DMat2, DVec2, DVec3};
        let triangle = |vertices: [usize; 3]| Triangle {
            vertices,
            rest: [DVec2::ZERO; 3],
            inv_dm: DMat2::IDENTITY,
            area: 1.,
            material: 0,
        };
        let mesh = |x: Vec<DVec3>| {
            (
                Mesh {
                    uv: vec![DVec2::ZERO; x.len()],
                    triangles: vec![triangle([0, 1, 2]), triangle([0, 2, 3])],
                    hinges: vec![],
                    rest_area: vec![],
                    masses: vec![],
                    pins: vec![],
                },
                State {
                    v: vec![DVec3::ZERO; x.len()],
                    x,
                    time: 0.,
                },
            )
        };
        let options = Schematic {
            garment_color: [1.; 3],
            line_color: [0.; 3],
            line_px: 1.5,
            silhouette: true,
            outlines: true,
        };
        // A flat square facing the default camera: four free edges, no fold.
        let camera = Camera::new(0., 0., 3., Vec3::ZERO);
        let flat = vec![
            DVec3::new(-0.5, -0.5, 0.),
            DVec3::new(0.5, -0.5, 0.),
            DVec3::new(0.5, 0.5, 0.),
            DVec3::new(-0.5, 0.5, 0.),
        ];
        let (m, s) = mesh(flat.clone());
        assert_eq!(schematic_lines(&m, &s, None, &camera, options).len(), 4);
        // Folded over the diagonal (behind the first half) so the second half faces away: the
        // diagonal becomes a silhouette line.
        let mut folded = flat;
        folded[3] = DVec3::new(0.5, -0.5, -0.2);
        let (m, s) = mesh(folded);
        let lines = schematic_lines(&m, &s, None, &camera, options);
        assert_eq!(lines.len(), 5, "four edges plus the fold");
        let only_folds = Schematic {
            outlines: false,
            ..options
        };
        assert_eq!(schematic_lines(&m, &s, None, &camera, only_folds).len(), 1);
        // Hidden triangles contribute nothing; the remaining one shows three free edges.
        assert_eq!(
            schematic_lines(&m, &s, Some(&[true, false]), &camera, options).len(),
            3
        );
    }
    #[test]
    fn strain_gradient_runs_through_the_eight_colours() {
        let close = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-6);
        assert!(close(strain_color(0.0, 0.2, true), STRAIN_BANDS[0]));
        assert!(close(strain_color(0.2, 0.2, true), STRAIN_BANDS[7]));
        assert!(close(strain_color(0.9, 0.2, true), STRAIN_BANDS[7]));
        // Each colour sits at k/7 of the range; halfway between two is their mean.
        let mid = strain_color(0.2 * 2.5 / 7., 0.2, true);
        let mean = [0, 1, 2].map(|k| (STRAIN_BANDS[2][k] + STRAIN_BANDS[3][k]) * 0.5);
        assert!(close(mid, mean), "{mid:?} vs {mean:?}");
        assert_eq!(strain_color(0.05, 0.2, false), STRAIN_BANDS[2]);
        assert_eq!(strain_color(f64::NAN, 0.2, true), STRAIN_BANDS[0]);
    }

    #[test]
    fn clamp_target_size_preserves_aspect_ratio_and_bounds() {
        let wide = clamp_target_size([5944, 3104], 4096);
        assert_eq!(wide, [4096, 2139]);
        assert!(wide[0] <= 4096 && wide[1] <= 4096);
        let wide_expected = 5944.0_f64 / 3104.0;
        let wide_actual = wide[0] as f64 / wide[1] as f64;
        assert!(
            (wide_actual - wide_expected).abs() < 1e-3,
            "wide aspect drifted: {wide_actual} vs {wide_expected}"
        );

        let tall = clamp_target_size([2400, 5200], 4096);
        assert_eq!(tall, [1890, 4096]);
        assert!(tall[0] <= 4096 && tall[1] <= 4096);
        let tall_expected = 2400.0_f64 / 5200.0;
        let tall_actual = tall[0] as f64 / tall[1] as f64;
        assert!(
            (tall_actual - tall_expected).abs() < 1e-3,
            "tall aspect drifted: {tall_actual} vs {tall_expected}"
        );

        assert_eq!(clamp_target_size([1600, 900], 4096), [1600, 900]);
        assert_eq!(clamp_target_size([0, 6000], 4096), [1, 4096]);
        assert_eq!(clamp_target_size([6000, 0], 4096), [4096, 1]);
        assert_eq!(clamp_target_size([0, 0], 4096), [1, 1]);
        assert_eq!(clamp_target_size([5944, 3104], 1), [1, 1]);
        assert_eq!(clamp_target_size([0, 6000], 1), [1, 1]);
        assert_eq!(clamp_target_size([5944, 3104], 0), [1, 1]);
    }

    #[test]
    fn wide_supersampled_target_matches_camera_projection() {
        let rect = viewport(1486., 776.);
        let requested = [(rect.width() * 4.) as u32, (rect.height() * 4.) as u32];
        assert_eq!(requested, [5944, 3104]);
        let clamped = clamp_target_size(requested, 4096);
        assert_eq!(clamped, [4096, 2139]);
        let requested_aspect = requested[0].max(1) as f32 / requested[1].max(1) as f32;

        let project_via_matrix = |matrix: Mat4, world: Vec3| {
            let clip = matrix * world.extend(1.);
            assert!(clip.w > 1e-6);
            let ndc = clip.truncate() / clip.w;
            egui::pos2(
                rect.left() + (ndc.x * 0.5 + 0.5) * rect.width(),
                rect.top() + (0.5 - ndc.y * 0.5) * rect.height(),
            )
        };

        for orthographic in [false, true] {
            let camera = Camera {
                orthographic,
                ..Default::default()
            };
            let world = camera.target + camera.right() * 0.35 + camera.up() * 0.2;
            let expected = camera.project(world, rect).unwrap();
            let rendered = project_via_matrix(camera.matrix(requested_aspect), world);
            assert!(
                (rendered - expected).length() < 1e-4,
                "orthographic={orthographic}: {rendered:?} vs {expected:?}"
            );

            // Equal horizontal and vertical world offsets at the target plane map to equal
            // screen distances (no horizontal stretch).
            let centre = project_via_matrix(camera.matrix(requested_aspect), camera.target);
            let right_px = (project_via_matrix(
                camera.matrix(requested_aspect),
                camera.target + camera.right() * 0.25,
            ) - centre)
                .length();
            let up_px = (project_via_matrix(
                camera.matrix(requested_aspect),
                camera.target + camera.up() * 0.25,
            ) - centre)
                .length();
            close(right_px, up_px, 1e-3, "isotropic screen scale");

            // Sanity check: independent per-axis clamping would have stretched horizontally.
            let broken_aspect = 4096.0_f32 / 3104.0_f32;
            let broken = project_via_matrix(camera.matrix(broken_aspect), world);
            assert!(
                (broken.x - expected.x).abs() > 50.,
                "independent clamp should produce measurable horizontal stretch"
            );
        }
    }
}

#[cfg(test)]
mod face_tests {
    use super::*;
    use crate::garment::appearance::{FabricAppearance, Weave, WeaveKind};

    #[test]
    fn faces_show_front_and_back_colours_and_flipping_swaps_them() {
        let a = FabricAppearance {
            color_srgb: [200, 30, 30],
            back_color_srgb: Some([30, 30, 200]),
            ..Default::default()
        };
        let uv = [glam::DVec2::ZERO, glam::DVec2::X, glam::DVec2::Y];
        let (front, s) = face_surface(&a, 0., uv, false, [None; 7], glam::DVec2::ZERO);
        assert!(
            front[0] > front[2] && s.back[2] > s.back[0],
            "red front, blue back"
        );
        let (front, s) = face_surface(&a, 0., uv, true, [None; 7], glam::DVec2::ZERO);
        assert!(
            front[2] > front[0] && s.back[0] > s.back[2],
            "flipped: blue front, red back"
        );
        // Without a back colour both faces are the front colour.
        let plain = FabricAppearance::default();
        let (front, s) = face_surface(&plain, 0., uv, true, [None; 7], glam::DVec2::ZERO);
        assert_eq!(front, s.back);
    }

    #[test]
    fn the_weave_follows_the_grain() {
        let a = FabricAppearance {
            weave: Some(Weave {
                kind: WeaveKind::Twill,
                spacing_mm: 2.,
                contrast: 0.5,
            }),
            ..Default::default()
        };
        let uv = [
            glam::DVec2::ZERO,
            glam::DVec2::new(0.01, 0.),
            glam::DVec2::Y,
        ];
        let (_, s) = face_surface(&a, 90., uv, false, [None; 7], glam::DVec2::ZERO);
        assert_eq!(s.weave, [2., 0.002, 0.5]);
        // A quarter-turned grain: the material x direction runs across the warp.
        assert!(
            s.uv[1][0].abs() < 1e-9 && (s.uv[1][1] + 0.01).abs() < 1e-7,
            "{:?}",
            s.uv
        );
    }

    #[test]
    fn a_fabric_texture_repeats_along_the_grain_on_its_layer() {
        use crate::garment::appearance::FabricTexture;
        let a = FabricAppearance {
            texture: Some(FabricTexture {
                asset_id: "image_1".into(),
                width_mm: 50.,
                height_mm: 25.,
                rotation_degrees: 0.,
                relief_mm: 0.5,
                ..Default::default()
            }),
            ..Default::default()
        };
        let uv = [
            glam::DVec2::ZERO,
            glam::DVec2::new(0.1, 0.),
            glam::DVec2::new(0., 0.05),
        ];
        let (_, s) = face_surface(
            &a,
            0.,
            uv,
            false,
            [Some(2), None, Some(3), None, None, None, None],
            glam::DVec2::ZERO,
        );
        assert_eq!(s.map, [2., 0.0005, -1., 3.]);
        // 10 cm along the warp is two 5 cm repeats; 5 cm along the weft is two 2.5 cm ones.
        assert_eq!(s.map_uv[1], [2., 0.]);
        assert_eq!(s.map_uv[2], [0., 2.]);
        // Without a loaded image (no layer) the face shows no texture.
        let (_, s) = face_surface(&a, 0., uv, false, [None; 7], glam::DVec2::ZERO);
        assert_eq!(s.map, [-1., 0., -1., -1.]);
        // A quarter-turned grain turns the repeat with it.
        let (_, s) = face_surface(
            &a,
            90.,
            uv,
            false,
            [Some(0), None, None, None, None, None, None],
            glam::DVec2::ZERO,
        );
        assert!((s.map_uv[1][0]).abs() < 1e-6 && (s.map_uv[1][1] + 4.).abs() < 1e-5);
    }
}

#[cfg(test)]
mod pressure_tests {
    use super::*;
    use crate::{
        authoring::{self, Command},
        garment::{CompiledGarment, meshing::MeshingSettings, presets},
    };
    use glam::{DVec2, DVec3};

    /// A 30 × 20 cm piece wrapped round a vertical cylinder of radius `r`, stretched by
    /// `stretch` across its width, with the cylinder's exact normals.
    fn wrapped(r: f64, stretch: f64) -> (CompiledGarment, Vec<DVec3>, Vec<DVec3>) {
        let points = [[0., 0.], [0.3, 0.], [0.3, 0.2], [0., 0.2]];
        let template = authoring::apply(
            &presets::basic(presets::GarmentKind::Tshirt, 0),
            Command::Polygon {
                points: points.iter().map(|p| DVec2::from_array(*p)).collect(),
                tangents: vec![DVec2::ZERO; 4],
                meshing: MeshingSettings {
                    target_edge_m: 0.01,
                    ..Default::default()
                },
                fabric: "woven-reference".into(),
                replace: true,
            },
        )
        .unwrap()
        .template;
        let g = template.compile().unwrap();
        let (x, n) = g
            .mesh
            .uv
            .iter()
            .map(|uv| {
                let a = uv.x * stretch / r;
                (
                    DVec3::new(r * a.sin(), -uv.y, r * a.cos()),
                    DVec3::new(a.sin(), 0., a.cos()),
                )
            })
            .unzip();
        (g, x, n)
    }

    fn mean_pressure(g: &CompiledGarment, x: &[DVec3], n: &[DVec3]) -> f64 {
        let values: Vec<f64> = g
            .mesh
            .triangles
            .iter()
            .map(|t| membrane_pressure(x, t, &g.materials[t.material], t.vertices.map(|i| n[i])))
            .collect();
        values.iter().sum::<f64>() / values.len() as f64
    }

    #[test]
    fn a_stretched_wrap_presses_with_its_tension_over_the_radius() {
        let (g, x, n) = wrapped(0.1, 1.05);
        // The width runs along the warp at grain 0°, along the weft at 90°.
        let m = &g.materials[0];
        let modulus = match m.grain_degrees.rem_euclid(180.) {
            0. => m.warp,
            90. => m.weft,
            other => panic!("unexpected grain {other}°"),
        };
        let expected = modulus * 0.05 / 0.1;
        let mean = mean_pressure(&g, &x, &n);
        assert!(
            (mean - expected).abs() < 0.03 * expected,
            "{mean} Pa vs {expected} Pa"
        );
        // Twice the radius, half the pressure.
        let (g, x, n) = wrapped(0.2, 1.05);
        let wide = mean_pressure(&g, &x, &n);
        assert!((wide / mean - 0.5).abs() < 0.03, "{wide} vs {mean}");
        // Unstretched cloth presses next to nothing, however curved (the chords of the wrap
        // are a hair shorter or longer than the arcs).
        let (g, x, n) = wrapped(0.1, 1.0);
        let slack = mean_pressure(&g, &x, &n);
        assert!(slack < 0.01 * mean, "{slack} vs {mean}");
    }
}

#[cfg(test)]
mod comfort_tests {
    use super::*;

    fn srgb(c: [f32; 3]) -> [u8; 3] {
        c.map(|v| {
            let s = if v <= 0.003_130_8 {
                v * 12.92
            } else {
                1.055 * v.powf(1. / 2.4) - 0.055
            };
            (s.clamp(0., 1.) * 255.).round() as u8
        })
    }

    #[test]
    fn the_ramp_hits_every_stop_and_scales_with_the_maximum() {
        for (kpa, hex) in COMFORT_STOPS {
            assert_eq!(srgb(comfort_ramp(kpa, 8.)), hex, "{kpa} kPa");
            // On a 0–4 kPa scale every stop sits at half its pressure.
            assert_eq!(
                srgb(comfort_ramp(kpa * 0.5, 4.)),
                hex,
                "{kpa} kPa at half scale"
            );
        }
        assert_eq!(srgb(comfort_ramp(50., 8.)), [0xb8, 0x1d, 0x22]);
        assert_eq!(srgb(comfort_ramp(f64::NAN, 8.)), [0x1a, 0x3a, 0x52]);
    }

    #[test]
    fn unloaded_skin_stays_legible_and_blends_into_the_ramp() {
        let base = AVATAR_COLOR;
        let quiet = comfort_color(0., 8., base);
        assert_eq!(quiet, comfort_color(0.04, 8., base));
        // Desaturated, not replaced: warmer red than blue still, but closer together.
        assert!(quiet[0] > quiet[2] && quiet[0] - quiet[2] < base[0] - base[2]);
        assert_eq!(comfort_color(0.2, 8., base), comfort_ramp(0.2, 8.));
        let mid = comfort_color(0.1, 8., base);
        assert!(mid != quiet && mid != comfort_ramp(0.1, 8.));
    }

    #[test]
    fn xray_shader_validates_without_gpu() {
        let module = naga::front::wgsl::parse_str(XRAY_WGSL).unwrap();
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap();
    }

    #[test]
    fn vertex_colours_replace_the_avatar_colour_and_key_the_buffer() {
        let avatar = SurfaceMesh {
            vertices: vec![glam::DVec3::ZERO, glam::DVec3::X, glam::DVec3::Y],
            triangles: vec![[0, 1, 2]],
        };
        let colors = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
        let plain = avatar_vertices(&avatar, None, &[], AVATAR_COLOR, None);
        let mapped = avatar_vertices(&avatar, None, &[], AVATAR_COLOR, Some(&colors));
        assert_eq!(plain.len(), mapped.len());
        // Colour floats sit after position (4) and normal (3).
        for (k, c) in colors.iter().enumerate() {
            let at = k * VERTEX_FLOATS + 7;
            assert_eq!(&mapped[at..at + 3], c);
            assert_eq!(&plain[at..at + 3], &AVATAR_COLOR);
        }
        // A map of the wrong length is ignored.
        let short = avatar_vertices(&avatar, None, &[], AVATAR_COLOR, Some(&colors[..2]));
        assert_eq!(short, plain);
        assert_eq!(colors_hash(None), 0);
        assert_ne!(colors_hash(Some(&colors)), 0);
        assert_ne!(colors_hash(Some(&colors)), colors_hash(Some(&colors[..2])));
    }

    #[test]
    fn thick_rim_is_watertight_and_uniformly_outward_wound() {
        use crate::model::{Material, Pattern, Scene};
        let (mesh, state) = Pattern {
            width: 0.24,
            height: 0.12,
            nx: 4,
            ny: 2,
        }
        .build(&Material::default(), Scene::Hanging)
        .unwrap();
        let mut smooth = vec![Vec3::ZERO; state.x.len()];
        for t in &mesh.triangles {
            let p = t.vertices.map(|i| state.x[i].as_vec3());
            let n = (p[1] - p[0]).cross(p[2] - p[0]);
            for i in t.vertices {
                smooth[i] += n;
            }
        }
        for n in &mut smooth {
            *n = n.normalize_or_zero();
        }
        let bit_key = |p: Vec3| [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()];
        for towards_front in [-0.0012_f32, 0.0012_f32] {
            let mut all_tris: Vec<[Vec3; 3]> = Vec::new();
            let mut rims: Vec<ThickFace> = Vec::new();
            let pos: Vec<Vec3> = state.x.iter().map(|p| p.as_vec3()).collect();
            for t in &mesh.triangles {
                let pts = t.vertices.map(|i| pos[i]);
                let nrm = t.vertices.map(|i| smooth[i]);
                for side in [1., -1.] {
                    all_tris.push([0, 1, 2].map(|k| pts[k] + nrm[k] * (towards_front * side)));
                }
                rims.push(ThickFace {
                    groups: t.vertices,
                    flip_normal: false,
                    towards_front,
                    color: [0.8, 0.8, 0.8],
                    roughness: 0.5,
                    look: None,
                });
            }
            let mut rim_tris: Vec<([Vec3; 3], [Vec3; 3])> = Vec::new();
            let mut collect = |pts: [Vec3; 3],
                               _color: [f32; 3],
                               _wire: bool,
                               normals: Option<[Vec3; 3]>,
                               _roughness: f32,
                               _surface: Option<Surface>| {
                let n = normals.expect("rim emits explicit vertex normals");
                rim_tris.push((pts, n));
                all_tris.push(pts);
            };
            emit_thick_rims(&pos, &smooth, &rims, &mut collect);
            assert_eq!(rim_tris.len(), 2 * (4 + 2) * 4, "4 rim tris per free edge");
            let mut edge_counts = std::collections::HashMap::<([u32; 3], [u32; 3]), usize>::new();
            for tri in &all_tris {
                for e in 0..3 {
                    let ka = bit_key(tri[e]);
                    let kb = bit_key(tri[(e + 1) % 3]);
                    let key = if ka <= kb { (ka, kb) } else { (kb, ka) };
                    *edge_counts.entry(key).or_insert(0) += 1;
                }
            }
            let open_edges = edge_counts.values().filter(|&&c| c < 2).count();
            assert_eq!(
                open_edges, 0,
                "towards_front={towards_front}: found {open_edges} open bevel/corner edges"
            );
            for (idx, (pts, n)) in rim_tris.iter().enumerate() {
                let geom = (pts[1] - pts[0]).cross(pts[2] - pts[0]);
                assert!(geom.length() > 1e-8, "degenerate rim triangle #{idx}");
                for corner_n in n {
                    assert!(
                        geom.dot(*corner_n) > 0.,
                        "towards_front={towards_front}: rim triangle #{idx} wound inward"
                    );
                }
            }
        }
    }
}
