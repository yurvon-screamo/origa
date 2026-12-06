//! Ungated compatibility probe for the delivered grammar precompute blob.
//!
//! `grammar_precompute_readings.rs` pins the corpus version and skips during
//! the deploy window. This test deliberately has no pin gate: both the old
//! and the new corpus bytes must decode with the same production decoder.

use origa::corpus::cdn_dir;
use origa::dictionary::cdn_blob::SCHEMA_VERSION;
use origa::dictionary::precompute_blob::access_precompute_deflated;
use std::fs;

#[test]
fn delivered_grammar_precompute_decodes_without_a_pin_gate() {
    let path = cdn_dir().join("grammar/grammar_precompute_v3.rkyv");
    let Ok(bytes) = fs::read(&path) else {
        eprintln!("[skip] corpus not found at {}", path.display());
        return;
    };

    let (view, header) = access_precompute_deflated(&bytes)
        .unwrap_or_else(|error| panic!("{}: decode: {error:?}", path.display()));
    assert_eq!(header.schema_version, SCHEMA_VERSION);
    assert!(!view.entries.is_empty());
}
