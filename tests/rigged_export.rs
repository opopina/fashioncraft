//! Automatic 104-bone Anny (and 19-bone fallback) skin-weight transfer, deterministic bind
//! transforms, and rigged / welded / quad / retopologized glTF 2.0 (GLB) and binary FBX 7.4
//! export verification.
use fashioncraft::{
    avatar::SurfaceMesh,
    avatar_rig::{INFLUENCES, PaintedWeights, Pose, Rig},
    fbx_export::{self, FbxOptions, FbxScene},
    fbx_import,
    fitting::FittingProject,
    garment::{arrangement::load_sidecar, presets::GarmentKind},
    gltf_avatar,
    gltf_export::{self, GltfOptions, GltfScene, front_triangles},
    retopology::retopologize,
    weld::weld,
};
use glam::{DMat4, DQuat, DVec3};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap},
    path::PathBuf,
};

fn mannequin_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/makehuman/mannequin.obj")
}

fn mannequin_rig() -> (SurfaceMesh, BTreeMap<String, DVec3>, Rig) {
    let path = mannequin_path();
    let surface = SurfaceMesh::load_obj(&path).unwrap();
    let landmarks: BTreeMap<String, DVec3> = load_sidecar(&path)
        .unwrap()
        .unwrap()
        .landmarks
        .into_iter()
        .map(|l| (l.id, l.position_m))
        .collect();
    let rig = Rig::new(&landmarks, &surface).unwrap();
    assert!(rig.is_anny());
    assert_eq!(rig.bones.len(), 104);
    (surface, landmarks, rig)
}

/// Unpack the JSON and BIN chunks of a GLB v2 buffer.
fn glb_chunks(bytes: &[u8]) -> (Value, Vec<u8>) {
    assert_eq!(&bytes[..4], b"glTF");
    let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
    assert_eq!(word(4), 2);
    assert_eq!(word(8), bytes.len());
    let json_len = word(12);
    assert_eq!(&bytes[16..20], b"JSON");
    assert_eq!(json_len % 4, 0);
    let json = serde_json::from_slice(&bytes[20..20 + json_len]).unwrap();
    let at = 20 + json_len;
    assert_eq!(&bytes[at + 4..at + 8], b"BIN\0");
    (json, bytes[at + 8..at + 8 + word(at)].to_vec())
}

fn accessor_slice<'a>(json: &Value, bin: &'a [u8], accessor_idx: usize) -> &'a [u8] {
    let acc = &json["accessors"][accessor_idx];
    let view = &json["bufferViews"][acc["bufferView"].as_u64().unwrap() as usize];
    let start = view["byteOffset"].as_u64().unwrap() as usize;
    let len = view["byteLength"].as_u64().unwrap() as usize;
    &bin[start..start + len]
}

fn read_f32s(bytes: &[u8]) -> Vec<f32> {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| f32::from_le_bytes(*c))
        .collect()
}

fn read_u16s(bytes: &[u8]) -> Vec<u16> {
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes(*c))
        .collect()
}

fn read_u32s(bytes: &[u8]) -> Vec<u32> {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_le_bytes(*c))
        .collect()
}

// ---------------------------------------------------------------------------
// Minimal binary FBX 7.4 parser for structural validation
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
enum FbxProp {
    I32(i32),
    I64(i64),
    Str(String),
    I32s(Vec<i32>),
    F64s(Vec<f64>),
    Other,
}

impl FbxProp {
    fn as_i64(&self) -> Option<i64> {
        match self {
            FbxProp::I64(v) => Some(*v),
            FbxProp::I32(v) => Some(*v as i64),
            _ => None,
        }
    }
    fn as_i32(&self) -> Option<i32> {
        match self {
            FbxProp::I32(v) => Some(*v),
            _ => None,
        }
    }
    fn as_str(&self) -> Option<&str> {
        match self {
            FbxProp::Str(s) => Some(s),
            _ => None,
        }
    }
    fn as_i32s(&self) -> Option<&[i32]> {
        match self {
            FbxProp::I32s(v) => Some(v),
            _ => None,
        }
    }
    fn as_f64s(&self) -> Option<&[f64]> {
        match self {
            FbxProp::F64s(v) => Some(v),
            _ => None,
        }
    }
}

#[derive(Debug)]
struct FbxNode {
    name: String,
    props: Vec<FbxProp>,
    children: Vec<FbxNode>,
}

impl FbxNode {
    fn child(&self, name: &str) -> Option<&FbxNode> {
        self.children.iter().find(|c| c.name == name)
    }
    fn children_named<'a>(&'a self, name: &'a str) -> Vec<&'a FbxNode> {
        self.children.iter().filter(|c| c.name == name).collect()
    }
}

fn parse_fbx_prop(bytes: &[u8], at: &mut usize) -> FbxProp {
    let kind = bytes[*at];
    *at += 1;
    let take = |at: &mut usize, n: usize| {
        let s = &bytes[*at..*at + n];
        *at += n;
        s
    };
    match kind {
        b'C' => {
            let _ = take(at, 1);
            FbxProp::Other
        }
        b'I' => FbxProp::I32(i32::from_le_bytes(take(at, 4).try_into().unwrap())),
        b'L' => FbxProp::I64(i64::from_le_bytes(take(at, 8).try_into().unwrap())),
        b'D' => {
            let _ = take(at, 8);
            FbxProp::Other
        }
        b'S' => {
            let n = u32::from_le_bytes(take(at, 4).try_into().unwrap()) as usize;
            let raw = take(at, n);
            FbxProp::Str(String::from_utf8(raw.to_vec()).unwrap())
        }
        b'i' | b'l' | b'f' | b'd' => {
            let count = u32::from_le_bytes(take(at, 4).try_into().unwrap()) as usize;
            let encoding = u32::from_le_bytes(take(at, 4).try_into().unwrap());
            let byte_len = u32::from_le_bytes(take(at, 4).try_into().unwrap()) as usize;
            assert_eq!(encoding, 0, "expected uncompressed array");
            let raw = take(at, byte_len);
            match kind {
                b'i' => {
                    assert_eq!(byte_len, count * 4);
                    FbxProp::I32s(
                        raw.as_chunks::<4>()
                            .0
                            .iter()
                            .map(|c| i32::from_le_bytes(*c))
                            .collect(),
                    )
                }
                b'l' => {
                    assert_eq!(byte_len, count * 8);
                    FbxProp::Other
                }
                b'f' => {
                    assert_eq!(byte_len, count * 4);
                    FbxProp::Other
                }
                b'd' => {
                    assert_eq!(byte_len, count * 8);
                    FbxProp::F64s(
                        raw.as_chunks::<8>()
                            .0
                            .iter()
                            .map(|c| f64::from_le_bytes(*c))
                            .collect(),
                    )
                }
                _ => unreachable!(),
            }
        }
        other => panic!("unexpected FBX property type byte: {:?}", other as char),
    }
}

fn parse_fbx_node(bytes: &[u8], at: &mut usize) -> Option<FbxNode> {
    let u32_at = |p: usize| u32::from_le_bytes(bytes[p..p + 4].try_into().unwrap());
    let end = u32_at(*at) as usize;
    if end == 0 {
        assert_eq!(&bytes[*at..*at + 13], &[0u8; 13]);
        *at += 13;
        return None;
    }
    let count = u32_at(*at + 4) as usize;
    let props_len = u32_at(*at + 8) as usize;
    let name_len = bytes[*at + 12] as usize;
    let name = String::from_utf8(bytes[*at + 13..*at + 13 + name_len].to_vec()).unwrap();
    let mut p = *at + 13 + name_len;
    let props_end = p + props_len;
    let mut props = Vec::with_capacity(count);
    for _ in 0..count {
        props.push(parse_fbx_prop(bytes, &mut p));
    }
    assert_eq!(p, props_end, "{name} property length mismatch");
    let mut children = Vec::new();
    if p < end {
        while let Some(child) = parse_fbx_node(bytes, &mut p) {
            children.push(child);
        }
    }
    assert_eq!(p, end, "{name} record end mismatch");
    *at = end;
    Some(FbxNode {
        name,
        props,
        children,
    })
}

fn parse_fbx(bytes: &[u8]) -> Vec<FbxNode> {
    assert_eq!(&bytes[..23], b"Kaydara FBX Binary  \x00\x1a\x00");
    assert_eq!(u32::from_le_bytes(bytes[23..27].try_into().unwrap()), 7400);
    let mut at = 27;
    let mut top = Vec::new();
    while let Some(n) = parse_fbx_node(bytes, &mut at) {
        top.push(n);
    }
    top
}

fn decode_polygons(indices: &[i32]) -> Vec<Vec<usize>> {
    let mut polys = Vec::new();
    let mut cur = Vec::new();
    for &raw in indices {
        if raw < 0 {
            cur.push((!raw) as usize);
            polys.push(std::mem::take(&mut cur));
        } else {
            cur.push(raw as usize);
        }
    }
    assert!(cur.is_empty(), "unterminated FBX polygon");
    polys
}

fn assert_mat4_near_identity(m: DMat4, tol: f64, label: &str) {
    let a = m.to_cols_array();
    let id = DMat4::IDENTITY.to_cols_array();
    for k in 0..16 {
        assert!(
            (a[k] - id[k]).abs() < tol,
            "{label}: entry {k} = {} (expected {}), matrix = {a:?}",
            a[k],
            id[k]
        );
    }
}

/// Map a `.L` bone name to `.R`, `.R` to `.L`, leaving midline names unchanged.
fn mirror_bone_name(name: &str) -> String {
    if let Some(stem) = name.strip_suffix(".L") {
        format!("{stem}.R")
    } else if let Some(stem) = name.strip_suffix(".R") {
        format!("{stem}.L")
    } else {
        name.to_string()
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[test]
fn skin_transfer_partition_of_unity_bounds_and_bind_transforms() {
    let (avatar, landmarks, anny_rig) = mannequin_rig();
    let legacy_rig =
        Rig::build_automatic(&landmarks, &avatar, &[], &PaintedWeights::new()).unwrap();
    assert!(!legacy_rig.is_anny());
    assert_eq!(legacy_rig.bones.len(), 19);

    // 1. Bind transforms are deterministic, invert cleanly, and match bone heads in both m and cm.
    for (label, rig) in [("anny-104", &anny_rig), ("legacy-19", &legacy_rig)] {
        let bind = rig.bind_transforms();
        assert_eq!(bind.len(), rig.bones.len());
        let mut rebuilt = Vec::with_capacity(rig.bones.len());
        for (i, (bone, bt)) in rig.bones.iter().zip(&bind).enumerate() {
            let local = DMat4::from_rotation_translation(bt.local_rotation, bt.local_translation);
            let global = match bone.parent {
                Some(p) => rebuilt[p] * local,
                None => local,
            };
            assert!(
                global.w_axis.truncate().distance(bone.head) < 1e-12,
                "{label} bone {i} ({}) global origin != head",
                bone.name
            );
            assert_mat4_near_identity(
                bt.global_matrix * bt.inverse_bind_matrix,
                1e-12,
                &format!("{label} m inverse {i}"),
            );
            assert_mat4_near_identity(
                bt.scaled_global(100.) * bt.scaled_inverse_bind(100.),
                1e-11,
                &format!("{label} cm inverse {i}"),
            );
            rebuilt.push(global);
        }
    }

    // 2. Transfer weights onto the compiled T-shirt on both rigs: partition of unity, <= INFLUENCES,
    //    no tiny weights < 1e-6, valid bone indices.
    let project = FittingProject::basic(GarmentKind::Tshirt, 1, mannequin_path());
    let scene = project.compile().unwrap();
    let faces: Vec<Vec<usize>> = front_triangles(&project.template, &scene.garment)
        .into_iter()
        .map(|t| t.to_vec())
        .collect();

    for (label, rig) in [("anny-104", &anny_rig), ("legacy-19", &legacy_rig)] {
        let weights = rig.transfer_weights_to_garment(&avatar, &scene.state.x, &faces);
        assert_eq!(weights.len(), scene.state.x.len());
        for (v, row) in weights.iter().enumerate() {
            assert!(!row.is_empty(), "{label} vertex {v} has empty weights");
            assert!(
                row.len() <= INFLUENCES,
                "{label} vertex {v} has {} > {INFLUENCES} influences",
                row.len()
            );
            let mut sum = 0.0;
            for &(b, w) in row {
                assert!(b < rig.bones.len(), "{label} vertex {v} bad bone {b}");
                assert!(
                    w.is_finite() && w >= 1e-6,
                    "{label} vertex {v} invalid/tiny weight {w}"
                );
                sum += w;
            }
            assert!(
                (sum - 1.0).abs() < 1e-6,
                "{label} vertex {v} weights sum to {sum}"
            );
        }
    }

    // 3. Distance-adaptive smoothing: a loose strip far from the pelvis/thighs (~12 cm off skin)
    //    is smoothed more strongly than an identical strip fitted 5 mm from the skin.
    let make_strip = |z_offset: f64| -> (Vec<DVec3>, Vec<Vec<usize>>) {
        let mut pts = Vec::new();
        let mut f = Vec::new();
        let nx = 9usize;
        let ny = 9usize;
        for iy in 0..ny {
            for ix in 0..nx {
                let x = -0.14 + 0.28 * (ix as f64 / (nx - 1) as f64);
                let y = 0.72 + 0.28 * (iy as f64 / (ny - 1) as f64);
                pts.push(DVec3::new(x, y, z_offset));
            }
        }
        for iy in 0..ny - 1 {
            for ix in 0..nx - 1 {
                let a = iy * nx + ix;
                f.push(vec![a, a + 1, a + nx + 1, a + nx]);
            }
        }
        (pts, f)
    };
    let edge_variation = |weights: &[Vec<(usize, f64)>], faces: &[Vec<usize>]| -> f64 {
        let mut total = 0.0;
        let mut count = 0usize;
        for f in faces {
            for k in 0..f.len() {
                let (a, b) = (f[k], f[(k + 1) % f.len()]);
                let mut map: HashMap<usize, f64> = HashMap::new();
                for &(bone, w) in &weights[a] {
                    *map.entry(bone).or_default() += w;
                }
                for &(bone, w) in &weights[b] {
                    *map.entry(bone).or_default() -= w;
                }
                total += map.values().map(|d| d.abs()).sum::<f64>();
                count += 1;
            }
        }
        total / count as f64
    };
    let (tight_pts, tight_faces) = make_strip(0.11);
    let (loose_pts, loose_faces) = make_strip(0.24);
    let tight_w = anny_rig.transfer_weights_to_garment(&avatar, &tight_pts, &tight_faces);
    let loose_w = anny_rig.transfer_weights_to_garment(&avatar, &loose_pts, &loose_faces);
    let tight_var = edge_variation(&tight_w, &tight_faces);
    let loose_var = edge_variation(&loose_w, &loose_faces);
    assert!(
        loose_var < tight_var,
        "expected looser drape to have lower neighbour weight variation ({loose_var:.4} vs tight {tight_var:.4})"
    );
}

#[test]
fn left_right_sleeve_symmetry_on_bundled_mannequin_anny_rig() {
    let (avatar, landmarks, rig) = mannequin_rig();
    let project = FittingProject::basic(GarmentKind::Tshirt, 1, mannequin_path());
    let scene = project.compile().unwrap();
    let faces: Vec<Vec<usize>> = front_triangles(&project.template, &scene.garment)
        .into_iter()
        .map(|t| t.to_vec())
        .collect();
    let weights = rig.transfer_weights_to_garment(&avatar, &scene.state.x, &faces);

    // 1. On the compiled T-shirt itself, left-sleeve vertices (+X) follow `.L` bones and right-sleeve
    //    vertices (-X) follow `.R` bones cleanly without cross-bleed.
    let mut left_count = 0usize;
    let mut right_count = 0usize;
    let mut left_l_sum = 0.0;
    let mut left_r_sum = 0.0;
    let mut right_r_sum = 0.0;
    let mut right_l_sum = 0.0;
    for (v, p) in scene.state.x.iter().enumerate() {
        if p.x > 0.22 {
            left_count += 1;
            for &(b, w) in &weights[v] {
                if rig.bones[b].name.ends_with(".L") {
                    left_l_sum += w;
                } else if rig.bones[b].name.ends_with(".R") {
                    left_r_sum += w;
                }
            }
        } else if p.x < -0.22 {
            right_count += 1;
            for &(b, w) in &weights[v] {
                if rig.bones[b].name.ends_with(".R") {
                    right_r_sum += w;
                } else if rig.bones[b].name.ends_with(".L") {
                    right_l_sum += w;
                }
            }
        }
    }
    assert!(left_count >= 10 && right_count >= 10);
    let left_l_mean = left_l_sum / (left_count as f64);
    let left_r_mean = left_r_sum / (left_count as f64);
    let right_r_mean = right_r_sum / (right_count as f64);
    let right_l_mean = right_l_sum / (right_count as f64);
    assert!(
        left_l_mean > 0.60 && left_r_mean < 1e-3,
        "left sleeve weights contaminated: L={left_l_mean} R={left_r_mean}"
    );
    assert!(
        right_r_mean > 0.60 && right_l_mean < 1e-3,
        "right sleeve weights contaminated: R={right_r_mean} L={right_l_mean}"
    );
    assert!(
        (left_l_mean - right_r_mean).abs() < 0.05,
        "T-shirt sleeve L/R asymmetry: L={left_l_mean} vs R={right_r_mean}"
    );

    // 2. Construct exact mirror-symmetric sleeve tubes around the mannequin's left and right upper
    //    arms and verify mirrored vertices receive symmetric Anny `.L` <-> `.R` weights.
    let l_shoulder = landmarks["joint-l-shoulder"];
    let l_elbow = landmarks["joint-l-elbow"];
    let axis = (l_elbow - l_shoulder).normalize();
    let u = axis.cross(DVec3::Z).normalize();
    let v_dir = axis.cross(u).normalize();
    let rings = 6usize;
    let segs = 12usize;
    let radius = 0.065;
    let mut left_pts = Vec::with_capacity(rings * segs);
    let mut right_pts = Vec::with_capacity(rings * segs);
    for r in 0..rings {
        let t = 0.1 + 0.75 * (r as f64 / (rings - 1) as f64);
        let centre = l_shoulder.lerp(l_elbow, t);
        for s in 0..segs {
            let theta = std::f64::consts::TAU * (s as f64 / segs as f64);
            let p = centre + (u * theta.cos() + v_dir * theta.sin()) * radius;
            left_pts.push(p);
            right_pts.push(DVec3::new(-p.x, p.y, p.z));
        }
    }
    let mut sleeve_faces = Vec::new();
    for r in 0..rings - 1 {
        for s in 0..segs {
            let s2 = (s + 1) % segs;
            let a = r * segs + s;
            let b = r * segs + s2;
            let c = (r + 1) * segs + s2;
            let d = (r + 1) * segs + s;
            sleeve_faces.push(vec![a, b, c, d]);
        }
    }
    let w_left = rig.transfer_weights_to_garment(&avatar, &left_pts, &sleeve_faces);
    let w_right = rig.transfer_weights_to_garment(&avatar, &right_pts, &sleeve_faces);
    let mut total_l1 = 0.0;
    for i in 0..left_pts.len() {
        let mut diff: HashMap<String, f64> = HashMap::new();
        for &(b, w) in &w_left[i] {
            *diff
                .entry(mirror_bone_name(&rig.bones[b].name))
                .or_default() += w;
        }
        for &(b, w) in &w_right[i] {
            *diff.entry(rig.bones[b].name.clone()).or_default() -= w;
        }
        let l1: f64 = diff.values().map(|d| d.abs()).sum();
        total_l1 += l1;
    }
    let mean_l1 = total_l1 / left_pts.len() as f64;
    assert!(
        mean_l1 < 0.05,
        "left/right sleeve mirror symmetry mean L1 diff too high: {mean_l1:.4}"
    );
}

#[test]
fn smooth_continuity_across_welded_seams() {
    let (avatar, _, rig) = mannequin_rig();
    // Mismatched mesh density on back panel forces seam splitting + welding.
    let mut project = FittingProject::basic(GarmentKind::Tshirt, 1, mannequin_path());
    project.template.panels[1]
        .polygon
        .as_mut()
        .unwrap()
        .meshing
        .as_mut()
        .unwrap()
        .target_edge_m = 0.037;
    let scene = project.compile().unwrap();
    let garment = &scene.garment;
    let triangles = front_triangles(&project.template, garment);
    let all = vec![true; garment.panels.len()];
    let welded = weld(garment, &triangles, &all);
    assert!(!welded.added.is_empty());

    let ext_x = welded.extend(&scene.state.x, |a, b, t| a.lerp(b, t));
    let group_pos = welded.positions(&ext_x);
    let group_faces: Vec<Vec<usize>> = welded
        .triangles
        .iter()
        .flatten()
        .map(|t| vec![welded.group[t[0]], welded.group[t[1]], welded.group[t[2]]])
        .collect();
    let group_w = rig.transfer_weights_to_garment(&avatar, &group_pos, &group_faces);
    assert_eq!(group_w.len(), welded.groups);

    // Every welded seam pair shares identical weights and remains locked together under an arm raise.
    let pose = Pose(
        [
            ("upper_arm.L".into(), [0., 0., 50.]),
            ("upper_arm.R".into(), [0., 0., -50.]),
        ]
        .into(),
    );
    let transforms = rig.transforms(|b| pose.rotation(b));
    let skin_point = |p: DVec3, w: &[(usize, f64)]| -> DVec3 {
        w.iter()
            .map(|&(b, x)| transforms[b].transform_point3(p) * x)
            .sum()
    };

    let mut checked_pairs = 0usize;
    for seam in &garment.seams {
        for [a, b] in &seam.pairs {
            let (va, vb) = (welded.vertex_at(*a).unwrap(), welded.vertex_at(*b).unwrap());
            let (ga, gb) = (welded.group[va], welded.group[vb]);
            assert_eq!(ga, gb);
            assert_eq!(group_w[ga], group_w[gb]);
            let pa = skin_point(group_pos[ga], &group_w[ga]);
            let pb = skin_point(group_pos[gb], &group_w[gb]);
            assert!(pa.distance(pb) < 1e-12);
            checked_pairs += 1;
        }
    }
    assert!(checked_pairs > 20);

    // Across every triangle edge touching a seam group, weight transitions remain smooth.
    let mut seam_groups = vec![false; welded.groups];
    let mut group_panels: Vec<u8> = vec![0; welded.groups];
    for (k, tris) in welded.triangles.iter().enumerate() {
        for t in tris {
            for &v in t {
                group_panels[welded.group[v]] |= 1 << (k.min(7));
            }
        }
    }
    for (g, &mask) in group_panels.iter().enumerate() {
        if mask.count_ones() > 1 {
            seam_groups[g] = true;
        }
    }
    let mut edge_l1_sum = 0.0;
    let mut edge_count = 0usize;
    for f in &group_faces {
        for k in 0..3 {
            let (a, b) = (f[k], f[(k + 1) % 3]);
            if seam_groups[a] != seam_groups[b] {
                let mut diff: HashMap<usize, f64> = HashMap::new();
                for &(bone, w) in &group_w[a] {
                    *diff.entry(bone).or_default() += w;
                }
                for &(bone, w) in &group_w[b] {
                    *diff.entry(bone).or_default() -= w;
                }
                edge_l1_sum += diff.values().map(|d| d.abs()).sum::<f64>();
                edge_count += 1;
            }
        }
    }
    assert!(edge_count > 50);
    let mean_seam_step = edge_l1_sum / edge_count as f64;
    assert!(
        mean_seam_step < 0.25,
        "abrupt weight discontinuity across welded seam: mean L1 step = {mean_seam_step:.4}"
    );
}

#[test]
fn glb_rigged_retopologized_and_welded_structural_validation() {
    let (avatar, _, rig) = mannequin_rig();
    let project = FittingProject::basic(GarmentKind::Tshirt, 1, mannequin_path());
    let scene = project.compile().unwrap();
    let export = GltfScene {
        template: &project.template,
        garment: &scene.garment,
        state: &scene.state,
        images: &[],
        avatar: Some(&avatar),
        take: None,
    };

    // 1. Rigged 104-bone Anny GLB (garment + avatar attached to the same skin).
    let opts = GltfOptions {
        skin: Some(&rig),
        ..Default::default()
    };
    let (json, bin) = glb_chunks(&gltf_export::glb_with_options(&export, &opts).unwrap());
    let skins = json["skins"].as_array().unwrap();
    assert_eq!(skins.len(), 1);
    let joints = skins[0]["joints"].as_array().unwrap();
    assert_eq!(joints.len(), 104);
    let ibm_acc_idx = skins[0]["inverseBindMatrices"].as_u64().unwrap() as usize;
    let ibm_acc = &json["accessors"][ibm_acc_idx];
    assert_eq!(ibm_acc["type"], "MAT4");
    assert_eq!(ibm_acc["componentType"], 5126);
    assert_eq!(ibm_acc["count"], 104);
    let ibm_view = &json["bufferViews"][ibm_acc["bufferView"].as_u64().unwrap() as usize];
    assert!(
        ibm_view.get("target").is_none(),
        "inverseBindMatrices bufferView must omit target per glTF 2.0"
    );

    // Verify joint node hierarchy & inverseBindMatrices match global bind transforms.
    let nodes = json["nodes"].as_array().unwrap();
    assert_eq!(nodes[0]["skin"], 0, "garment node must attach to skin 0");
    assert_eq!(nodes[1]["skin"], 0, "avatar node must attach to skin 0");
    let ibm_floats = read_f32s(accessor_slice(&json, &bin, ibm_acc_idx));
    assert_eq!(ibm_floats.len(), 104 * 16);
    let mut global_mats = Vec::with_capacity(104);
    for (i, bone) in rig.bones.iter().enumerate() {
        let node_idx = joints[i].as_u64().unwrap() as usize;
        let node = &nodes[node_idx];
        assert_eq!(node["name"], bone.name.as_str());
        let t = node["translation"].as_array().unwrap();
        let r = node["rotation"].as_array().unwrap();
        if let Some(children) = node.get("children") {
            assert!(!children.as_array().unwrap().is_empty());
        }
        let local = DMat4::from_rotation_translation(
            DQuat::from_xyzw(
                r[0].as_f64().unwrap(),
                r[1].as_f64().unwrap(),
                r[2].as_f64().unwrap(),
                r[3].as_f64().unwrap(),
            ),
            DVec3::new(
                t[0].as_f64().unwrap(),
                t[1].as_f64().unwrap(),
                t[2].as_f64().unwrap(),
            ),
        );
        let global = match bone.parent {
            Some(p) => global_mats[p] * local,
            None => local,
        };
        let ibm_chunk: [f64; 16] = ibm_floats[i * 16..(i + 1) * 16]
            .iter()
            .map(|&v| v as f64)
            .collect::<Vec<_>>()
            .try_into()
            .unwrap();
        let ibm = DMat4::from_cols_array(&ibm_chunk);
        assert_mat4_near_identity(global * ibm, 1e-4, &format!("glb joint {i}"));
        global_mats.push(global);
    }

    // Verify JOINTS_0/WEIGHTS_0 (and JOINTS_1/WEIGHTS_1 when present) on garment and avatar.
    let verify_mesh_skin = |mesh_idx: usize, expected_verts: usize, require_second_set: bool| {
        let prim = &json["meshes"][mesh_idx]["primitives"][0];
        let attrs = &prim["attributes"];
        let j0_idx = attrs["JOINTS_0"].as_u64().unwrap() as usize;
        let w0_idx = attrs["WEIGHTS_0"].as_u64().unwrap() as usize;
        assert_eq!(json["accessors"][j0_idx]["componentType"], 5123);
        assert_eq!(json["accessors"][j0_idx]["type"], "VEC4");
        assert_eq!(json["accessors"][j0_idx]["count"], expected_verts);
        assert_eq!(json["accessors"][w0_idx]["componentType"], 5126);
        assert_eq!(json["accessors"][w0_idx]["type"], "VEC4");
        assert_eq!(json["accessors"][w0_idx]["count"], expected_verts);
        let j0 = read_u16s(accessor_slice(&json, &bin, j0_idx));
        let w0 = read_f32s(accessor_slice(&json, &bin, w0_idx));
        let second = match (attrs.get("JOINTS_1"), attrs.get("WEIGHTS_1")) {
            (Some(j1_v), Some(w1_v)) => {
                let j1_idx = j1_v.as_u64().unwrap() as usize;
                let w1_idx = w1_v.as_u64().unwrap() as usize;
                assert_eq!(json["accessors"][j1_idx]["componentType"], 5123);
                assert_eq!(json["accessors"][j1_idx]["type"], "VEC4");
                assert_eq!(json["accessors"][w1_idx]["componentType"], 5126);
                assert_eq!(json["accessors"][w1_idx]["type"], "VEC4");
                Some((
                    read_u16s(accessor_slice(&json, &bin, j1_idx)),
                    read_f32s(accessor_slice(&json, &bin, w1_idx)),
                ))
            }
            (None, None) => {
                assert!(!require_second_set, "expected JOINTS_1/WEIGHTS_1");
                None
            }
            _ => panic!("mismatched JOINTS_1 / WEIGHTS_1"),
        };
        for v in 0..expected_verts {
            let mut sum = 0.0f32;
            for k in 0..4 {
                assert!((j0[4 * v + k] as usize) < 104);
                let w = w0[4 * v + k];
                assert!(w >= 0.0 && w.is_finite());
                sum += w;
            }
            if let Some((j1, w1)) = &second {
                for k in 0..4 {
                    assert!((j1[4 * v + k] as usize) < 104);
                    let w = w1[4 * v + k];
                    assert!(w >= 0.0 && w.is_finite());
                    sum += w;
                }
            }
            assert!(
                (sum - 1.0).abs() < 1e-5,
                "mesh {mesh_idx} vertex {v} f32 weight sum = {sum}"
            );
        }
    };
    verify_mesh_skin(0, scene.state.x.len(), false);
    // Anny body vertices carry up to 8 influences, so avatar must emit JOINTS_1/WEIGHTS_1.
    verify_mesh_skin(1, avatar.vertices.len(), true);

    // 2. Retopologized + rigged GLB (`retopology: Some(0.025)`): quads cleanly split into mode 4 tris.
    let raw_tris = front_triangles(&project.template, &scene.garment);
    let expected_retopo = retopologize(
        &scene.garment,
        &raw_tris,
        0.025,
        &vec![true; scene.garment.panels.len()],
    )
    .unwrap();
    let expected_retopo_tris: usize = expected_retopo
        .pieces
        .iter()
        .flat_map(|p| &p.faces)
        .map(|f| f.len() - 2)
        .sum();
    let retopo_opts = GltfOptions {
        retopology: Some(0.025),
        skin: Some(&rig),
        ..Default::default()
    };
    let (r_json, r_bin) =
        glb_chunks(&gltf_export::glb_with_options(&export, &retopo_opts).unwrap());
    let r_prim = &r_json["meshes"][0]["primitives"][0];
    assert_eq!(r_prim["mode"], 4);
    let r_pos_acc = r_prim["attributes"]["POSITION"].as_u64().unwrap() as usize;
    assert_eq!(
        r_json["accessors"][r_pos_acc]["count"],
        expected_retopo.points.len()
    );
    let r_uv0_acc = r_prim["attributes"]["TEXCOORD_0"].as_u64().unwrap() as usize;
    let r_uv1_acc = r_prim["attributes"]["TEXCOORD_1"].as_u64().unwrap() as usize;
    assert_eq!(
        r_json["accessors"][r_uv0_acc]["count"],
        expected_retopo.points.len()
    );
    assert_eq!(
        r_json["accessors"][r_uv1_acc]["count"],
        expected_retopo.points.len()
    );
    let uv1_vals = read_f32s(accessor_slice(&r_json, &r_bin, r_uv1_acc));
    assert!(
        uv1_vals
            .iter()
            .all(|v| v.is_finite() && *v >= -1e-4 && *v <= 1.0001)
    );
    let total_r_indices: usize = r_json["meshes"][0]["primitives"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            let idx = p["indices"].as_u64().unwrap() as usize;
            read_u32s(accessor_slice(&r_json, &r_bin, idx)).len()
        })
        .sum();
    assert_eq!(total_r_indices, expected_retopo_tris * 3);
    assert!(r_prim["attributes"].get("JOINTS_0").is_some());
    assert!(r_prim["attributes"].get("WEIGHTS_0").is_some());

    // Unskinned retopologized GLB round-trips through our static glTF importer cleanly.
    let dir = tempfile::tempdir().unwrap();
    let retopo_path = dir.path().join("retopo_static.glb");
    gltf_export::write_with_options(
        &GltfScene {
            template: export.template,
            garment: export.garment,
            state: export.state,
            images: export.images,
            avatar: None,
            take: None,
        },
        &GltfOptions {
            retopology: Some(0.025),
            ..Default::default()
        },
        &retopo_path,
    )
    .unwrap();
    let loaded = gltf_avatar::load(&retopo_path, None, Default::default()).unwrap();
    assert_eq!(loaded.mesh.triangles.len(), expected_retopo_tris);

    // 3. Welded + rigged GLB (`weld: true`): seam partners share exact 3D position and weights
    //    while preserving distinct per-piece UV layout coordinates.
    let weld_opts = GltfOptions {
        weld: true,
        skin: Some(&rig),
        ..Default::default()
    };
    let (w_json, w_bin) = glb_chunks(&gltf_export::glb_with_options(&export, &weld_opts).unwrap());
    let welded = weld(
        &scene.garment,
        &raw_tris,
        &vec![true; scene.garment.panels.len()],
    );
    let w_prim = &w_json["meshes"][0]["primitives"][0];
    let w_pos = read_f32s(accessor_slice(
        &w_json,
        &w_bin,
        w_prim["attributes"]["POSITION"].as_u64().unwrap() as usize,
    ));
    let w_uv1 = read_f32s(accessor_slice(
        &w_json,
        &w_bin,
        w_prim["attributes"]["TEXCOORD_1"].as_u64().unwrap() as usize,
    ));
    let w_j0 = read_u16s(accessor_slice(
        &w_json,
        &w_bin,
        w_prim["attributes"]["JOINTS_0"].as_u64().unwrap() as usize,
    ));
    let w_w0 = read_f32s(accessor_slice(
        &w_json,
        &w_bin,
        w_prim["attributes"]["WEIGHTS_0"].as_u64().unwrap() as usize,
    ));
    let mut distinct_uv_seam_pairs = 0usize;
    for seam in &scene.garment.seams {
        for [a, b] in &seam.pairs {
            let (va, vb) = (welded.vertex_at(*a).unwrap(), welded.vertex_at(*b).unwrap());
            assert_eq!(w_pos[3 * va..3 * va + 3], w_pos[3 * vb..3 * vb + 3]);
            assert_eq!(w_j0[4 * va..4 * va + 4], w_j0[4 * vb..4 * vb + 4]);
            assert_eq!(w_w0[4 * va..4 * va + 4], w_w0[4 * vb..4 * vb + 4]);
            if w_uv1[2 * va..2 * va + 2] != w_uv1[2 * vb..2 * vb + 2] {
                distinct_uv_seam_pairs += 1;
            }
        }
    }
    assert!(
        distinct_uv_seam_pairs > 20,
        "expected per-piece UV islands to stay distinct along welded seams"
    );
}

#[test]
fn fbx_rigged_quads_retopology_and_weld_structural_validation() {
    let (avatar, _, rig) = mannequin_rig();
    let project = FittingProject::basic(GarmentKind::Tshirt, 1, mannequin_path());
    let scene = project.compile().unwrap();
    let export = FbxScene {
        template: &project.template,
        garment: &scene.garment,
        state: &scene.state,
        images: &[],
        avatar: Some(&avatar),
        take: None,
    };

    // Helper: validate every Skin/Cluster deformer in a parsed FBX tree.
    let verify_fbx_skinning = |top: &[FbxNode], expected_skinned_geometries: usize| {
        let objects = top.iter().find(|n| n.name == "Objects").unwrap();
        let connections = top.iter().find(|n| n.name == "Connections").unwrap();

        let limb_models: Vec<&FbxNode> = objects
            .children_named("Model")
            .into_iter()
            .filter(|m| m.props.get(2).and_then(FbxProp::as_str) == Some("LimbNode"))
            .collect();
        let limb_attrs: Vec<&FbxNode> = objects
            .children_named("NodeAttribute")
            .into_iter()
            .filter(|a| a.props.get(2).and_then(FbxProp::as_str) == Some("LimbNode"))
            .collect();
        assert_eq!(limb_models.len(), 104);
        assert_eq!(limb_attrs.len(), 104);

        let bone_id_to_index: HashMap<i64, usize> = limb_models
            .iter()
            .enumerate()
            .map(|(i, m)| (m.props[0].as_i64().unwrap(), i))
            .collect();

        // BindPose exists and carries all 104 bones + skinned meshes.
        let poses = objects.children_named("Pose");
        assert_eq!(poses.len(), 1);
        assert_eq!(poses[0].props[2].as_str(), Some("BindPose"));
        let nb = poses[0].child("NbPoseNodes").unwrap().props[0]
            .as_i32()
            .unwrap() as usize;
        assert_eq!(nb, 104 + expected_skinned_geometries);
        assert_eq!(poses[0].children_named("PoseNode").len(), nb);

        // Map geometry vertex counts and connections.
        let geom_vcount: HashMap<i64, usize> = objects
            .children_named("Geometry")
            .into_iter()
            .map(|g| {
                let id = g.props[0].as_i64().unwrap();
                let verts = g.child("Vertices").unwrap().props[0]
                    .as_f64s()
                    .unwrap()
                    .len()
                    / 3;
                (id, verts)
            })
            .collect();
        let mut parent_of: HashMap<i64, Vec<i64>> = HashMap::new();
        let mut children_of: HashMap<i64, Vec<i64>> = HashMap::new();
        for c in connections.children_named("C") {
            if c.props[0].as_str() == Some("OO") {
                let ch = c.props[1].as_i64().unwrap();
                let pa = c.props[2].as_i64().unwrap();
                parent_of.entry(ch).or_default().push(pa);
                children_of.entry(pa).or_default().push(ch);
            }
        }

        let skins: Vec<&FbxNode> = objects
            .children_named("Deformer")
            .into_iter()
            .filter(|d| d.props.get(2).and_then(FbxProp::as_str) == Some("Skin"))
            .collect();
        let clusters: HashMap<i64, &FbxNode> = objects
            .children_named("Deformer")
            .into_iter()
            .filter(|d| d.props.get(2).and_then(FbxProp::as_str) == Some("Cluster"))
            .map(|d| (d.props[0].as_i64().unwrap(), d))
            .collect();
        assert_eq!(skins.len(), expected_skinned_geometries);
        assert!(!clusters.is_empty());

        for skin in skins {
            let skin_id = skin.props[0].as_i64().unwrap();
            let geom_id = parent_of[&skin_id][0];
            let vcount = geom_vcount[&geom_id];
            let mut sum_w = vec![0.0_f64; vcount];
            let skin_clusters = &children_of[&skin_id];
            assert!(!skin_clusters.is_empty());
            for &cid in skin_clusters {
                let cl = clusters[&cid];
                let idxs = cl.child("Indexes").unwrap().props[0].as_i32s().unwrap();
                let wts = cl.child("Weights").unwrap().props[0].as_f64s().unwrap();
                assert_eq!(idxs.len(), wts.len());
                for (&v, &w) in idxs.iter().zip(wts) {
                    assert!(v >= 0 && (v as usize) < vcount);
                    assert!(w > 0.0 && w.is_finite());
                    sum_w[v as usize] += w;
                }
                let tr = DMat4::from_cols_array(
                    cl.child("Transform").unwrap().props[0]
                        .as_f64s()
                        .unwrap()
                        .try_into()
                        .unwrap(),
                );
                let tr_link = DMat4::from_cols_array(
                    cl.child("TransformLink").unwrap().props[0]
                        .as_f64s()
                        .unwrap()
                        .try_into()
                        .unwrap(),
                );
                assert_mat4_near_identity(
                    tr_link * tr,
                    1e-9,
                    "fbx cluster TransformLink*Transform",
                );
                // Check TransformLink translation matches the linked bone head in centimetres.
                let bone_id = children_of[&cid][0];
                let bone_idx = bone_id_to_index[&bone_id];
                let expected_cm = rig.bones[bone_idx].head * 100.;
                assert!(
                    tr_link.w_axis.truncate().distance(expected_cm) < 1e-6,
                    "cluster bone {} TransformLink translation mismatch",
                    rig.bones[bone_idx].name
                );
            }
            for (v, &s) in sum_w.iter().enumerate() {
                assert!(
                    (s - 1.0).abs() < 1e-6,
                    "FBX geometry {geom_id} vertex {v} weight sum = {s}"
                );
            }
        }
    };

    // 1. Rigged 104-bone Anny FBX (per-piece garment + avatar).
    let (bytes, _) = fbx_export::fbx_with_options(
        &export,
        &FbxOptions {
            skin: Some(&rig),
            ..Default::default()
        },
        "rigged",
    )
    .unwrap();
    let top = parse_fbx(&bytes);
    verify_fbx_skinning(&top, scene.garment.panels.len() + 1);
    let imported = fbx_import::fbx(&bytes).unwrap();
    assert_eq!(
        imported.mesh.vertices.len(),
        scene.garment.mesh.uv.len() + avatar.vertices.len()
    );

    // 2. Retopologized + rigged FBX (`retopology: Some(0.025)`): real native 4-vertex quads.
    let (r_bytes, _) = fbx_export::fbx_with_options(
        &export,
        &FbxOptions {
            retopology: Some(0.025),
            skin: Some(&rig),
            ..Default::default()
        },
        "retopo",
    )
    .unwrap();
    let r_top = parse_fbx(&r_bytes);
    verify_fbx_skinning(&r_top, scene.garment.panels.len() + 1);
    let r_objects = r_top.iter().find(|n| n.name == "Objects").unwrap();
    let r_geoms = r_objects.children_named("Geometry");
    let mut r_quads = 0usize;
    let mut r_polys_total = 0usize;
    for g in &r_geoms[..scene.garment.panels.len()] {
        let pvi = g.child("PolygonVertexIndex").unwrap().props[0]
            .as_i32s()
            .unwrap();
        let polys = decode_polygons(pvi);
        assert!(polys.iter().all(|p| (3..=4).contains(&p.len())));
        r_quads += polys.iter().filter(|p| p.len() == 4).count();
        r_polys_total += polys.len();
        let uvs = g.children_named("LayerElementUV");
        assert_eq!(uvs.len(), 2);
        let uv_names: Vec<&str> = uvs
            .iter()
            .map(|u| u.child("Name").unwrap().props[0].as_str().unwrap())
            .collect();
        assert_eq!(uv_names, vec!["UVMap", "UVLayout"]);
        for u in uvs {
            assert_eq!(
                u.child("UVIndex").unwrap().props[0]
                    .as_i32s()
                    .unwrap()
                    .len(),
                pvi.len()
            );
        }
    }
    assert!(
        r_quads as f64 > 0.7 * r_polys_total as f64,
        "expected >70% native quads in retopologized FBX, got {r_quads}/{r_polys_total}"
    );
    assert!(fbx_import::fbx(&r_bytes).is_ok());

    // 3. Paired-quads FBX (`quads: true`): native 4-vertex quads from coplanar triangles.
    let (q_bytes, _) = fbx_export::fbx_with_options(
        &export,
        &FbxOptions {
            quads: true,
            ..Default::default()
        },
        "quads",
    )
    .unwrap();
    let q_top = parse_fbx(&q_bytes);
    let q_objects = q_top.iter().find(|n| n.name == "Objects").unwrap();
    let q_geoms = q_objects.children_named("Geometry");
    let mut q_quads = 0usize;
    for g in &q_geoms[..scene.garment.panels.len()] {
        let pvi = g.child("PolygonVertexIndex").unwrap().props[0]
            .as_i32s()
            .unwrap();
        let polys = decode_polygons(pvi);
        assert!(polys.iter().all(|p| (3..=4).contains(&p.len())));
        q_quads += polys.iter().filter(|p| p.len() == 4).count();
    }
    assert!(
        q_quads > 20,
        "expected native quads with quads:true, got {q_quads}"
    );
    assert!(fbx_import::fbx(&q_bytes).is_ok());

    // 4. Welded + rigged FBX (`weld: true`): single connected garment geometry with reduced
    //    unique vertex count, preserving per-piece UVMap/UVLayout and valid skinning.
    let raw_tris = front_triangles(&project.template, &scene.garment);
    let welded = weld(
        &scene.garment,
        &raw_tris,
        &vec![true; scene.garment.panels.len()],
    );
    let dir = tempfile::tempdir().unwrap();
    let welded_path = dir.path().join("welded_rigged.fbx");
    fbx_export::write_with_options(
        &export,
        &FbxOptions {
            weld: true,
            quads: true,
            skin: Some(&rig),
            ..Default::default()
        },
        &welded_path,
    )
    .unwrap();
    let w_bytes = std::fs::read(&welded_path).unwrap();
    let w_top = parse_fbx(&w_bytes);
    // 1 welded garment geometry + 1 avatar geometry = 2 skinned geometries.
    verify_fbx_skinning(&w_top, 2);
    let w_objects = w_top.iter().find(|n| n.name == "Objects").unwrap();
    let w_geoms = w_objects.children_named("Geometry");
    assert_eq!(w_geoms.len(), 2);
    let garment_geom = w_geoms[0];
    let unique_verts = garment_geom.child("Vertices").unwrap().props[0]
        .as_f64s()
        .unwrap()
        .len()
        / 3;
    assert_eq!(unique_verts, welded.groups);
    assert!(
        unique_verts < scene.garment.mesh.uv.len(),
        "expected welded unique vertex count ({unique_verts}) < unwelded ({})",
        scene.garment.mesh.uv.len()
    );
    let pvi = garment_geom.child("PolygonVertexIndex").unwrap().props[0]
        .as_i32s()
        .unwrap();
    let w_polys = decode_polygons(pvi);
    assert!(w_polys.iter().any(|p| p.len() == 4));
    let uvs = garment_geom.children_named("LayerElementUV");
    assert_eq!(uvs.len(), 2);
    for u in uvs {
        assert_eq!(
            u.child("UV").unwrap().props[0].as_f64s().unwrap().len() / 2,
            scene.garment.mesh.uv.len() + welded.added.len()
        );
        assert_eq!(
            u.child("UVIndex").unwrap().props[0]
                .as_i32s()
                .unwrap()
                .len(),
            pvi.len()
        );
    }
    assert!(fbx_import::fbx(&w_bytes).is_ok());
}

#[test]
fn in_pose_rig_degenerate_triangle_resilience_and_exact_f32_weight_sums() {
    let (avatar, _, rig) = mannequin_rig();
    let project = FittingProject::basic(GarmentKind::Tshirt, 1, mannequin_path());
    let scene = project.compile().unwrap();
    let faces: Vec<Vec<usize>> = front_triangles(&project.template, &scene.garment)
        .into_iter()
        .map(|t| t.to_vec())
        .collect();

    // 1. Posed bind contract: `Rig::in_pose(&pose)` shifts bone endpoints to match
    //    `rig.posed(&avatar, &pose)` so bind transforms and joint nodes sit at the posed pivots.
    let pose = Pose(
        [
            ("upper_arm.L".into(), [0., 0., 45.]),
            ("forearm.L".into(), [0., 25., 0.]),
            ("thigh.R".into(), [20., 0., 0.]),
        ]
        .into(),
    );
    let posed_avatar = rig.posed(&avatar, &pose);
    let posed_rig = rig.in_pose(&pose);
    assert_eq!(posed_rig.bones.len(), rig.bones.len());
    assert_eq!(posed_rig.weights, rig.weights);
    let expected_bones = rig.posed_bones(&pose);
    for (i, (bone, (eh, et))) in posed_rig.bones.iter().zip(expected_bones).enumerate() {
        assert!(bone.head.distance(eh) < 1e-12, "bone {i} head mismatch");
        assert!(bone.tail.distance(et) < 1e-12, "bone {i} tail mismatch");
    }
    let hand_idx = posed_rig.bone("hand.L").unwrap();
    assert!(
        posed_rig.bones[hand_idx]
            .head
            .distance(rig.bones[hand_idx].head)
            > 0.05,
        "expected hand.L head to move significantly under 45-deg shoulder rotation"
    );
    let posed_bind = posed_rig.bind_transforms();
    for (i, (bone, bt)) in posed_rig.bones.iter().zip(&posed_bind).enumerate() {
        assert!(bt.global_matrix.w_axis.truncate().distance(bone.head) < 1e-12);
        assert_mat4_near_identity(
            bt.global_matrix * bt.inverse_bind_matrix,
            1e-12,
            &format!("posed bind {i}"),
        );
    }

    // 2. Resilient surface projection: injecting a zero-area triangle falls back cleanly to a
    //    filtered collider without dropping back to nearest-bone weights or shifting indices.
    let mut degraded_avatar = avatar.clone();
    degraded_avatar.triangles.push([0, 0, 1]);
    assert!(degraded_avatar.validate().is_err());
    let clean_w = rig.transfer_weights_to_garment(&avatar, &scene.state.x, &faces);
    let filtered_w = rig.transfer_weights_to_garment(&degraded_avatar, &scene.state.x, &faces);
    assert_eq!(filtered_w, clean_w);

    // 3. Exported glTF joints match `posed_rig` and `WEIGHTS_0`/`WEIGHTS_1` sum to `1.0f32`
    //    within single-precision machine epsilon.
    let posed_export = GltfScene {
        template: &project.template,
        garment: &scene.garment,
        state: &scene.state,
        images: &[],
        avatar: Some(&posed_avatar),
        take: None,
    };
    let (json, bin) = glb_chunks(
        &gltf_export::glb_with_options(
            &posed_export,
            &GltfOptions {
                skin: Some(&posed_rig),
                ..Default::default()
            },
        )
        .unwrap(),
    );
    let nodes = json["nodes"].as_array().unwrap();
    let joints = json["skins"][0]["joints"].as_array().unwrap();
    let hand_node = &nodes[joints[hand_idx].as_u64().unwrap() as usize];
    let hand_t = hand_node["translation"].as_array().unwrap();
    let exported_hand_local = DVec3::new(
        hand_t[0].as_f64().unwrap(),
        hand_t[1].as_f64().unwrap(),
        hand_t[2].as_f64().unwrap(),
    );
    assert!(
        exported_hand_local.distance(posed_bind[hand_idx].local_translation) < 1e-6,
        "exported posed joint translation mismatch"
    );

    for (mesh_idx, expected_verts) in [(0, scene.state.x.len()), (1, posed_avatar.vertices.len())] {
        let attrs = &json["meshes"][mesh_idx]["primitives"][0]["attributes"];
        let w0 = read_f32s(accessor_slice(
            &json,
            &bin,
            attrs["WEIGHTS_0"].as_u64().unwrap() as usize,
        ));
        let w1 = attrs
            .get("WEIGHTS_1")
            .map(|v| read_f32s(accessor_slice(&json, &bin, v.as_u64().unwrap() as usize)));
        for v in 0..expected_verts {
            let mut sum = w0[4 * v..4 * v + 4].iter().copied().sum::<f32>();
            if let Some(w1) = &w1 {
                sum += w1[4 * v..4 * v + 4].iter().copied().sum::<f32>();
            }
            assert!(
                (sum - 1.0).abs() <= f32::EPSILON,
                "mesh {mesh_idx} vertex {v} f32 weight sum {sum} exceeds f32::EPSILON"
            );
        }
    }
}

/// A garment-only rigged export (`avatar: None`) that names the body in `skin_surface` takes the
/// same transferred weights as an export that includes that body as `scene.avatar`.
#[test]
fn skin_surface_transfers_the_same_weights_without_the_avatar_in_the_scene() {
    let (avatar, _, rig) = mannequin_rig();
    let project = FittingProject::basic(GarmentKind::Tshirt, 1, mannequin_path());
    let scene = project.compile().unwrap();
    let export = |avatar: Option<&SurfaceMesh>, skin_surface: Option<&SurfaceMesh>, weld: bool| {
        let gltf = GltfScene {
            template: &project.template,
            garment: &scene.garment,
            state: &scene.state,
            images: &[],
            avatar,
            take: None,
        };
        glb_chunks(
            &gltf_export::glb_with_options(
                &gltf,
                &GltfOptions {
                    weld,
                    skin: Some(&rig),
                    skin_surface,
                    ..Default::default()
                },
            )
            .unwrap(),
        )
    };
    // Every skinning attribute of the garment mesh (mesh 0), by primitive and attribute name.
    let garment_skin = |json: &Value, bin: &[u8]| -> Vec<(String, Vec<u8>)> {
        let mut out = vec![];
        for (p, prim) in json["meshes"][0]["primitives"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
        {
            let attrs = prim["attributes"].as_object().unwrap();
            for (name, idx) in attrs {
                if name.starts_with("JOINTS_") || name.starts_with("WEIGHTS_") {
                    let bytes = accessor_slice(json, bin, idx.as_u64().unwrap() as usize);
                    out.push((format!("{p}/{name}"), bytes.to_vec()));
                }
            }
        }
        out.sort();
        out
    };
    for weld in [false, true] {
        let (with_json, with_bin) = export(Some(&avatar), None, weld);
        let (alone_json, alone_bin) = export(None, Some(&avatar), weld);
        assert_eq!(with_json["meshes"].as_array().unwrap().len(), 2);
        assert_eq!(alone_json["meshes"].as_array().unwrap().len(), 1);
        assert_eq!(alone_json["skins"].as_array().unwrap().len(), 1);
        let with = garment_skin(&with_json, &with_bin);
        let alone = garment_skin(&alone_json, &alone_bin);
        assert!(
            with.iter().any(|(n, _)| n.ends_with("WEIGHTS_0")),
            "the garment carries weights"
        );
        assert_eq!(
            with, alone,
            "garment weights differ without the avatar (weld {weld})"
        );
        // `skin_surface` takes precedence over the scene's avatar surface.
        let (both_json, both_bin) = export(Some(&avatar), Some(&avatar), weld);
        assert_eq!(garment_skin(&both_json, &both_bin), with);
    }
}
