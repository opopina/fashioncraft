//! FBX export (binary, version 7.4) of the garment and the avatar.
//!
//! Written from publicly documented descriptions of the binary FBX layout: a 27-byte header,
//! nested node records (end offset, property count, property bytes, name, typed properties,
//! children, a 13-byte null record closing any list of children) and a footer. Each garment
//! piece is a mesh model with its fabric's material (diffuse colour, and its texture image
//! copied next to the file, with its maps linked to the material properties Blender and Maya
//! read: NormalMap, ShininessExponent for roughness, ReflectionFactor for metalness,
//! TransparencyFactor for opacity and DisplacementColor; FBX has no ambient-occlusion slot); the
//! avatar is one more model. Positions are in centimetres, the
//! file's declared unit, Y up. Polygons are wound counter-clockwise seen from the fabric's
//! front face; normals and texture coordinates are given per polygon corner. Each piece has
//! two sets of texture coordinates: the fabric's own (`UVMap`) and the garment's UV layout,
//! its island in the unit square (`UVLayout`, see [`crate::garment::uv_layout`]).
//!
//! A recorded take animates the cloth (and the avatar, given its frames) with blend shapes,
//! as the glTF export does with morph targets: each mesh gets a `BlendShape` deformer with one
//! channel per frame after the first, holding that frame's offsets from the first; the
//! channel's `DeformPercent` rises from 0 to 100 at its frame and falls back at the next, so
//! the mesh passes through every frame and blends linearly in between.
use crate::{
    avatar::SurfaceMesh,
    avatar_animation::Take,
    avatar_rig::{BoneBindTransform, Rig},
    garment::{CompiledGarment, GarmentTemplate},
    gltf_export::{front_triangles, texture_coordinates},
    model::State,
};
use glam::{DMat4, DQuat, DVec3, EulerRot};
use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
};

const VERSION: u32 = 7400;

/// A typed node property.
enum Prop {
    Bool(bool),
    I32(i32),
    I64(i64),
    F64(f64),
    Str(String),
    F64s(Vec<f64>),
    I32s(Vec<i32>),
    I64s(Vec<i64>),
    F32s(Vec<f32>),
}

/// A node with its properties and children.
struct Node {
    name: &'static str,
    props: Vec<Prop>,
    children: Vec<Node>,
}

fn node(name: &'static str, props: Vec<Prop>) -> Node {
    Node {
        name,
        props,
        children: Vec::new(),
    }
}

fn with(name: &'static str, props: Vec<Prop>, children: Vec<Node>) -> Node {
    Node {
        name,
        props,
        children,
    }
}

fn s(text: &str) -> Prop {
    Prop::Str(text.to_string())
}

/// An object's name as FBX stores it: the name, a separator and its class.
fn object_name(name: &str, class: &str) -> Prop {
    Prop::Str(format!("{name}\u{0}\u{1}{class}"))
}

impl Prop {
    fn write(&self, out: &mut Vec<u8>) {
        match self {
            Prop::Bool(v) => {
                out.push(b'C');
                out.push(*v as u8);
            }
            Prop::I32(v) => {
                out.push(b'I');
                out.extend_from_slice(&v.to_le_bytes());
            }
            Prop::I64(v) => {
                out.push(b'L');
                out.extend_from_slice(&v.to_le_bytes());
            }
            Prop::F64(v) => {
                out.push(b'D');
                out.extend_from_slice(&v.to_le_bytes());
            }
            Prop::Str(v) => {
                out.push(b'S');
                out.extend_from_slice(&(v.len() as u32).to_le_bytes());
                out.extend_from_slice(v.as_bytes());
            }
            Prop::F64s(v) => {
                out.push(b'd');
                out.extend_from_slice(&(v.len() as u32).to_le_bytes());
                out.extend_from_slice(&0u32.to_le_bytes());
                out.extend_from_slice(&((v.len() * 8) as u32).to_le_bytes());
                for x in v {
                    out.extend_from_slice(&x.to_le_bytes());
                }
            }
            Prop::I32s(v) => {
                out.push(b'i');
                out.extend_from_slice(&(v.len() as u32).to_le_bytes());
                out.extend_from_slice(&0u32.to_le_bytes());
                out.extend_from_slice(&((v.len() * 4) as u32).to_le_bytes());
                for x in v {
                    out.extend_from_slice(&x.to_le_bytes());
                }
            }
            Prop::I64s(v) => {
                out.push(b'l');
                out.extend_from_slice(&(v.len() as u32).to_le_bytes());
                out.extend_from_slice(&0u32.to_le_bytes());
                out.extend_from_slice(&((v.len() * 8) as u32).to_le_bytes());
                for x in v {
                    out.extend_from_slice(&x.to_le_bytes());
                }
            }
            Prop::F32s(v) => {
                out.push(b'f');
                out.extend_from_slice(&(v.len() as u32).to_le_bytes());
                out.extend_from_slice(&0u32.to_le_bytes());
                out.extend_from_slice(&((v.len() * 4) as u32).to_le_bytes());
                for x in v {
                    out.extend_from_slice(&x.to_le_bytes());
                }
            }
        }
    }
}

impl Node {
    /// Write this record at the end of `out`, whose length is its offset in the file.
    fn write(&self, out: &mut Vec<u8>) {
        let start = out.len();
        out.extend_from_slice(&[0u8; 12]);
        out.push(self.name.len() as u8);
        out.extend_from_slice(self.name.as_bytes());
        let props_start = out.len();
        for p in &self.props {
            p.write(out);
        }
        let props_len = out.len() - props_start;
        for child in &self.children {
            child.write(out);
        }
        if !self.children.is_empty() {
            out.extend_from_slice(&[0u8; 13]);
        }
        let end = out.len() as u32;
        out[start..start + 4].copy_from_slice(&end.to_le_bytes());
        out[start + 4..start + 8].copy_from_slice(&(self.props.len() as u32).to_le_bytes());
        out[start + 8..start + 12].copy_from_slice(&(props_len as u32).to_le_bytes());
    }
}

/// A `P` entry of a Properties70 block.
fn p(name: &str, kind: &str, label: &str, flags: &str, values: Vec<Prop>) -> Node {
    let mut props = vec![s(name), s(kind), s(label), s(flags)];
    props.extend(values);
    node("P", props)
}

fn properties(entries: Vec<Node>) -> Node {
    with("Properties70", vec![], entries)
}

/// What to write.
pub struct FbxScene<'a> {
    pub template: &'a GarmentTemplate,
    pub garment: &'a CompiledGarment,
    pub state: &'a State,
    /// Image files of fabric textures, by asset ID.
    pub images: &'a [(String, PathBuf)],
    pub avatar: Option<&'a SurfaceMesh>,
    /// A recorded take of the cloth, and the avatar's vertices at each of its frames.
    pub take: Option<(&'a Take, Option<Vec<Vec<DVec3>>>)>,
}

/// Export options for binary FBX 7.4.
#[derive(Clone, Debug, Default)]
pub struct FbxOptions<'a> {
    /// Weld each seam's two edges vertex-to-vertex (see [`crate::weld`]), exporting the garment as
    /// one connected mesh with shared seam positions and per-piece UVs. Ignored when `retopology`
    /// is set.
    pub weld: bool,
    /// Pair neighbouring coplanar triangles into native 4-vertex quads (see
    /// [`crate::obj_export::quads`]). Ignored when `retopology` is set.
    pub quads: bool,
    /// Remesh each piece into grain-aligned native quads of this edge size in metres (see
    /// [`crate::retopology`]).
    pub retopology: Option<f64>,
    /// Rig whose skeleton, bind pose, and skin/cluster deformers are exported in centimetres.
    ///
    /// **Bind-pose contract:** `LimbNode`s, `BindPose`, and `Cluster` `Transform`/`TransformLink`
    /// matrices come from [`Rig::bind_transforms`], which places every bone at `rig.bones[i].head`.
    /// Therefore `rig` must be in the **same pose** as the exported garment (`state` or `take`
    /// frame 0) and `avatar` surface—either export in rest pose, or pass `&rig.in_pose(&pose)` for
    /// a posed fitting. Using `weld: true` alongside `skin` is recommended so seam sides share
    /// identical smoothed weights.
    pub skin: Option<&'a Rig>,
    /// The avatar body surface the skin weights are transferred from, in the same pose as `skin`.
    /// `None` uses `scene.avatar`; set it when the scene's avatar is left out of the export or has
    /// scene objects merged into it, so the garment still takes its weights from the bare body.
    pub skin_surface: Option<&'a SurfaceMesh>,
}

/// FBX time units per second.
const KTIME_PER_SECOND: i64 = 46_186_158_000;

/// The blend shape deformer of mesh geometry `geometry`, with one channel per frame after the
/// first holding that frame's offsets from `frames[0]` (metres, written in centimetres).
/// Returns the channels' ids with their frame numbers.
fn blend_shapes(
    objects: &mut Vec<Node>,
    connections: &mut Vec<Node>,
    id: &mut impl FnMut() -> i64,
    geometry: i64,
    name: &str,
    frames: &[Vec<DVec3>],
) -> Vec<(i64, usize)> {
    let deformer = id();
    objects.push(with(
        "Deformer",
        vec![
            Prop::I64(deformer),
            object_name(name, "Deformer"),
            s("BlendShape"),
        ],
        vec![node("Version", vec![Prop::I32(100)])],
    ));
    connections.push(connection(deformer, geometry));
    let base = &frames[0];
    let indexes: Vec<i32> = (0..base.len() as i32).collect();
    let mut channels = vec![];
    for (k, frame) in frames.iter().enumerate().skip(1) {
        let (channel, shape) = (id(), id());
        let label = format!("{name}_frame_{k}");
        let offsets: Vec<f64> = frame
            .iter()
            .zip(base)
            .flat_map(|(p, q)| ((*p - *q) * 100.).to_array())
            .collect();
        objects.push(with(
            "Deformer",
            vec![
                Prop::I64(channel),
                object_name(&label, "SubDeformer"),
                s("BlendShapeChannel"),
            ],
            vec![
                node("Version", vec![Prop::I32(100)]),
                node("DeformPercent", vec![Prop::F64(0.)]),
                node("FullWeights", vec![Prop::F64s(vec![100.])]),
            ],
        ));
        objects.push(with(
            "Geometry",
            vec![
                Prop::I64(shape),
                object_name(&label, "Geometry"),
                s("Shape"),
            ],
            vec![
                node("Version", vec![Prop::I32(100)]),
                node("Indexes", vec![Prop::I32s(indexes.clone())]),
                node("Vertices", vec![Prop::F64s(offsets)]),
                node("Normals", vec![Prop::F64s(vec![0.; base.len() * 3])]),
            ],
        ));
        connections.push(connection(channel, deformer));
        connections.push(connection(shape, channel));
        channels.push((channel, k));
    }
    channels
}

/// The take's animation: each channel's `DeformPercent` keyed 0 at the frame before its own,
/// 100 at its own and 0 at the next.
fn take_animation(
    objects: &mut Vec<Node>,
    connections: &mut Vec<Node>,
    id: &mut impl FnMut() -> i64,
    channels: &[(i64, usize)],
    frames: usize,
    fps: f64,
) -> usize {
    let time = |k: usize| (k as f64 / fps * KTIME_PER_SECOND as f64).round() as i64;
    let (stack, layer) = (id(), id());
    let end = time(frames - 1);
    objects.push(with(
        "AnimationStack",
        vec![
            Prop::I64(stack),
            object_name("Take 001", "AnimStack"),
            s(""),
        ],
        vec![properties(vec![
            p("LocalStart", "KTime", "Time", "", vec![Prop::I64(0)]),
            p("LocalStop", "KTime", "Time", "", vec![Prop::I64(end)]),
            p("ReferenceStart", "KTime", "Time", "", vec![Prop::I64(0)]),
            p("ReferenceStop", "KTime", "Time", "", vec![Prop::I64(end)]),
        ])],
    ));
    objects.push(with(
        "AnimationLayer",
        vec![
            Prop::I64(layer),
            object_name("BaseLayer", "AnimLayer"),
            s(""),
        ],
        vec![],
    ));
    connections.push(connection(layer, stack));
    for &(channel, k) in channels {
        let (curve_node, curve) = (id(), id());
        let keys: Vec<(usize, f32)> = [(k - 1, 0.), (k, 100.), (k + 1, 0.)]
            .into_iter()
            .filter(|(f, _)| *f < frames)
            .collect();
        objects.push(with(
            "AnimationCurveNode",
            vec![
                Prop::I64(curve_node),
                object_name("DeformPercent", "AnimCurveNode"),
                s(""),
            ],
            vec![properties(vec![p(
                "d|DeformPercent",
                "Number",
                "",
                "A",
                vec![Prop::F64(0.)],
            )])],
        ));
        objects.push(with(
            "AnimationCurve",
            vec![Prop::I64(curve), object_name("", "AnimCurve"), s("")],
            vec![
                node("Default", vec![Prop::F64(0.)]),
                node("KeyVer", vec![Prop::I32(4008)]),
                node(
                    "KeyTime",
                    vec![Prop::I64s(keys.iter().map(|(f, _)| time(*f)).collect())],
                ),
                node(
                    "KeyValueFloat",
                    vec![Prop::F32s(keys.iter().map(|(_, v)| *v).collect())],
                ),
                // Linear interpolation between keys.
                node("KeyAttrFlags", vec![Prop::I32s(vec![4])]),
                node("KeyAttrDataFloat", vec![Prop::F32s(vec![0.; 4])]),
                node("KeyAttrRefCount", vec![Prop::I32s(vec![keys.len() as i32])]),
            ],
        ));
        connections.push(connection(curve_node, layer));
        connections.push(node(
            "C",
            vec![
                s("OP"),
                Prop::I64(curve_node),
                Prop::I64(channel),
                s("DeformPercent"),
            ],
        ));
        connections.push(node(
            "C",
            vec![
                s("OP"),
                Prop::I64(curve),
                Prop::I64(curve_node),
                s("d|DeformPercent"),
            ],
        ));
    }
    2 * channels.len()
}

/// A mesh's geometry node: centimetre positions, arbitrary polygons (triangles or quads, closing
/// each polygon with `-(idx + 1)`), per-corner normals, per-corner UVs (optionally indexed
/// separately from positions, as when seams are welded), and either one material (`AllSame`) or
/// per-polygon material indices (`ByPolygon`).
fn geometry(
    id: i64,
    name: &str,
    points: &[DVec3],
    faces: &[Vec<usize>],
    uv_faces: Option<&[Vec<usize>]>,
    uv: &[(&str, &[[f64; 2]])],
    face_materials: Option<&[i32]>,
) -> Node {
    let mut normal = vec![DVec3::ZERO; points.len()];
    for f in faces {
        if f.len() < 3 {
            continue;
        }
        let mut face = DVec3::ZERO;
        for k in 1..f.len() - 1 {
            face += (points[f[k]] - points[f[0]]).cross(points[f[k + 1]] - points[f[0]]);
        }
        for &i in f {
            normal[i] += face;
        }
    }
    let normal: Vec<DVec3> = normal.iter().map(|n| n.normalize_or(DVec3::Y)).collect();
    let vertices: Vec<f64> = points.iter().flat_map(|q| (*q * 100.).to_array()).collect();
    let mut corners: Vec<i32> = Vec::new();
    for f in faces {
        if let Some((&last, rest)) = f.split_last() {
            for &v in rest {
                corners.push(v as i32);
            }
            corners.push(-(last as i32) - 1);
        }
    }
    let normals: Vec<f64> = faces
        .iter()
        .flatten()
        .flat_map(|i| normal[*i].to_array())
        .collect();
    let mut children = vec![
        node("GeometryVersion", vec![Prop::I32(124)]),
        node("Vertices", vec![Prop::F64s(vertices)]),
        node("PolygonVertexIndex", vec![Prop::I32s(corners)]),
        with(
            "LayerElementNormal",
            vec![Prop::I32(0)],
            vec![
                node("Version", vec![Prop::I32(101)]),
                node("Name", vec![s("")]),
                node("MappingInformationType", vec![s("ByPolygonVertex")]),
                node("ReferenceInformationType", vec![s("Direct")]),
                node("Normals", vec![Prop::F64s(normals)]),
            ],
        ),
    ];
    let mut layers = vec![with(
        "LayerElement",
        vec![],
        vec![
            node("Type", vec![s("LayerElementNormal")]),
            node("TypedIndex", vec![Prop::I32(0)]),
        ],
    )];
    // Each set of texture coordinates is a UV element; the first goes in layer 0 with the
    // normals and the material, each other one in a layer of its own.
    let uv_corners = uv_faces.unwrap_or(faces);
    let mut extra_layers = vec![];
    for (k, (name, uv)) in uv.iter().enumerate() {
        let values: Vec<f64> = uv.iter().flatten().copied().collect();
        let index: Vec<i32> = uv_corners.iter().flatten().map(|i| *i as i32).collect();
        children.push(with(
            "LayerElementUV",
            vec![Prop::I32(k as i32)],
            vec![
                node("Version", vec![Prop::I32(101)]),
                node("Name", vec![s(name)]),
                node("MappingInformationType", vec![s("ByPolygonVertex")]),
                node("ReferenceInformationType", vec![s("IndexToDirect")]),
                node("UV", vec![Prop::F64s(values)]),
                node("UVIndex", vec![Prop::I32s(index)]),
            ],
        ));
        let element = with(
            "LayerElement",
            vec![],
            vec![
                node("Type", vec![s("LayerElementUV")]),
                node("TypedIndex", vec![Prop::I32(k as i32)]),
            ],
        );
        if k == 0 {
            layers.push(element);
        } else {
            extra_layers.push(with(
                "Layer",
                vec![Prop::I32(k as i32)],
                vec![node("Version", vec![Prop::I32(100)]), element],
            ));
        }
    }
    let (mat_mapping, mat_indices) = match face_materials {
        Some(mats) => ("ByPolygon", mats.to_vec()),
        None => ("AllSame", vec![0]),
    };
    children.push(with(
        "LayerElementMaterial",
        vec![Prop::I32(0)],
        vec![
            node("Version", vec![Prop::I32(101)]),
            node("Name", vec![s("")]),
            node("MappingInformationType", vec![s(mat_mapping)]),
            node("ReferenceInformationType", vec![s("IndexToDirect")]),
            node("Materials", vec![Prop::I32s(mat_indices)]),
        ],
    ));
    layers.push(with(
        "LayerElement",
        vec![],
        vec![
            node("Type", vec![s("LayerElementMaterial")]),
            node("TypedIndex", vec![Prop::I32(0)]),
        ],
    ));
    let mut layer = vec![node("Version", vec![Prop::I32(100)])];
    layer.extend(layers);
    children.push(with("Layer", vec![Prop::I32(0)], layer));
    children.extend(extra_layers);
    with(
        "Geometry",
        vec![Prop::I64(id), object_name(name, "Geometry"), s("Mesh")],
        children,
    )
}

fn limb_node_attribute(id: i64, name: &str) -> Node {
    with(
        "NodeAttribute",
        vec![
            Prop::I64(id),
            object_name(name, "NodeAttribute"),
            s("LimbNode"),
        ],
        vec![
            node("TypeFlags", vec![s("Skeleton")]),
            properties(vec![p("Size", "double", "Number", "", vec![Prop::F64(1.)])]),
        ],
    )
}

fn limb_model(id: i64, name: &str, translation_cm: DVec3, rotation_deg: [f64; 3]) -> Node {
    with(
        "Model",
        vec![Prop::I64(id), object_name(name, "Model"), s("LimbNode")],
        vec![
            node("Version", vec![Prop::I32(232)]),
            properties(vec![
                p(
                    "Lcl Translation",
                    "Lcl Translation",
                    "",
                    "A",
                    translation_cm.to_array().map(Prop::F64).into(),
                ),
                p(
                    "Lcl Rotation",
                    "Lcl Rotation",
                    "",
                    "A",
                    rotation_deg.map(Prop::F64).into(),
                ),
                p(
                    "Lcl Scaling",
                    "Lcl Scaling",
                    "",
                    "A",
                    vec![Prop::F64(1.), Prop::F64(1.), Prop::F64(1.)],
                ),
            ]),
            node("Shading", vec![Prop::Bool(true)]),
            node("Culling", vec![s("CullingOff")]),
        ],
    )
}

fn bind_pose_node(id: i64, entries: &[(i64, DMat4)]) -> Node {
    let mut children = vec![
        node("Type", vec![s("BindPose")]),
        node("Version", vec![Prop::I32(100)]),
        node("NbPoseNodes", vec![Prop::I32(entries.len() as i32)]),
    ];
    for &(model_id, matrix) in entries {
        children.push(with(
            "PoseNode",
            vec![],
            vec![
                node("Node", vec![Prop::I64(model_id)]),
                node("Matrix", vec![Prop::F64s(matrix.to_cols_array().to_vec())]),
            ],
        ));
    }
    with(
        "Pose",
        vec![
            Prop::I64(id),
            object_name("BindPose", "Pose"),
            s("BindPose"),
        ],
        children,
    )
}

/// Emit a `Skin` deformer attached to `geometry` and one `Cluster` sub-deformer per influencing
/// bone, with `Transform` (`bone_global_cm^-1 * mesh_global_cm`, where `mesh_global_cm = I`)
/// and `TransformLink` (`bone_global_cm`) in centimetres. Returns the number of `Deformer`
/// objects added (1 + cluster count).
#[allow(clippy::too_many_arguments)]
fn skin_deformer(
    objects: &mut Vec<Node>,
    connections: &mut Vec<Node>,
    id: &mut impl FnMut() -> i64,
    geometry: i64,
    name: &str,
    rig: &Rig,
    bind: &[BoneBindTransform],
    bone_models: &[i64],
    vertex_weights: &[Vec<(usize, f64)>],
) -> usize {
    let mut per_bone: Vec<(Vec<i32>, Vec<f64>)> = vec![(Vec::new(), Vec::new()); rig.bones.len()];
    for (v, weights) in vertex_weights.iter().enumerate() {
        for &(bone, w) in weights {
            if bone < rig.bones.len() && w > 0.0 {
                per_bone[bone].0.push(v as i32);
                per_bone[bone].1.push(w);
            }
        }
    }
    let skin = id();
    objects.push(with(
        "Deformer",
        vec![
            Prop::I64(skin),
            object_name(&format!("{name}_skin"), "Deformer"),
            s("Skin"),
        ],
        vec![
            node("Version", vec![Prop::I32(101)]),
            node("Link_DeformAcuracy", vec![Prop::F64(50.)]),
        ],
    ));
    connections.push(connection(skin, geometry));
    let mut count = 1;
    for (b, (indexes, weights)) in per_bone.into_iter().enumerate() {
        if indexes.is_empty() {
            continue;
        }
        let cluster = id();
        let transform = bind[b].scaled_inverse_bind(100.).to_cols_array().to_vec();
        let transform_link = bind[b].scaled_global(100.).to_cols_array().to_vec();
        objects.push(with(
            "Deformer",
            vec![
                Prop::I64(cluster),
                object_name(&format!("{name}_{}", rig.bones[b].name), "SubDeformer"),
                s("Cluster"),
            ],
            vec![
                node("Version", vec![Prop::I32(100)]),
                node("UserData", vec![s(""), s("")]),
                node("Indexes", vec![Prop::I32s(indexes)]),
                node("Weights", vec![Prop::F64s(weights)]),
                node("Transform", vec![Prop::F64s(transform)]),
                node("TransformLink", vec![Prop::F64s(transform_link)]),
            ],
        ));
        connections.push(connection(cluster, skin));
        connections.push(connection(bone_models[b], cluster));
        count += 1;
    }
    count
}

fn model(id: i64, name: &str) -> Node {
    with(
        "Model",
        vec![Prop::I64(id), object_name(name, "Model"), s("Mesh")],
        vec![
            node("Version", vec![Prop::I32(232)]),
            properties(vec![
                p(
                    "Lcl Translation",
                    "Lcl Translation",
                    "",
                    "A",
                    vec![Prop::F64(0.), Prop::F64(0.), Prop::F64(0.)],
                ),
                p(
                    "Lcl Rotation",
                    "Lcl Rotation",
                    "",
                    "A",
                    vec![Prop::F64(0.), Prop::F64(0.), Prop::F64(0.)],
                ),
                p(
                    "Lcl Scaling",
                    "Lcl Scaling",
                    "",
                    "A",
                    vec![Prop::F64(1.), Prop::F64(1.), Prop::F64(1.)],
                ),
            ]),
            node("Shading", vec![Prop::Bool(true)]),
            node("Culling", vec![s("CullingOff")]),
        ],
    )
}

fn material(id: i64, name: &str, color: [f64; 3]) -> Node {
    with(
        "Material",
        vec![Prop::I64(id), object_name(name, "Material"), s("")],
        vec![
            node("Version", vec![Prop::I32(102)]),
            node("ShadingModel", vec![s("Phong")]),
            node("MultiLayer", vec![Prop::I32(0)]),
            properties(vec![
                p(
                    "DiffuseColor",
                    "Color",
                    "",
                    "A",
                    color.map(Prop::F64).into(),
                ),
                p("DiffuseFactor", "Number", "", "A", vec![Prop::F64(1.)]),
                p("SpecularFactor", "Number", "", "A", vec![Prop::F64(0.05)]),
            ]),
        ],
    )
}

/// Decompose `q` into FBX `Lcl Rotation` Euler angles `[rx, ry, rz]` in degrees matching FBX's
/// default extrinsic XYZ (= intrinsic `Rz · Ry · Rx`, `EulerRot::ZYX`) convention.
fn fbx_euler_degrees(q: DQuat) -> [f64; 3] {
    let (z, y, x) = q.to_euler(EulerRot::ZYX);
    [x.to_degrees(), y.to_degrees(), z.to_degrees()]
}

fn connection(child: i64, parent: i64) -> Node {
    node("C", vec![s("OO"), Prop::I64(child), Prop::I64(parent)])
}

/// Texture images to write next to the file, by the name the file uses for each.
pub type Textures = Vec<(String, crate::texture_maps::TextureFile)>;

/// The file's bytes, and the texture images to copy next to it by the name it uses.
pub fn fbx(scene: &FbxScene, stem: &str) -> Result<(Vec<u8>, Textures), String> {
    fbx_with_options(scene, &FbxOptions::default(), stem)
}

/// The file's bytes and companion texture images, with weld, quad, retopology, and/or skinning
/// options.
pub fn fbx_with_options(
    scene: &FbxScene,
    options: &FbxOptions,
    stem: &str,
) -> Result<(Vec<u8>, Textures), String> {
    let garment = scene.garment;
    if scene.state.x.len() != garment.mesh.uv.len() {
        return Err("The cloth does not match the garment".into());
    }
    if let Some(rig) = options.skin
        && rig.bones.is_empty()
    {
        return Err("The rig has no bones".into());
    }
    let appearances = crate::garment::appearance::bind(scene.template, garment);
    let triangles = front_triangles(scene.template, garment);
    let uv = texture_coordinates(scene.template, garment);
    // The UV layout, counted from the image's bottom as FBX texture coordinates are.
    let layout = crate::garment::uv_layout::coordinates(scene.template, garment);
    let take = scene
        .take
        .as_ref()
        .map(|(take, bodies)| (*take, bodies.as_ref()));
    if let Some((take, bodies)) = take {
        if take.frames.is_empty() || take.frames[0].len() != garment.mesh.uv.len() {
            return Err("The take was recorded on another mesh".into());
        }
        if let (Some(bodies), Some(avatar)) = (bodies, scene.avatar)
            && (bodies.len() != take.frames.len()
                || bodies.iter().any(|b| b.len() != avatar.vertices.len()))
        {
            return Err("The avatar's frames do not match the take".into());
        }
    }
    // With a take, the cloth starts at its first frame.
    let cloth_frames: Option<Vec<Vec<DVec3>>> =
        take.map(|(t, _)| (0..t.frames.len()).map(|k| t.positions(k)).collect());
    let x = cloth_frames.as_ref().map_or(&scene.state.x, |f| &f[0]);
    let animated = take.is_some_and(|(t, _)| t.frames.len() > 1);
    let mut channels: Vec<(i64, usize)> = vec![];
    let mut deformers = 0;
    let mut node_attributes = 0;
    let mut poses = 0;
    let mut next_id = 1_000_000_i64;
    let mut id = || {
        next_id += 1;
        next_id
    };
    let mut objects = Vec::new();
    let mut connections = Vec::new();
    let mut materials: BTreeMap<String, i64> = BTreeMap::new();
    let mut textures: Textures = Vec::new();
    let (mut models, mut geometries, mut videos) = (0, 0, 0);

    // Emit skeleton hierarchy first when skinning is requested.
    let mut pose_nodes: Vec<(i64, DMat4)> = Vec::new();
    let skin_context = options.skin.map(|rig| {
        let bind = rig.bind_transforms();
        let mut bone_models = Vec::with_capacity(rig.bones.len());
        for (bone, bt) in rig.bones.iter().zip(&bind) {
            let (attr_id, bone_id) = (id(), id());
            objects.push(limb_node_attribute(attr_id, &bone.name));
            objects.push(limb_model(
                bone_id,
                &bone.name,
                bt.local_translation * 100.,
                fbx_euler_degrees(bt.local_rotation),
            ));
            connections.push(connection(attr_id, bone_id));
            let parent_id = bone.parent.map_or(0, |p| bone_models[p]);
            connections.push(connection(bone_id, parent_id));
            bone_models.push(bone_id);
            pose_nodes.push((bone_id, bt.scaled_global(100.)));
        }
        models += rig.bones.len();
        node_attributes += rig.bones.len();
        (rig, bind, bone_models)
    });

    // Resolve (or emit once) the FBX material and its linked textures for a panel.
    let mut panel_materials: Vec<i64> = Vec::with_capacity(garment.panels.len());
    for panel in &garment.panels {
        let fabric = scene
            .template
            .panels
            .iter()
            .find(|q| q.id == panel.id)
            .map_or_else(
                || format!("fabric_{}", panel.material),
                |q| q.fabric.clone(),
            );
        let material_id = match materials.get(&fabric) {
            Some(m) => *m,
            None => {
                let m = id();
                let appearance = appearances[panel.material].as_ref();
                let color =
                    appearance.map_or([0.91, 0.92, 0.94], |a| a.linear_color().map(f64::from));
                objects.push(material(m, &fabric, color));
                if let Some(t) = appearance.and_then(|a| a.texture.as_ref()) {
                    use crate::{garment::appearance::MapSlot, texture_maps as maps};
                    // Each image is a video clip and a texture linked to one of the material's
                    // properties, as Blender and Maya read them: the roughness map goes to
                    // ShininessExponent as roughness, the way Blender writes and reads it.
                    let mut link = |asset: &str, file: maps::TextureFile, property: &str| {
                        let name = file.name(stem, asset);
                        let label = name.trim_start_matches(&format!("{stem}_")).to_string();
                        let label = label
                            .rsplit_once('.')
                            .map_or(label.clone(), |(l, _)| l.into());
                        let (video, texture) = (id(), id());
                        objects.push(with(
                            "Video",
                            vec![Prop::I64(video), object_name(&label, "Video"), s("Clip")],
                            vec![
                                node("Type", vec![s("Clip")]),
                                node("FileName", vec![s(&name)]),
                                node("RelativeFilename", vec![s(&name)]),
                            ],
                        ));
                        objects.push(with(
                            "Texture",
                            vec![Prop::I64(texture), object_name(&label, "Texture"), s("")],
                            vec![
                                node("Type", vec![s("TextureVideoClip")]),
                                node("Version", vec![Prop::I32(202)]),
                                node("TextureName", vec![object_name(&label, "Texture")]),
                                node("Media", vec![object_name(&label, "Video")]),
                                node("FileName", vec![s(&name)]),
                                node("RelativeFilename", vec![s(&name)]),
                            ],
                        ));
                        connections.push(connection(video, texture));
                        connections.push(node(
                            "C",
                            vec![s("OP"), Prop::I64(texture), Prop::I64(m), s(property)],
                        ));
                        if !textures.iter().any(|(n, _)| *n == name) {
                            textures.push((name, file));
                        }
                        videos += 1;
                    };
                    let color = maps::plain(maps::source(scene.images, &t.asset_id)?, false)?;
                    link(&t.asset_id, color, "DiffuseColor");
                    let asset = |slot| t.map(slot).unwrap_or_default();
                    if let Some(file) = maps::opengl_normal(t, scene.images, false)? {
                        link(asset(MapSlot::Normal), file, "NormalMap");
                    }
                    if let Some(file) = maps::grey_roughness(t, scene.images, false, false)? {
                        link(asset(MapSlot::Roughness), file, "ShininessExponent");
                    }
                    for (slot, property) in [
                        (MapSlot::Metalness, "ReflectionFactor"),
                        (MapSlot::Opacity, "TransparencyFactor"),
                        (MapSlot::Displacement, "DisplacementColor"),
                    ] {
                        if let Some(file) = maps::grey(t, slot, scene.images, false)? {
                            link(asset(slot), file, property);
                        }
                    }
                }
                materials.insert(fabric.clone(), m);
                m
            }
        };
        panel_materials.push(material_id);
    }

    let empty_surface = SurfaceMesh {
        vertices: Vec::new(),
        triangles: Vec::new(),
    };
    let transfer_surface = options
        .skin_surface
        .or(scene.avatar)
        .unwrap_or(&empty_surface);

    if let Some(size) = options.retopology {
        let all = vec![true; garment.panels.len()];
        let retopo = crate::retopology::retopologize(garment, &triangles, size, &all)?;
        let retopo_x = retopo.sample(x);
        let retopo_uv = retopo.sample(&uv);
        let retopo_layout = retopo.sample(&layout);
        let retopo_frames: Option<Vec<Vec<DVec3>>> = cloth_frames
            .as_ref()
            .map(|frames| frames.iter().map(|f| retopo.sample(f)).collect());
        let garment_weights = skin_context.as_ref().map(|(rig, _, _)| {
            let faces: Vec<Vec<usize>> = retopo
                .pieces
                .iter()
                .flat_map(|p| p.faces.iter().cloned())
                .collect();
            rig.transfer_weights_to_garment(transfer_surface, &retopo_x, &faces)
        });
        for (k, panel) in garment.panels.iter().enumerate() {
            let piece = &retopo.pieces[k];
            let local = &piece.vertices;
            let index: HashMap<usize, usize> =
                local.iter().enumerate().map(|(i, v)| (*v, i)).collect();
            let faces: Vec<Vec<usize>> = piece
                .faces
                .iter()
                .map(|f| f.iter().map(|v| index[v]).collect())
                .collect();
            let points: Vec<DVec3> = local.iter().map(|i| retopo_x[*i]).collect();
            let st: Vec<[f64; 2]> = local
                .iter()
                .map(|i| [retopo_uv[*i].x, retopo_uv[*i].y])
                .collect();
            let island: Vec<[f64; 2]> = local
                .iter()
                .map(|i| [retopo_layout[*i].x, 1. - retopo_layout[*i].y])
                .collect();
            let (m, g) = (id(), id());
            objects.push(geometry(
                g,
                &panel.id,
                &points,
                &faces,
                None,
                &[("UVMap", &st), ("UVLayout", &island)],
                None,
            ));
            objects.push(model(m, &panel.id));
            connections.push(connection(m, 0));
            connections.push(connection(g, m));
            connections.push(connection(panel_materials[k], m));
            models += 1;
            geometries += 1;
            if let (Some((rig, bind, bone_models)), Some(all_w)) = (&skin_context, &garment_weights)
            {
                let local_w: Vec<Vec<(usize, f64)>> =
                    local.iter().map(|i| all_w[*i].clone()).collect();
                deformers += skin_deformer(
                    &mut objects,
                    &mut connections,
                    &mut id,
                    g,
                    &panel.id,
                    rig,
                    bind,
                    bone_models,
                    &local_w,
                );
                pose_nodes.push((m, DMat4::IDENTITY));
            }
            if animated && let Some(frames) = &retopo_frames {
                let local_frames: Vec<Vec<DVec3>> = frames
                    .iter()
                    .map(|f| local.iter().map(|i| f[*i]).collect())
                    .collect();
                let added = blend_shapes(
                    &mut objects,
                    &mut connections,
                    &mut id,
                    g,
                    &panel.id,
                    &local_frames,
                );
                deformers += 1 + added.len();
                geometries += added.len();
                channels.extend(added);
            }
        }
    } else if options.weld {
        let all = vec![true; garment.panels.len()];
        let welded = crate::weld::weld(garment, &triangles, &all);
        let group_pos = welded.positions(&welded.extend(x, |a, b, t| a.lerp(b, t)));
        let x_per_vert: Vec<DVec3> = welded.group.iter().map(|&g| group_pos[g]).collect();
        let ext_uv = welded.extend(&uv, |a, b, t| a.lerp(b, t));
        let ext_layout = welded.extend(&layout, |a, b, t| a.lerp(b, t));
        let st: Vec<[f64; 2]> = ext_uv.iter().map(|p| [p.x, p.y]).collect();
        let island: Vec<[f64; 2]> = ext_layout.iter().map(|p| [p.x, 1. - p.y]).collect();
        let mut pos_faces: Vec<Vec<usize>> = Vec::new();
        let mut uv_faces: Vec<Vec<usize>> = Vec::new();
        let mut face_materials: Vec<i32> = Vec::new();
        let mut garment_mats: Vec<i64> = Vec::new();
        for (k, &mat_id) in panel_materials.iter().enumerate() {
            let slot = match garment_mats.iter().position(|&m| m == mat_id) {
                Some(i) => i,
                None => {
                    garment_mats.push(mat_id);
                    garment_mats.len() - 1
                }
            };
            let piece_faces: Vec<Vec<usize>> = if options.quads {
                crate::obj_export::quads(&x_per_vert, &welded.triangles[k])
            } else {
                welded.triangles[k].iter().map(|t| t.to_vec()).collect()
            };
            for f in piece_faces {
                pos_faces.push(f.iter().map(|&v| welded.group[v]).collect());
                uv_faces.push(f);
                face_materials.push(slot as i32);
            }
        }
        let (m, g) = (id(), id());
        objects.push(geometry(
            g,
            "garment",
            &group_pos,
            &pos_faces,
            Some(&uv_faces),
            &[("UVMap", &st), ("UVLayout", &island)],
            (garment_mats.len() > 1).then_some(&face_materials),
        ));
        objects.push(model(m, "garment"));
        connections.push(connection(m, 0));
        connections.push(connection(g, m));
        for mat_id in garment_mats {
            connections.push(connection(mat_id, m));
        }
        models += 1;
        geometries += 1;
        if let Some((rig, bind, bone_models)) = &skin_context {
            let weights = rig.transfer_weights_to_garment(transfer_surface, &group_pos, &pos_faces);
            deformers += skin_deformer(
                &mut objects,
                &mut connections,
                &mut id,
                g,
                "garment",
                rig,
                bind,
                bone_models,
                &weights,
            );
            pose_nodes.push((m, DMat4::IDENTITY));
        }
        if animated && let Some(frames) = &cloth_frames {
            let welded_frames: Vec<Vec<DVec3>> = frames
                .iter()
                .map(|f| welded.positions(&welded.extend(f, |a, b, t| a.lerp(b, t))))
                .collect();
            let added = blend_shapes(
                &mut objects,
                &mut connections,
                &mut id,
                g,
                "garment",
                &welded_frames,
            );
            deformers += 1 + added.len();
            geometries += added.len();
            channels.extend(added);
        }
    } else {
        // Unwelded per-piece meshes (triangles, or paired quads when `options.quads` is set).
        let piece_global_faces: Vec<Vec<Vec<usize>>> = garment
            .panels
            .iter()
            .map(|panel| {
                let tris = &triangles[panel.triangles.clone()];
                if options.quads {
                    crate::obj_export::quads(x, tris)
                } else {
                    tris.iter().map(|t| t.to_vec()).collect()
                }
            })
            .collect();
        let garment_weights = skin_context.as_ref().map(|(rig, _, _)| {
            let all_faces: Vec<Vec<usize>> = piece_global_faces
                .iter()
                .flat_map(|fs| fs.iter().cloned())
                .collect();
            rig.transfer_weights_to_garment(transfer_surface, x, &all_faces)
        });
        for (k, panel) in garment.panels.iter().enumerate() {
            let local: Vec<usize> = panel.vertices.clone().collect();
            let index: HashMap<usize, usize> =
                local.iter().enumerate().map(|(i, v)| (*v, i)).collect();
            let faces: Vec<Vec<usize>> = piece_global_faces[k]
                .iter()
                .map(|f| f.iter().map(|i| index[i]).collect())
                .collect();
            let points: Vec<DVec3> = local.iter().map(|i| x[*i]).collect();
            let st: Vec<[f64; 2]> = local.iter().map(|i| [uv[*i].x, uv[*i].y]).collect();
            let island: Vec<[f64; 2]> = local
                .iter()
                .map(|i| [layout[*i].x, 1. - layout[*i].y])
                .collect();
            let (m, g) = (id(), id());
            objects.push(geometry(
                g,
                &panel.id,
                &points,
                &faces,
                None,
                &[("UVMap", &st), ("UVLayout", &island)],
                None,
            ));
            objects.push(model(m, &panel.id));
            connections.push(connection(m, 0));
            connections.push(connection(g, m));
            connections.push(connection(panel_materials[k], m));
            models += 1;
            geometries += 1;
            if let (Some((rig, bind, bone_models)), Some(all_w)) = (&skin_context, &garment_weights)
            {
                let local_w: Vec<Vec<(usize, f64)>> =
                    local.iter().map(|i| all_w[*i].clone()).collect();
                deformers += skin_deformer(
                    &mut objects,
                    &mut connections,
                    &mut id,
                    g,
                    &panel.id,
                    rig,
                    bind,
                    bone_models,
                    &local_w,
                );
                pose_nodes.push((m, DMat4::IDENTITY));
            }
            if animated && let Some(frames) = &cloth_frames {
                let local_frames: Vec<Vec<DVec3>> = frames
                    .iter()
                    .map(|f| local.iter().map(|i| f[*i]).collect())
                    .collect();
                let added = blend_shapes(
                    &mut objects,
                    &mut connections,
                    &mut id,
                    g,
                    &panel.id,
                    &local_frames,
                );
                deformers += 1 + added.len();
                geometries += added.len();
                channels.extend(added);
            }
        }
    }

    let mut avatar_material = 0;
    if let Some(avatar) = scene.avatar {
        let (m, g, mat) = (id(), id(), id());
        let bodies = take.and_then(|(_, bodies)| bodies);
        let avatar_faces: Vec<Vec<usize>> = avatar.triangles.iter().map(|t| t.to_vec()).collect();
        objects.push(geometry(
            g,
            "avatar",
            bodies.map_or(&avatar.vertices, |b| &b[0]),
            &avatar_faces,
            None,
            &[],
            None,
        ));
        if let Some((rig, bind, bone_models)) = &skin_context
            && avatar.vertices.len() == rig.weights.len()
        {
            deformers += skin_deformer(
                &mut objects,
                &mut connections,
                &mut id,
                g,
                "avatar",
                rig,
                bind,
                bone_models,
                &rig.weights,
            );
            pose_nodes.push((m, DMat4::IDENTITY));
        }
        if animated && let Some(bodies) = bodies {
            let added = blend_shapes(&mut objects, &mut connections, &mut id, g, "avatar", bodies);
            deformers += 1 + added.len();
            geometries += added.len();
            channels.extend(added);
        }
        objects.push(model(m, "avatar"));
        objects.push(material(mat, "avatar", [0.45, 0.45, 0.47]));
        connections.push(connection(m, 0));
        connections.push(connection(g, m));
        connections.push(connection(mat, m));
        models += 1;
        geometries += 1;
        avatar_material = 1;
    }

    if !pose_nodes.is_empty() {
        let pose_id = id();
        objects.push(bind_pose_node(pose_id, &pose_nodes));
        poses = 1;
    }

    let mut animation_objects = 0;
    if let Some((take, _)) = take
        && !channels.is_empty()
    {
        let curves = take_animation(
            &mut objects,
            &mut connections,
            &mut id,
            &channels,
            take.frames.len(),
            take.fps,
        );
        animation_objects = 2 + curves;
    }
    // The take's frame rate and span, so importers place its keys on its own frames.
    let mut timing = vec![];
    if let Some((take, _)) = take {
        let end = (take.duration() * KTIME_PER_SECOND as f64).round() as i64;
        timing = vec![
            // Custom frame rate.
            p("TimeMode", "enum", "", "", vec![Prop::I32(14)]),
            p(
                "CustomFrameRate",
                "double",
                "Number",
                "",
                vec![Prop::F64(take.fps)],
            ),
            p("TimeSpanStart", "KTime", "Time", "", vec![Prop::I64(0)]),
            p("TimeSpanStop", "KTime", "Time", "", vec![Prop::I64(end)]),
        ];
    }
    let count = |kind: &str, n: usize| {
        with(
            "ObjectType",
            vec![s(kind)],
            vec![node("Count", vec![Prop::I32(n as i32)])],
        )
    };
    let mut definitions = vec![
        node("Version", vec![Prop::I32(100)]),
        node(
            "Count",
            vec![Prop::I32(
                (1 + models
                    + geometries
                    + materials.len()
                    + avatar_material
                    + 2 * videos
                    + deformers
                    + animation_objects
                    + node_attributes
                    + poses) as i32,
            )],
        ),
        count("GlobalSettings", 1),
        count("Model", models),
        count("Geometry", geometries),
        count("Material", materials.len() + avatar_material),
    ];
    if node_attributes > 0 {
        definitions.push(count("NodeAttribute", node_attributes));
    }
    if poses > 0 {
        definitions.push(count("Pose", poses));
    }
    if videos > 0 {
        definitions.push(count("Texture", videos));
        definitions.push(count("Video", videos));
    }
    if deformers > 0 {
        definitions.push(count("Deformer", deformers));
    }
    if animation_objects > 0 {
        definitions.push(count("AnimationStack", 1));
        definitions.push(count("AnimationLayer", 1));
        definitions.push(count("AnimationCurveNode", channels.len()));
        definitions.push(count("AnimationCurve", channels.len()));
    }
    let top = vec![
        with(
            "FBXHeaderExtension",
            vec![],
            vec![
                node("FBXHeaderVersion", vec![Prop::I32(1003)]),
                node("FBXVersion", vec![Prop::I32(VERSION as i32)]),
                node("Creator", vec![s("FashionCraft")]),
            ],
        ),
        node("Creator", vec![s("FashionCraft")]),
        with(
            "GlobalSettings",
            vec![],
            vec![
                node("Version", vec![Prop::I32(1000)]),
                properties(
                    vec![
                        p("UpAxis", "int", "Integer", "", vec![Prop::I32(1)]),
                        p("UpAxisSign", "int", "Integer", "", vec![Prop::I32(1)]),
                        p("FrontAxis", "int", "Integer", "", vec![Prop::I32(2)]),
                        p("FrontAxisSign", "int", "Integer", "", vec![Prop::I32(1)]),
                        p("CoordAxis", "int", "Integer", "", vec![Prop::I32(0)]),
                        p("CoordAxisSign", "int", "Integer", "", vec![Prop::I32(1)]),
                        p(
                            "UnitScaleFactor",
                            "double",
                            "Number",
                            "",
                            vec![Prop::F64(1.)],
                        ),
                        p(
                            "OriginalUnitScaleFactor",
                            "double",
                            "Number",
                            "",
                            vec![Prop::F64(1.)],
                        ),
                    ]
                    .into_iter()
                    .chain(timing)
                    .collect(),
                ),
            ],
        ),
        with("Documents", vec![], vec![node("Count", vec![Prop::I32(0)])]),
        node("References", vec![]),
        with("Definitions", vec![], definitions),
        with("Objects", vec![], objects),
        with("Connections", vec![], connections),
    ];
    let mut out = Vec::new();
    out.extend_from_slice(b"Kaydara FBX Binary  \x00\x1a\x00");
    out.extend_from_slice(&VERSION.to_le_bytes());
    for n in &top {
        n.write(&mut out);
    }
    out.extend_from_slice(&[0u8; 13]);
    // Footer: an identifier, padding to a 16-byte boundary, the version, and a closing magic.
    out.extend_from_slice(&[
        0xfa, 0xbc, 0xab, 0x09, 0xd0, 0xc8, 0xd4, 0x66, 0xb1, 0x76, 0xfb, 0x83, 0x1c, 0xf7, 0x26,
        0x7e,
    ]);
    let pad = match out.len() % 16 {
        0 => 16,
        r => 16 - r,
    };
    out.resize(out.len() + pad, 0);
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.resize(out.len() + 120, 0);
    out.extend_from_slice(&[
        0xf8, 0x5a, 0x8c, 0x6a, 0xde, 0xf5, 0xd9, 0x7e, 0xec, 0xe9, 0x0c, 0xe3, 0x75, 0x8f, 0x29,
        0x0b,
    ]);
    Ok((out, textures))
}

/// Collapses repeated trailing `.fbx` extensions (such as `coat.fbx.fbx` added by a native
/// save panel when `.fbx` has no system UTI) while keeping interior dots intact.
pub fn normalize_fbx_path(path: &Path) -> PathBuf {
    let mut out = path.to_path_buf();
    while out
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("fbx"))
        && let Some(stem) = out.file_stem()
        && Path::new(stem)
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("fbx"))
    {
        out.set_extension("");
    }
    out
}

/// Write `path` and copy the fabric texture images next to it.
pub fn write(scene: &FbxScene, path: &Path) -> Result<(), String> {
    write_with_options(scene, &FbxOptions::default(), path)
}

/// Write `path` with weld, quad, retopology, and/or skinning options, and copy the fabric texture
/// images next to it.
pub fn write_with_options(
    scene: &FbxScene,
    options: &FbxOptions,
    path: &Path,
) -> Result<(), String> {
    let path = normalize_fbx_path(path);
    let stem = path
        .file_stem()
        .ok_or("The file needs a name")?
        .to_string_lossy()
        .into_owned();
    let (bytes, textures) = fbx_with_options(scene, options, &stem)?;
    let dir = path.parent().unwrap_or(Path::new("."));
    for (name, file) in textures {
        file.write(&dir.join(&name))?;
    }
    std::fs::write(&path, bytes).map_err(|e| e.to_string())
}
