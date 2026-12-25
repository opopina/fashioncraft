//! Boundary-geometry block parsers for PatternMagic pieces.
//!
//! A piece's outline lives in `SegmentPath`/`Polygon` child graphics, whose segments are Line,
//! Curve and Arc graphics. Each stores its coordinates in a self-delimiting byte block whose layout
//! is documented in `docs/patternmagic/pd2-format.md` (§3 of the schema). These parsers decode those
//! blocks; the surrounding structural traversal (headers, reflection blocks, dispatch) is layered on
//! top once the full piece-to-layer path is wired.

use crate::geom::{GCur, Point};

/// One boundary segment of a piece.
#[derive(Debug, Clone, PartialEq)]
pub enum Segment {
    Line { start: Point, end: Point },
    /// Cubic Bézier: start → startCtrl → endCtrl → end.
    Curve { start: Point, start_ctrl: Point, end_ctrl: Point, end: Point },
    /// Arc as the Arc *graphic* stores it: center, radius, start/sweep in **degrees**, direction.
    Arc { center: Point, radius: f64, start_deg: f64, sweep_deg: f64, clockwise: bool },
}

/// Parse a `Line` graphic's `ConvertFromBinary` block: two tagged MFPoints (start, end).
pub fn parse_line_block(block: &[u8]) -> Option<Segment> {
    let mut g = GCur::new(block);
    Some(Segment::Line { start: g.point()?, end: g.point()? })
}

/// Parse an `Arc` graphic's `ConvertFromBinary` block:
/// MFPoint center, f64 radius, f64 startAngle(deg), f64 sweepAngle(deg), bool clockwise.
pub fn parse_arc_block(block: &[u8]) -> Option<Segment> {
    let mut g = GCur::new(block);
    let center = g.point()?;
    let radius = g.f64()?;
    let start_deg = g.f64()?;
    let sweep_deg = g.f64()?;
    let clockwise = g.u8()? == 0; // original: Clockwise = flag ? 0 : 1 (so byte 0 => clockwise)
    Some(Segment::Arc { center, radius, start_deg, sweep_deg, clockwise })
}

/// Parse a `SegmentPath` Curve control-point block: `[u16 count][count × tagged MFPoint]`, then
/// build cubic Bézier curves with a stride of 3 (each curve shares its end point with the next's
/// start): curve_i = pts[3i], pts[3i+1], pts[3i+2], pts[3i+3].
pub fn parse_curve_ctrlpts(block: &[u8]) -> Option<Vec<Segment>> {
    let mut g = GCur::new(block);
    // The block carries two u16 length prefixes: `num4` (SegmentPath's loop bound) then the
    // MFPoint[]'s own element count (written by GetBytes(MFPoint[])). The control points follow.
    let _num4 = g.u16()?;
    let count = g.u16()? as usize;
    let mut pts = Vec::with_capacity(count);
    // Best effort: capture the control points that decode cleanly rather than discarding the whole
    // curve run if one point is malformed. The segment-path walker derives the member count from
    // `num4` independently, so a short read here never desyncs the record stream.
    for _ in 0..count {
        match g.point() {
            Some(p) => pts.push(p),
            None => break,
        }
    }
    Some(curves_from_ctrlpts(&pts))
}

/// Build Bézier segments from a shared control-point list (stride 3).
pub fn curves_from_ctrlpts(pts: &[Point]) -> Vec<Segment> {
    let mut out = Vec::new();
    let mut k = 0;
    while k + 3 < pts.len() {
        out.push(Segment::Curve {
            start: pts[k],
            start_ctrl: pts[k + 1],
            end_ctrl: pts[k + 2],
            end: pts[k + 3],
        });
        k += 3;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    // Encode an MFPoint with tag 3 (both coordinates as f64) for test fixtures.
    fn mfpoint_f64(x: f64, y: f64) -> Vec<u8> {
        let mut v = vec![3u8];
        v.extend_from_slice(&x.to_le_bytes());
        v.extend_from_slice(&y.to_le_bytes());
        v
    }
    // Encode an MFPoint with tag 0 (both coordinates as scaled int32).
    fn mfpoint_i32(x: f64, y: f64) -> Vec<u8> {
        let mut v = vec![0u8];
        v.extend_from_slice(&((x * 100000.0).round() as i32).to_le_bytes());
        v.extend_from_slice(&((y * 100000.0).round() as i32).to_le_bytes());
        v
    }

    #[test]
    fn line_block_roundtrips_both_tags() {
        let mut b = mfpoint_f64(1.5, -2.25);
        b.extend(mfpoint_i32(10.0, 20.0)); // integral -> int32 path exercises the x100000 scale
        let seg = parse_line_block(&b).unwrap();
        assert_eq!(
            seg,
            Segment::Line {
                start: Point { x: 1.5, y: -2.25 },
                end: Point { x: 10.0, y: 20.0 },
            }
        );
    }

    #[test]
    fn arc_block_parses_degrees_and_direction() {
        let mut b = mfpoint_f64(5.0, 5.0);
        b.extend_from_slice(&3.0f64.to_le_bytes()); // radius
        b.extend_from_slice(&0.0f64.to_le_bytes()); // start deg
        b.extend_from_slice(&90.0f64.to_le_bytes()); // sweep deg
        b.push(0); // clockwise
        match parse_arc_block(&b).unwrap() {
            Segment::Arc { center, radius, start_deg, sweep_deg, clockwise } => {
                assert_eq!(center, Point { x: 5.0, y: 5.0 });
                assert_eq!(radius, 3.0);
                assert_eq!(start_deg, 0.0);
                assert_eq!(sweep_deg, 90.0);
                assert!(clockwise);
            }
            _ => panic!("expected Arc"),
        }
    }

    #[test]
    fn curve_stride_builds_one_curve_per_three_points() {
        // 4 points -> 1 curve; 7 points -> 2 curves (overlapping end/start).
        let pts: Vec<Point> = (0..7).map(|i| Point { x: i as f64, y: 0.0 }).collect();
        let curves = curves_from_ctrlpts(&pts);
        assert_eq!(curves.len(), 2);
        assert_eq!(
            curves[0],
            Segment::Curve {
                start: Point { x: 0.0, y: 0.0 },
                start_ctrl: Point { x: 1.0, y: 0.0 },
                end_ctrl: Point { x: 2.0, y: 0.0 },
                end: Point { x: 3.0, y: 0.0 },
            }
        );
        assert_eq!(curves[1].clone(), Segment::Curve {
            start: Point { x: 3.0, y: 0.0 },
            start_ctrl: Point { x: 4.0, y: 0.0 },
            end_ctrl: Point { x: 5.0, y: 0.0 },
            end: Point { x: 6.0, y: 0.0 },
        });
    }

    #[test]
    fn curve_block_parses_count_prefixed_points() {
        // Two u16 prefixes (num4, then the MFPoint[] element count) precede the control points.
        let mut b = (4u16).to_le_bytes().to_vec(); // num4
        b.extend((4u16).to_le_bytes()); // MFPoint[] count
        for i in 0..4 {
            b.extend(mfpoint_f64(i as f64, (i * i) as f64));
        }
        let curves = parse_curve_ctrlpts(&b).unwrap();
        assert_eq!(curves.len(), 1);
    }
}
