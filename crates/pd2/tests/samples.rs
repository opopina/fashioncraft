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
