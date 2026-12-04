/// Parse and validate WGSL entirely on CPU. Never create a wgpu Instance or adapter.
#[test]
fn viewport_shader_validates_without_gpu() {
    let module = naga::front::wgsl::parse_str(include_str!("../src/cloth.wgsl")).unwrap();
    let view = module
        .types
        .iter()
        .find(|(_, ty)| ty.name.as_deref() == Some("View"))
        .unwrap()
        .1;
    let naga::TypeInner::Struct { span, ref members } = view.inner else {
        panic!("View uniform must be a struct")
    };
    assert_eq!(span, 112);
    assert_eq!(
        members.iter().map(|m| m.offset).collect::<Vec<_>>(),
        [0, 64, 80, 96]
    );
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
}

#[test]
fn environment_shader_and_uniform_layout_validate_without_gpu() {
    let module =
        naga::front::wgsl::parse_str(include_str!("../src/render/environment.wgsl")).unwrap();
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
    let uniform = module
        .types
        .iter()
        .find(|(_, ty)| ty.name.as_deref() == Some("Environment"))
        .unwrap()
        .1;
    let naga::TypeInner::Struct { span, ref members } = uniform.inner else {
        panic!("uniform must be a struct")
    };
    assert_eq!(span, 208, "must match the host uniform allocation");
    assert_eq!(
        members.iter().map(|m| m.offset).collect::<Vec<_>>(),
        [0, 64, 128, 144, 160, 176, 192]
    );
}

#[test]
fn graphic_shader_shares_the_view_uniform_and_validates_without_gpu() {
    let module = naga::front::wgsl::parse_str(include_str!("../src/render/graphic.wgsl")).unwrap();
    let view = module
        .types
        .iter()
        .find(|(_, ty)| ty.name.as_deref() == Some("View"))
        .unwrap()
        .1;
    let naga::TypeInner::Struct { span, ref members } = view.inner else {
        panic!("View uniform must be a struct")
    };
    // The graphics pipeline binds the viewport's camera buffer as is.
    assert_eq!(span, 112);
    assert_eq!(
        members.iter().map(|m| m.offset).collect::<Vec<_>>(),
        [0, 64, 80, 96]
    );
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
}

/// The viewport shader validates with alpha to coverage off and on, the two values the
/// pipeline passes for `ALPHA_TO_COVERAGE`.
#[test]
fn viewport_shader_validates_with_and_without_alpha_to_coverage() {
    let source = include_str!("../src/cloth.wgsl");
    let declaration = "override ALPHA_TO_COVERAGE: bool = false;";
    assert!(source.contains(declaration));
    let module = naga::front::wgsl::parse_str(source).unwrap();
    let (_, flag) = module
        .overrides
        .iter()
        .find(|(_, o)| o.name.as_deref() == Some("ALPHA_TO_COVERAGE"))
        .expect("the pipeline sets ALPHA_TO_COVERAGE");
    assert!(matches!(
        module.types[flag.ty].inner,
        naga::TypeInner::Scalar(naga::Scalar::BOOL)
    ));
    // Both values the pipeline passes, fixed as constants: each must still validate, with the
    // derivatives in uniform control flow.
    for value in ["false", "true"] {
        let fixed = source.replace(
            declaration,
            &format!("const ALPHA_TO_COVERAGE: bool = {value};"),
        );
        let module = naga::front::wgsl::parse_str(&fixed).unwrap();
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("ALPHA_TO_COVERAGE = {value}: {e:?}"));
    }
}

/// The see-through garment style has its own fragment entry next to the opaque one.
#[test]
fn viewport_shader_has_a_translucent_entry() {
    let module = naga::front::wgsl::parse_str(include_str!("../src/cloth.wgsl")).unwrap();
    let names: Vec<_> = module
        .entry_points
        .iter()
        .map(|e| e.name.as_str())
        .collect();
    for entry in ["vs_main", "fs_main", "fs_translucent"] {
        assert!(names.contains(&entry), "missing {entry}: {names:?}");
    }
}

#[test]
fn path_tracer_shader_and_its_layouts_validate_without_gpu() {
    let module =
        naga::front::wgsl::parse_str(include_str!("../src/render/path_trace.wgsl")).unwrap();
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
    // The host writes these sizes: a 240-byte frame, 32-byte tree nodes, 96-byte materials.
    for (name, bytes) in [("Frame", 240), ("Node", 32), ("Material", 96)] {
        let ty = module
            .types
            .iter()
            .find(|(_, ty)| ty.name.as_deref() == Some(name))
            .unwrap()
            .1;
        let naga::TypeInner::Struct { span, .. } = ty.inner else {
            panic!("{name} must be a struct")
        };
        assert_eq!(span, bytes, "{name}");
    }
    for entry in ["trace", "resolve"] {
        assert!(
            module.entry_points.iter().any(|e| e.name == entry),
            "{entry}"
        );
    }
}
