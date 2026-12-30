//! Ungated compatibility probe for the delivered grammar precompute blob.
//!
//! `grammar_precompute_readings.rs` pins the corpus version and skips during
//! the deploy window. This test deliberately has no pin gate: both the old
//! and the new corpus bytes must decode with the same production decoder.

// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
use origa::corpus::{cdn_dir, corpus_available};
use origa::dictionary::cdn_blob::SCHEMA_VERSION;
use origa::dictionary::precompute_blob::access_precompute_deflated;
use std::fs;

#[test]
fn delivered_grammar_precompute_decodes_without_a_pin_gate() {
    let path = cdn_dir().join("grammar/grammar_precompute_v3.rkyv");
    if !corpus_available("delivered grammar precompute decode probe", &path) {
        return;
    }
    let bytes = fs::read(&path).unwrap_or_else(|error| panic!("{}: read: {error}", path.display()));

    let (view, header) = access_precompute_deflated(&bytes)
        .unwrap_or_else(|error| panic!("{}: decode: {error:?}", path.display()));
    assert_eq!(header.schema_version, SCHEMA_VERSION);
    assert!(!view.entries.is_empty());
}
