//! Server dictionary: the same CDN corpus the client installs, loaded into
//! the process-wide stores of the `origa` crate at startup.
//!
//! The pins are the client's own (`origa/tests/fixtures/*.sha256`, embedded
//! at compile time): every pinned file's hash must match the CDN manifest
//! and the bytes actually read. A mismatch refuses startup, so the client
//! and the server can never silently serve different dictionaries
//! (task origa#3165, slice 2).

use origa::dictionary::counters::init_counters;
use origa::dictionary::furigana_dict::{init_furigana_dict, install_archived_furigana};
use origa::dictionary::grammar::{GrammarData, init_grammar};
use origa::dictionary::kanji::{KanjiData, init_kanji};
use origa::dictionary::kanji_components::init_kanji_components;
use origa::dictionary::vocabulary::{VocabularyChunkData, init_vocabulary};
use origa::domain::{
    JapaneseLevel, JlptContent, StudyCard, jlpt_set_id, jlpt_set_level, loaded_jlpt_content,
    resolve_set_path, set_jlpt_content,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::{OnceLock, RwLock};
use std::time::Duration;

/// Words of a loaded well-known set, when the id is known. Derived from
/// the installed `JlptContent` (the single copy of the set words since
/// task origa#3581: a second cloned index duplicated every word list).
/// The content holds a hash set, so the returned order is sorted for
/// determinism; `import_set` only cares about the word set.
pub fn set_words(set_id: &str) -> Option<Vec<String>> {
    let level = jlpt_set_level(set_id)?;
    let mut words: Vec<String> = loaded_jlpt_content()?
        .words_by_level
        .get(&level)?
        .iter()
        .cloned()
        .collect();
    words.sort();
    Some(words)
}

/// Set ids loaded at startup, with their sizes.
pub fn loaded_sets() -> Vec<(String, usize)> {
    let Some(content) = loaded_jlpt_content() else {
        return Vec::new();
    };
    JapaneseLevel::ALL
        .iter()
        .filter_map(|level| {
            content
                .words_by_level
                .get(level)
                .map(|words| (jlpt_set_id(*level), words.len()))
        })
        .collect()
}

const WORD_PIN: &str = include_str!("../../origa/tests/fixtures/word_identity_corpus.sha256");
const GRAMMAR_PIN: &str = include_str!("../../origa/tests/fixtures/cdn_grammar_v3.sha256");

#[derive(Debug, thiserror::Error)]
pub enum DictionaryError {
    #[error("corpus is unreachable: {0}")]
    Transport(String),
    #[error("corpus file {0} is missing or not readable: {1}")]
    Missing(String, String),
    #[error(
        "corpus pin mismatch for {path}: pinned {pinned}, manifest has {manifest}, bytes hash to {actual}"
    )]
    PinMismatch {
        path: String,
        pinned: String,
        manifest: String,
        actual: String,
    },
    #[error("the dictionary did not parse: {0}")]
    Parse(String),
}

/// Where the corpus comes from: a local directory (development) or the CDN
/// over HTTP (production on Railway has no local corpus).
#[derive(Clone)]
pub enum Source {
    Dir(PathBuf),
    Http {
        client: reqwest::Client,
        base: String,
    },
}

impl Source {
    /// HTTP source over a reqwest client (tests and production).
    pub fn http(base_url: &str) -> Self {
        Self::Http {
            client: crate::trailbase::http_client(Duration::from_secs(60)),
            base: base_url.trim_end_matches('/').to_string(),
        }
    }

    pub fn from_env(cdn_dir: Option<&str>, cdn_base_url: &str) -> Self {
        if let Some(dir) = cdn_dir {
            return Self::Dir(PathBuf::from(dir));
        }
        if let Ok(home) = std::env::var("HOME") {
            let local = PathBuf::from(home).join("origa-cdn");
            if local.join("manifest.json").exists() {
                return Self::Dir(local);
            }
        }
        Self::Http {
            client: crate::trailbase::http_client(Duration::from_secs(60)),
            base: cdn_base_url.trim_end_matches('/').to_string(),
        }
    }

    /// Reads one corpus file (used by set import at call time).
    pub async fn fetch_bytes(&self, path: &str) -> Result<Vec<u8>, DictionaryError> {
        self.bytes(path).await
    }

    async fn bytes(&self, path: &str) -> Result<Vec<u8>, DictionaryError> {
        match self {
            Self::Dir(root) => {
                let full = root.join(path);
                std::fs::read(&full)
                    .map_err(|e| DictionaryError::Missing(path.to_string(), e.to_string()))
            },
            Self::Http { client, base } => {
                let url = format!("{base}/{path}");
                let response = client.get(&url).send().await.map_err(|e| {
                    DictionaryError::Transport(format!("{url}: {}", crate::errors::error_chain(&e)))
                })?;
                let status = response.status();
                let body = response.bytes().await.map_err(|e| {
                    DictionaryError::Transport(format!("{url}: {}", crate::errors::error_chain(&e)))
                })?;
                if !status.is_success() {
                    return Err(DictionaryError::Missing(
                        path.to_string(),
                        format!("HTTP {}", status.as_u16()),
                    ));
                }
                Ok(body.to_vec())
            },
        }
    }
}

/// Hash gate of one corpus file: the client pin when the path is pinned,
/// else the manifest entry. Used at startup and by set imports at call time.
fn verify_bytes(
    path: &str,
    bytes: &[u8],
    pinned: &HashMap<String, String>,
    manifest: &Manifest,
) -> Result<(), DictionaryError> {
    let actual = sha256_hex(bytes);
    let expected = pinned
        .get(path)
        .cloned()
        .or_else(|| manifest.files.get(path).cloned())
        .unwrap_or_default();
    if !expected.is_empty() && actual != expected {
        return Err(DictionaryError::PinMismatch {
            path: path.to_string(),
            pinned: expected,
            manifest: manifest.files.get(path).cloned().unwrap_or_default(),
            actual,
        });
    }
    Ok(())
}

/// Process-wide manifest cache, keyed by the source base (`dir:<path>` or
/// `http:<base>`), so a directory corpus and an HTTP base never share an
/// entry. `fetch_verified` used to re-download the manifest (about 100 KB)
/// on every call; lazy chunk loading would multiply that per chunk.
static MANIFEST_CACHE: OnceLock<RwLock<HashMap<String, (std::time::Instant, Manifest)>>> =
    OnceLock::new();

/// A cached manifest older than this is refetched on next use, so a
/// corpus redeploy reaches lazy chunk verification without a restart.
const MANIFEST_TTL: Duration = Duration::from_secs(600);

fn source_key(source: &Source) -> String {
    match source {
        Source::Dir(root) => format!("dir:{}", root.display()),
        Source::Http { base, .. } => format!("http:{base}"),
    }
}

async fn manifest_for(source: &Source) -> Result<Manifest, DictionaryError> {
    let key = source_key(source);
    let cache = MANIFEST_CACHE.get_or_init(|| RwLock::new(HashMap::new()));
    // An expired entry is kept as the fallback: when the refetch fails
    // (CDN outage past the TTL) the stale manifest still verifies the
    // chunks already cached in-process (uwuwu#3592). The error surfaces
    // only with an empty cache.
    let mut stale: Option<Manifest> = None;
    if let Ok(guard) = cache.read() {
        if let Some((fetched_at, manifest)) = guard.get(&key) {
            if fetched_at.elapsed() < MANIFEST_TTL {
                return Ok(manifest.clone());
            }
            stale = Some(manifest.clone());
        }
    }
    let fetched: Result<Manifest, DictionaryError> = async {
        let bytes = source.fetch_bytes("manifest.json").await?;
        serde_json::from_slice(&bytes)
            .map_err(|e| DictionaryError::Parse(format!("manifest.json: {e}")))
    }
    .await;
    match fetched {
        Ok(manifest) => {
            if let Ok(mut guard) = cache.write() {
                guard.insert(key, (std::time::Instant::now(), manifest.clone()));
            }
            Ok(manifest)
        },
        Err(e) => match stale {
            Some(manifest) => {
                tracing::warn!(source = %key, error = %e, "manifest refetch failed; serving the stale cache entry");
                Ok(manifest)
            },
            None => Err(e),
        },
    }
}

fn seed_manifest_cache(source: &Source, manifest: &Manifest) {
    let cache = MANIFEST_CACHE.get_or_init(|| RwLock::new(HashMap::new()));
    if let Ok(mut guard) = cache.write() {
        guard.insert(
            source_key(source),
            (std::time::Instant::now(), manifest.clone()),
        );
    }
}

/// Loads the missing phrase/example detail chunks for `cards` into the
/// domain caches (task #3582 slice 2). Phrase chunks live outside the CDN
/// manifest (`phrases/data` is a SYNC_DIR in the deploy), so they are read
/// without a hash check; example chunks are in the manifest and go through
/// `fetch_verified`. A failed chunk only leaves its cards unplayable: the
/// caller decides, this function never fails. Distinct missing chunks
/// only; already-loaded chunks are not refetched.
pub async fn ensure_chunks(source: &Source, cards: &[&StudyCard]) {
    let mut phrase_chunks = BTreeSet::new();
    let mut example_chunks = BTreeSet::new();
    for card in cards {
        match card.card() {
            origa::domain::Card::Phrase(phrase) => {
                if let Some(chunk) = origa::dictionary::phrase::get_chunk_id(phrase.phrase_id()) {
                    if !origa::dictionary::phrase::is_chunk_loaded(chunk) {
                        phrase_chunks.insert(chunk);
                    }
                }
            },
            origa::domain::Card::Example(example) => {
                let chunk =
                    origa::dictionary::example::chunk_id_for_sentence(example.sentence_id());
                if !origa::dictionary::example::is_example_chunk_loaded(chunk) {
                    example_chunks.insert(chunk);
                }
            },
            _ => {},
        }
    }
    // Bounded-parallel fetch: a first page of 50 phrase cards is up to 50
    // chunk downloads; sequentially that stretches one tool call over
    // minutes on a slow CDN. Batches of 8 in flight, deduped above.
    #[derive(Clone, Copy)]
    enum ChunkJob {
        Phrase(u32),
        Example(u32),
    }
    let jobs: Vec<ChunkJob> = phrase_chunks
        .into_iter()
        .map(ChunkJob::Phrase)
        .chain(example_chunks.into_iter().map(ChunkJob::Example))
        .collect();
    for batch in jobs.chunks(8) {
        let mut tasks = tokio::task::JoinSet::new();
        for job in batch.iter().copied() {
            let source = source.clone();
            // The path rides with the task result: without it the warn
            // below cannot be filtered by chunk path in the logs
            // (uwuwu#3592).
            let path = match job {
                ChunkJob::Phrase(chunk) => format!("phrases/data/p{chunk:04}.json"),
                ChunkJob::Example(chunk) => format!("examples/data/s{chunk:04}.json"),
            };
            tasks.spawn(async move {
                let result = match job {
                    ChunkJob::Phrase(chunk) => {
                        (async {
                            let bytes = source.bytes(&path).await.map_err(|e| e.to_string())?;
                            let text = String::from_utf8(bytes).map_err(|e| e.to_string())?;
                            origa::dictionary::phrase::cache_phrase_details(chunk, &text)
                                .map_err(|e| e.to_string())?;
                            Ok::<(), String>(())
                        })
                        .await
                    },
                    ChunkJob::Example(_chunk) => {
                        (async {
                            let bytes = fetch_verified(&source, &path)
                                .await
                                .map_err(|e| e.to_string())?;
                            let text = String::from_utf8(bytes).map_err(|e| e.to_string())?;
                            origa::dictionary::example::cache_example_details(&text)
                                .map_err(|e| e.to_string())?;
                            Ok::<(), String>(())
                        })
                        .await
                    },
                };
                (path, result)
            });
        }
        while let Some(joined) = tasks.join_next().await {
            match joined {
                Ok((_, Ok(()))) => {},
                Ok((path, Err(e))) => {
                    tracing::warn!(path = %path, error = %e, "chunk not loaded; its cards stay unplayable")
                },
                Err(e) => {
                    tracing::warn!(error = %e, "chunk load task failed; its cards stay unplayable")
                },
            }
        }
    }
}

/// Reads one corpus file at call time through the same gate as startup:
/// the manifest entry (and the client pin when the path is pinned) must
/// match the bytes, otherwise the file is refused.
pub async fn fetch_verified(source: &Source, path: &str) -> Result<Vec<u8>, DictionaryError> {
    let manifest = manifest_for(source).await?;
    let bytes = source.fetch_bytes(path).await?;
    verify_bytes(path, &bytes, &pins(), &manifest)?;
    Ok(bytes)
}

/// The SudachiDict tokenizer dictionary, the same nine files the client
/// loads (`origa_ui` `loaders/dictionary.rs`): eight deflated on the CDN
/// (raw deflate) and `metadata.json` as is. Without it every text tool
/// fails with "Dictionary not loaded".
async fn init_tokenizer_dictionary(
    source: &Source,
    manifest: &Manifest,
    pinned: &HashMap<String, String>,
) -> Result<(), DictionaryError> {
    use origa::domain::SUDACHIDICT_DIR;
    let mut by_name: HashMap<String, Vec<u8>> = HashMap::new();
    for file in [
        "dict.words",
        "matrix.mtx",
        "dict.trie",
        "dict.vals",
        "dict.valsidx",
        "dict.wordsidx",
        "unk.bin",
        "char_def.bin",
        "metadata.json",
    ] {
        let path = format!("dictionaries/{SUDACHIDICT_DIR}/{file}");
        let bytes = source.bytes(&path).await?;
        // The hash is of the stored bytes, so it is checked before inflate.
        verify_bytes(&path, &bytes, pinned, manifest)?;
        let raw = if file == "metadata.json" {
            bytes
        } else {
            inflate(&bytes).map_err(|e| DictionaryError::Parse(format!("{path}: {e}")))?
        };
        by_name.insert(file.to_string(), raw);
    }
    let mut take = |file: &str| -> Result<Vec<u8>, DictionaryError> {
        by_name.remove(file).ok_or_else(|| {
            DictionaryError::Parse(format!("tokenizer dictionary file missing: {file}"))
        })
    };
    origa::domain::init_dictionary(origa::domain::DictionaryData {
        char_def: take("char_def.bin")?,
        matrix: take("matrix.mtx")?,
        dict_trie: take("dict.trie")?,
        dict_vals_idx: take("dict.valsidx")?,
        dict_vals: take("dict.vals")?,
        unk: take("unk.bin")?,
        words_idx: take("dict.wordsidx")?,
        words: take("dict.words")?,
        metadata: take("metadata.json")?,
    })
    .map_err(|e| DictionaryError::Parse(format!("tokenizer dictionary: {e}")))
}

/// Raw-deflate decompression (no zlib header), the scheme of the CDN deploy.
fn inflate(data: &[u8]) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let mut decoder = flate2::read::DeflateDecoder::new(data);
    let mut out = Vec::with_capacity(data.len() * 8);
    decoder
        .read_to_end(&mut out)
        .map_err(|e| format!("failed to inflate a dictionary file: {e}"))?;
    Ok(out)
}

#[derive(Clone, Deserialize)]
struct Manifest {
    files: HashMap<String, String>,
}

/// Parses one sha256sum pin file into (path, hash) pairs.
fn parse_pin(content: &str) -> Vec<(String, String)> {
    content
        .lines()
        .filter_map(|line| {
            let (hash, path) = line.split_once(char::is_whitespace)?;
            let path = path.trim().trim_start_matches('*');
            Some((path.to_string(), hash.trim().to_string()))
        })
        .collect()
}

/// Every pinned hash, by corpus path.
fn pins() -> HashMap<String, String> {
    let mut out = HashMap::new();
    for (path, hash) in parse_pin(WORD_PIN)
        .into_iter()
        .chain(parse_pin(GRAMMAR_PIN))
    {
        out.insert(path, hash);
    }
    out
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// Installs the phrase index, mirroring the client loader chain (task
/// #3582 slice 2): v3 blob (deflated, guard-checked against the manifest
/// hash of `phrases/phrase_index.json`), then the v2 blob (same guard),
/// then the JSON source. Best-effort: the caller logs and continues, so a
/// phrase-index failure degrades phrase cards instead of refusing the
/// whole dictionary.
async fn install_phrase_index(
    source: &Source,
    manifest: &Manifest,
    pinned: &HashMap<String, String>,
) -> Result<(), String> {
    use origa::dictionary::cdn_blob::guard_expectation;
    use origa::dictionary::phrase::{init_phrase_index, is_phrases_loaded};
    if is_phrases_loaded() {
        return Ok(());
    }
    let expectation = guard_expectation(Some(&[manifest
        .files
        .get("phrases/phrase_index.json")
        .cloned()]));
    // Each layer reports why it rejected the blob before the fallthrough,
    // so a stale or torn CDN file is diagnosable from the log.
    if let Err(e) = install_phrase_blob_v3(source, manifest, pinned, &expectation).await {
        tracing::warn!(error = %e, "phrase index v3 blob rejected, falling back");
    } else {
        return Ok(());
    }
    if let Err(e) = install_phrase_blob_v2(source, manifest, pinned, &expectation).await {
        tracing::warn!(error = %e, "phrase index v2 blob rejected, falling back to JSON");
    }
    let bytes = source
        .bytes("phrases/phrase_index.json")
        .await
        .map_err(|e| e.to_string())?;
    verify_bytes("phrases/phrase_index.json", &bytes, pinned, manifest)
        .map_err(|e| e.to_string())?;
    let text = String::from_utf8(bytes).map_err(|e| e.to_string())?;
    init_phrase_index(&text).map_err(|e| e.to_string())
}

/// The v3 layer: deflated blob, hash-verified, inflated, guard-checked
/// against the manifest, then installed as the archived view.
async fn install_phrase_blob_v3(
    source: &Source,
    manifest: &Manifest,
    pinned: &HashMap<String, String>,
    expectation: &origa::dictionary::cdn_blob::GuardExpectation,
) -> Result<(), String> {
    use origa::dictionary::cdn_blob::{guard_matches, split_blob};
    let deflated = source
        .bytes("phrases/phrase_index.v3.rkyv")
        .await
        .map_err(|e| e.to_string())?;
    verify_bytes("phrases/phrase_index.v3.rkyv", &deflated, pinned, manifest)
        .map_err(|e| e.to_string())?;
    let inflated = inflate(&deflated)?;
    let (header, payload) = split_blob(&inflated).map_err(|e| e.to_string())?;
    if !guard_matches(&header, expectation) {
        return Err("manifest guard mismatch".to_string());
    }
    let view =
        origa::dictionary::phrase::access_phrase_blob_v3(payload).map_err(|e| e.to_string())?;
    origa::dictionary::phrase::install_archived_phrase_index_v3(view).map_err(|e| e.to_string())
}

/// The v2 layer: raw blob (the client does not inflate it), same gate.
async fn install_phrase_blob_v2(
    source: &Source,
    manifest: &Manifest,
    pinned: &HashMap<String, String>,
    expectation: &origa::dictionary::cdn_blob::GuardExpectation,
) -> Result<(), String> {
    use origa::dictionary::cdn_blob::{guard_matches, split_blob};
    let blob = source
        .bytes("phrases/phrase_index.rkyv")
        .await
        .map_err(|e| e.to_string())?;
    verify_bytes("phrases/phrase_index.rkyv", &blob, pinned, manifest)
        .map_err(|e| e.to_string())?;
    let (header, payload) = split_blob(&blob).map_err(|e| e.to_string())?;
    if !guard_matches(&header, expectation) {
        return Err("manifest guard mismatch".to_string());
    }
    let view = origa::dictionary::phrase::access_phrase_blob(payload).map_err(|e| e.to_string())?;
    origa::dictionary::phrase::install_archived_phrase_index(view).map_err(|e| e.to_string())
}

/// Installs the example index (`examples/index.json`, manifest-verified).
async fn install_example_index(
    source: &Source,
    manifest: &Manifest,
    pinned: &HashMap<String, String>,
) -> Result<(), String> {
    if origa::dictionary::example::is_examples_loaded() {
        return Ok(());
    }
    let bytes = source
        .bytes("examples/index.json")
        .await
        .map_err(|e| e.to_string())?;
    verify_bytes("examples/index.json", &bytes, pinned, manifest).map_err(|e| e.to_string())?;
    let text = String::from_utf8(bytes).map_err(|e| e.to_string())?;
    origa::dictionary::example::init_example_index(&text).map_err(|e| e.to_string())
}

/// Furigana from the CDN rkyv blob when the corpus carries one (the
/// zero-copy archived view replaces the owned text dictionary: measured
/// ~175 MB owned vs ~83 MB archived on the local corpus, task
/// origa#3581 C0b/C6). The blob bytes must match the manifest entry and
/// the header guard must match the manifest hash of the text source,
/// exactly like the client's loader; any rejection falls back to the
/// verified text file.
async fn init_furigana(
    source: &Source,
    pinned: &HashMap<String, String>,
    manifest: &Manifest,
) -> Result<(), DictionaryError> {
    use origa::dictionary::cdn_blob::{guard_expectation, guard_matches, split_blob};
    const TEXT_PATH: &str = "dictionaries/JmdictFurigana.txt";
    const BLOB_PATH: &str = "dictionaries/JmdictFurigana.rkyv";
    match source.bytes(BLOB_PATH).await {
        Ok(bytes) => match verify_bytes(BLOB_PATH, &bytes, pinned, manifest) {
            Ok(()) => match split_blob(&bytes) {
                Ok((header, payload)) => {
                    let expectation =
                        guard_expectation(Some(&[manifest.files.get(TEXT_PATH).cloned()]));
                    if guard_matches(&header, &expectation) {
                        match origa::dictionary::furigana_dict::access_furigana_payload(payload) {
                            Ok(view) => {
                                return install_archived_furigana(view)
                                    .map_err(|e| DictionaryError::Parse(e.to_string()));
                            },
                            Err(e) => {
                                tracing::warn!(error = %e, "furigana rkyv payload rejected, falling back to text");
                            },
                        }
                    } else {
                        tracing::warn!(
                            "furigana rkyv blob stale against the manifest guard, falling back to text"
                        );
                    }
                },
                Err(e) => {
                    tracing::warn!(error = %e, "furigana rkyv blob header rejected, falling back to text");
                },
            },
            Err(e) => {
                tracing::warn!(error = %e, "furigana rkyv blob failed verification, falling back to text");
            },
        },
        Err(e) => {
            tracing::warn!(error = %e, "furigana rkyv blob unavailable, falling back to text");
        },
    }
    let text = {
        let bytes = source.bytes(TEXT_PATH).await?;
        verify_bytes(TEXT_PATH, &bytes, pinned, manifest)?;
        String::from_utf8(bytes).map_err(|e| DictionaryError::Parse(format!("{TEXT_PATH}: {e}")))?
    };
    init_furigana_dict(&text).map_err(|e| DictionaryError::Parse(e.to_string()))
}

/// Loads the whole dictionary and installs it into the `origa` globals.
/// Every file is hash-gated (pin or manifest) before it is parsed, and
/// files load interleaved: a pin disagreement fails the startup, but
/// dictionaries installed before the failing file stay installed in
/// this process — moot, because the caller treats the error as fatal
/// and the process does not serve.
pub async fn load(source: &Source) -> Result<(), DictionaryError> {
    let started = std::time::Instant::now();
    let manifest: Manifest = serde_json::from_slice(&source.bytes("manifest.json").await?)
        .map_err(|e| DictionaryError::Parse(format!("manifest.json: {e}")))?;
    seed_manifest_cache(source, &manifest);
    let pinned = pins();

    // Manifest against pins: cheap, and catches a corpus built from a
    // different source before a single dictionary file is read.
    for (path, hash) in &pinned {
        let in_manifest = manifest.files.get(path).cloned().unwrap_or_default();
        if in_manifest != *hash {
            return Err(DictionaryError::PinMismatch {
                path: path.clone(),
                pinned: hash.clone(),
                manifest: in_manifest,
                actual: String::new(),
            });
        }
    }

    // Dictionary files through one gate, interleaved: each file is read,
    // verified and parsed before the next is read, so the raw corpus
    // bytes never all sit in memory at once (task origa#3581, C6: the
    // previous read-all-then-parse-all staging held every file's bytes
    // in one map on top of the structures being built).
    async fn read_text(
        source: &Source,
        path: &str,
        pinned: &HashMap<String, String>,
        manifest: &Manifest,
    ) -> Result<String, DictionaryError> {
        let bytes = source.bytes(path).await?;
        verify_bytes(path, &bytes, pinned, manifest)?;
        String::from_utf8(bytes).map_err(|e| DictionaryError::Parse(format!("{path}: {e}")))
    }

    let mut chunks: Vec<String> = Vec::with_capacity(11);
    for index in 1..=11 {
        let path = format!("dictionary/chunk_{index:02}.json");
        chunks.push(read_text(source, &path, &pinned, &manifest).await?);
    }
    let [
        chunk_01,
        chunk_02,
        chunk_03,
        chunk_04,
        chunk_05,
        chunk_06,
        chunk_07,
        chunk_08,
        chunk_09,
        chunk_10,
        chunk_11,
    ]: [String; 11] = chunks
        .try_into()
        .map_err(|_| DictionaryError::Parse("vocabulary chunks: expected 11".to_string()))?;
    init_vocabulary(VocabularyChunkData {
        chunk_01,
        chunk_02,
        chunk_03,
        chunk_04,
        chunk_05,
        chunk_06,
        chunk_07,
        chunk_08,
        chunk_09,
        chunk_10,
        chunk_11,
    })
    .map_err(|e| DictionaryError::Parse(e.to_string()))?;

    init_furigana(source, &pinned, &manifest).await?;

    init_kanji(KanjiData {
        kanji_json: read_text(source, "dictionary/kanji.json", &pinned, &manifest).await?,
    })
    .map_err(|e| DictionaryError::Parse(e.to_string()))?;
    init_grammar(GrammarData {
        grammar_json: read_text(source, "grammar/grammar_v3.json", &pinned, &manifest).await?,
    })
    .map_err(|e| DictionaryError::Parse(e.to_string()))?;
    init_kanji_components(
        &read_text(
            source,
            "dictionary/kanji_components.json",
            &pinned,
            &manifest,
        )
        .await?,
    )
    .map_err(|e| DictionaryError::Parse(e.to_string()))?;
    init_tokenizer_dictionary(source, &manifest, &pinned).await?;
    init_counters(&read_text(source, "counters/counters.json", &pinned, &manifest).await?)
        .map_err(DictionaryError::Parse)?;

    // JLPT content mirrors the client loader: index what is installed,
    // then the word lists themselves.
    let mut content = JlptContent::new();
    content.index_kanji();
    content.index_grammar();
    for level in JapaneseLevel::ALL {
        let path = resolve_set_path(&jlpt_set_id(level));
        let json = read_text(source, &path, &pinned, &manifest).await?;
        #[derive(Deserialize)]
        struct WordsFile {
            words: Vec<String>,
        }
        let file: WordsFile = serde_json::from_str(&json)
            .map_err(|e| DictionaryError::Parse(format!("{path}: {e}")))?;
        content
            .words_by_level
            .entry(level)
            .or_default()
            .extend(file.words);
    }
    content.index_counters();
    set_jlpt_content(content);

    // Phrase and example indexes (task #3582 slice 2): best-effort, the
    // pinned dictionaries above are the hard gate. Detail chunks load
    // lazily per emitted card (`ensure_chunks`).
    if let Err(e) = install_phrase_index(source, &manifest, &pinned).await {
        tracing::warn!(error = %e, "phrase index not installed; phrase cards degrade to unplayable");
    }
    if let Err(e) = install_example_index(source, &manifest, &pinned).await {
        tracing::warn!(error = %e, "example index not installed; example cards degrade");
    }

    tracing::info!(
        elapsed_secs = started.elapsed().as_secs_f64(),
        pinned_files = pinned.len(),
        "dictionary loaded"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pin_files_parse_to_paths_and_hashes() {
        let parsed = parse_pin("abc123  dictionary/chunk_01.json\n");
        assert_eq!(
            parsed,
            vec![("dictionary/chunk_01.json".to_string(), "abc123".to_string())]
        );
        let all = pins();
        assert!(all.contains_key("dictionary/kanji.json"));
        assert!(all.contains_key("grammar/grammar_v3.json"));
        assert!(all.contains_key("dictionaries/JmdictFurigana.txt"));
    }

    #[tokio::test]
    async fn transport_error_keeps_the_source_chain() {
        // The chain carries the root cause (DNS, connect, TLS) that the
        // top-level Display of a reqwest error hides.
        let source = Source::http("http://127.0.0.1:1");
        let shown = match source.fetch_bytes("manifest.json").await {
            Ok(_) => panic!("closed port must fail"),
            Err(e) => e.to_string(),
        };
        assert!(shown.contains("127.0.0.1:1"), "url lost: {shown}");
        // Root cause of a refused loopback connect, two levels below the
        // top-level reqwest Display.
        assert!(
            shown.contains("Connection refused"),
            "root cause missing from chain: {shown}"
        );
    }

    #[tokio::test]
    async fn expired_manifest_is_served_stale_when_the_refetch_fails() {
        // uwuwu#3592: past the TTL a CDN outage must not refuse chunks
        // whose verification manifest is already cached in-process.
        let unique = format!(
            "origa-3592-stale-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let root = std::env::temp_dir().join(unique);
        let chunk_dir = root.join("test");
        std::fs::create_dir_all(&chunk_dir).unwrap();
        let payload = b"payload";
        let manifest = format!(
            "{{\"files\":{{\"test/chunk.json\":\"{}\"}}}}",
            sha256_hex(payload)
        );
        std::fs::write(root.join("manifest.json"), &manifest).unwrap();
        std::fs::write(chunk_dir.join("chunk.json"), payload).unwrap();
        let source = Source::Dir(root.clone());

        let first = fetch_verified(&source, "test/chunk.json").await.unwrap();
        assert_eq!(first, payload);

        // Expire the cache entry, then make the manifest source fail.
        {
            let cache = MANIFEST_CACHE.get_or_init(|| RwLock::new(HashMap::new()));
            let mut guard = cache.write().unwrap();
            let entry = guard.get_mut(&source_key(&source)).unwrap();
            entry.0 = std::time::Instant::now() - (MANIFEST_TTL + Duration::from_secs(1));
        }
        std::fs::remove_file(root.join("manifest.json")).unwrap();

        let second = fetch_verified(&source, "test/chunk.json").await.unwrap();
        assert_eq!(second, payload);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[tokio::test]
    async fn manifest_failure_with_an_empty_cache_is_an_error() {
        // The stale fallback needs an entry to fall back to: a cold
        // cache plus a dead source still errors (uwuwu#3592).
        let source = Source::http("http://127.0.0.1:1");
        {
            let cache = MANIFEST_CACHE.get_or_init(|| RwLock::new(HashMap::new()));
            cache.write().unwrap().remove(&source_key(&source));
        }
        assert!(manifest_for(&source).await.is_err());
    }

    #[test]
    fn sha256_hex_matches_the_known_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
