//! A small software rasterizer for headless pictures: an orthographic view of the avatar and
//! the draped cloth, flat-shaded per triangle with a head-on light, hidden surfaces removed
//! with a depth buffer. It needs no GPU and no window, so `fashioncraft-cli mcp --headless`
//! can answer `screenshot` and `check_garment` with `view`.
//!
//! It is a schematic picture for checking shape and placement (where the hem falls, whether a
//! sleeve hangs on the arm), not the window's shaded render: no textures, no thickness, no
//! shadows, no anti-aliasing.
use glam::DVec3;
use std::f64::consts::FRAC_1_SQRT_2;

/// A named view and its direction from the target toward the eye, matching the window's view
/// presets: the avatar faces +z and its left side is +x.
pub const VIEWS: [(&str, [f64; 3]); 9] = [
    ("front", [0., 0., 1.]),
    ("back", [0., 0., -1.]),
    ("left", [1., 0., 0.]),
    ("right", [-1., 0., 0.]),
    ("three_quarter_left", [FRAC_1_SQRT_2, 0., FRAC_1_SQRT_2]),
    ("three_quarter_right", [-FRAC_1_SQRT_2, 0., FRAC_1_SQRT_2]),
    ("top", [0., 1., 0.]),
    ("bottom", [0., -1., 0.]),
    ("isometric", [0.577_350_269, 0.577_350_269, 0.577_350_269]),
];

/// Yaw and pitch in degrees (yaw about +y from +z, pitch up from the horizontal) of a named
/// view, as the window's camera reports them.
pub fn view_angles(name: &str) -> Option<(f64, f64)> {
    let (_, d) = VIEWS.iter().find(|(n, _)| *n == name)?;
    let d = DVec3::from_array(*d);
    Some((
        d.x.atan2(d.z).to_degrees(),
        d.y.clamp(-1., 1.).asin().to_degrees(),
    ))
}

/// One triangle to draw, world metres, with its sRGB colour.
#[derive(Clone, Copy, Debug)]
pub struct Tri {
    pub p: [DVec3; 3],
    pub rgb: [u8; 3],
}

/// The picture's frame: where the eye looks from (yaw and pitch, degrees) and the size in
/// pixels.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub yaw_degrees: f64,
    pub pitch_degrees: f64,
    pub width: u32,
    pub height: u32,
}

/// The light grey of the background, sRGB.
pub const BACKGROUND: [u8; 3] = [238, 238, 240];

/// Draws `triangles` orthographically, framed to fit them with a margin, as RGB pixels
/// (row-major, `width * height * 3` bytes).
pub fn draw(triangles: &[Tri], frame: &Frame) -> Vec<u8> {
    let (w, h) = (frame.width.max(1) as usize, frame.height.max(1) as usize);
    let mut rgb = BACKGROUND.repeat(w * h);
    let (yaw, pitch) = (
        frame.yaw_degrees.to_radians(),
        frame.pitch_degrees.clamp(-89.99, 89.99).to_radians(),
    );
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    // Toward the eye, the camera's up and right, as the window's camera builds them.
    let toward = DVec3::new(cp * sy, sp, cp * cy);
    let up = DVec3::new(-sp * sy, cp, -sp * cy);
    let right = (-toward).cross(up).normalize_or_zero();
    let project = |p: DVec3| (p.dot(right), p.dot(up), p.dot(toward));
    let (mut lo_x, mut hi_x, mut lo_y, mut hi_y) = (
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
    );
    for t in triangles {
        for p in t.p {
            if !p.is_finite() {
                continue;
            }
            let (x, y, _) = project(p);
            lo_x = lo_x.min(x);
            hi_x = hi_x.max(x);
            lo_y = lo_y.min(y);
            hi_y = hi_y.max(y);
        }
    }
    if !(lo_x.is_finite() && lo_y.is_finite()) {
        return rgb;
    }
    // Fit with 5 % margins, the same scale on both axes.
    let span_x = (hi_x - lo_x).max(1e-6);
    let span_y = (hi_y - lo_y).max(1e-6);
    let scale = ((w as f64 * 0.9) / span_x).min((h as f64 * 0.9) / span_y);
    let (cx, cy_) = ((lo_x + hi_x) / 2., (lo_y + hi_y) / 2.);
    let to_pixel = |x: f64, y: f64| {
        (
            w as f64 / 2. + (x - cx) * scale,
            h as f64 / 2. - (y - cy_) * scale,
        )
    };
    let mut depth = vec![f64::NEG_INFINITY; w * h];
    // A light a little above and to the right of the eye, so folds read.
    let light = (toward + 0.35 * up + 0.25 * right).normalize();
    for t in triangles {
        if t.p.iter().any(|p| !p.is_finite()) {
            continue;
        }
        let n = (t.p[1] - t.p[0]).cross(t.p[2] - t.p[0]);
        let Some(n) = n.try_normalize() else { continue };
        // Two-sided: cloth is seen from both faces.
        let shade = 0.28 + 0.72 * n.dot(light).abs();
        let colour = t
            .rgb
            .map(|c| (f64::from(c) * shade).round().clamp(0., 255.) as u8);
        let s: Vec<(f64, f64, f64)> =
            t.p.iter()
                .map(|p| {
                    let (x, y, z) = project(*p);
                    let (px, py) = to_pixel(x, y);
                    (px, py, z)
                })
                .collect();
        let area = (s[1].0 - s[0].0) * (s[2].1 - s[0].1) - (s[2].0 - s[0].0) * (s[1].1 - s[0].1);
        if area.abs() < 1e-12 {
            continue;
        }
        let min_x = s
            .iter()
            .map(|p| p.0)
            .fold(f64::INFINITY, f64::min)
            .floor()
            .max(0.) as usize;
        let max_x = (s
            .iter()
            .map(|p| p.0)
            .fold(f64::NEG_INFINITY, f64::max)
            .ceil() as isize)
            .min(w as isize - 1);
        let min_y = s
            .iter()
            .map(|p| p.1)
            .fold(f64::INFINITY, f64::min)
            .floor()
            .max(0.) as usize;
        let max_y = (s
            .iter()
            .map(|p| p.1)
            .fold(f64::NEG_INFINITY, f64::max)
            .ceil() as isize)
            .min(h as isize - 1);
        if max_x < 0 || max_y < 0 {
            continue;
        }
        for py in min_y..=max_y as usize {
            for px in min_x..=max_x as usize {
                let (x, y) = (px as f64 + 0.5, py as f64 + 0.5);
                let w0 = ((s[1].0 - x) * (s[2].1 - y) - (s[2].0 - x) * (s[1].1 - y)) / area;
                let w1 = ((s[2].0 - x) * (s[0].1 - y) - (s[0].0 - x) * (s[2].1 - y)) / area;
                let w2 = 1. - w0 - w1;
                if w0 < -1e-9 || w1 < -1e-9 || w2 < -1e-9 {
                    continue;
                }
                let z = w0 * s[0].2 + w1 * s[1].2 + w2 * s[2].2;
                let k = py * w + px;
                if z > depth[k] {
                    depth[k] = z;
                    rgb[k * 3..k * 3 + 3].copy_from_slice(&colour);
                }
            }
        }
    }
    rgb
}

/// [`draw`], encoded as a PNG.
pub fn png(triangles: &[Tri], frame: &Frame) -> Result<Vec<u8>, String> {
    let pixels = draw(triangles, frame);
    let picture = image::RgbImage::from_raw(frame.width, frame.height, pixels)
        .ok_or("The picture has the wrong size")?;
    let mut out = Vec::new();
    image::DynamicImage::ImageRgb8(picture)
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_nearer_triangle_hides_a_farther_one() {
        let square = |z: f64, rgb: [u8; 3]| {
            [
                Tri {
                    p: [
                        DVec3::new(-1., -1., z),
                        DVec3::new(1., -1., z),
                        DVec3::new(1., 1., z),
                    ],
                    rgb,
                },
                Tri {
                    p: [
                        DVec3::new(-1., -1., z),
                        DVec3::new(1., 1., z),
                        DVec3::new(-1., 1., z),
                    ],
                    rgb,
                },
            ]
        };
        let mut tris = square(0., [255, 0, 0]).to_vec();
        tris.extend(square(0.5, [0, 0, 255]));
        let frame = Frame {
            yaw_degrees: 0.,
            pitch_degrees: 0.,
            width: 32,
            height: 32,
        };
        let px = draw(&tris, &frame);
        let centre = (16 * 32 + 16) * 3;
        assert!(
            px[centre + 2] > px[centre],
            "front view sees the blue square"
        );
        let back = Frame {
            yaw_degrees: 180.,
            ..frame
        };
        let px = draw(&tris, &back);
        assert!(px[centre] > px[centre + 2], "back view sees the red square");
        assert_eq!(view_angles("left").map(|a| a.0.round()), Some(90.));
    }
}
