use super::base_bundle::get_base_bundle_resources;
use super::legacy_cleanup::legacy_cleanup_pairs;
use super::phrase_bundles::{load_bundle_chunks_via, phrase_bundle_chunks_with_expectation};
use super::phrase_bundles::{phrase_bundle_blob_path, phrase_bundle_json_path};
use super::*;
use crate::loaders::data_loader::VOCABULARY_CHUNK_PATHS;
use origa::dictionary::cdn_blob::{self, guard_matches, split_blob};
use origa::dictionary::precompute_blob::inflate_blob;
use origa::domain::OrigaError;
use origa::traits::CdnProvider;

#[test]
fn base_bundle_includes_dictionaries() {
    let resources = get_base_bundle_resources();

    assert!(resources.contains(&"dictionaries/sudachidict-20260723/char_def.bin".to_string()));
    assert!(resources.contains(&"dictionaries/sudachidict-20260723/matrix.mtx".to_string()));
    assert!(resources.contains(&"dictionaries/sudachidict-20260723/dict.trie".to_string()));
    assert!(resources.contains(&"dictionaries/sudachidict-20260723/dict.valsidx".to_string()));
    assert!(resources.contains(&"dictionaries/JmdictFurigana.txt".to_string()));
    assert!(resources.contains(&"dictionary/vocabulary.rkyv".to_string()));
    assert!(resources.contains(&"dictionary/kanji.rkyv".to_string()));
    assert!(resources.contains(&"dictionary/kanji_components.rkyv".to_string()));
    assert!(resources.contains(&"grammar/grammar_v3.rkyv".to_string()));
    assert!(resources.contains(&"phrases/phrase_index.v3.rkyv".to_string()));
    assert!(resources.contains(&"pitch/index.rkyv".to_string()));
    assert!(resources.contains(&"well_known_set/jlpt_n5.json".to_string()));
}

#[test]
fn base_bundle_rides_blobs_instead_of_raw_json_for_every_converted_family() {
    // uwuwu #1484: dictionary chunks, grammar, kanji, components and
    // pitch precache their deflated blobs — the raw JSON files never
    // ride the precache pass (detector-invisible wire format, the
    // JSON sources stay on CDN as fallback + released-client source).
    let resources = get_base_bundle_resources();

    assert!(resources.contains(&"dictionary/vocabulary.rkyv".to_string()));
    assert!(!resources.contains(&"dictionary/kanji.json".to_string()));
    assert!(!resources.contains(&"dictionary/kanji_components.json".to_string()));
    assert!(!resources.contains(&"grammar/grammar_v3.json".to_string()));
    assert!(!resources.contains(&"pitch/index.json".to_string()));
    for chunk in VOCABULARY_CHUNK_PATHS {
        assert!(
            !resources.contains(&chunk.to_string()),
            "chunk {chunk} must not ride the precache pass"
        );
    }
}

#[test]
fn base_bundle_includes_phrase_data_bundles() {
    let resources = get_base_bundle_resources();
    for i in 0..PHRASE_BUNDLE_COUNT {
        assert!(
            resources.contains(&format!("phrases/data_bundle_{}.v3.rkyv", i)),
            "Missing phrases/data_bundle_{}.v3.rkyv",
            i
        );
    }
}

#[test]
fn base_bundle_includes_phrase_blob_paths_instead_of_raw_json() {
    let resources = get_base_bundle_resources();

    assert!(resources.contains(&"phrases/phrase_index.v3.rkyv".to_string()));
    for i in 0..PHRASE_BUNDLE_COUNT {
        assert!(
            resources.contains(&format!("phrases/data_bundle_{}.v3.rkyv", i)),
            "Missing phrases/data_bundle_{}.v3.rkyv",
            i
        );
    }
    // Raw JSON phrase files never ride the precache pass — their
    // blob replacements are the only wire format (uwuwu #1451).
    assert!(!resources.contains(&"phrases/phrase_index.json".to_string()));
    assert!(
        !resources
            .iter()
            .any(|r| r.starts_with("phrases/data_bundle_") && r.ends_with(".json"))
    );
}

#[test]
fn base_bundle_does_not_include_individual_phrase_chunks() {
    // Individual phrase data files should NOT be in the base bundle
    // anymore — they're replaced by data_bundle blobs
    let resources = get_base_bundle_resources();
    assert!(!resources.iter().any(|r| r.starts_with("phrases/data/p")));
}

#[test]
fn legacy_cleanup_pairs_cover_every_removed_key() {
    // The cleanup contract: a legacy JSON key is removed only when its
    // blob replacement is cached — every removable key must have a named
    // replacement, and no pair may point at a non-legacy key.
    let pairs = legacy_cleanup_pairs();
    let mut expected: Vec<(String, String)> = vec![(
        "phrases/phrase_index.json".to_string(),
        "phrases/phrase_index.v3.rkyv".to_string(),
    )];
    for idx in 0..PHRASE_BUNDLE_COUNT {
        expected.push((phrase_bundle_json_path(idx), phrase_bundle_blob_path(idx)));
    }
    for chunk in VOCABULARY_CHUNK_PATHS {
        expected.push((chunk.to_string(), "dictionary/vocabulary.rkyv".to_string()));
    }
    expected.push((
        "dictionary/kanji.json".to_string(),
        "dictionary/kanji.rkyv".to_string(),
    ));
    expected.push((
        "dictionary/kanji_components.json".to_string(),
        "dictionary/kanji_components.rkyv".to_string(),
    ));
    for retired in ["dictionary/radicals.json", "dictionary/kanji_ids.json"] {
        expected.push((
            retired.to_string(),
            "dictionary/kanji_components.rkyv".to_string(),
        ));
    }
    expected.push((
        "grammar/grammar_v3.json".to_string(),
        "grammar/grammar_v3.rkyv".to_string(),
    ));
    expected.push((
        "pitch/index.json".to_string(),
        "pitch/index.rkyv".to_string(),
    ));

    assert_eq!(pairs, expected);
    // Every stale key is a JSON path — blobs are never cleanup targets.
    for (path, _) in &pairs {
        assert!(
            path.ends_with(".json"),
            "cleanup target must be JSON: {path}"
        );
    }
}

/// Recording mock: serves canned bytes/text per path and tracks which
/// paths were requested (external CDN boundary — a mock is appropriate;
/// the same pattern as the phrase_loader tests next door).
struct MockCdn {
    responses: std::cell::RefCell<Vec<(String, MockResponse)>>,
    requested: std::cell::RefCell<Vec<String>>,
}

enum MockResponse {
    Bytes(Vec<u8>),
    Text(String),
}

impl MockCdn {
    fn with_blob_and_json(blob: Option<Vec<u8>>, json: &str) -> Self {
        let mut responses = Vec::new();
        if let Some(bytes) = blob {
            responses.push((phrase_bundle_blob_path(0), MockResponse::Bytes(bytes)));
        }
        responses.push((
            phrase_bundle_json_path(0),
            MockResponse::Text(json.to_string()),
        ));
        Self {
            responses: std::cell::RefCell::new(responses),
            requested: std::cell::RefCell::new(Vec::new()),
        }
    }

    fn requested_paths(&self) -> Vec<String> {
        self.requested.borrow().clone()
    }

    fn find(&self, path: &str) -> Option<MockResponse> {
        self.responses
            .borrow()
            .iter()
            .find(|(candidate, _)| candidate == path)
            .map(|(_, response)| match response {
                MockResponse::Bytes(bytes) => MockResponse::Bytes(bytes.clone()),
                MockResponse::Text(text) => MockResponse::Text(text.clone()),
            })
    }
}

impl CdnProvider for MockCdn {
    fn fetch_text(&self, path: &str) -> impl Future<Output = Result<String, OrigaError>> {
        self.requested.borrow_mut().push(path.to_string());
        let result = match self.find(path) {
            Some(MockResponse::Text(text)) => Ok(text),
            _ => Err(OrigaError::NetworkError {
                url: path.to_string(),
                reason: "not stubbed".to_string(),
            }),
        };
        std::future::ready(result)
    }

    fn fetch_bytes(&self, path: &str) -> impl Future<Output = Result<Vec<u8>, OrigaError>> {
        self.requested.borrow_mut().push(path.to_string());
        let result = match self.find(path) {
            Some(MockResponse::Bytes(bytes)) => Ok(bytes),
            _ => Err(OrigaError::NetworkError {
                url: path.to_string(),
                reason: "not stubbed".to_string(),
            }),
        };
        std::future::ready(result)
    }
}

fn sample_chunks() -> std::collections::BTreeMap<String, serde_json::Value> {
    let mut chunks = std::collections::BTreeMap::new();
    chunks.insert(
        "p0000".to_string(),
        serde_json::json!({"i": "01A", "t": ["hello"], "c": 0}),
    );
    chunks.insert(
        "p0001".to_string(),
        serde_json::json!({"i": "01B", "t": ["world"], "c": 0}),
    );
    chunks
}

fn bundle_json(chunks: &std::collections::BTreeMap<String, serde_json::Value>) -> String {
    serde_json::to_string(chunks).unwrap()
}

fn hex_digest(data: &[u8]) -> String {
    origa::dictionary::cdn_blob::sha256_bytes(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>()
}

/// Build a deflated bundle blob with the production guard wiring
/// (manifest_guard = sha256 over the hex hash of the source JSON);
/// `guard_hashes` overrides it to simulate a stale (deploy-window)
/// blob bound to a foreign generation.
fn build_bundle_blob(
    chunks: &std::collections::BTreeMap<String, serde_json::Value>,
    guard_hashes: Option<Vec<String>>,
) -> Vec<u8> {
    use origa::dictionary::cdn_blob::{
        BlobHeader, SCHEMA_VERSION, manifest_guard_from_hex_hashes, sha256_bytes,
    };
    use origa::dictionary::precompute_blob::deflate_blob;

    let json = bundle_json(chunks);
    let hexes: Vec<String> = guard_hashes.unwrap_or_else(|| vec![hex_digest(json.as_bytes())]);
    let refs: Vec<&str> = hexes.iter().map(String::as_str).collect();
    let header = BlobHeader {
        schema_version: SCHEMA_VERSION,
        source_sha256: sha256_bytes(json.as_bytes()),
        manifest_guard: manifest_guard_from_hex_hashes(&refs),
    };
    deflate_blob(&cdn_blob::build_blob(&header, json.as_bytes()))
}

/// The expectation the client derives in production from the fetched
/// manifest for the bundle's source path (injectable form of
/// `guard_expectation_for` — the OnceLock cannot be primed per-case).
fn expectation_from_source_json(
    chunks: &std::collections::BTreeMap<String, serde_json::Value>,
) -> cdn_blob::GuardExpectation {
    let hex = hex_digest(bundle_json(chunks).as_bytes());
    cdn_blob::guard_expectation(Some(&[Some(hex)]))
}

#[tokio::test]
async fn valid_bundle_blob_serves_extraction_without_touching_json() {
    // Arrange
    let chunks = sample_chunks();
    let provider = MockCdn::with_blob_and_json(
        Some(build_bundle_blob(&chunks, None)),
        &bundle_json(&chunks),
    );

    // Act
    let loaded = load_bundle_chunks_via(&provider, 0).await.unwrap();

    // Assert: the blob answers; the JSON fallback is never requested.
    assert_eq!(loaded, chunks);
    assert!(
        !provider
            .requested_paths()
            .contains(&phrase_bundle_json_path(0)),
        "blob path must serve extraction without the JSON fallback"
    );
}

#[tokio::test]
async fn corrupted_bundle_blob_falls_back_to_json() {
    // Arrange: bytes that do not inflate — the shape of truncated/garbage.
    let chunks = sample_chunks();
    let provider = MockCdn::with_blob_and_json(Some(vec![0xff_u8; 64]), &bundle_json(&chunks));

    // Act
    let loaded = load_bundle_chunks_via(&provider, 0).await.unwrap();

    // Assert: JSON fallback serves the same chunks.
    assert_eq!(loaded, chunks);
    assert!(
        provider
            .requested_paths()
            .contains(&phrase_bundle_json_path(0))
    );
}

#[tokio::test]
async fn missing_bundle_blob_falls_back_to_json() {
    // Arrange
    let chunks = sample_chunks();
    let provider = MockCdn::with_blob_and_json(None, &bundle_json(&chunks));

    // Act
    let loaded = load_bundle_chunks_via(&provider, 0).await.unwrap();

    // Assert
    assert_eq!(loaded, chunks);
    assert!(
        provider
            .requested_paths()
            .contains(&phrase_bundle_json_path(0))
    );
}

#[test]
fn phrase_bundle_blob_guard_is_verified_against_the_source_hash() {
    // Arrange: a blob built with the source-bound guard plus the client
    // expectation derived from the same source hex — the production
    // wiring (guard path = phrases/data_bundle_N.json, VERSIONED_FILES).
    let chunks = sample_chunks();
    let deflated = build_bundle_blob(&chunks, None);
    let expectation = expectation_from_source_json(&chunks);

    // Act: inflate + header + guard, exactly as the client core does.
    let inflated = inflate_blob(&deflated).unwrap();
    let (header, payload) = split_blob(&inflated).unwrap();

    // Assert: the guard matches and the payload parses into the chunks.
    assert!(guard_matches(&header, &expectation));
    let parsed = phrase_bundle_chunks_with_expectation(&header, &expectation, payload, 0).unwrap();
    assert_eq!(parsed, chunks);
}

#[test]
fn stale_guard_is_rejected_by_the_injected_expectation() {
    // Arrange: blob bound to a foreign generation, expectation bound to
    // the real source hash (the phrase_loader injectable pattern — the
    // process manifest OnceLock cannot be primed per-case).
    let chunks = sample_chunks();
    let foreign_hashes: Vec<String> = vec![hex_digest(b"older generation")];
    let deflated = build_bundle_blob(&chunks, Some(foreign_hashes));
    let expectation = expectation_from_source_json(&chunks);

    // Act
    let inflated = inflate_blob(&deflated).unwrap();
    let (header, payload) = split_blob(&inflated).unwrap();
    let rejected = phrase_bundle_chunks_with_expectation(&header, &expectation, payload, 0);

    // Assert
    assert!(rejected.is_err(), "a stale guard must be rejected");
}
