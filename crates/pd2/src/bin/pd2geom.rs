//! Diagnostic: scan a `.pd2` payload for boundary-geometry blocks and report the coordinate extent.
//!
//! This walks the record stream and, for each byte block, tests whether it is exactly a Line block
//! (two MFPoints that consume the whole block). It is a validation aid — it confirms the geometry
//! parsers work on real bytes and shows the garment's coordinate range — not the structural decoder
//! (which attributes segments to specific pieces).
use pd2::geom::GCur;
use pd2::piece::Segment;
use pd2::{Pd2File, Value};

fn main() {
    let Some(path) = std::env::args().nth(1) else {
        eprintln!("usage: pd2geom <file.pd2>");
        std::process::exit(2);
    };
    let f = Pd2File::open(&path).unwrap_or_else(|e| {
        eprintln!("error: {e}");
        std::process::exit(1);
    });
    println!("doc={:?} version={} payload={}B", f.document_name, f.version, f.payload.len());

    let mut r = f.records();
    let mut lines = 0usize;
    let (mut minx, mut miny, mut maxx, mut maxy) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    let mut samples = Vec::new();

    while !r.at_end() {
        let Ok(v) = r.read() else { break };
        if let Value::Bytes(b) = v {
            // A Line block is exactly two tagged MFPoints with nothing left over.
            let mut g = GCur::new(&b);
            if let (Some(a), Some(c)) = (g.point(), g.point()) {
                if g.remaining() == 0 && a.x.is_finite() && a.y.is_finite() && c.x.is_finite() && c.y.is_finite() {
                    lines += 1;
                    for p in [a, c] {
                        minx = minx.min(p.x);
                        miny = miny.min(p.y);
                        maxx = maxx.max(p.x);
                        maxy = maxy.max(p.y);
                    }
                    if samples.len() < 6 {
                        samples.push(Segment::Line { start: a, end: c });
                    }
                }
            }
        }
    }

    println!("line-shaped blocks: {lines}");
    if lines > 0 {
        println!("coordinate extent: x [{minx:.3} .. {maxx:.3}]  y [{miny:.3} .. {maxy:.3}]  (model units)");
        println!("samples:");
        for s in &samples {
            if let Segment::Line { start, end } = s {
                println!("  ({:.3},{:.3}) -> ({:.3},{:.3})", start.x, start.y, end.x, end.y);
            }
        }
    }
}
