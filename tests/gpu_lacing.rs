//! Optional GPU check of lacing: a lace's stretches of cord (kind-2 terms with a rest length)
//! draw two squares to the cord's length on the GPU solver as on the CPU, with the GPU's
//! local gradients checked against the f64 terms every step. Ordinary test runs must not
//! initialize a GPU.
#![cfg(feature = "desktop")]
use eframe::wgpu;
use fashioncraft::{
    avatar::SurfaceMesh,
    garment::{
        GarmentTemplate,
        lacing::{self, Lacing},
        template::TackPoint,
    },
    gpu_vbd::GpuVbd,
    vbd::{VbdSettings, VbdSolver},
};
use glam::{DVec2, DVec3};
use std::sync::Arc;

#[test]
#[ignore = "requires an explicitly authorized hardware GPU"]
fn gpu_lace_draws_two_squares_to_its_cord_length() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))
    .unwrap();
    assert_ne!(adapter.get_info().device_type, wgpu::DeviceType::Cpu);
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).unwrap();
    let mut gpu = GpuVbd::new(device, queue);
    gpu.check_gradients = true;
    let mut t = GarmentTemplate::two_panel_demo();
    t.seams.clear();
    for (k, p) in t.panels.iter_mut().enumerate() {
        p.pins.clear();
        p.placement.rotation_degrees = DVec3::ZERO;
        p.pattern = fashioncraft::model::Pattern {
            width: 0.1,
            height: 0.1,
            nx: 5,
            ny: 5,
        };
        p.placement.translation = DVec3::new(0.15 * k as f64, 1., 0.);
    }
    let (a, b) = (t.panels[0].id.clone(), t.panels[1].id.clone());
    let at = |panel: &str, x: f64, y: f64| TackPoint {
        panel: panel.into(),
        uv: DVec2::new(x, y),
    };
    // Eyelets on mesh vertices (the 2 cm grid), as garment specs set them on internal lines:
    // an eyelet inside a triangle spreads over three vertices a side, which the GPU reduces
    // to four as it does a tack's (lossy, so its gradient would not match the f64 terms).
    let mut lace = Lacing::new(
        "back",
        vec![
            at(&a, 0.1, 0.02),
            at(&b, 0.0, 0.04),
            at(&a, 0.1, 0.06),
            at(&b, 0.0, 0.08),
            at(&a, 0.1, 0.1),
        ],
    );
    lace.rest_m = vec![0.03; 4];
    t.lacings = vec![lace.clone()];
    let g = Arc::new(t.compile().unwrap());
    assert_eq!(g.seams.iter().filter(|s| s.is_lace()).count(), 1);
    let far = SurfaceMesh {
        vertices: vec![
            DVec3::new(50., 0.5, 50.),
            DVec3::new(50.1, 0.5, 50.),
            DVec3::new(50., 0.6, 50.),
        ],
        triangles: vec![[0, 1, 2]],
    };
    let mut s = g.initial_state.clone();
    let mut solver = VbdSolver::new(g.clone(), Some(&far), &s).unwrap();
    let settings = VbdSettings {
        dt: 1. / 240.,
        iterations: 32,
        damping: 3.,
        gravity: DVec3::ZERO,
        ..Default::default()
    };
    let before = lacing::current_lengths(&lace, &g, &s.x).unwrap();
    assert!(before.iter().all(|l| *l > 0.05), "{before:?}");
    for _ in 0..480 {
        gpu.step(&mut solver, &mut s, &settings, None).unwrap();
    }
    let after = lacing::current_lengths(&lace, &g, &s.x).unwrap();
    for l in &after {
        assert!(*l < 0.036, "drawn to the cord on the GPU: {after:?}");
        assert!(*l > 0.015, "and no further than the cord: {after:?}");
    }
    let pulls = lacing::tensions(&lace, &g, &s.x).unwrap();
    assert!(
        pulls.iter().all(|p| *p < 10.),
        "nearly slack at rest: {pulls:?}"
    );
}
