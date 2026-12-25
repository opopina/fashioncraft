//! MF geometry primitives and their byte layouts (DataKind 26–36).
//!
//! Coordinates are fixed-point: an integral in-range coordinate is stored as `int32 = v*100000`,
//! otherwise as an `f64`. A per-coordinate selector byte chooses. See `docs/patternmagic/pd2-format.md`.

pub const SCALE: f64 = 100000.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct Point3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct Size {
    pub w: f64,
    pub h: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}

/// One boundary segment, as PatternMagic stores it (MFAbstractPath, kind 31).
#[derive(Debug, Clone)]
pub enum Path {
    Line { start: Point, end: Point },
    /// start/sweep angles in radians, plus the arc's circle.
    Arc { start_rad: f64, sweep_rad: f64, center: Point, radius: f64 },
    /// Cubic Bézier: start → control → control → end.
    Curve { start: Point, start_ctrl: Point, end_ctrl: Point, end: Point },
}

/// A cursor over raw geometry bytes.
pub struct GCur<'a> {
    pub b: &'a [u8],
    pub p: usize,
}

impl<'a> GCur<'a> {
    pub fn new(b: &'a [u8]) -> Self {
        GCur { b, p: 0 }
    }
    pub fn remaining(&self) -> usize {
        self.b.len().saturating_sub(self.p)
    }
    pub fn u8(&mut self) -> Option<u8> {
        let v = *self.b.get(self.p)?;
        self.p += 1;
        Some(v)
    }
    pub fn u16(&mut self) -> Option<u16> {
        let s = self.take(2)?;
        Some(u16::from_le_bytes([s[0], s[1]]))
    }
    pub fn i16(&mut self) -> Option<i16> {
        let s = self.take(2)?;
        Some(i16::from_le_bytes([s[0], s[1]]))
    }
    fn i32(&mut self) -> Option<i32> {
        let s = self.take(4)?;
        Some(i32::from_le_bytes(s.try_into().ok()?))
    }
    pub fn f64(&mut self) -> Option<f64> {
        let s = self.take(8)?;
        Some(f64::from_le_bytes(s.try_into().ok()?))
    }
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.p + n > self.b.len() {
            return None;
        }
        let s = &self.b[self.p..self.p + n];
        self.p += n;
        Some(s)
    }

    /// Decode one fixed-point scalar given its selector bit (false=int32/scale, true=f64).
    fn scalar(&mut self, is_f64: bool) -> Option<f64> {
        if is_f64 {
            self.f64()
        } else {
            Some(int_to_coord(self.i32()?))
        }
    }

    /// MFPoint / MFSize / MFVector: `[flag:u8][a][b]`, flag 0/1/2/3 selects int32|f64 per coord.
    pub fn point(&mut self) -> Option<Point> {
        let flag = self.u8()?;
        let x = self.scalar(flag == 2 || flag == 3)?;
        let y = self.scalar(flag == 1 || flag == 3)?;
        Some(Point { x, y })
    }
    pub fn size(&mut self) -> Option<Size> {
        let p = self.point()?;
        Some(Size { w: p.x, h: p.y })
    }
    pub fn rect(&mut self) -> Option<Rect> {
        Some(Rect { origin: self.point()?, size: self.size()? })
    }
    /// A single flag-tagged scalar (flag 0 = int32/scaled, else f64). Used for e.g. MFRectR angle.
    pub fn tagged_scalar(&mut self) -> Option<f64> {
        let flag = self.u8()?;
        self.scalar(flag != 0)
    }

    /// MFAbstractPath (kind 31): `[PathType:i16]` then line/arc/curve.
    pub fn path(&mut self) -> Option<Path> {
        match self.i16()? {
            1 => Some(Path::Line { start: self.point()?, end: self.point()? }),
            2 => {
                let start_rad = self.f64()?;
                let sweep_rad = self.f64()?;
                let center = self.point()?;
                let radius = self.f64()?;
                Some(Path::Arc { start_rad, sweep_rad, center, radius })
            }
            3 => Some(Path::Curve {
                start: self.point()?,
                start_ctrl: self.point()?,
                end_ctrl: self.point()?,
                end: self.point()?,
            }),
            _ => None,
        }
    }

    /// MF3DPoint / MF3DVector: `[flag:u8]` bitmask (bit i set = coord i is f64) then three scalars.
    pub fn point3(&mut self) -> Option<Point3> {
        let flag = self.u8()?;
        let x = self.scalar(flag & 1 != 0)?;
        let y = self.scalar(flag & 2 != 0)?;
        let z = self.scalar(flag & 4 != 0)?;
        Some(Point3 { x, y, z })
    }
}

/// Decode a scaled int32 coordinate: `v/100000`, with the two sentinels mapping to infinities.
pub fn int_to_coord(i: i32) -> f64 {
    match i {
        i32::MIN => f64::NEG_INFINITY,
        i32::MAX => f64::INFINITY,
        _ => i as f64 / SCALE,
    }
}
