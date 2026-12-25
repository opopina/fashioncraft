//! Regression tests against real `.pd2` samples.
//!
//! These require sample files that are not committed (they are third-party pattern files kept
//! outside the repo). Point `PD2_SAMPLES` at the directory holding them to run; the tests skip
//! cleanly when it is unset or a file is missing.
//!
//!   PD2_SAMPLES=/path/to/_assets/patterns cargo test -p pd2 --test samples -- --nocapture

use pd2::Pd2File;

fn sample(name: &str) -> Option<Pd2File> {
    let dir = std::env::var("PD2_SAMPLES").ok()?;
    let path = std::path::Path::new(&dir).join(name);
    if !path.exists() {
        eprintln!("skip: {} not found", path.display());
        return None;
    }
    Some(Pd2File::open(&path).expect("sample should parse"))
}

/// Walk the whole payload and return how many records parsed and how many bytes were left over.
fn walk(f: &Pd2File) -> (usize, usize) {
    let mut r = f.records();
    let mut n = 0;
    while !r.at_end() {
        if r.read().is_err() {
            break;
        }
        n += 1;
    }
    (n, r.remaining())
}

#[test]
fn decodes_header_metadata_across_versions() {
    let cases = [
        ("PMGR__ACS-Model.pd2", "1.00", "ACS-Model"),
        ("PMGR__ACS-Blouse(GR).pd2", "5.00", "ACS-Blouse(GR)"),
        (
            "CAD.PMModel__88b9e5a8-5d8d-4465-868e-89ade3fb9579.pd2",
            "8.00",
            "Untitled",
        ),
    ];
    for (name, ver, doc) in cases {
        let Some(f) = sample(name) else { continue };
        assert_eq!(f.version, ver, "{name} version");
        assert_eq!(f.document_name, doc, "{name} document name");
    }
}

#[test]
fn whole_payload_is_a_clean_record_stream() {
    // The entire decompressed payload must parse as self-delimiting records with nothing left over.
    for name in [
        "PMGR__ACS-Model.pd2",
        "PMGR__ACS-Blouse(GR).pd2",
        "CAD.PMModel__88b9e5a8-5d8d-4465-868e-89ade3fb9579.pd2",
    ] {
        let Some(f) = sample(name) else { continue };
        let (records, leftover) = walk(&f);
        assert_eq!(leftover, 0, "{name}: {records} records, {leftover} bytes left");
        assert!(records > 0, "{name}: no records");
    }
}

#[test]
fn summary_counts_are_consistent() {
    let Some(f) = sample("PMGR__ACS-Blouse(GR).pd2") else { return };
    let s = pd2::model::Summary::parse(&f).expect("summary");
    assert_eq!(s.layer_count, 1);
    assert_eq!(s.parts_count, 5);
    assert_eq!(s.document_name, "ACS-Blouse(GR)");
}

#[test]
fn native_walker_extracts_blouse_pieces() {
    // End-to-end structural extraction: the walker follows the document the way ReadFromBuffer does,
    // reaching every pattern piece's boundary geometry. The graded blouse has five PMParts; each
    // must carry a non-empty boundary, and the walk must consume the document exactly the way the
    // original reader does (which stops at the simulation-result table, leaving a small fixed tail).
    let Some(f) = sample("PMGR__ACS-Blouse(GR).pd2") else { return };
    let mut w = pd2::walk::Walker::new(&f);
    let pieces = w.pieces().expect("walk to the pieces");
    assert_eq!(pieces.len(), 5, "blouse piece count");
    assert!(
        pieces.iter().all(|p| !p.boundary.is_empty()),
        "every piece has boundary segments"
    );
    // Total boundary segments across the five pieces (regression anchor for the geometry decode).
    let segs: usize = pieces.iter().map(|p| p.boundary.len()).sum();
    assert!(segs >= 100, "expected a rich boundary decode, got {segs} segments");
    // The walk matches ReadFromBuffer, which halts right after the (empty) simulation-result table.
    assert!(w.remaining() <= 8, "walk consumed the document: {} bytes left", w.remaining());
}
