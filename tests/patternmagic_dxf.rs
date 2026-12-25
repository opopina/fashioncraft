//! PatternMagic II / CREACOMPO interoperability: their DXF-AAMA export imports into FashionCraft.
//!
//! The sample files are third-party pattern exports kept outside the repo. Point `PM_DXF_SAMPLES`
//! at the directory holding them to run; the tests skip cleanly when it is unset or a file is
//! missing.
//!
//!   PM_DXF_SAMPLES=/path/to/_assets/patterns cargo test --no-default-features --test patternmagic_dxf

use fashioncraft::garment::dxf_aama::{self, ReadOptions};

fn read(name: &str) -> Option<dxf_aama::PatternFile> {
    let dir = std::env::var("PM_DXF_SAMPLES").ok()?;
    let path = std::path::Path::new(&dir).join(name);
    if !path.exists() {
        eprintln!("skip: {} not found", path.display());
        return None;
    }
    let text = dxf_aama::load(&path).expect("load sample");
    Some(dxf_aama::read(&text, ReadOptions::default()).expect("read sample"))
}

#[test]
fn imports_creacompo_jacket_dxf() {
    let Some(p) = read("PMGR__ACS-Jacket.dxf") else { return };
    // The CREACOMPO jacket has 21 pieces; every one must import with a boundary.
    assert_eq!(p.pieces.len(), 21, "jacket piece count");
    assert!(
        p.pieces.iter().all(|pc| !pc.cut.points.is_empty()),
        "every jacket piece has a boundary"
    );
}

#[test]
fn imports_creacompo_onepiece_aam() {
    let Some(p) = read("PMGR__ACS-OnePiece.aam") else { return };
    // The .aam extension is DXF-AAMA text; it carries 10 pieces.
    assert_eq!(p.pieces.len(), 10, "one-piece dress piece count");
    assert!(p.pieces.iter().all(|pc| !pc.cut.points.is_empty()));
}
