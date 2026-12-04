//! glTF 2.0 export of the garment, optionally with the avatar and a recorded take.
//!
//! Independently implemented from the Khronos glTF 2.0.1 specification:
//! https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html
//!
//! The garment is one mesh with a primitive per fabric. Each fabric becomes a metallic-
//! roughness material with its colour, roughness and metalness, double-sided like cloth, and its
//! image texture (embedded) when it has one, with its maps where glTF has a place for them:
//! the normal map (made OpenGL-handed), roughness and metalness packed into one image, ambient
//! occlusion, and opacity in the colour image's alpha (cut out at one half). glTF has no
//! displacement, so a displacement map is left out. Texture coordinates then count image
//! repeats along the grain, otherwise they are the pattern's warp and weft in metres. A second
//! set of texture coordinates (`TEXCOORD_1`) holds the garment's UV layout, every piece's island
//! in the unit square (see [`crate::garment::uv_layout`]), for baking and texture painting
//! elsewhere. Triangles are wound so
//! the fabric's front face (opposite the solver's winding normal, or along it on a flipped
//! piece) is glTF's front face, as the editor draws it. Vertices stay split along seams, each
//! piece keeping its own texture coordinates. Units are metres, Y up.
//!
//! A take becomes morph targets, one per frame after the first, and an animation of the
//! mesh's weights with one key per frame: blending linearly between neighbouring targets is
//! exactly the linear interpolation of the cloth between frames. The avatar, when included,
//! moves the same way.
use crate::{
    avatar::SurfaceMesh,
    avatar_animation::Take,
    avatar_rig::Rig,
    garment::appearance::MapSlot,
    garment::{CompiledGarment, GarmentTemplate},
    model::State,
};
use glam::{DVec2, DVec3};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

const ARRAY_BUFFER: u32 = 34962;
const ELEMENT_ARRAY_BUFFER: u32 = 34963;
const UNSIGNED_SHORT: u32 = 5123;
const UNSIGNED_INT: u32 = 5125;
const FLOAT: u32 = 5126;

/// Export options for glTF 2.0 / GLB.
#[derive(Clone, Debug, Default)]
pub struct GltfOptions<'a> {
    /// Weld each seam's two edges vertex-to-vertex (see [`crate::weld`]), sharing 3D positions,
    /// normals, and transferred skin weights along seams while keeping per-piece UVs. Ignored when
    /// `retopology` is set.
    pub weld: bool,
    /// Remesh each piece into grain-aligned quads of this edge size in metres (see
    /// [`crate::retopology`]), splitting each quad into two front-wound triangles for glTF
    /// `mode: 4`.
    pub retopology: Option<f64>,
    /// Rig whose skeleton is emitted as a glTF `skin` and whose skin weights are transferred onto
    /// the garment (and attached directly to the avatar when its vertex count matches).
    ///
    /// **Bind-pose contract:** joint `translation`/`rotation` and `inverseBindMatrices` come from
    /// [`Rig::bind_transforms`], which places every bone at `rig.bones[i].head`. Therefore `rig`
    /// must be in the **same pose** as the exported garment (`state` or `take` frame 0) and
    /// `avatar` surface—either export in rest pose, or pass `&rig.in_pose(&pose)` for a posed
    /// fitting. Using `weld: true` alongside `skin` is recommended so seam sides share identical
    /// smoothed weights.
    pub skin: Option<&'a Rig>,
    /// The avatar body surface the skin weights are transferred from, in the same pose as `skin`.
    /// `None` uses `scene.avatar`; set it when the scene's avatar is left out of the export or has
    /// scene objects merged into it, so the garment still takes its weights from the bare body.
    pub skin_surface: Option<&'a SurfaceMesh>,
}

/// What to write.
pub struct GltfScene<'a> {
    pub template: &'a GarmentTemplate,
    pub garment: &'a CompiledGarment,
    /// The cloth as it is shown; with a take, its first frame is used instead.
    pub state: &'a State,
    /// Image files of fabric textures, by asset ID.
    pub images: &'a [(String, PathBuf)],
    /// The avatar (and scene objects) as one surface.
    pub avatar: Option<&'a SurfaceMesh>,
    /// A recorded take of the cloth, and the avatar's vertices at each of its frames.
    pub take: Option<(&'a Take, Option<Vec<Vec<DVec3>>>)>,
}

/// Binary payload and the JSON that indexes it.
struct Builder {
    json: Value,
    bin: Vec<u8>,
}

impl Builder {
    fn new() -> Self {
        Self {
            json: json!({
                "asset": {"version": "2.0", "generator": "FashionCraft"},
                "scene": 0,
                "scenes": [{"nodes": []}],
                "nodes": [],
                "meshes": [],
                "materials": [],
                "accessors": [],
                "bufferViews": [],
                "buffers": [],
            }),
            bin: Vec::new(),
        }
    }

    fn push(&mut self, key: &str, value: Value) -> usize {
        let list = self.json[key].as_array_mut().unwrap();
        list.push(value);
        list.len() - 1
    }

    fn view(&mut self, bytes: &[u8], target: Option<u32>) -> usize {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        let offset = self.bin.len();
        self.bin.extend_from_slice(bytes);
        let mut view = json!({"buffer": 0, "byteOffset": offset, "byteLength": bytes.len()});
        if let Some(target) = target {
            view["target"] = json!(target);
        }
        self.push("bufferViews", view)
    }

    /// Float vectors of `width` components; positions get the bounds the format requires.
    fn floats(&mut self, data: &[f32], width: usize, bounds: bool) -> usize {
        let bytes: Vec<u8> = data.iter().flat_map(|v| v.to_le_bytes()).collect();
        let view = self.view(&bytes, Some(ARRAY_BUFFER));
        let kind = ["SCALAR", "VEC2", "VEC3", "VEC4"][width - 1];
        let mut accessor = json!({
            "bufferView": view, "componentType": FLOAT, "count": data.len() / width, "type": kind,
        });
        if bounds {
            let mut lo = vec![f32::INFINITY; width];
            let mut hi = vec![f32::NEG_INFINITY; width];
            for chunk in data.chunks(width) {
                for (k, v) in chunk.iter().enumerate() {
                    lo[k] = lo[k].min(*v);
                    hi[k] = hi[k].max(*v);
                }
            }
            accessor["min"] = json!(lo);
            accessor["max"] = json!(hi);
        }
        self.push("accessors", accessor)
    }

    /// Animation inputs and outputs: scalars, not vertex data.
    fn scalars(&mut self, data: &[f32], bounds: bool) -> usize {
        let bytes: Vec<u8> = data.iter().flat_map(|v| v.to_le_bytes()).collect();
        let view = self.view(&bytes, None);
        let mut accessor = json!({
            "bufferView": view, "componentType": FLOAT, "count": data.len(), "type": "SCALAR",
        });
        if bounds {
            let lo = data.iter().copied().fold(f32::INFINITY, f32::min);
            let hi = data.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            accessor["min"] = json!([lo]);
            accessor["max"] = json!([hi]);
        }
        self.push("accessors", accessor)
    }

    fn indices(&mut self, data: &[u32]) -> usize {
        let bytes: Vec<u8> = data.iter().flat_map(|v| v.to_le_bytes()).collect();
        let view = self.view(&bytes, Some(ELEMENT_ARRAY_BUFFER));
        self.push(
            "accessors",
            json!({"bufferView": view, "componentType": UNSIGNED_INT, "count": data.len(), "type": "SCALAR"}),
        )
    }

    /// Joint index attribute (`JOINTS_0` / `JOINTS_1`): `UNSIGNED_SHORT` `VEC4`.
    fn joints_u16(&mut self, data: &[u16]) -> usize {
        let bytes: Vec<u8> = data.iter().flat_map(|v| v.to_le_bytes()).collect();
        let view = self.view(&bytes, Some(ARRAY_BUFFER));
        self.push(
            "accessors",
            json!({
                "bufferView": view,
                "componentType": UNSIGNED_SHORT,
                "count": data.len() / 4,
                "type": "VEC4",
            }),
        )
    }

    /// Column-major 4×4 matrices (e.g. `inverseBindMatrices`), with no `bufferView.target`.
    fn mat4s(&mut self, data: &[f32]) -> usize {
        let bytes: Vec<u8> = data.iter().flat_map(|v| v.to_le_bytes()).collect();
        let view = self.view(&bytes, None);
        self.push(
            "accessors",
            json!({
                "bufferView": view,
                "componentType": FLOAT,
                "count": data.len() / 16,
                "type": "MAT4",
            }),
        )
    }

    /// Pack per-vertex `(bone, weight)` lists into glTF `JOINTS_0`/`WEIGHTS_0` and, whenever any
    /// vertex carries 5–8 influences, `JOINTS_1`/`WEIGHTS_1`, renormalized to sum to `1.0f32`.
    fn skin_attributes(
        &mut self,
        weights: &[Vec<(usize, f64)>],
    ) -> (usize, usize, Option<(usize, usize)>) {
        let has_second = weights.iter().any(|w| w.len() > 4);
        let max_slots = if has_second { 8 } else { 4 };
        let mut j0 = Vec::with_capacity(weights.len() * 4);
        let mut w0 = Vec::with_capacity(weights.len() * 4);
        let mut j1 = if has_second {
            Vec::with_capacity(weights.len() * 4)
        } else {
            Vec::new()
        };
        let mut w1 = if has_second {
            Vec::with_capacity(weights.len() * 4)
        } else {
            Vec::new()
        };
        for row in weights {
            let mut jf = [0u16; 8];
            let mut wf = [0.0f32; 8];
            let mut sum = 0.0f32;
            for (slot, &(bone, weight)) in row.iter().take(max_slots).enumerate() {
                let val = (weight as f32).max(0.0);
                if val > 0.0 {
                    jf[slot] = bone as u16;
                    wf[slot] = val;
                    sum += val;
                }
            }
            if sum > 0.0 {
                for x in wf.iter_mut().take(max_slots) {
                    *x /= sum;
                }
                if let Some((best, _)) = wf[..max_slots]
                    .iter()
                    .copied()
                    .enumerate()
                    .max_by(|a, b| a.1.total_cmp(&b.1))
                {
                    let exact_sum: f32 = wf[..max_slots].iter().sum();
                    wf[best] = (wf[best] + (1.0 - exact_sum)).max(0.0);
                }
            } else {
                jf[0] = 0;
                wf[0] = 1.0;
            }
            j0.extend_from_slice(&jf[0..4]);
            w0.extend_from_slice(&wf[0..4]);
            if has_second {
                j1.extend_from_slice(&jf[4..8]);
                w1.extend_from_slice(&wf[4..8]);
            }
        }
        let j0_acc = self.joints_u16(&j0);
        let w0_acc = self.floats(&w0, 4, false);
        let second = has_second.then(|| (self.joints_u16(&j1), self.floats(&w1, 4, false)));
        (j0_acc, w0_acc, second)
    }

    /// Morph targets, one per frame after the first, displacing the base positions.
    fn targets(&mut self, base: &[DVec3], frames: &[Vec<DVec3>]) -> Vec<Value> {
        frames
            .iter()
            .skip(1)
            .map(|frame| {
                let delta: Vec<f32> = frame
                    .iter()
                    .zip(base)
                    .flat_map(|(p, b)| (*p - *b).as_vec3().to_array())
                    .collect();
                json!({"POSITION": self.floats(&delta, 3, true)})
            })
            .collect()
    }
}

/// Each vertex's texture coordinates: image repeats along the grain on a textured fabric,
/// otherwise the pattern's warp and weft in metres.
pub fn texture_coordinates(template: &GarmentTemplate, garment: &CompiledGarment) -> Vec<DVec2> {
    let appearances = crate::garment::appearance::bind(template, garment);
    let mut uv = vec![DVec2::ZERO; garment.mesh.uv.len()];
    for panel in &garment.panels {
        let material = &garment.materials[panel.material];
        let (sin, cos) = material.grain_degrees.to_radians().sin_cos();
        let texture = appearances[panel.material]
            .as_ref()
            .and_then(|a| a.texture.as_ref());
        // The image sits where the piece's texture position puts it.
        let offset = template
            .texture_offsets
            .get(&panel.id)
            .copied()
            .unwrap_or_default();
        for i in panel.vertices.clone() {
            let p = garment.mesh.uv[i];
            let warp_weft = DVec2::new(p.x * cos + p.y * sin, -p.x * sin + p.y * cos);
            uv[i] = texture.map_or(warp_weft, |t| {
                let q = p - offset;
                t.image_uv(DVec2::new(q.x * cos + q.y * sin, -q.x * sin + q.y * cos))
            });
        }
    }
    uv
}

/// The garment's triangles wound counter-clockwise seen from the fabric's front face, which
/// is opposite the solver's winding normal except on flipped pieces.
pub fn front_triangles(template: &GarmentTemplate, garment: &CompiledGarment) -> Vec<[usize; 3]> {
    let mut flipped = vec![false; garment.mesh.triangles.len()];
    for panel in &garment.panels {
        if template.flipped_panels.contains(&panel.id) {
            flipped[panel.triangles.clone()].fill(true);
        }
    }
    garment
        .mesh
        .triangles
        .iter()
        .zip(&flipped)
        .map(|(t, &flip)| {
            let [a, b, c] = t.vertices;
            if flip { [a, b, c] } else { [a, c, b] }
        })
        .collect()
}

/// Outward vertex normals: area weighted, from triangles wound outwards.
fn normals(points: &[DVec3], triangles: &[[u32; 3]]) -> Vec<f32> {
    let mut n = vec![DVec3::ZERO; points.len()];
    for t in triangles {
        let [a, b, c] = t.map(|i| points[i as usize]);
        let face = (b - a).cross(c - a);
        for i in t {
            n[*i as usize] += face;
        }
    }
    n.iter()
        .flat_map(|v| v.normalize_or(DVec3::Y).as_vec3().to_array())
        .collect()
}

/// The texture index of `file` (an asset's image, as it is or converted), embedding it the
/// first time it is asked for.
fn embed(
    b: &mut Builder,
    index: &mut Vec<(String, usize)>,
    asset: &str,
    file: crate::texture_maps::TextureFile,
) -> Result<usize, String> {
    let key = file.name("", asset);
    if let Some((_, k)) = index.iter().find(|(id, _)| *id == key) {
        return Ok(*k);
    }
    let bytes = file.bytes()?;
    let view = b.view(&bytes, None);
    if b.json.get("samplers").is_none() {
        b.json["samplers"] = json!([{"wrapS": 10497, "wrapT": 10497}]);
        b.json["textures"] = json!([]);
        b.json["images"] = json!([]);
    }
    let mime = if file.extension() == "png" {
        "image/png"
    } else {
        "image/jpeg"
    };
    let image = b.push(
        "images",
        json!({"bufferView": view, "mimeType": mime, "name": key.trim_start_matches('_')}),
    );
    let k = b.push("textures", json!({"sampler": 0, "source": image}));
    index.push((key, k));
    Ok(k)
}

fn build(scene: &GltfScene, options: &GltfOptions) -> Result<Builder, String> {
    let garment = scene.garment;
    let n = garment.mesh.uv.len();
    if scene.state.x.len() != n {
        return Err("The cloth does not match the garment".into());
    }
    if let Some(rig) = options.skin {
        if rig.bones.is_empty() {
            return Err("The rig has no bones".into());
        }
        if rig.bones.len() > u16::MAX as usize {
            return Err("The rig exceeds the 16-bit glTF joint index limit".into());
        }
    }
    let take = scene
        .take
        .as_ref()
        .map(|(take, bodies)| (*take, bodies.as_ref()));
    if let Some((take, bodies)) = take {
        if take.frames.is_empty() || take.frames[0].len() != n {
            return Err("The take was recorded on another mesh".into());
        }
        if let (Some(bodies), Some(avatar)) = (bodies, scene.avatar)
            && (bodies.len() != take.frames.len()
                || bodies.iter().any(|b| b.len() != avatar.vertices.len()))
        {
            return Err("The avatar's frames do not match the take".into());
        }
    }
    let raw_frames: Option<Vec<Vec<DVec3>>> =
        take.map(|(t, _)| (0..t.frames.len()).map(|k| t.positions(k)).collect());
    let raw_base: Vec<DVec3> = raw_frames
        .as_ref()
        .map_or_else(|| scene.state.x.clone(), |f| f[0].clone());
    let appearances = crate::garment::appearance::bind(scene.template, garment);
    // Fabric of each material slot, from the pieces that use it.
    let mut fabric_of = vec![None; garment.materials.len()];
    for panel in &garment.panels {
        if let Some(source) = scene.template.panels.iter().find(|p| p.id == panel.id) {
            fabric_of[panel.material] = Some(source.fabric.clone());
        }
    }

    let raw_triangles = front_triangles(scene.template, garment);
    let raw_uv = texture_coordinates(scene.template, garment);
    let raw_layout = crate::garment::uv_layout::coordinates(scene.template, garment);
    let empty_surface = SurfaceMesh {
        vertices: Vec::new(),
        triangles: Vec::new(),
    };
    let transfer_surface = options
        .skin_surface
        .or(scene.avatar)
        .unwrap_or(&empty_surface);

    // Prepare vertex positions, normals, UVs, per-panel triangle lists, morph frames, and
    // optional transferred skin weights under the requested topology mode.
    let (base, normal_data, uv_coords, layout_coords, panel_tris, cloth_frames, garment_weights) =
        if let Some(size) = options.retopology {
            let all = vec![true; garment.panels.len()];
            let retopo = crate::retopology::retopologize(garment, &raw_triangles, size, &all)?;
            let base = retopo.sample(&raw_base);
            let uv_coords = retopo.sample(&raw_uv);
            let layout_coords = retopo.sample(&raw_layout);
            let cloth_frames = raw_frames
                .as_ref()
                .map(|frames| frames.iter().map(|f| retopo.sample(f)).collect());
            let panel_tris: Vec<Vec<[u32; 3]>> = retopo
                .pieces
                .iter()
                .map(|piece| {
                    piece
                        .faces
                        .iter()
                        .flat_map(|f| {
                            (1..f.len().saturating_sub(1))
                                .map(move |i| [f[0] as u32, f[i] as u32, f[i + 1] as u32])
                        })
                        .collect()
                })
                .collect();
            let all_tris: Vec<[u32; 3]> = panel_tris.iter().flatten().copied().collect();
            let normal_data = normals(&base, &all_tris);
            let garment_weights = options.skin.map(|rig| {
                let faces: Vec<Vec<usize>> = retopo
                    .pieces
                    .iter()
                    .flat_map(|p| p.faces.iter().cloned())
                    .collect();
                rig.transfer_weights_to_garment(transfer_surface, &base, &faces)
            });
            (
                base,
                normal_data,
                uv_coords,
                layout_coords,
                panel_tris,
                cloth_frames,
                garment_weights,
            )
        } else if options.weld {
            let all = vec![true; garment.panels.len()];
            let welded = crate::weld::weld(garment, &raw_triangles, &all);
            let group_pos = welded.positions(&welded.extend(&raw_base, |a, b, t| a.lerp(b, t)));
            let base: Vec<DVec3> = welded.group.iter().map(|&g| group_pos[g]).collect();
            let uv_coords = welded.extend(&raw_uv, |a, b, t| a.lerp(b, t));
            let layout_coords = welded.extend(&raw_layout, |a, b, t| a.lerp(b, t));
            let cloth_frames = raw_frames.as_ref().map(|frames| {
                frames
                    .iter()
                    .map(|f| {
                        let fg = welded.positions(&welded.extend(f, |a, b, t| a.lerp(b, t)));
                        welded.group.iter().map(|&g| fg[g]).collect()
                    })
                    .collect()
            });
            let panel_tris: Vec<Vec<[u32; 3]>> = welded
                .triangles
                .iter()
                .map(|ts| ts.iter().map(|t| t.map(|i| i as u32)).collect())
                .collect();
            let group_tris: Vec<[u32; 3]> = welded
                .triangles
                .iter()
                .flatten()
                .map(|t| t.map(|i| welded.group[i] as u32))
                .collect();
            let group_normals = normals(&group_pos, &group_tris);
            let normal_data: Vec<f32> = welded
                .group
                .iter()
                .flat_map(|&g| {
                    [
                        group_normals[3 * g],
                        group_normals[3 * g + 1],
                        group_normals[3 * g + 2],
                    ]
                })
                .collect();
            let garment_weights = options.skin.map(|rig| {
                let group_faces: Vec<Vec<usize>> = welded
                    .triangles
                    .iter()
                    .flatten()
                    .map(|t| vec![welded.group[t[0]], welded.group[t[1]], welded.group[t[2]]])
                    .collect();
                let group_w =
                    rig.transfer_weights_to_garment(transfer_surface, &group_pos, &group_faces);
                welded.group.iter().map(|&g| group_w[g].clone()).collect()
            });
            (
                base,
                normal_data,
                uv_coords,
                layout_coords,
                panel_tris,
                cloth_frames,
                garment_weights,
            )
        } else {
            let panel_tris: Vec<Vec<[u32; 3]>> = garment
                .panels
                .iter()
                .map(|p| {
                    raw_triangles[p.triangles.clone()]
                        .iter()
                        .map(|t| t.map(|i| i as u32))
                        .collect()
                })
                .collect();
            let all_tris: Vec<[u32; 3]> =
                raw_triangles.iter().map(|t| t.map(|i| i as u32)).collect();
            let normal_data = normals(&raw_base, &all_tris);
            let garment_weights = options.skin.map(|rig| {
                let faces: Vec<Vec<usize>> = raw_triangles.iter().map(|t| t.to_vec()).collect();
                rig.transfer_weights_to_garment(transfer_surface, &raw_base, &faces)
            });
            (
                raw_base,
                normal_data,
                raw_uv,
                raw_layout,
                panel_tris,
                raw_frames,
                garment_weights,
            )
        };

    let mut b = Builder::new();
    let uv: Vec<[f32; 2]> = uv_coords.iter().map(|p| p.as_vec2().to_array()).collect();
    let positions: Vec<f32> = base.iter().flat_map(|p| p.as_vec3().to_array()).collect();
    let position = b.floats(&positions, 3, true);
    let normal = b.floats(&normal_data, 3, false);
    let texcoord = b.floats(&uv.concat(), 2, false);
    let layout_uv: Vec<f32> = layout_coords
        .iter()
        .flat_map(|p| p.as_vec2().to_array())
        .collect();
    let layout = b.floats(&layout_uv, 2, false);
    let garment_skin_attrs = garment_weights.as_deref().map(|w| b.skin_attributes(w));
    let targets = cloth_frames
        .as_ref()
        .map(|frames| b.targets(&base, frames))
        .unwrap_or_default();
    // Embedded images and their textures, by asset and conversion.
    let mut image_index: Vec<(String, usize)> = Vec::new();
    let mut primitives = Vec::new();
    for (slot, fabric) in fabric_of.iter().enumerate() {
        let indices: Vec<u32> = garment
            .panels
            .iter()
            .zip(&panel_tris)
            .filter(|(p, _)| p.material == slot)
            .flat_map(|(_, ts)| ts.iter().flat_map(|t| *t))
            .collect();
        if indices.is_empty() {
            continue;
        }
        let appearance = appearances[slot].as_ref();
        let color = appearance.map_or([0.91, 0.92, 0.94], |a| a.linear_color());
        let metalness = appearance.map_or(0., |a| a.metalness);
        let mut pbr = json!({
            "baseColorFactor": [color[0], color[1], color[2], 1.0],
            "metallicFactor": metalness,
            "roughnessFactor": appearance.map_or(0.8, |a| a.roughness),
        });
        let mut material = json!({
            "name": fabric.clone().unwrap_or_else(|| format!("fabric {slot}")),
            "doubleSided": true,
        });
        if let Some((appearance, texture)) = appearance.and_then(|a| Some((a, a.texture.as_ref()?)))
        {
            use crate::texture_maps as maps;
            // The colour image, with the opacity map in its alpha when there is one: glTF
            // cuts the cloth away where that alpha is under one half.
            let (color, key) = match maps::color_with_opacity(texture, scene.images)? {
                Some(file) => {
                    material["alphaMode"] = json!("MASK");
                    material["alphaCutoff"] = json!(0.5);
                    let opacity = texture.opacity_asset_id.as_deref().unwrap_or_default();
                    (file, format!("{}+{opacity}", texture.asset_id))
                }
                None => (
                    maps::plain(maps::source(scene.images, &texture.asset_id)?, true)?,
                    texture.asset_id.clone(),
                ),
            };
            pbr["baseColorTexture"] =
                json!({"index": embed(&mut b, &mut image_index, &key, color)?});
            if let Some(file) = maps::gltf_metallic_roughness(appearance, scene.images)? {
                // Packed from both maps, or a map and the fabric's single value.
                let key = format!(
                    "{}+{}",
                    texture
                        .roughness_asset_id
                        .clone()
                        .unwrap_or_else(|| format!("{:.3}", appearance.roughness)),
                    texture
                        .metalness_asset_id
                        .clone()
                        .unwrap_or_else(|| format!("{:.3}", appearance.metalness)),
                );
                pbr["metallicRoughnessTexture"] =
                    json!({"index": embed(&mut b, &mut image_index, &key, file)?});
                pbr["metallicFactor"] = json!(1.0);
                pbr["roughnessFactor"] = json!(1.0);
            }
            if let Some(file) = maps::opengl_normal(texture, scene.images, true)? {
                let asset = texture.normal_asset_id.as_deref().unwrap_or_default();
                material["normalTexture"] =
                    json!({"index": embed(&mut b, &mut image_index, asset, file)?});
            }
            if let Some(file) = maps::grey(texture, MapSlot::Occlusion, scene.images, true)? {
                let asset = texture.occlusion_asset_id.as_deref().unwrap_or_default();
                material["occlusionTexture"] =
                    json!({"index": embed(&mut b, &mut image_index, asset, file)?});
            }
        }
        material["pbrMetallicRoughness"] = pbr;
        let material = b.push("materials", material);
        let indices = b.indices(&indices);
        let mut attributes = json!({
            "POSITION": position,
            "NORMAL": normal,
            "TEXCOORD_0": texcoord,
            "TEXCOORD_1": layout,
        });
        if let Some((j0, w0, second)) = garment_skin_attrs {
            attributes["JOINTS_0"] = json!(j0);
            attributes["WEIGHTS_0"] = json!(w0);
            if let Some((j1, w1)) = second {
                attributes["JOINTS_1"] = json!(j1);
                attributes["WEIGHTS_1"] = json!(w1);
            }
        }
        let mut primitive = json!({
            "attributes": attributes,
            "indices": indices,
            "material": material,
            "mode": 4,
        });
        if !targets.is_empty() {
            primitive["targets"] = json!(targets);
        }
        primitives.push(primitive);
    }
    let mut garment_mesh = json!({"name": "garment", "primitives": primitives});
    if !targets.is_empty() {
        garment_mesh["weights"] = json!(vec![0.0; targets.len()]);
    }
    let mesh = b.push("meshes", garment_mesh);
    let mut garment_node = json!({"name": "garment", "mesh": mesh});
    if options.skin.is_some() {
        garment_node["skin"] = json!(0);
    }
    let node = b.push("nodes", garment_node);
    b.json["scenes"][0]["nodes"]
        .as_array_mut()
        .unwrap()
        .push(json!(node));
    let mut animated = vec![(node, targets.len())];
    if let Some(avatar) = scene.avatar {
        let frames = take.and_then(|(_, bodies)| bodies);
        let base: Vec<DVec3> = frames.map_or_else(|| avatar.vertices.clone(), |f| f[0].clone());
        let triangles: Vec<[u32; 3]> = avatar
            .triangles
            .iter()
            .map(|t| t.map(|i| i as u32))
            .collect();
        let positions: Vec<f32> = base.iter().flat_map(|p| p.as_vec3().to_array()).collect();
        let position = b.floats(&positions, 3, true);
        let normal = b.floats(&normals(&base, &triangles), 3, false);
        let targets = frames.map(|f| b.targets(&base, f)).unwrap_or_default();
        let material = b.push(
            "materials",
            json!({
                "name": "avatar",
                "pbrMetallicRoughness": {"baseColorFactor": [0.45, 0.45, 0.47, 1.0], "metallicFactor": 0.0, "roughnessFactor": 0.7},
            }),
        );
        let indices = b.indices(&triangles.concat());
        let mut attributes = json!({"POSITION": position, "NORMAL": normal});
        let avatar_skinned = options
            .skin
            .filter(|rig| rig.weights.len() == avatar.vertices.len());
        if let Some(rig) = avatar_skinned {
            let (j0, w0, second) = b.skin_attributes(&rig.weights);
            attributes["JOINTS_0"] = json!(j0);
            attributes["WEIGHTS_0"] = json!(w0);
            if let Some((j1, w1)) = second {
                attributes["JOINTS_1"] = json!(j1);
                attributes["WEIGHTS_1"] = json!(w1);
            }
        }
        let mut primitive = json!({
            "attributes": attributes,
            "indices": indices,
            "material": material,
            "mode": 4,
        });
        let mut mesh = json!({"name": "avatar"});
        if !targets.is_empty() {
            primitive["targets"] = json!(targets);
            mesh["weights"] = json!(vec![0.0; targets.len()]);
        }
        mesh["primitives"] = json!([primitive]);
        let mesh = b.push("meshes", mesh);
        let mut avatar_node = json!({"name": "avatar", "mesh": mesh});
        if avatar_skinned.is_some() {
            avatar_node["skin"] = json!(0);
        }
        let node = b.push("nodes", avatar_node);
        b.json["scenes"][0]["nodes"]
            .as_array_mut()
            .unwrap()
            .push(json!(node));
        if frames.is_some() {
            animated.push((node, targets.len()));
        }
    }
    if let Some(rig) = options.skin {
        let bind = rig.bind_transforms();
        let joint_base = b.json["nodes"].as_array().unwrap().len();
        let mut children_of: Vec<Vec<usize>> = vec![Vec::new(); rig.bones.len()];
        for (i, bone) in rig.bones.iter().enumerate() {
            if let Some(p) = bone.parent {
                children_of[p].push(joint_base + i);
            }
        }
        let mut joints = Vec::with_capacity(rig.bones.len());
        for (i, (bone, bt)) in rig.bones.iter().zip(&bind).enumerate() {
            let mut jnode = json!({
                "name": bone.name,
                "translation": [
                    bt.local_translation.x as f32,
                    bt.local_translation.y as f32,
                    bt.local_translation.z as f32,
                ],
                "rotation": [
                    bt.local_rotation.x as f32,
                    bt.local_rotation.y as f32,
                    bt.local_rotation.z as f32,
                    bt.local_rotation.w as f32,
                ],
            });
            if !children_of[i].is_empty() {
                jnode["children"] = json!(children_of[i]);
            }
            let idx = b.push("nodes", jnode);
            joints.push(idx);
            if bone.parent.is_none() {
                b.json["scenes"][0]["nodes"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!(idx));
            }
        }
        let ibm_data: Vec<f32> = bind
            .iter()
            .flat_map(|bt| bt.inverse_bind_matrix.as_mat4().to_cols_array())
            .collect();
        let ibm = b.mat4s(&ibm_data);
        let mut skin_obj = json!({
            "name": "skeleton",
            "inverseBindMatrices": ibm,
            "joints": joints,
        });
        if let Some(root) = rig.bones.iter().position(|bone| bone.parent.is_none()) {
            skin_obj["skeleton"] = json!(joint_base + root);
        }
        b.json["skins"] = json!([skin_obj]);
    }
    if let Some((take, _)) = take
        && take.frames.len() > 1
    {
        let frames = take.frames.len();
        let times: Vec<f32> = (0..frames).map(|k| (k as f64 / take.fps) as f32).collect();
        let input = b.scalars(&times, true);
        let mut samplers = Vec::new();
        let mut channels = Vec::new();
        for (node, count) in animated {
            if count == 0 {
                continue;
            }
            // Frame k shows target k - 1 fully; frame 0 shows none.
            let mut weights = vec![0f32; frames * count];
            for k in 1..frames {
                weights[k * count + k - 1] = 1.;
            }
            let output = b.scalars(&weights, false);
            samplers.push(json!({"input": input, "output": output, "interpolation": "LINEAR"}));
            channels.push(
                json!({"sampler": samplers.len() - 1, "target": {"node": node, "path": "weights"}}),
            );
        }
        b.json["animations"] =
            json!([{"name": "take", "samplers": samplers, "channels": channels}]);
    }
    Ok(b)
}

/// The scene as a single binary GLB file.
pub fn glb(scene: &GltfScene) -> Result<Vec<u8>, String> {
    glb_with_options(scene, &GltfOptions::default())
}

/// The scene as a single binary GLB file, with weld, retopology, and/or skinning options.
pub fn glb_with_options(scene: &GltfScene, options: &GltfOptions) -> Result<Vec<u8>, String> {
    let mut b = build(scene, options)?;
    while !b.bin.len().is_multiple_of(4) {
        b.bin.push(0);
    }
    b.json["buffers"] = json!([{"byteLength": b.bin.len()}]);
    let mut text = serde_json::to_vec(&b.json).map_err(|e| e.to_string())?;
    while !text.len().is_multiple_of(4) {
        text.push(b' ');
    }
    let total = 12 + 8 + text.len() + 8 + b.bin.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(text.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&text);
    out.extend_from_slice(&(b.bin.len() as u32).to_le_bytes());
    out.extend_from_slice(b"BIN\0");
    out.extend_from_slice(&b.bin);
    Ok(out)
}

/// The scene as glTF JSON referring to a binary buffer file named `bin_name`, and that
/// buffer's bytes.
pub fn gltf(scene: &GltfScene, bin_name: &str) -> Result<(String, Vec<u8>), String> {
    gltf_with_options(scene, &GltfOptions::default(), bin_name)
}

/// The scene as glTF JSON referring to `bin_name`, with weld, retopology, and/or skinning options.
pub fn gltf_with_options(
    scene: &GltfScene,
    options: &GltfOptions,
    bin_name: &str,
) -> Result<(String, Vec<u8>), String> {
    let mut b = build(scene, options)?;
    b.json["buffers"] = json!([{"byteLength": b.bin.len(), "uri": bin_name}]);
    let text = serde_json::to_string_pretty(&b.json).map_err(|e| e.to_string())?;
    Ok((text, b.bin))
}

/// Write the scene to `path`: GLB unless the extension is `.gltf`, in which case the buffer
/// goes next to it with the same name and `.bin`.
pub fn write(scene: &GltfScene, path: &Path) -> Result<(), String> {
    write_with_options(scene, &GltfOptions::default(), path)
}

/// Write the scene to `path` with weld, retopology, and/or skinning options.
pub fn write_with_options(
    scene: &GltfScene,
    options: &GltfOptions,
    path: &Path,
) -> Result<(), String> {
    let gltf_json = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("gltf"));
    if gltf_json {
        let bin = path.with_extension("bin");
        let name = bin
            .file_name()
            .ok_or("The file needs a name")?
            .to_string_lossy()
            .into_owned();
        let (text, bytes) = gltf_with_options(scene, options, &name)?;
        std::fs::write(&bin, bytes).map_err(|e| e.to_string())?;
        std::fs::write(path, text).map_err(|e| e.to_string())
    } else {
        std::fs::write(path, glb_with_options(scene, options)?).map_err(|e| e.to_string())
    }
}
