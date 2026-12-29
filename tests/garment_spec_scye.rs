//! The sleeved top block's scye: the armhole of every sleeved garment (jackets, coats, dresses
//! and tops with sleeves, polos, jumpsuits) is a curve from the shoulder tip to the underarm
//! through a front or a back pitch, hollowed in under the shoulder, instead of the straight
//! slant from the shoulder tip to the side seam; the set-in sleeve's cap is cut to the armhole
//! as drafted, so it still eases onto it. Sleeveless tops and raglans are not touched.
use fashioncraft::{
    avatar::SurfaceMesh,
    garment::{GarmentTemplate, arrangement::load_sidecar, polygon::PolygonPattern},
    garment_spec::{self, Body, GarmentSpec},
};
use glam::{DVec2, DVec3};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::PathBuf};

type Avatar = (SurfaceMesh, BTreeMap<String, DVec3>);

fn mannequin() -> Avatar {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/makehuman/mannequin.obj");
    let joints = load_sidecar(&path)
        .unwrap()
        .unwrap()
        .landmarks
        .into_iter()
        .map(|l| (l.id, l.position_m))
        .collect();
    (SurfaceMesh::load_obj(&path).unwrap(), joints)
}

fn build(v: &Value, avatar: &Avatar) -> GarmentTemplate {
    let spec: GarmentSpec = serde_json::from_value(v.clone()).unwrap();
    let body = Body::measure(&avatar.0, &avatar.1).unwrap();
    garment_spec::compile(&spec, &body, Some(&avatar.0.vertices))
        .unwrap_or_else(|e| panic!("{v}: {e}"))
        .template
}

fn polygon<'a>(t: &'a GarmentTemplate, id: &str) -> &'a PolygonPattern {
    t.panels
        .iter()
        .find(|p| p.id == id)
        .unwrap_or_else(|| panic!("no piece {id}"))
        .polygon
        .as_ref()
        .unwrap()
}

/// An edge of a piece: its start, its end and its two control points when it is curved.
struct Edge {
    start: DVec2,
    end: DVec2,
    bend: Option<[DVec2; 2]>,
}

fn edge(poly: &PolygonPattern, name: &str) -> Option<Edge> {
    let i = poly.edges.iter().position(|e| e == name)?;
    Some(Edge {
        start: poly.points[i],
        end: poly.points[(i + 1) % poly.points.len()],
        bend: poly.curves.get(name).copied(),
    })
}

impl Edge {
    fn samples(&self) -> Vec<DVec2> {
        let n = 400;
        (0..=n)
            .map(|k| {
                let t = k as f64 / n as f64;
                match self.bend {
                    None => self.start.lerp(self.end, t),
                    Some([c1, c2]) => {
                        let m = 1. - t;
                        self.start * (m * m * m)
                            + c1 * (3. * m * m * t)
                            + c2 * (3. * m * t * t)
                            + self.end * (t * t * t)
                    }
                }
            })
            .collect()
    }

    fn length(&self) -> f64 {
        self.samples().windows(2).map(|w| w[0].distance(w[1])).sum()
    }

    /// How far the curve hollows in from the shoulder tip toward the centre (the shoulder tip
    /// lies inside the side seam on every block), and where the hollow's deepest point lies.
    fn hollow(&self) -> (f64, DVec2) {
        let inward = if self.start.x < self.end.x { -1. } else { 1. };
        let deepest = self
            .samples()
            .into_iter()
            .max_by(|a, b| (a.x * inward).total_cmp(&(b.x * inward)))
            .unwrap();
        ((deepest.x - self.start.x) * inward, deepest)
    }
}

/// The front's and the back's right armhole: the front is cut whole (`bodice-front`) or in
/// halves (`bodice-front-right`, a tailored front among them), the back whole.
fn armholes(t: &GarmentTemplate) -> (Edge, Edge) {
    let front = t
        .panels
        .iter()
        .find(|p| {
            p.id.starts_with("bodice-front")
                && p.polygon
                    .as_ref()
                    .is_some_and(|poly| poly.edges.iter().any(|e| e == "armhole-right"))
        })
        .unwrap_or_else(|| {
            let pieces: Vec<String> = t
                .panels
                .iter()
                .map(|p| {
                    let arm: Vec<&String> = p
                        .polygon
                        .as_ref()
                        .map(|poly| poly.edges.iter().filter(|e| e.contains("arm")).collect())
                        .unwrap_or_default();
                    format!("{} {arm:?}", p.id)
                })
                .collect();
            panic!("no front piece with a right armhole among {pieces:?}")
        });
    (
        edge(front.polygon.as_ref().unwrap(), "armhole-right").expect("front armhole"),
        edge(polygon(t, "bodice-back"), "armhole-right").expect("back armhole"),
    )
}

/// A quarter of the block's chest, read off the back, which is cut whole and symmetric: from
/// its middle to where its armhole meets the side seam.
fn quarter(t: &GarmentTemplate) -> f64 {
    let back = polygon(t, "bodice-back");
    let armhole = edge(back, "armhole-right").unwrap();
    let (lo, hi) = back
        .points
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), p| {
            (l.min(p.x), h.max(p.x))
        });
    (armhole.end.x - (lo + hi) / 2.).abs()
}

/// Where the pitch should lie on `armhole`: `share` of the chest (four quarters) from the side
/// seam toward the centre, at least a centimetre inside the shoulder tip, and `up` of the
/// armhole's depth above the underarm.
fn pitch(armhole: &Edge, quarter: f64, share: f64, up: f64) -> DVec2 {
    let inward = if armhole.start.x < armhole.end.x {
        -1.
    } else {
        1.
    };
    let from_side = (share * 4. * quarter).max((armhole.end.x - armhole.start.x).abs() + 0.01);
    DVec2::new(
        armhole.end.x + inward * from_side,
        armhole.end.y + up * (armhole.start.y - armhole.end.y),
    )
}

fn sleeved_specs() -> Vec<(&'static str, Value)> {
    vec![
        ("blazer", json!({"kind": "blazer", "armhole": "scye"})),
        (
            "dress with long sleeves",
            json!({"kind": "dress", "straps": "long_sleeves", "armhole": "scye"}),
        ),
        ("polo", json!({"kind": "polo", "armhole": "scye"})),
        (
            "jumpsuit with long sleeves",
            json!({"kind": "jumpsuit", "straps": "long_sleeves", "armhole": "scye"}),
        ),
    ]
}

#[test]
fn a_sleeved_top_has_a_scye_curved_through_its_pitches() {
    let avatar = mannequin();
    for (what, spec) in sleeved_specs() {
        let t = build(&spec, &avatar);
        let (front, back) = armholes(&t);
        assert!(front.bend.is_some(), "{what}: the front armhole is curved");
        assert!(back.bend.is_some(), "{what}: the back armhole is curved");
        let (hf, deep_f) = front.hollow();
        let (hb, _) = back.hollow();
        eprintln!(
            "{what}: front armhole {:.4} m (slant {:.4}), back {:.4} m (slant {:.4}); hollow \
             front {:.4} m, back {:.4} m; tip inside the side by {:.4} m",
            front.length(),
            front.start.distance(front.end),
            back.length(),
            back.start.distance(back.end),
            hf,
            hb,
            (front.end.x - front.start.x).abs()
        );
        // Both hollow in under the shoulder tip, the front more than the back.
        assert!(hf > 0.01, "{what}: the front scye hollows {hf:.3} m in");
        assert!(hb > 0.0, "{what}: the back scye hollows {hb:.3} m in");
        assert!(
            hf > hb,
            "{what}: front hollow {hf:.3} > back hollow {hb:.3}"
        );
        // The curve stays between the shoulder tip and the underarm, never past the side seam.
        for e in [&front, &back] {
            let (lo, hi) = (e.start.y.min(e.end.y), e.start.y.max(e.end.y));
            let outward = if e.start.x < e.end.x { 1. } else { -1. };
            for p in e.samples() {
                assert!(
                    p.y >= lo - 1e-9 && p.y <= hi + 1e-9,
                    "{what}: the scye stays between the tip and the underarm"
                );
                assert!(
                    (p.x - e.end.x) * outward <= 1e-9,
                    "{what}: the scye never passes the side seam"
                );
            }
        }
        // The front hollow lies forward of the side seam by a plausible share of the chest.
        let forward = (front.end.x - deep_f.x).abs();
        assert!(
            (0.04..=0.14).contains(&forward),
            "{what}: the front hollow is {forward:.3} m forward of the side seam"
        );
        // Each curve passes through its pitch: the front's a twelfth of the chest forward of
        // the side and 30 % of the depth up, the back's a twenty-fourth behind and 45 % up.
        let nearest = |e: &Edge, p: DVec2| {
            e.samples()
                .into_iter()
                .map(|s| s.distance(p))
                .fold(f64::INFINITY, f64::min)
        };
        let q = quarter(&t);
        let pf = pitch(&front, q, 1. / 12., 0.30);
        let pb = pitch(&back, q, 1. / 24., 0.45);
        let (df, db) = (nearest(&front, pf), nearest(&back, pb));
        assert!(
            df < 0.002,
            "{what}: the front scye passes {df:.4} m from its pitch"
        );
        assert!(
            db < 0.002,
            "{what}: the back scye passes {db:.4} m from its pitch"
        );
    }
}

#[test]
fn the_armhole_keeps_the_slants_length_and_the_cap_is_the_same_piece() {
    let avatar = mannequin();
    for (what, spec) in sleeved_specs() {
        let t = build(&spec, &avatar);
        let (front, back) = armholes(&t);
        let sleeve = polygon(&t, "sleeve-right");
        let cap = edge(sleeve, "cap-right").expect("a cap");
        let left = edge(sleeve, "cap-left").expect("a cap");
        // The cap is the triangle it was: straight edges, the slant plus 1 cm.
        assert!(
            cap.bend.is_none() && left.bend.is_none(),
            "{what}: straight cap edges"
        );
        let chord = cap.length();
        let slant = chord - 0.01;
        // The front's curve is as long as the slant it replaced (within the 2 mm step the
        // underarm rises by), never longer; the back, hollowed less, is shorter.
        assert!(
            front.length() <= slant + 1e-6 && front.length() > slant - 0.004,
            "{what}: front armhole {:.4} m for a slant of {slant:.4} m",
            front.length()
        );
        assert!(
            back.length() < front.length(),
            "{what}: the back is the shorter armhole"
        );
        // Both sides share the raised underarm, which lies above where the slant ended: the
        // tip's distance to the old underarm was the slant, so the old depth follows from it.
        assert!(
            (front.end.y - back.end.y).abs() < 1e-9,
            "{what}: one underarm height"
        );
        let reach = (front.end.x - front.start.x).abs();
        let depth_was = (slant * slant - reach * reach).sqrt();
        let depth = (front.end.y - front.start.y).abs();
        assert!(
            depth < depth_was - 0.005,
            "{what}: the underarm rose from {depth_was:.4} m to {depth:.4} m deep"
        );
        eprintln!(
            "{what}: slant {slant:.4} m, front {:.4} m, back {:.4} m; underarm {:.4} m deep, \
             was {depth_was:.4} m",
            front.length(),
            back.length(),
            depth
        );
    }
}

#[test]
fn tops_not_asked_for_a_scye_and_raglans_keep_their_armholes() {
    let avatar = mannequin();
    // The slant is the default: a sleeved top says `armhole: scye` to get the curve, and a
    // sleeveless one is not curved whatever it says.
    let plain = build(&json!({"kind": "blazer"}), &avatar);
    let (pf, pb) = armholes(&plain);
    for (what, spec) in [
        (
            "sleeveless jacket",
            json!({"kind": "jacket", "straps": "sleeveless"}),
        ),
        (
            "sleeveless jacket asking for a scye",
            json!({"kind": "jacket", "straps": "sleeveless", "armhole": "scye"}),
        ),
        ("sleeveless dress", json!({"kind": "dress"})),
        (
            "top with wide straps",
            json!({"kind": "top", "straps": "wide_straps"}),
        ),
        ("blazer", json!({"kind": "blazer"})),
        (
            "blazer with a slant",
            json!({"kind": "blazer", "armhole": "slant"}),
        ),
    ] {
        let t = build(&spec, &avatar);
        let (front, back) = armholes(&t);
        assert!(
            front.bend.is_none(),
            "{what}: the front armhole is straight"
        );
        assert!(back.bend.is_none(), "{what}: the back armhole is straight");
        if what.starts_with("blazer") {
            assert_eq!(
                (front.start, front.end, back.start, back.end),
                (pf.start, pf.end, pb.start, pb.end),
                "{what}: the same armhole as the plain blazer"
            );
        }
    }
    for spec in [
        json!({"kind": "blazer", "sleeve_style": "raglan"}),
        json!({"kind": "blazer", "sleeve_style": "raglan", "armhole": "scye"}),
    ] {
        let t = build(&spec, &avatar);
        assert!(edge(polygon(&t, "bodice-front-right"), "armhole-right").is_none());
        assert!(edge(polygon(&t, "bodice-back"), "armhole-right").is_none());
    }
}
