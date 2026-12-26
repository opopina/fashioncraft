//! Bidirectional paired geometry editing. No recursive propagation, no 3D pose
//! coupling, and no cached mesh indices in the relation.
use super::*;

pub(super) fn check_command(t: &GarmentTemplate, c: &Command) -> Result<(), String> {
    let linked = |id: &str| t.mirror_links.iter().any(|l| l.a == id || l.b == id);
    let blocked = match c {
        Command::LinkedMirror { panel, .. }
        | Command::SplitBoundary { panel, .. }
        | Command::CutAndExtend { panel, .. }
        | Command::RemovePoint { panel, .. }
        | Command::Mirror {
            panel,
            copy_side: None,
            ..
        } => linked(panel),
        Command::Boolean { a, b, .. } => linked(a) || linked(b),
        _ => false,
    };
    if blocked {
        Err("Unlink the mirrored pair before changing contour topology or flipping it independently".into())
    } else {
        Ok(())
    }
}

fn shape(p: &Panel) -> serde_json::Value {
    serde_json::json!([p.pattern, p.polygon, p.grain_degrees, p.pin_points])
}

/// How far, in its own old material frame, the partner's origin moves when `edited`'s did: the
/// mirror image of the step `normalize` put in `edited`'s placement. A flat partner keeps its
/// placement, but a wrapped one is bent round a line fixed in the world, so leaving its origin
/// would slide its cloth round that line, away from where the edited piece's went.
/// None when the edit did more to the placement than slide the piece in its own plane.
fn partner_origin_shift(old: &GarmentTemplate, edited: &Panel, axis: MirrorAxis) -> Option<DVec2> {
    let before = old.panels.iter().find(|p| p.id == edited.id)?;
    if before.placement.rotation_degrees != edited.placement.rotation_degrees {
        return None;
    }
    let step = before.placement.rotation().inverse()
        * (edited.placement.translation - before.placement.translation);
    if step.z.abs() > 1e-9 {
        return None;
    }
    let lo = DVec2::new(step.x, -step.y);
    let far = DVec2::new(
        before.pattern.width - edited.pattern.width,
        before.pattern.height - edited.pattern.height,
    ) - lo;
    Some(match axis {
        MirrorAxis::X => DVec2::new(far.x, lo.y),
        MirrorAxis::Y => DVec2::new(lo.x, far.y),
    })
}

pub(super) fn synchronize(old: &GarmentTemplate, t: &mut GarmentTemplate) -> Result<(), String> {
    // Removing a piece or replacing the garment also removes its relationship.
    t.mirror_links
        .retain(|l| t.panels.iter().any(|p| p.id == l.a) && t.panels.iter().any(|p| p.id == l.b));
    for link in t.mirror_links.clone() {
        if !old
            .mirror_links
            .iter()
            .any(|l| l.a == link.a && l.b == link.b)
        {
            continue;
        }
        let a = t
            .panels
            .iter()
            .position(|p| p.id == link.a)
            .ok_or("Missing linked panel")?;
        let b = t
            .panels
            .iter()
            .position(|p| p.id == link.b)
            .ok_or("Missing linked panel")?;
        let changed = |i: usize| {
            old.panels
                .iter()
                .find(|p| p.id == t.panels[i].id)
                .is_some_and(|p| shape(p) != shape(&t.panels[i]))
        };
        let (from, to) = match (changed(a), changed(b)) {
            (false, false) => continue,
            (true, false) => (a, b),
            (false, true) => (b, a),
            (true, true) => return Err("Edit one member of a mirrored pair at a time".into()),
        };
        let source = t.panels[from].clone();
        let mut polygon = source.polygon.clone().ok_or("Linked polygon missing")?;
        crate::garment::shapes::mirror(
            &mut polygon,
            link.axis,
            DVec2::new(source.pattern.width, source.pattern.height),
        );
        let shift = partner_origin_shift(old, &source, link.axis);
        let wrapped = t.panel_wraps.contains_key(&t.panels[to].id);
        let target = &mut t.panels[to];
        if let Some(shift) = shift.filter(|_| wrapped) {
            target.placement.translation = target
                .placement
                .transform(DVec3::new(shift.x, -shift.y, 0.));
        }
        target.pattern = source.pattern;
        target.polygon = Some(polygon);
        target.grain_degrees = match link.axis {
            MirrorAxis::X => 180. - source.grain_degrees,
            MirrorAxis::Y => -source.grain_degrees,
        }
        .rem_euclid(180.);
        target.pin_points = source
            .pin_points
            .into_iter()
            .map(|p| match link.axis {
                MirrorAxis::X => DVec2::new(target.pattern.width - p.x, p.y),
                MirrorAxis::Y => DVec2::new(p.x, target.pattern.height - p.y),
            })
            .collect();
        // IDs, boundary directions, fabric, board layout and arrangement remain
        // those of the existing target (a wrapped one's origin followed above, so its
        // cloth stays about its wrap). Its contour was mirrored on creation;
        // reflecting every later edit keeps that orientation, so seam ranges
        // must NOT be flipped again on each edit. Compile validates all seams.
    }
    Ok(())
}
