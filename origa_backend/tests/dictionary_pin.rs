#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests: expect() is the assertion language here
//! The pin gate: a corpus whose manifest or bytes disagree with the
//! client pins refuses to load. Skips without a local corpus.
// integration tests: expect() is the assertion language here
use origa_backend::dictionary::{DictionaryError, Source, load};

fn corpus() -> Option<Source> {
    let dir = std::env::var("ORIGA_CDN_DIR")
        .ok()
        .filter(|v| !v.is_empty())
        .or_else(|| {
            let home = std::env::var("HOME").ok()?;
            let candidate = std::path::Path::new(&home).join("origa-cdn");
            candidate
                .join("manifest.json")
                .exists()
                .then(|| candidate.to_string_lossy().into_owned())
        })?;
    Some(Source::Dir(std::path::PathBuf::from(dir)))
}

#[tokio::test]
async fn pinned_corpus_loads() {
    let Some(source) = corpus() else {
        eprintln!("[skip] local corpus not found");
        return;
    };
    load(&source).await.expect("pinned corpus loads");
}

#[tokio::test]
async fn tampered_manifest_is_refused() {
    let Some(Source::Dir(root)) = corpus() else {
        eprintln!("[skip] local corpus not found");
        return;
    };
    let scratch = std::env::temp_dir().join("origa-pin-test");
    let _ = std::fs::remove_dir_all(&scratch);
    std::fs::create_dir_all(&scratch).expect("scratch");
    let manifest = std::fs::read_to_string(root.join("manifest.json")).expect("manifest");
    let tampered = manifest.replace(
        "\"grammar/grammar_v3.json\": \"",
        "\"grammar/grammar_v3.json\": \"0000",
    );
    assert_ne!(tampered, manifest);
    std::fs::write(scratch.join("manifest.json"), tampered).expect("write manifest");
    let error = load(&Source::Dir(scratch.clone()))
        .await
        .expect_err("pin mismatch");
    assert!(
        matches!(error, DictionaryError::PinMismatch { .. }),
        "expected a pin mismatch, got: {error}"
    );
    let _ = std::fs::remove_dir_all(&scratch);
}
