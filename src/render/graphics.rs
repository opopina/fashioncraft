//! Graphics (prints and logos) drawn over the cloth: one texture per image, alpha-blended
//! clipped triangles lifted off the fabric. Textures stay resident while their image is
//! drawn and are dropped the first frame it is not.
use super::*;
use crate::garment::graphics::GraphicTriangle;
use std::collections::HashMap;

/// Floats per graphic vertex: position, normal, image coordinates, opacity, and the fabric's
/// look there (weave coordinates and parameters, map coordinates, layers and relief).
const GRAPHIC_FLOATS: usize = 20;

/// Decoded straight-alpha RGBA8 pixels of a graphic's image, in sRGB. `key` identifies the
/// pixels: equal keys must mean equal pixels, as the uploaded texture is reused.
#[derive(Clone, Debug)]
pub struct GraphicImage {
    pub key: u64,
    pub size: [u32; 2],
    pub rgba: Vec<u8>,
}

/// One graphic to draw this frame.
#[derive(Clone, Copy)]
pub struct GraphicDraw<'a> {
    pub image: &'a GraphicImage,
    pub triangles: &'a [GraphicTriangle],
    /// Multiplies the image's alpha.
    pub opacity: f32,
}

pub(super) struct GraphicLayer {
    pipeline: wgpu::RenderPipeline,
    view_bind: wgpu::BindGroup,
    /// The fabric maps of this frame, for the relief under the prints.
    maps: Option<wgpu::BindGroup>,
    sampler: wgpu::Sampler,
    textures: HashMap<u64, wgpu::BindGroup>,
    vertices: wgpu::Buffer,
    capacity: u64,
    /// Texture and vertex range of each graphic of the last prepared frame.
    batches: Vec<(u64, std::ops::Range<u32>)>,
}

/// Mip chain of straight-alpha RGBA8 pixels, halving with a 2×2 box filter.
pub(super) fn mip_chain(image: &GraphicImage) -> Vec<([u32; 2], Vec<u8>)> {
    let mut levels = vec![(image.size, image.rgba.clone())];
    while let Some(([w, h], pixels)) = levels.last()
        && (*w > 1 || *h > 1)
    {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let mut next = vec![0u8; (nw * nh * 4) as usize];
        for y in 0..nh {
            for x in 0..nw {
                for c in 0..4 {
                    let mut sum = 0u32;
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let sx = (2 * x + dx).min(w - 1);
                        let sy = (2 * y + dy).min(h - 1);
                        sum += u32::from(pixels[((sy * w + sx) * 4 + c) as usize]);
                    }
                    next[((y * nw + x) * 4 + c) as usize] = ((sum + 2) / 4) as u8;
                }
            }
        }
        levels.push(([nw, nh], next));
    }
    levels
}

/// Fill the colour of fully clear texels from their partly or fully opaque neighbours,
/// weighted by alpha, without changing any alpha. Clear texels in straight-alpha images are
/// often black; bilinear filtering and mipmaps would otherwise mix that black into the edges
/// of what is drawn. Each pass grows the filled border by one texel; texels filled by an
/// earlier pass count with a small weight, so original colours dominate.
pub(super) fn bleed_transparent_rgb(rgba: &mut [u8], size: [u32; 2], passes: usize) {
    let [w, h] = size.map(|v| v as usize);
    if rgba.len() != w * h * 4 {
        return;
    }
    // Weight of each texel as a colour source: its alpha, 1 once filled, 0 while unknown.
    let mut weight: Vec<u32> = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| u32::from(p[3]))
        .collect();
    for _ in 0..passes {
        let before = weight.clone();
        let mut filled = false;
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                if before[i] > 0 {
                    continue;
                }
                let (mut sum, mut total) = ([0u32; 3], 0u32);
                for (dx, dy) in [
                    (-1, -1),
                    (0, -1),
                    (1, -1),
                    (-1, 0),
                    (1, 0),
                    (-1, 1),
                    (0, 1),
                    (1, 1),
                ] {
                    let (nx, ny) = (x as isize + dx, y as isize + dy);
                    if nx < 0 || ny < 0 || nx >= w as isize || ny >= h as isize {
                        continue;
                    }
                    let j = ny as usize * w + nx as usize;
                    let k = before[j];
                    if k == 0 {
                        continue;
                    }
                    for c in 0..3 {
                        sum[c] += k * u32::from(rgba[j * 4 + c]);
                    }
                    total += k;
                }
                if total == 0 {
                    continue;
                }
                for c in 0..3 {
                    rgba[i * 4 + c] = ((sum[c] + total / 2) / total) as u8;
                }
                weight[i] = 1;
                filled = true;
            }
        }
        if !filled {
            break;
        }
    }
}

/// Fraction of texels whose alpha, scaled by `scale`, reaches `threshold`.
fn alpha_coverage(rgba: &[u8], scale: f32, threshold: u8) -> f64 {
    let texels = rgba.len() / 4;
    if texels == 0 {
        return 0.;
    }
    let covered = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| (f32::from(p[3]) * scale).round().clamp(0., 255.) >= f32::from(threshold))
        .count();
    covered as f64 / texels as f64
}

/// Mip chain of a cut-out image (hair, eyelashes), drawn only where its alpha reaches
/// `threshold`. Colours are averaged weighted by alpha, so clear texels never darken the
/// strands; each level's alpha is then scaled so that the fraction of texels at or above the
/// threshold matches the full-size image's (coverage-preserving mipmaps), instead of thin
/// strands fading below the cut-off at a distance.
pub(super) fn mip_chain_cutout(image: &GraphicImage, threshold: u8) -> Vec<([u32; 2], Vec<u8>)> {
    let target = alpha_coverage(&image.rgba, 1., threshold);
    let mut levels = vec![(image.size, image.rgba.clone())];
    // Each level is filtered from the previous unscaled one, so scaling never compounds.
    let mut source = (image.size, image.rgba.clone());
    while let ([w, h], ref pixels) = source
        && (w > 1 || h > 1)
    {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let mut next = vec![0u8; (nw * nh * 4) as usize];
        for y in 0..nh {
            for x in 0..nw {
                let (mut rgb, mut plain, mut alpha) = ([0u32; 3], [0u32; 3], 0u32);
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let sx = (2 * x + dx).min(w - 1);
                    let sy = (2 * y + dy).min(h - 1);
                    let at = ((sy * w + sx) * 4) as usize;
                    let a = u32::from(pixels[at + 3]);
                    for c in 0..3 {
                        rgb[c] += a * u32::from(pixels[at + c]);
                        plain[c] += u32::from(pixels[at + c]);
                    }
                    alpha += a;
                }
                let out = ((y * nw + x) * 4) as usize;
                for c in 0..3 {
                    next[out + c] = (rgb[c] + alpha / 2)
                        .checked_div(alpha)
                        .unwrap_or((plain[c] + 2) / 4) as u8;
                }
                next[out + 3] = ((alpha + 2) / 4) as u8;
            }
        }
        let mut scaled = next.clone();
        if target > 0. && target < 1. {
            let (mut lo, mut hi) = (0.5_f32, 4.0_f32);
            for _ in 0..16 {
                let mid = 0.5 * (lo + hi);
                if alpha_coverage(&next, mid, threshold) < target {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            let error = |s: f32| (alpha_coverage(&next, s, threshold) - target).abs();
            let scale = if error(lo) < error(hi) { lo } else { hi };
            for p in scaled.as_chunks_mut::<4>().0.iter_mut() {
                p[3] = (f32::from(p[3]) * scale).round().clamp(0., 255.) as u8;
            }
        }
        levels.push(([nw, nh], scaled));
        source = ([nw, nh], next);
    }
    levels
}

impl GraphicLayer {
    pub fn new(device: &wgpu::Device, samples: u32, view_uniform: &wgpu::Buffer) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("cloth graphics"),
            source: wgpu::ShaderSource::Wgsl(include_str!("graphic.wgsl").into()),
        });
        let attrs = wgpu::vertex_attr_array![
            0=>Float32x3, 1=>Float32x3, 2=>Float32x2, 3=>Float32,
            4=>Float32x2, 5=>Float32x3, 6=>Float32x2, 7=>Float32x4
        ];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("cloth graphics"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: (GRAPHIC_FLOATS * std::mem::size_of::<f32>()) as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &attrs,
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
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
            // Tested against the cloth and the body, but overlapping prints blend instead of
            // hiding each other.
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: samples,
                ..Default::default()
            },
            multiview_mask: None,
            cache: None,
        });
        let view_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("graphics camera"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: view_uniform.as_entire_binding(),
            }],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("graphics"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let capacity = 1024;
        let vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("graphics-vertices"),
            size: capacity,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            pipeline,
            view_bind,
            maps: None,
            sampler,
            textures: HashMap::new(),
            vertices,
            capacity,
            batches: Vec::new(),
        }
    }

    fn upload(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        image: &GraphicImage,
    ) -> wgpu::BindGroup {
        // Clear texels take their neighbours' colour, so a print's edge has no dark fringe.
        let mut bled = image.clone();
        bleed_transparent_rgb(&mut bled.rgba, bled.size, 3);
        let levels = mip_chain(&bled);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("graphic image"),
            size: wgpu::Extent3d {
                width: image.size[0],
                height: image.size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: levels.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        for (level, ([w, h], pixels)) in levels.iter().enumerate() {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: level as u32,
                    origin: wgpu::Origin3d::ZERO,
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
        let view = texture.create_view(&Default::default());
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("graphic image"),
            layout: &self.pipeline.get_bind_group_layout(1),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        })
    }

    /// The layout the fabric maps are bound with (group 2).
    pub fn maps_layout(&self) -> wgpu::BindGroupLayout {
        self.pipeline.get_bind_group_layout(2)
    }

    /// Upload new images and this frame's triangles, each with the fabric look under it
    /// (`looks`, per draw and triangle); images no longer drawn are released.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        draws: &[GraphicDraw],
        looks: &[Vec<Option<Surface>>],
        maps: wgpu::BindGroup,
    ) {
        self.maps = Some(maps);
        self.textures
            .retain(|key, _| draws.iter().any(|d| d.image.key == *key));
        let mut data = Vec::<f32>::new();
        self.batches.clear();
        for (d, draw) in draws.iter().enumerate() {
            if draw.image.size[0] == 0
                || draw.image.size[1] == 0
                || draw.image.rgba.len() != (draw.image.size[0] * draw.image.size[1] * 4) as usize
            {
                continue;
            }
            if !self.textures.contains_key(&draw.image.key) {
                let bind = self.upload(device, queue, draw.image);
                self.textures.insert(draw.image.key, bind);
            }
            let start = (data.len() / GRAPHIC_FLOATS) as u32;
            for (i, t) in draw.triangles.iter().enumerate() {
                let look = looks.get(d).and_then(|l| l.get(i).copied().flatten());
                for k in 0..3 {
                    data.extend_from_slice(&t.points[k].as_vec3().to_array());
                    data.extend_from_slice(&t.normals[k].as_vec3().to_array());
                    data.extend_from_slice(&t.uv[k].as_vec2().to_array());
                    data.push(draw.opacity.clamp(0., 1.));
                    match &look {
                        Some(s) => {
                            data.extend_from_slice(&s.uv[k]);
                            data.extend_from_slice(&s.weave);
                            data.extend_from_slice(&s.map_uv[k]);
                            data.extend_from_slice(&s.map);
                        }
                        None => {
                            data.extend_from_slice(&[0.; 7]);
                            data.extend_from_slice(&[-1., 0., -1., -1.]);
                        }
                    }
                }
            }
            let end = (data.len() / GRAPHIC_FLOATS) as u32;
            if end > start {
                self.batches.push((draw.image.key, start..end));
            }
        }
        let bytes: &[u8] = bytemuck::cast_slice(&data);
        if bytes.len() as u64 > self.capacity {
            self.capacity = (bytes.len() as u64).next_power_of_two();
            self.vertices = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("graphics-vertices"),
                size: self.capacity,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        if !bytes.is_empty() {
            queue.write_buffer(&self.vertices, 0, bytes);
        }
    }

    /// Draw the prepared graphics; call after the cloth and the body.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.batches.is_empty() {
            return;
        }
        let Some(maps) = &self.maps else {
            return;
        };
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.view_bind, &[]);
        pass.set_bind_group(2, maps, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        for (key, range) in &self.batches {
            if let Some(bind) = self.textures.get(key) {
                pass.set_bind_group(1, bind, &[]);
                pass.draw(range.clone(), 0..1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mip_chain_halves_down_to_one_pixel_and_averages() {
        let image = GraphicImage {
            key: 1,
            size: [4, 2],
            rgba: (0..32).map(|i| if i % 8 < 4 { 0 } else { 200 }).collect(),
        };
        let levels = mip_chain(&image);
        let sizes: Vec<_> = levels.iter().map(|(s, _)| *s).collect();
        assert_eq!(sizes, vec![[4, 2], [2, 1], [1, 1]]);
        // Each 2×2 block mixes one black and one light column: the mean is 100.
        assert!(levels[1].1.iter().all(|&c| c == 100));
        assert!(levels[2].1.iter().all(|&c| c == 100));
    }

    #[test]
    fn bleed_fills_clear_neighbours_with_opaque_colour_and_keeps_alpha() {
        // A 4×1 strip: one opaque red texel, then three clear black ones.
        let mut rgba = vec![200, 40, 10, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        bleed_transparent_rgb(&mut rgba, [4, 1], 3);
        for texel in rgba.as_chunks::<4>().0.iter() {
            assert_eq!(&texel[..3], &[200, 40, 10]);
        }
        let alphas: Vec<u8> = rgba.as_chunks::<4>().0.iter().map(|p| p[3]).collect();
        assert_eq!(alphas, vec![255, 0, 0, 0]);
        // One pass reaches only the direct neighbour.
        let mut rgba = vec![200, 40, 10, 255, 0, 0, 0, 0, 0, 0, 0, 0];
        bleed_transparent_rgb(&mut rgba, [3, 1], 1);
        assert_eq!(&rgba[4..8], &[200, 40, 10, 0]);
        assert_eq!(&rgba[8..12], &[0, 0, 0, 0]);
        // Partly opaque neighbours weigh by alpha.
        let mut rgba = vec![255, 255, 255, 51, 0, 0, 0, 0, 0, 0, 0, 204];
        bleed_transparent_rgb(&mut rgba, [3, 1], 1);
        assert_eq!(&rgba[4..8], &[51, 51, 51, 0]);
    }

    #[test]
    fn cutout_mips_weight_colour_by_alpha() {
        // Half the texels opaque light, half clear black: the colour stays light.
        let image = GraphicImage {
            key: 1,
            size: [2, 2],
            rgba: vec![
                200, 180, 160, 255, 0, 0, 0, 0, 0, 0, 0, 0, 200, 180, 160, 255,
            ],
        };
        let levels = mip_chain_cutout(&image, 102);
        assert_eq!(levels.len(), 2);
        assert_eq!(&levels[1].1[..3], &[200, 180, 160]);
        // Plain averaging would darken it to half.
        assert_eq!(&mip_chain(&image)[1].1[..3], &[100, 90, 80]);
    }
}
