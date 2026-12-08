//! View bars for the 3D garment window and the 2D pattern board.
//!
//! Presentation only. The 3D bar moves the orbit camera, frames the scene and
//! switches the projection; the 2D bar moves the board's view transform. Neither
//! writes material coordinates, rest geometry, grain, masses or cache signatures,
//! and no control here commits an authoring command.
use super::{authoring_ui::Tool, board::Board, settings::NavigationMode, *};
use crate::render::{Camera, PresetView};
use glam::{DVec3, Vec3};

/// Zoom and scroll inputs extracted cleanly from egui without collapsing Shift+scroll axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ScrollInputs {
    /// Combined zoom multiplier (`> 1.0` zooms in, `< 1.0` zooms out), covering pinch-to-zoom
    /// (`Event::Zoom` / multitouch) and `Cmd/Ctrl + scroll`.
    pub zoom_factor: f32,
    /// Two-finger / wheel scroll delta with `Shift` held, preserving both X and Y axes.
    pub shift_scroll: egui::Vec2,
    /// Unmodified two-finger / wheel scroll delta (combined, smoothed by egui).
    pub scroll: egui::Vec2,
    /// Unmodified two-finger / continuous scroll (`MouseWheelUnit::Point` / `Page`) delta.
    pub point_scroll: egui::Vec2,
    /// Unmodified discrete mouse scroll wheel (`MouseWheelUnit::Line`) delta in pixels.
    pub line_wheel: egui::Vec2,
}

impl Default for ScrollInputs {
    fn default() -> Self {
        Self {
            zoom_factor: 1.0,
            shift_scroll: egui::Vec2::ZERO,
            scroll: egui::Vec2::ZERO,
            point_scroll: egui::Vec2::ZERO,
            line_wheel: egui::Vec2::ZERO,
        }
    }
}

impl ScrollInputs {
    /// Read pinch-zoom, `Cmd/Ctrl + scroll`, `Shift + scroll`, and plain scroll for this frame.
    pub(super) fn read(ctx: &egui::Context) -> Self {
        let (line_speed, zoom_speed) = ctx.options(|o| {
            (
                o.input_options.line_scroll_speed,
                o.input_options.scroll_zoom_speed,
            )
        });
        ctx.input(|i| {
            let mut zoom_factor = i.zoom_delta();
            if !zoom_factor.is_finite() || zoom_factor <= 0.0 {
                zoom_factor = 1.0;
            }
            let page_h = i.content_rect().height().max(400.);

            let mut shift_scroll = egui::Vec2::ZERO;
            let mut point_scroll = egui::Vec2::ZERO;
            let mut line_wheel = egui::Vec2::ZERO;
            let mut saw_shift_wheel = false;
            let mut saw_ctrl_wheel = false;
            for event in &i.events {
                let egui::Event::MouseWheel {
                    unit,
                    delta,
                    modifiers,
                    ..
                } = event
                else {
                    continue;
                };
                let px = match unit {
                    egui::MouseWheelUnit::Point => *delta,
                    egui::MouseWheelUnit::Line => *delta * line_speed,
                    egui::MouseWheelUnit::Page => *delta * page_h,
                };
                if modifiers.command {
                    // Already applied to `i.zoom_delta()`.
                } else if modifiers.ctrl {
                    // On macOS physical Ctrl does not set `modifiers.command`; support Ctrl+scroll zoom too.
                    saw_ctrl_wheel = true;
                    zoom_factor *= (zoom_speed * (px.x + px.y)).exp();
                } else if modifiers.shift {
                    // `i.smooth_scroll_delta` collapses Y into X when Shift is held; keep raw axes.
                    saw_shift_wheel = true;
                    shift_scroll += px;
                } else {
                    match unit {
                        egui::MouseWheelUnit::Line => line_wheel += px,
                        egui::MouseWheelUnit::Point | egui::MouseWheelUnit::Page => {
                            point_scroll += px;
                        }
                    }
                }
            }

            let ctrl_only = i.modifiers.ctrl && !i.modifiers.command;
            let plain_allowed = !saw_shift_wheel
                && !saw_ctrl_wheel
                && !i.modifiers.shift
                && !i.modifiers.command
                && !ctrl_only;
            let scroll = if plain_allowed {
                i.smooth_scroll_delta
            } else {
                egui::Vec2::ZERO
            };
            if !plain_allowed {
                point_scroll = egui::Vec2::ZERO;
                line_wheel = egui::Vec2::ZERO;
            }

            Self {
                zoom_factor,
                shift_scroll,
                scroll,
                point_scroll,
                line_wheel,
            }
        })
    }
}

/// Apply 2D board pan & zoom gestures according to the active [`NavigationMode`].
pub(super) fn board_interact(
    board: &mut Board,
    rect: egui::Rect,
    response: &egui::Response,
    navigation: NavigationMode,
) {
    if response.dragged_by(egui::PointerButton::Middle)
        || response.dragged_by(egui::PointerButton::Secondary)
    {
        board.pan_by(response.ctx.input(|i| i.pointer.delta()));
    }
    if !response.hovered() {
        return;
    }
    let inputs = ScrollInputs::read(&response.ctx);
    let cursor = response.hover_pos().unwrap_or_else(|| rect.center());
    if (inputs.zoom_factor - 1.0).abs() > 1e-4 {
        board.zoom_at(rect, cursor, f64::from(inputs.zoom_factor));
    }
    match navigation {
        NavigationMode::Trackpad => {
            // Discrete mouse-wheel steps (`Line`) always zoom around the cursor, while
            // continuous trackpad two-finger scrolls (`Point`) pan the 2D board.
            if inputs.line_wheel.y != 0. {
                board.zoom_at(rect, cursor, (f64::from(inputs.line_wheel.y) * 0.002).exp());
            }
            if inputs.point_scroll != egui::Vec2::ZERO {
                board.pan_by(inputs.point_scroll);
            }
        }
        NavigationMode::Mouse => {
            if inputs.scroll.y != 0. {
                board.zoom_at(rect, cursor, (f64::from(inputs.scroll.y) * 0.002).exp());
            }
        }
    }
}

/// Apply 3D camera orbit, pan & zoom gestures according to the active [`NavigationMode`].
pub(super) fn garment_interact(
    camera: &mut Camera,
    response: &egui::Response,
    navigation: NavigationMode,
    alt_orbit: &mut bool,
) {
    camera.apply_pending_frame(response.rect);
    let delta = response.ctx.input(|i| i.pointer.delta());
    if response.dragged_by(egui::PointerButton::Secondary)
        || (*alt_orbit
            && navigation == NavigationMode::Trackpad
            && response.dragged_by(egui::PointerButton::Primary))
    {
        camera.orbit_by(delta);
    }
    if response.dragged_by(egui::PointerButton::Middle) {
        camera.pan_by(delta, response.rect);
    }
    if !response.ctx.input(|i| i.pointer.primary_down()) {
        *alt_orbit = false;
    }
    if !response.hovered() {
        return;
    }
    let inputs = ScrollInputs::read(&response.ctx);
    if (inputs.zoom_factor - 1.0).abs() > 1e-4 {
        let factor = inputs.zoom_factor.recip();
        match response.hover_pos() {
            Some(cursor) => camera.zoom_at(cursor, response.rect, factor),
            None => camera.zoom(factor),
        }
    }
    match navigation {
        NavigationMode::Trackpad => {
            if inputs.shift_scroll != egui::Vec2::ZERO {
                camera.pan_by(inputs.shift_scroll, response.rect);
            } else if inputs.scroll != egui::Vec2::ZERO {
                camera.orbit_by(inputs.scroll);
            }
        }
        NavigationMode::Mouse => {
            if inputs.scroll.y != 0. {
                let factor = (-inputs.scroll.y * 0.002).exp();
                match response.hover_pos() {
                    Some(cursor) => camera.zoom_at(cursor, response.rect, factor),
                    None => camera.zoom(factor),
                }
            }
        }
    }
}

/// World-space bounds the 3D bar can frame, in metres.
#[derive(Clone, Copy, Default)]
pub(super) struct ViewBounds {
    /// The garment alone, when any garment vertex exists.
    pub garment: Option<(Vec3, Vec3)>,
    /// The garment plus the mannequin.
    pub all: Option<(Vec3, Vec3)>,
    /// The selected panel, when it is part of the compiled garment.
    pub selection: Option<(Vec3, Vec3)>,
}

/// Bounds of a point set, or `None` when it is empty or entirely non-finite.
fn bounds_of<'a>(points: impl IntoIterator<Item = &'a DVec3>) -> Option<(Vec3, Vec3)> {
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = Vec3::splat(f32::NEG_INFINITY);
    let mut seen = false;
    for p in points {
        let p = p.as_vec3();
        if !p.is_finite() {
            continue;
        }
        lo = lo.min(p);
        hi = hi.max(p);
        seen = true;
    }
    seen.then_some((lo, hi))
}

/// Centre and bounding-sphere radius of a box.
fn center_radius(bounds: Option<(Vec3, Vec3)>) -> Option<(Vec3, f32)> {
    bounds.map(|(lo, hi)| ((lo + hi) * 0.5, ((hi - lo) * 0.5).length().max(1e-3)))
}

/// On-screen binding hint for the 3D viewport, matching the active tool and [`NavigationMode`].
pub(super) fn hint_3d(tool: Tool, navigation: NavigationMode) -> &'static str {
    match (tool, navigation) {
        (Tool::Inspect, NavigationMode::Mouse) => {
            "Paint visible faces · Shift: erase · right drag: orbit · middle drag: pan · wheel: zoom"
        }
        (Tool::Place, NavigationMode::Mouse) => {
            "G: move · R: rotate · X/Y/Z rings · Shift: 15° · Esc: cancel · right drag: orbit · middle drag: pan · wheel: zoom toward the cursor"
        }
        (Tool::Sew, NavigationMode::Mouse) => {
            "Click boundaries to sew · right drag: orbit · middle drag: pan · wheel: zoom toward the cursor"
        }
        (Tool::Grab, NavigationMode::Mouse) => {
            "Left: grab the fabric · right drag: orbit · middle drag: pan · wheel: zoom toward the cursor"
        }
        (Tool::Graphic, NavigationMode::Mouse) => {
            "Graphics are moved on the 2D board · right drag: orbit · middle drag: pan · wheel: zoom toward the cursor"
        }
        (
            Tool::Edit
            | Tool::Draw
            | Tool::Rectangle
            | Tool::Ellipse
            | Tool::Sector
            | Tool::Measure
            | Tool::InternalLine
            | Tool::WalkSeam,
            NavigationMode::Mouse,
        ) => {
            "Select a boundary · right drag: orbit · middle drag: pan · wheel: zoom toward the cursor"
        }
        (Tool::Inspect, NavigationMode::Trackpad) => {
            "Paint visible faces · Shift: erase · two-finger scroll or Option/Alt+drag: orbit · Shift+scroll: pan · pinch/Cmd+scroll: zoom"
        }
        (Tool::Place, NavigationMode::Trackpad) => {
            "G: move · R: rotate · X/Y/Z rings · Shift: 15° · Esc: cancel · two-finger scroll or Option/Alt+drag: orbit · Shift+scroll: pan · pinch/Cmd+scroll: zoom"
        }
        (Tool::Sew, NavigationMode::Trackpad) => {
            "Click boundaries to sew · two-finger scroll or Option/Alt+drag: orbit · Shift+scroll: pan · pinch/Cmd+scroll: zoom"
        }
        (Tool::Grab, NavigationMode::Trackpad) => {
            "Left: grab the fabric · two-finger scroll or Option/Alt+drag: orbit · Shift+scroll: pan · pinch/Cmd+scroll: zoom"
        }
        (Tool::Graphic, NavigationMode::Trackpad) => {
            "Graphics are moved on the 2D board · two-finger scroll or Option/Alt+drag: orbit · Shift+scroll: pan · pinch/Cmd+scroll: zoom"
        }
        (
            Tool::Edit
            | Tool::Draw
            | Tool::Rectangle
            | Tool::Ellipse
            | Tool::Sector
            | Tool::Measure
            | Tool::InternalLine
            | Tool::WalkSeam,
            NavigationMode::Trackpad,
        ) => {
            "Select a boundary · two-finger scroll or Option/Alt+drag: orbit · Shift+scroll: pan · pinch/Cmd+scroll: zoom"
        }
    }
}

/// On-screen binding hint for classic Mouse 2D board navigation.
const HINT_2D_VIEW: &str = "Alt + left drag: rotate · middle or right drag: pan · wheel: zoom toward the cursor · [ and ]: rotate 15° · Home: reset view";

/// On-screen binding hint for the 2D board matching [`NavigationMode`].
pub(super) fn hint_2d_view(navigation: NavigationMode) -> &'static str {
    match navigation {
        NavigationMode::Mouse => HINT_2D_VIEW,
        NavigationMode::Trackpad => {
            "Two-finger scroll: pan · pinch or Cmd/Ctrl+scroll: zoom · Alt + left drag: rotate · [ and ]: rotate 15° · Home: reset view"
        }
    }
}

impl Atelier {
    /// Framing bounds for the 3D view bar.
    pub(super) fn view_bounds(&self) -> ViewBounds {
        let garment = bounds_of(self.scene.state.x.iter());
        let mannequin = if self.project.avatar_removed {
            None
        } else {
            bounds_of(self.scene.collider.surface.vertices.iter())
        };
        let all = match (garment, mannequin) {
            (Some((a, b)), Some((c, d))) => Some((a.min(c), b.max(d))),
            (garment, mannequin) => garment.or(mannequin),
        };
        let selection = self.authoring.selected.as_ref().and_then(|id| {
            let index = self
                .project
                .template
                .panels
                .iter()
                .position(|p| &p.id == id)?;
            let range = self.scene.garment.panels.get(index)?;
            bounds_of(self.scene.state.x[range.vertices.clone()].iter())
        });
        ViewBounds {
            garment,
            all,
            selection,
        }
    }
    /// Draw the 3D view bar for this workspace. Call it once per frame, above
    /// the 3D canvas; the frame request is applied when the canvas rectangle is
    /// known.
    pub(super) fn show_view_bar(&mut self, ui: &mut egui::Ui) {
        let bounds = self.view_bounds();
        view_bar(ui, &mut self.camera, bounds);
    }
}

/// 3D view bar: preset directions, framing, restore and the projection toggle.
pub(super) fn view_bar(ui: &mut egui::Ui, camera: &mut Camera, bounds: ViewBounds) {
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new(i18n::tr_ui("View")).small());
        for preset in PresetView::ALL {
            if ui
                .selectable_label(false, i18n::tr_ui(preset.label()))
                .on_hover_text(i18n::trf!(
                    "Look at the model from the {} direction",
                    i18n::tr_ui(preset.label())
                ))
                .clicked()
            {
                camera.apply_preset(preset);
            }
        }
        ui.separator();
        let all = center_radius(bounds.all);
        if ui
            .add_enabled(all.is_some(), egui::Button::new(i18n::tr_ui("Frame all")))
            .on_hover_text(i18n::tr_ui("Frame the garment and the mannequin"))
            .clicked()
            && let Some((center, radius)) = all
        {
            camera.request_frame(center, radius);
        }
        let selection = center_radius(bounds.selection);
        if ui
            .add_enabled(
                selection.is_some(),
                egui::Button::new(i18n::tr_ui("Frame selection")),
            )
            .on_hover_text(i18n::tr_ui("Frame the selected piece"))
            .clicked()
            && let Some((center, radius)) = selection
        {
            camera.request_frame(center, radius);
        }
        ui.separator();
        if ui
            .add_enabled(
                camera.has_saved_pose(),
                egui::Button::new(i18n::tr_ui("Restore")),
            )
            .on_hover_text(i18n::tr_ui(
                "Swap back to the view from before the last preset or frame",
            ))
            .clicked()
        {
            camera.restore_pose();
        }
        let projection = if camera.orthographic {
            i18n::tr_ui("Orthographic")
        } else {
            i18n::tr_ui("Perspective")
        };
        if ui
            .selectable_label(camera.orthographic, projection)
            .on_hover_text(i18n::tr_ui(
                "Switch between the matched perspective and orthographic projections",
            ))
            .clicked()
        {
            camera.toggle_projection();
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.small(i18n::trf!("distance {:.2} m", camera.distance));
        });
    });
}

/// 2D board bar: view rotation, fit and reset. Presentation only.
pub(super) fn board_bar(ui: &mut egui::Ui, board: &mut Board, navigation: NavigationMode) {
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new(i18n::tr_ui("Board view")).small());
        if ui
            .button(i18n::tr_ui("Rotate -90°"))
            .on_hover_text(i18n::tr_ui("Turn the board a quarter turn anticlockwise"))
            .clicked()
        {
            board.rotate_view_by(-90.);
        }
        if ui
            .button(i18n::tr_ui("Rotate +90°"))
            .on_hover_text(i18n::tr_ui("Turn the board a quarter turn clockwise"))
            .clicked()
        {
            board.rotate_view_by(90.);
        }
        let mut degrees = board.view_rotation_degrees();
        if ui
            .add(
                egui::DragValue::new(&mut degrees)
                    .speed(1.)
                    .range(-180.0..=180.0)
                    .suffix("°"),
            )
            .on_hover_text(i18n::tr_ui("Board view angle in degrees"))
            .changed()
        {
            board.set_view_rotation_degrees(degrees);
        }
        ui.separator();
        if ui
            .button(i18n::tr_ui("Fit all"))
            .on_hover_text(i18n::tr_ui("Fit every piece in the window"))
            .clicked()
        {
            board.request_fit();
        }
        if ui
            .button(i18n::tr_ui("Reset view"))
            .on_hover_text(i18n::tr_ui("Reset the rotation and fit the pieces again"))
            .clicked()
        {
            board.reset_view();
        }
        ui.separator();
        ui.label(egui::RichText::new(i18n::tr_ui(hint_2d_view(navigation))).small());
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_board_frame(
        ctx: &egui::Context,
        board: &mut Board,
        navigation: NavigationMode,
        mut events: Vec<egui::Event>,
        modifiers: egui::Modifiers,
    ) -> egui::Rect {
        events.insert(0, egui::Event::ModifiersChanged(modifiers));
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(800., 600.));
        let mut board_rect = egui::Rect::NOTHING;
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            |ui| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ui, |ui| {
                        let (rect, response) = ui.allocate_exact_size(
                            Vec2::new(600., 500.),
                            egui::Sense::click_and_drag(),
                        );
                        board_rect = rect;
                        board_interact(board, rect, &response, navigation);
                    });
            },
        );
        output.textures_delta.clear();
        board_rect
    }

    fn run_camera_frame(
        ctx: &egui::Context,
        camera: &mut Camera,
        navigation: NavigationMode,
        alt_orbit: &mut bool,
        mut events: Vec<egui::Event>,
        modifiers: egui::Modifiers,
    ) {
        events.insert(0, egui::Event::ModifiersChanged(modifiers));
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(800., 600.));
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            |ui| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ui, |ui| {
                        let (_, response) = ui.allocate_exact_size(
                            Vec2::new(600., 500.),
                            egui::Sense::click_and_drag(),
                        );
                        garment_interact(camera, &response, navigation, alt_orbit);
                    });
            },
        );
        output.textures_delta.clear();
    }

    #[test]
    fn trackpad_mode_2d_scroll_pans_xy_and_mouse_mode_scroll_zooms() {
        let cursor = egui::pos2(240., 210.);

        // Trackpad: two-finger scroll pans cleanly in both X and Y without changing zoom scale.
        let mut board = Board::default();
        board.scale = 500.;
        let ctx = egui::Context::default();
        run_board_frame(
            &ctx,
            &mut board,
            NavigationMode::Trackpad,
            vec![egui::Event::PointerMoved(cursor)],
            egui::Modifiers::NONE,
        );
        let center_before = board.center;
        run_board_frame(
            &ctx,
            &mut board,
            NavigationMode::Trackpad,
            vec![
                egui::Event::PointerMoved(cursor),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(25., -15.),
                    phase: egui::TouchPhase::Start,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(25., -15.),
                    phase: egui::TouchPhase::Move,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            egui::Modifiers::NONE,
        );
        assert_eq!(board.scale, 500.);
        assert!(board.center.x < center_before.x);
        assert!(board.center.y > center_before.y);

        // Mouse: plain scroll zooms toward cursor.
        let mut mouse_board = Board::default();
        mouse_board.scale = 500.;
        let ctx_m = egui::Context::default();
        let rect = run_board_frame(
            &ctx_m,
            &mut mouse_board,
            NavigationMode::Mouse,
            vec![egui::Event::PointerMoved(cursor)],
            egui::Modifiers::NONE,
        );
        let world_under_cursor = mouse_board.world(rect, cursor);
        run_board_frame(
            &ctx_m,
            &mut mouse_board,
            NavigationMode::Mouse,
            vec![
                egui::Event::PointerMoved(cursor),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(0., 30.),
                    phase: egui::TouchPhase::Start,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(0., 30.),
                    phase: egui::TouchPhase::Move,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            egui::Modifiers::NONE,
        );
        assert!(mouse_board.scale > 500.);
        assert!((mouse_board.world(rect, cursor) - world_under_cursor).length() < 1e-4);
    }

    #[test]
    fn pinch_and_cmd_or_ctrl_scroll_zoom_around_cursor_in_2d_and_3d() {
        let cursor = egui::pos2(260., 190.);

        // 2D pinch-to-zoom (`Event::Zoom`) in Trackpad mode stays anchored under cursor.
        let mut board = Board::default();
        board.scale = 400.;
        let ctx = egui::Context::default();
        let rect = run_board_frame(
            &ctx,
            &mut board,
            NavigationMode::Trackpad,
            vec![egui::Event::PointerMoved(cursor)],
            egui::Modifiers::NONE,
        );
        let world_anchor = board.world(rect, cursor);
        run_board_frame(
            &ctx,
            &mut board,
            NavigationMode::Trackpad,
            vec![egui::Event::PointerMoved(cursor), egui::Event::Zoom(1.25)],
            egui::Modifiers::NONE,
        );
        assert!((board.scale - 500.).abs() < 1e-2);
        assert!((board.world(rect, cursor) - world_anchor).length() < 1e-4);

        // 2D physical Ctrl + scroll (without COMMAND, i.e. macOS Ctrl+scroll).
        run_board_frame(
            &ctx,
            &mut board,
            NavigationMode::Trackpad,
            vec![
                egui::Event::PointerMoved(cursor),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(0., 40.),
                    phase: egui::TouchPhase::Start,
                    modifiers: egui::Modifiers::CTRL,
                },
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(0., 40.),
                    phase: egui::TouchPhase::Move,
                    modifiers: egui::Modifiers::CTRL,
                },
            ],
            egui::Modifiers::CTRL,
        );
        assert!(board.scale > 500.);

        // 3D pinch & Cmd+scroll zoom IN (camera distance shrinks).
        let mut cam = Camera::default();
        let start_dist = cam.distance;
        let ctx3 = egui::Context::default();
        let mut alt_orbit = false;
        run_camera_frame(
            &ctx3,
            &mut cam,
            NavigationMode::Trackpad,
            &mut alt_orbit,
            vec![egui::Event::PointerMoved(cursor)],
            egui::Modifiers::NONE,
        );
        run_camera_frame(
            &ctx3,
            &mut cam,
            NavigationMode::Trackpad,
            &mut alt_orbit,
            vec![egui::Event::PointerMoved(cursor), egui::Event::Zoom(1.25)],
            egui::Modifiers::NONE,
        );
        assert!(cam.distance < start_dist);
        let mid_dist = cam.distance;
        run_camera_frame(
            &ctx3,
            &mut cam,
            NavigationMode::Trackpad,
            &mut alt_orbit,
            vec![
                egui::Event::PointerMoved(cursor),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(0., 40.),
                    phase: egui::TouchPhase::Start,
                    modifiers: egui::Modifiers::COMMAND,
                },
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(0., 40.),
                    phase: egui::TouchPhase::Move,
                    modifiers: egui::Modifiers::COMMAND,
                },
            ],
            egui::Modifiers::COMMAND,
        );
        assert!(cam.distance < mid_dist);
    }

    #[test]
    fn trackpad_mode_3d_orbits_on_scroll_pans_on_shift_scroll_and_alt_drags() {
        let cursor = egui::pos2(250., 220.);
        let mut cam = Camera::default();
        let ctx = egui::Context::default();
        let mut alt_orbit = false;

        run_camera_frame(
            &ctx,
            &mut cam,
            NavigationMode::Trackpad,
            &mut alt_orbit,
            vec![egui::Event::PointerMoved(cursor)],
            egui::Modifiers::NONE,
        );

        // Two-finger scroll orbits in X & Y without panning target.
        let before_yaw = cam.yaw;
        let before_pitch = cam.pitch;
        let before_target = cam.target;
        run_camera_frame(
            &ctx,
            &mut cam,
            NavigationMode::Trackpad,
            &mut alt_orbit,
            vec![
                egui::Event::PointerMoved(cursor),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(15., 10.),
                    phase: egui::TouchPhase::Start,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(15., 10.),
                    phase: egui::TouchPhase::Move,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            egui::Modifiers::NONE,
        );
        assert_ne!(cam.yaw, before_yaw);
        assert_ne!(cam.pitch, before_pitch);
        assert_eq!(cam.target, before_target);

        // Shift + two-finger scroll pans BOTH X and Y (target changes along right & up).
        let yaw_after_orbit = cam.yaw;
        let pitch_after_orbit = cam.pitch;
        let target_before_pan = cam.target;
        run_camera_frame(
            &ctx,
            &mut cam,
            NavigationMode::Trackpad,
            &mut alt_orbit,
            vec![
                egui::Event::PointerMoved(cursor),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(20., 16.),
                    phase: egui::TouchPhase::Move,
                    modifiers: egui::Modifiers::SHIFT,
                },
            ],
            egui::Modifiers::SHIFT,
        );
        assert_eq!(cam.yaw, yaw_after_orbit);
        assert_eq!(cam.pitch, pitch_after_orbit);
        assert_ne!(cam.target.y, target_before_pan.y);
        assert!(
            (cam.target.x - target_before_pan.x).abs() > 1e-5
                || (cam.target.z - target_before_pan.z).abs() > 1e-5
        );

        // Option/Alt + left drag orbits cleanly.
        alt_orbit = true;
        let yaw_before_drag = cam.yaw;
        run_camera_frame(
            &ctx,
            &mut cam,
            NavigationMode::Trackpad,
            &mut alt_orbit,
            vec![
                egui::Event::PointerMoved(cursor),
                egui::Event::PointerButton {
                    pos: cursor,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::ALT,
                },
            ],
            egui::Modifiers::ALT,
        );
        run_camera_frame(
            &ctx,
            &mut cam,
            NavigationMode::Trackpad,
            &mut alt_orbit,
            vec![egui::Event::PointerMoved(cursor + Vec2::new(24., 12.))],
            egui::Modifiers::ALT,
        );
        assert_ne!(cam.yaw, yaw_before_drag);

        // Mouse mode keeps classic middle-drag pan, right-drag orbit, and wheel zoom.
        let mut cam_m = Camera::default();
        let mut alt_m = false;
        let ctx_m = egui::Context::default();
        run_camera_frame(
            &ctx_m,
            &mut cam_m,
            NavigationMode::Mouse,
            &mut alt_m,
            vec![egui::Event::PointerMoved(cursor)],
            egui::Modifiers::NONE,
        );
        let dist_before = cam_m.distance;
        run_camera_frame(
            &ctx_m,
            &mut cam_m,
            NavigationMode::Mouse,
            &mut alt_m,
            vec![
                egui::Event::PointerMoved(cursor),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(0., 35.),
                    phase: egui::TouchPhase::Start,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(0., 35.),
                    phase: egui::TouchPhase::Move,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            egui::Modifiers::NONE,
        );
        assert!(cam_m.distance < dist_before);
    }
}
