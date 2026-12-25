//! Extract and summarise the pieces in a `.pd2` file via the structural walker.
use pd2::piece::Segment;
use pd2::walk::Walker;
use pd2::Pd2File;

fn main() {
    let mut args = std::env::args().skip(1);
    let path = match args.next() {
        Some(p) => p,
        None => {
            eprintln!("usage: pd2pieces <file.pd2> [-v]");
            std::process::exit(2);
        }
    };
    let verbose = args.any(|a| a == "-v");

    let f = Pd2File::open(&path).unwrap_or_else(|e| {
        eprintln!("error: {e}");
        std::process::exit(1);
    });
    println!("doc={:?} version={}", f.document_name, f.version);

    let mut w = Walker::new(&f);
    w.verbose = verbose;
    match w.pieces() {
        Ok(pieces) => {
            println!("pieces: {} (walk ended at @{}, {} bytes remaining)", pieces.len(), w.pos(), w.remaining());
            for (i, p) in pieces.iter().enumerate() {
                let (lines, curves, arcs) = p.boundary.iter().fold((0, 0, 0), |(l, c, a), s| match s {
                    Segment::Line { .. } => (l + 1, c, a),
                    Segment::Curve { .. } => (l, c + 1, a),
                    Segment::Arc { .. } => (l, c, a + 1),
                });
                let bbox = bbox(&p.boundary);
                println!(
                    "  [{i}] kind={} segments={} (L{lines} C{curves} A{arcs}) notches={} bbox={bbox}",
                    p.kind,
                    p.boundary.len(),
                    p.notches.len(),
                );
            }
        }
        Err(e) => {
            // Show how far the walk got before diverging — useful while wiring the traversal.
            let last = w.trace.last().cloned().unwrap_or_default();
            eprintln!("walk stopped at @{}: {e}\n  last step: {last}", w.pos());
            std::process::exit(1);
        }
    }
}

fn bbox(segs: &[Segment]) -> String {
    let (mut minx, mut miny, mut maxx, mut maxy) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    let mut push = |p: &pd2::geom::Point| {
        if p.x.is_finite() && p.y.is_finite() {
            minx = minx.min(p.x);
            miny = miny.min(p.y);
            maxx = maxx.max(p.x);
            maxy = maxy.max(p.y);
        }
    };
    for s in segs {
        match s {
            Segment::Line { start, end } => {
                push(start);
                push(end);
            }
            Segment::Curve { start, start_ctrl, end_ctrl, end } => {
                push(start);
                push(start_ctrl);
                push(end_ctrl);
                push(end);
            }
            Segment::Arc { center, .. } => push(center),
        }
    }
    if minx > maxx {
        "∅".into()
    } else {
        format!("[{minx:.2},{miny:.2} .. {maxx:.2},{maxy:.2}]")
    }
}
