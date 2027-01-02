//! Server dictionary: the same CDN corpus the client installs, loaded into
//! the process-wide stores of the `origa` crate at startup.
//!
//! The pins are the client's own (`origa/tests/fixtures/*.sha256`, embedded
//! at compile time): every pinned file's hash must match the CDN manifest
//! and the bytes actually read. A mismatch refuses startup, so the client
//! and the server can never silently serve different dictionaries
//! (task origa#3165, slice 2).

use origa::dictionary::counters::init_counters;
use origa::dictionary::furigana_dict::init_furigana_dict;
use origa::dictionary::grammar::{GrammarData, init_grammar};
use origa::dictionary::kanji::{KanjiData, init_kanji};
use origa::dictionary::kanji_components::init_kanji_components;
use origa::dictionary::vocabulary::word_steps::WordStepTable;
use origa::dictionary::vocabulary::{VocabularyChunkData, init_vocabulary};
use origa::domain::{
    JapaneseLevel, JlptContent, StepContent, jlpt_set_id, resolve_set_path, set_jlpt_content,
    set_step_content,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;

/// Words of the well-known sets loaded at startup (JLPT sets today),
/// keyed by set id. Read by `import_set` and `list_sets`.
static SET_WORDS: OnceLock<HashMap<String, Vec<String>>> = OnceLock::new();

/// Words of a loaded well-known set, when the id is known.
pub fn set_words(set_id: &str) -> Option<Vec<String>> {
    SET_WORDS.get().and_then(|sets| sets.get(set_id).cloned())
}

/// Set ids loaded at startup, with their sizes.
pub fn loaded_sets() -> Vec<(String, usize)> {
    SET_WORDS
        .get()
        .map(|sets| {
            sets.iter()
                .map(|(id, words)| (id.clone(), words.len()))
                .collect()
        })
        .unwrap_or_default()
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

/// Reads one corpus file at call time through the same gate as startup:
/// the manifest entry (and the client pin when the path is pinned) must
/// match the bytes, otherwise the file is refused.
pub async fn fetch_verified(source: &Source, path: &str) -> Result<Vec<u8>, DictionaryError> {
    let manifest: Manifest = serde_json::from_slice(&source.fetch_bytes("manifest.json").await?)
        .map_err(|e| DictionaryError::Parse(format!("manifest.json: {e}")))?;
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

#[derive(Deserialize)]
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

/// Loads the whole dictionary and installs it into the `origa` globals.
/// Fails before installing anything when a pin disagrees with the manifest
/// or with the bytes read.
pub async fn load(source: &Source) -> Result<(), DictionaryError> {
    let started = std::time::Instant::now();
    let manifest: Manifest = serde_json::from_slice(&source.bytes("manifest.json").await?)
        .map_err(|e| DictionaryError::Parse(format!("manifest.json: {e}")))?;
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

    // Dictionary files through one gate: bytes hash must equal the pin for
    // pinned paths and the manifest for the rest.
    let mut verified: HashMap<String, Vec<u8>> = HashMap::new();
    let mut read_verified = |path: &str, bytes: Vec<u8>| -> Result<(), DictionaryError> {
        verify_bytes(path, &bytes, &pinned, &manifest)?;
        verified.insert(path.to_string(), bytes);
        Ok(())
    };

    for index in 1..=11 {
        let path = format!("dictionary/chunk_{index:02}.json");
        let bytes = source.bytes(&path).await?;
        read_verified(&path, bytes)?;
    }
    let furigana = source.bytes("dictionaries/JmdictFurigana.txt").await?;
    read_verified("dictionaries/JmdictFurigana.txt", furigana)?;
    for path in [
        "dictionary/kanji.json",
        "grammar/grammar_v3.json",
        "dictionary/kanji_components.json",
        "counters/counters.json",
    ] {
        let bytes = source.bytes(path).await?;
        read_verified(path, bytes)?;
    }
    for level in JapaneseLevel::ALL {
        let path = resolve_set_path(&jlpt_set_id(level));
        let bytes = source.bytes(&path).await?;
        read_verified(&path, bytes)?;
    }

    let mut text = |path: &str| -> Result<String, DictionaryError> {
        let bytes = verified
            .remove(path)
            .ok_or_else(|| DictionaryError::Parse(format!("{path}: not read")))?;
        String::from_utf8(bytes).map_err(|e| DictionaryError::Parse(format!("{path}: {e}")))
    };
    let mut chunk = |index: usize| -> Result<String, DictionaryError> {
        text(&format!("dictionary/chunk_{index:02}.json"))
    };

    init_vocabulary(VocabularyChunkData {
        chunk_01: chunk(1)?,
        chunk_02: chunk(2)?,
        chunk_03: chunk(3)?,
        chunk_04: chunk(4)?,
        chunk_05: chunk(5)?,
        chunk_06: chunk(6)?,
        chunk_07: chunk(7)?,
        chunk_08: chunk(8)?,
        chunk_09: chunk(9)?,
        chunk_10: chunk(10)?,
        chunk_11: chunk(11)?,
    })
    .map_err(|e| DictionaryError::Parse(e.to_string()))?;
    init_furigana_dict(&text("dictionaries/JmdictFurigana.txt")?)
        .map_err(|e| DictionaryError::Parse(e.to_string()))?;
    init_kanji(KanjiData {
        kanji_json: text("dictionary/kanji.json")?,
    })
    .map_err(|e| DictionaryError::Parse(e.to_string()))?;
    init_grammar(GrammarData {
        grammar_json: text("grammar/grammar_v3.json")?,
    })
    .map_err(|e| DictionaryError::Parse(e.to_string()))?;
    init_kanji_components(&text("dictionary/kanji_components.json")?)
        .map_err(|e| DictionaryError::Parse(e.to_string()))?;
    init_tokenizer_dictionary(source, &manifest, &pinned).await?;
    init_counters(&text("counters/counters.json")?).map_err(DictionaryError::Parse)?;

    // JLPT content mirrors the client loader: index what is installed,
    // then the word lists themselves.
    let mut content = JlptContent::new();
    content.index_kanji();
    content.index_grammar();
    let mut loaded_sets_map: HashMap<String, Vec<String>> = HashMap::new();
    for level in JapaneseLevel::ALL {
        let path = resolve_set_path(&jlpt_set_id(level));
        let json = text(&path)?;
        #[derive(Deserialize)]
        struct WordsFile {
            words: Vec<String>,
        }
        let file: WordsFile = serde_json::from_str(&json)
            .map_err(|e| DictionaryError::Parse(format!("{path}: {e}")))?;
        loaded_sets_map.insert(jlpt_set_id(level), file.words.clone());
        content
            .words_by_level
            .entry(level)
            .or_default()
            .extend(file.words);
    }
    content.index_counters();
    set_jlpt_content(content);

    // Step content (uwuwu#3164): the word steps table joined with the kanji
    // and grammar installed above. An older corpus without the table or
    // the marking leaves the step content empty; MCP tools read JLPT.
    match text("dictionary/word_steps.json") {
        Ok(json) => match WordStepTable::parse(&json) {
            Ok(words) => {
                let content = StepContent::from_dictionaries(
                    &words,
                    origa::dictionary::kanji::KANJI_DICTIONARY.get(),
                    origa::dictionary::grammar::GRAMMAR_RULES
                        .get()
                        .into_iter()
                        .flatten(),
                );
                tracing::info!(
                    words = content.total_identities(origa::domain::StepCategory::Words),
                    "step content loaded"
                );
                set_step_content(content);
            },
            Err(e) => tracing::warn!("word_steps.json not parsed, step content empty: {e}"),
        },
        Err(e) => tracing::warn!("word_steps.json not read, step content empty: {e}"),
    }
    let _ = SET_WORDS.set(loaded_sets_map);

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

    #[test]
    fn sha256_hex_matches_the_known_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
