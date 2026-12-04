//! Fabric textures for the cloth shader: every fabric image resized into one layer of a
//! mipmapped sRGB texture array, so the single cloth draw shows them all. With no textures
//! the array holds one white layer that no vertex uses. Maps (normal, roughness, metalness,
//! opacity, displacement, occlusion) are data, not colours: their layers are stored
//! sRGB-encoded so that sampling returns their values, a DirectX normal map with its green
//! flipped and a glossiness map inverted, so the shader reads every map one way.
use super::graphics::{GraphicImage, bleed_transparent_rgb, mip_chain, mip_chain_cutout};
use super::*;

/// Side of every layer; images are resized to it, as each repeat spans the whole layer.
const LAYER_SIDE: u32 = 1024;

/// Alpha at or above which a cut-out texel is drawn: the cloth shader's 0.4 cut-off.
const CUTOUT_THRESHOLD: u8 = 102;

/// Passes of colour bleeding into a cut-out's clear texels, in texels from the edge.
const CUTOUT_BLEED_PASSES: usize = 3;

/// How an image is stored in its layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LayerKind {
    /// Colours, decoded from sRGB when sampled.
    Color,
    /// Values (a normal, roughness, metalness, opacity, height or occlusion map) returned as
    /// they are.
    Data,
    /// A DirectX normal map, its green flipped to read the OpenGL way.
    FlipGreen,
    /// A glossiness map, inverted to read as roughness.
    Invert,
    /// Colours of a cut-out image (hair, eyebrows, eyelashes), drawn only where opaque: clear
    /// texels take their neighbours' colour and the mipmaps keep the opaque fraction.
    Cutout,
}

pub(super) struct FabricMaps {
    /// Keys of the images in layer order, and how each is stored.
    keys: Vec<(u64, LayerKind)>,
    /// The pixels of the layers, kept for the photoreal render.
    layers: Vec<std::sync::Arc<GraphicImage>>,
    view: wgpu::TextureView,
    sampler: wgpu::Sampler,
    pub bind: wgpu::BindGroup,
}

/// The byte that an sRGB texture decodes to `value`/255.
fn srgb_encoded(value: u8) -> u8 {
    let v = value as f64 / 255.;
    let e = if v <= 0.0031308 {
        12.92 * v
    } else {
        1.055 * v.powf(1. / 2.4) - 0.055
    };
    (e * 255.).round().clamp(0., 255.) as u8
}

/// Resize a straight-alpha image to a layer in premultiplied alpha (16 bits a channel), so
/// clear texels add no colour to the partly opaque ones around them; clear texels come back
/// black, for [`bleed_transparent_rgb`] to fill.
fn resize_premultiplied(rgba: &[u8], [w, h]: [u32; 2]) -> Option<Vec<u8>> {
    let premultiplied: Vec<u16> = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| {
            let a = u32::from(p[3]);
            // c·a scaled from 255² to 65535.
            let m = |c: u8| ((u32::from(c) * a * 257 + 127) / 255) as u16;
            [m(p[0]), m(p[1]), m(p[2]), u16::from(p[3]) * 257]
        })
        .collect();
    let buffer = image::ImageBuffer::<image::Rgba<u16>, _>::from_raw(w, h, premultiplied)?;
    let resized = image::imageops::resize(
        &buffer,
        LAYER_SIDE,
        LAYER_SIDE,
        image::imageops::FilterType::Triangle,
    );
    Some(
        resized
            .into_raw()
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| {
                let a = u32::from(p[3]);
                let straight = |c: u16| {
                    (u32::from(c) * 255 + a / 2)
                        .checked_div(a)
                        .map_or(0, |v| v.min(255) as u8)
                };
                [
                    straight(p[0]),
                    straight(p[1]),
                    straight(p[2]),
                    ((a + 128) / 257) as u8,
                ]
            })
            .collect(),
    )
}

pub(super) fn layer_pixels(image: &GraphicImage, kind: LayerKind) -> Option<GraphicImage> {
    let [w, h] = image.size;
    if image.rgba.len() != (w as usize) * (h as usize) * 4 {
        return None;
    }
    let mut rgba = if [w, h] == [LAYER_SIDE; 2] {
        image.rgba.clone()
    } else if kind == LayerKind::Cutout {
        resize_premultiplied(&image.rgba, [w, h])?
    } else {
        let buffer = image::RgbaImage::from_raw(w, h, image.rgba.clone())?;
        image::imageops::resize(
            &buffer,
            LAYER_SIDE,
            LAYER_SIDE,
            image::imageops::FilterType::Triangle,
        )
        .into_raw()
    };
    if kind == LayerKind::Cutout {
        bleed_transparent_rgb(&mut rgba, [LAYER_SIDE; 2], CUTOUT_BLEED_PASSES);
    } else if kind != LayerKind::Color {
        for (k, byte) in rgba.iter_mut().enumerate() {
            let value = match (kind, k % 4) {
                (_, 3) => continue,
                (LayerKind::FlipGreen, 1) | (LayerKind::Invert, _) => 255 - *byte,
                _ => *byte,
            };
            *byte = srgb_encoded(value);
        }
    }
    Some(GraphicImage {
        key: image.key,
        size: [LAYER_SIDE; 2],
        rgba,
    })
}

fn bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    view: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("fabric maps"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}

/// The mip chain of a layer, as its kind is stored.
fn layer_mips(image: &GraphicImage, kind: LayerKind) -> Vec<([u32; 2], Vec<u8>)> {
    match kind {
        LayerKind::Cutout => mip_chain_cutout(image, CUTOUT_THRESHOLD),
        _ => mip_chain(image),
    }
}

/// A texture array with one layer per image, each stored as its kind (a white pixel when
/// there are none).
fn array(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layers: &[(GraphicImage, LayerKind)],
) -> wgpu::TextureView {
    let white = GraphicImage {
        key: 0,
        size: [1, 1],
        rgba: vec![255; 4],
    };
    let layers: Vec<(&GraphicImage, LayerKind)> = if layers.is_empty() {
        vec![(&white, LayerKind::Color)]
    } else {
        layers.iter().map(|(image, kind)| (image, *kind)).collect()
    };
    let chains: Vec<_> = layers
        .iter()
        .map(|(l, kind)| layer_mips(l, *kind))
        .collect();
    let size = layers[0].0.size;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("fabric maps"),
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: layers.len() as u32,
        },
        mip_level_count: chains[0].len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (layer, chain) in chains.iter().enumerate() {
        for (level, ([w, h], pixels)) in chain.iter().enumerate() {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: level as u32,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: 0,
                        z: layer as u32,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                pixels,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * w),
                    rows_per_image: Some(*h),
                },
                wgpu::Extent3d {
                    width: *w,
                    height: *h,
                    depth_or_array_layers: 1,
                },
            );
        }
    }
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

impl FabricMaps {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, layout: &wgpu::BindGroupLayout) -> Self {
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("fabric maps"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let view = array(device, queue, &[]);
        let bind = bind_group(device, layout, &view, &sampler);
        Self {
            keys: vec![],
            layers: vec![],
            view,
            sampler,
            bind,
        }
    }

    /// Bind the same textures to a rebuilt pipeline's layout.
    /// The maps bound for another pipeline's layout of the same two entries.
    pub fn bind_for(
        &self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
    ) -> wgpu::BindGroup {
        bind_group(device, layout, &self.view, &self.sampler)
    }

    pub fn rebind(&mut self, device: &wgpu::Device, layout: &wgpu::BindGroupLayout) {
        self.bind = bind_group(device, layout, &self.view, &self.sampler);
    }

    /// The layer of each image of each material (`None` where it has none), rebuilding the
    /// array when the set of images or the way they are stored changed.
    pub fn update<const N: usize>(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        images: &[[Option<(&GraphicImage, LayerKind)>; N]],
    ) -> Vec<[Option<u32>; N]> {
        let mut distinct: Vec<(&GraphicImage, LayerKind)> = vec![];
        let layers = images
            .iter()
            .map(|maps| {
                let mut out = [None; N];
                for (k, image) in maps.iter().enumerate() {
                    let Some((image, kind)) = *image else {
                        continue;
                    };
                    let at = distinct
                        .iter()
                        .position(|(d, stored)| d.key == image.key && *stored == kind);
                    out[k] = Some(at.unwrap_or_else(|| {
                        distinct.push((image, kind));
                        distinct.len() - 1
                    }) as u32);
                }
                out
            })
            .collect();
        let keys: Vec<(u64, LayerKind)> = distinct.iter().map(|(d, kind)| (d.key, *kind)).collect();
        if keys != self.keys {
            let pixels: Vec<(GraphicImage, LayerKind)> = distinct
                .iter()
                .filter_map(|(d, kind)| Some((layer_pixels(d, *kind)?, *kind)))
                .collect();
            if pixels.len() == distinct.len() {
                self.view = array(device, queue, &pixels);
                self.bind = bind_group(device, layout, &self.view, &self.sampler);
                self.keys = keys;
                self.layers = pixels
                    .into_iter()
                    .map(|(image, _)| std::sync::Arc::new(image))
                    .collect();
            } else {
                return vec![[None; N]; images.len()];
            }
        }
        layers
    }

    /// The pixels of every layer, in order, as the shader reads them.
    pub fn layers(&self) -> &[std::sync::Arc<GraphicImage>] {
        &self.layers
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bundled_hair(name: &str) -> GraphicImage {
        let path = format!(
            "{}/assets/avatars/parts/hair/{name}/image.png",
            env!("CARGO_MANIFEST_DIR")
        );
        let decoded = image::open(&path).unwrap().into_rgba8();
        GraphicImage {
            key: 1,
            size: [decoded.width(), decoded.height()],
            rgba: decoded.into_raw(),
        }
    }

    fn coverage(rgba: &[u8]) -> f64 {
        let covered = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[3] >= CUTOUT_THRESHOLD)
            .count();
        covered as f64 / (rgba.len() / 4) as f64
    }

    #[test]
    fn large_cutouts_resize_without_a_dark_fringe() {
        // 2304 px: a light opaque disc with a soft rim on clear black.
        let side = 2304_u32;
        let colour = [200_u8, 180, 160];
        let mut rgba = vec![0u8; (side * side * 4) as usize];
        let centre = side as f32 / 2.;
        for y in 0..side {
            for x in 0..side {
                let r = ((x as f32 - centre).powi(2) + (y as f32 - centre).powi(2)).sqrt();
                let a = ((700. - r) / 40.).clamp(0., 1.);
                if a > 0. {
                    let at = ((y * side + x) * 4) as usize;
                    rgba[at..at + 3].copy_from_slice(&colour);
                    rgba[at + 3] = (a * 255.).round() as u8;
                }
            }
        }
        let image = GraphicImage {
            key: 1,
            size: [side, side],
            rgba,
        };
        let stored = layer_pixels(&image, LayerKind::Cutout).unwrap();
        assert_eq!(stored.size, [LAYER_SIDE; 2]);
        let mut rim = 0;
        for p in stored.rgba.as_chunks::<4>().0 {
            if p[3] > 0 {
                rim += usize::from(p[3] < 255);
                for c in 0..3 {
                    assert!(
                        p[c].abs_diff(colour[c]) <= 2,
                        "texel {p:?} darkened against {colour:?}"
                    );
                }
            }
        }
        assert!(
            rim > 100,
            "the soft rim must survive the resize: {rim} texels"
        );
        // A straight-alpha resize darkens the same rim.
        let buffer = image::RgbaImage::from_raw(side, side, image.rgba.clone()).unwrap();
        let plain = image::imageops::resize(
            &buffer,
            LAYER_SIDE,
            LAYER_SIDE,
            image::imageops::FilterType::Triangle,
        );
        assert!(
            plain
                .pixels()
                .any(|p| p.0[3] > 0 && p.0[3] < 255 && p.0[0] < colour[0] - 10)
        );
    }

    #[test]
    fn cutout_layers_keep_alpha_and_hair_coverage_across_mips() {
        for name in ["bob02", "ponytail01", "short02"] {
            let source = bundled_hair(name);
            let stored = layer_pixels(&source, LayerKind::Cutout).unwrap();
            // Alpha is untouched; clear texels next to strands take a strand's colour.
            if source.size == [LAYER_SIDE; 2] {
                assert!(
                    source
                        .rgba
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .zip(stored.rgba.as_chunks::<4>().0.iter())
                        .all(|(a, b)| a[3] == b[3])
                );
            }
            let levels = mip_chain_cutout(&stored, CUTOUT_THRESHOLD);
            let plain = mip_chain(&stored);
            let base = coverage(&levels[0].1);
            assert!(base > 0.01 && base < 0.99, "{name}: coverage {base}");
            for level in 1..=5 {
                let kept = coverage(&levels[level].1);
                let unscaled = coverage(&plain[level].1);
                assert!(
                    (kept - base).abs() <= 0.02,
                    "{name} mip {level}: coverage {kept} against {base} (plain {unscaled})"
                );
                assert!((kept - base).abs() <= (unscaled - base).abs() + 1e-9);
            }
        }
    }
}
