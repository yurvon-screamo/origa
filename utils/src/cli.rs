use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "tokenizer")]
#[command(about = "Unified CLI for Japanese tokenization and OCR tools", long_about = None)]
#[command(version)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Tokenize Japanese text and extract vocabulary words
    Tokenize {
        /// Text to tokenize or path to file
        text: String,

        /// Read text from file
        #[arg(short, long)]
        file: bool,
    },

    /// Japanese OCR using NDLOCR-Lite models
    Ndlocr {
        /// Input image path
        #[arg(short, long)]
        input: PathBuf,

        /// Detector model path
        #[arg(long, default_value = "../ndlocr-lite/src/model/deim-s-1024x1024.onnx")]
        detector: PathBuf,

        /// Parseq 30 model path
        #[arg(
            long,
            default_value = "../ndlocr-lite/src/model/parseq-ndl-16x256-30-tiny-192epoch-tegaki3.onnx"
        )]
        rec30: PathBuf,

        /// Parseq 50 model path
        #[arg(
            long,
            default_value = "../ndlocr-lite/src/model/parseq-ndl-16x384-50-tiny-146epoch-tegaki2.onnx"
        )]
        rec50: PathBuf,

        /// Parseq 100 model path
        #[arg(
            long,
            default_value = "../ndlocr-lite/src/model/parseq-ndl-16x768-100-tiny-165epoch-tegaki2.onnx"
        )]
        rec100: PathBuf,

        /// Vocabulary file path
        #[arg(long, default_value = "config/NDLmoji.txt")]
        vocab: PathBuf,
    },

    /// Batch process JSON files in well_known_set format
    TokenizeWellKnown {
        /// Path to directory or JSON file
        path: PathBuf,
    },

    /// Find vocabulary words missing from dictionary and generate translations
    FindMissing {
        /// Output path for the markdown report (default: missing_vocabulary.md in project root)
        #[arg(short, long)]
        output: Option<PathBuf>,

        /// Auto-generate missing words with translations
        #[arg(short, long)]
        generate: bool,

        /// OpenAI API base URL
        #[arg(
            long,
            env = "ORIGA_API_URL",
            default_value = "http://localhost:8001/v1"
        )]
        api_base: String,

        /// OpenAI API key
        #[arg(long, default_value = "none")]
        api_key: String,

        /// Model name for the OpenAI-compatible endpoint
        #[arg(long, default_value = "llm")]
        model: String,

        /// Number of concurrent translation requests
        #[arg(short = 'w', long, default_value = "32")]
        workers: usize,

        /// Chunk size for processing
        #[arg(long, default_value = "512")]
        chunk_size: usize,

        /// Only translate to Russian
        #[arg(long)]
        russian_only: bool,

        /// Only translate to English
        #[arg(long)]
        english_only: bool,
    },

    /// Build phrase dataset from transcriptions
    BuildPhraseDataset {
        /// Input JSON file with transcriptions
        #[arg(short, long)]
        input: PathBuf,

        /// Output directory for results
        #[arg(short, long)]
        output: PathBuf,

        /// Minimum vocabulary tokens per phrase
        #[arg(long, default_value = "2")]
        min_tokens: usize,
    },

    /// Validate vocabulary dictionary translations using LLM
    ValidateDictionary {
        /// OpenRouter API key (required, or set OPENROUTER_API_KEY env var)
        #[arg(long, env = "OPENROUTER_API_KEY")]
        api_key: String,

        /// OpenAI-compatible API base URL
        #[arg(long, default_value = "https://openrouter.ai/api/v1")]
        api_base: String,

        /// LLM model to use
        #[arg(long, default_value = "google/gemini-2.0-flash-001")]
        model: String,

        /// Number of concurrent validation requests
        #[arg(short = 'w', long, default_value = "8")]
        workers: usize,

        /// Output path for JSONL progress file (default: invalid_vocabulary.jsonl in project root)
        #[arg(short, long)]
        output: Option<PathBuf>,

        /// Show what would be done without making API calls
        #[arg(long)]
        dry_run: bool,

        /// Limit number of words to validate
        #[arg(long)]
        limit: Option<usize>,
    },

    /// Print a grammar prompt to stdout without calling the LLM
    GenerateGrammarPrompt {
        /// Grammar pattern title (e.g. ～ます, ～てください)
        #[arg(short, long)]
        title: String,

        /// JLPT level (N5, N4, N3, N2, N1)
        #[arg(short, long, default_value = "N5")]
        level: String,

        /// Optional rule name from grammar index for additional context
        #[arg(long)]
        rule_name_from_index: Option<String>,
    },

    /// Generate grammar rule descriptions using LLM
    GenerateGrammar {
        /// Rule ID to generate (omit with --all for batch mode)
        rule_id: Option<String>,

        /// Generate descriptions for all rules
        #[arg(long)]
        all: bool,

        /// Rule indices to regenerate (comma-separated, e.g. "153,176,202,193")
        #[arg(long)]
        indices: Option<String>,

        /// Filter by JLPT level (N5, N4, N3) — use with --all
        #[arg(long)]
        level: Option<String>,

        /// OpenAI-compatible API base URL
        #[arg(
            long,
            env = "ORIGA_API_URL",
            default_value = "http://localhost:8001/v1"
        )]
        api_base: String,

        /// API key
        #[arg(long, default_value = "none")]
        api_key: String,

        /// LLM model to use (e.g. "minimax/minimax-m2.5:free")
        #[arg(long)]
        model: Option<String>,

        /// Enable reasoning with high effort
        #[arg(long)]
        reasoning: bool,

        /// Number of concurrent workers (0 = sequential)
        #[arg(short = 'w', long, default_value = "1")]
        workers: usize,

        /// Show what would be done without making changes
        #[arg(long)]
        dry_run: bool,

        /// Custom path to grammar.json
        #[arg(long)]
        grammar_path: Option<PathBuf>,
    },

    /// Remove duplicate readings from kanji dictionary
    DedupKanjiReadings {
        /// Path to kanji.json
        #[arg(short, long, default_value = "cdn/dictionary/kanji.json")]
        input: PathBuf,

        /// Show what would be changed without writing
        #[arg(long)]
        dry_run: bool,
    },

    /// Collapse same-body kun readings and on reading variants in kanji.json
    CollapseKanjiReadings {
        /// Path to kanji.json
        #[arg(short, long, default_value = "cdn/dictionary/kanji.json")]
        input: PathBuf,

        /// Path to the JmdictFurigana corpus
        #[arg(long, default_value = "cdn/dictionaries/JmdictFurigana.txt")]
        furigana: PathBuf,

        /// Write changes back (with a .bak backup); without this flag the
        /// run only reports what would change
        #[arg(long)]
        apply: bool,
    },

    /// Apply targeted reading removal patches to kanji dictionary
    PatchKanjiReadings {
        /// Path to kanji.json
        #[arg(short, long, default_value = "cdn/dictionary/kanji.json")]
        input: PathBuf,

        /// Path to patches JSON file
        #[arg(short, long, default_value = "cdn/dictionary/kanji_patches.json")]
        patches: PathBuf,

        /// Show what would be changed without writing
        #[arg(long)]
        dry_run: bool,
    },

    /// Regenerate translations for invalid vocabulary words
    RegenerateInvalid {
        /// Path to JSONL progress file from validate-dictionary
        #[arg(short, long)]
        input: PathBuf,

        /// OpenAI-compatible API base URL
        #[arg(
            long,
            env = "ORIGA_API_URL",
            default_value = "http://localhost:8001/v1"
        )]
        api_base: String,

        /// API key
        #[arg(long, default_value = "none")]
        api_key: String,

        /// Number of concurrent translation requests
        #[arg(short = 'w', long, default_value = "8")]
        workers: usize,

        /// Show what would be done without making changes
        #[arg(long)]
        dry_run: bool,

        /// Only translate to Russian
        #[arg(long)]
        russian_only: bool,

        /// Only translate to English
        #[arg(long)]
        english_only: bool,
    },

    /// Re-tokenize phrase_index.json tokens with the current tokenizer
    RetokenizePhrases {
        /// Path to phrase_index.json
        #[arg(long)]
        index: PathBuf,

        /// Directory containing data_bundle_*.json (phrase texts)
        #[arg(long)]
        data_dir: PathBuf,
    },

    /// Enrich phrase index with grammar rule detection
    EnrichPhrasesWithGrammar {
        /// Input phrase_index.json path
        #[arg(short, long)]
        input: PathBuf,

        /// Directory containing chunk data files (p*.json)
        #[arg(long)]
        chunks_dir: PathBuf,

        /// Path to grammar.json
        #[arg(short, long)]
        grammar: PathBuf,

        /// Output enriched phrase_index.json path
        #[arg(short, long)]
        output: PathBuf,

        /// Dictionary directory for tokenizer (optional, uses default path)
        #[arg(long)]
        dictionary_dir: Option<PathBuf>,
    },

    /// Build pre-parsed rkyv blobs (furigana, vocabulary) for CDN deploy.
    ///
    /// Regenerates blobs whose sources changed (skip when the existing blob
    /// header is fresh). Blobs are deterministic: identical sources produce
    /// identical bytes, keeping the CDN manifest hash stable.
    BuildCdnRkyv {
        /// CDN root directory ($ORIGA_CDN_DIR or ~/origa-cdn).
        #[arg(long, default_value = None)]
        cdn_dir: Option<PathBuf>,
    },

    /// Build phrase tokenization precompute blobs (#521): per-chunk rkyv
    /// blobs with furigana spans + tokens for every phrase render string.
    ///
    /// Requires the tokenizer dictionary (lindera) and JmdictFurigana in
    /// the CDN checkout. Freshness binds to the chunk bytes plus the
    /// dictionary inputs, so a dictionary bump regenerates all chunks.
    /// Build grammar tokenization precompute (#521): one deflated rkyv
    /// blob with furigana spans for every grammar markdown text node and
    /// whole string. Freshness binds to both grammar sources plus the
    /// tokenizer inputs.
    BuildGrammarPrecompute {
        /// CDN root directory ($ORIGA_CDN_DIR or ~/origa-cdn).
        #[arg(long, default_value = None)]
        cdn_dir: Option<PathBuf>,
    },

    /// Build phrase tokenization precompute (#521): per-chunk deflated
    /// rkyv blobs keyed by the full phrase text and each of its render
    /// sentences.
    ///
    /// Requires the tokenizer dictionary (lindera) and JmdictFurigana in
    /// the CDN checkout. Freshness binds the chunk bytes plus the
    /// dictionary inputs, so a dictionary bump regenerates all chunks.
    BuildPhrasePrecompute {
        /// CDN root directory ($ORIGA_CDN_DIR or ~/origa-cdn).
        #[arg(long, default_value = None)]
        cdn_dir: Option<PathBuf>,
    },

    /// Guard dictionary hole-fill candidates against kana duplicates
    /// (uwuwu#3599): reject a kana candidate that duplicates a live kanji
    /// entry with the same reading and overlapping glosses (K3/K1 of the
    /// origa#3226 audit). Writes the accepted candidates and a JSONL
    /// report; the corpus itself is only read.
    GuardKanaDups {
        /// Candidate map JSON (chunk-shaped: key -> ru/en/vi/ko lists)
        #[arg(short, long)]
        input: PathBuf,

        /// Output path for the accepted candidate map
        #[arg(short, long)]
        output: PathBuf,

        /// Output path for the JSONL report (one line per candidate)
        #[arg(short, long)]
        report: PathBuf,

        /// CDN root directory ($ORIGA_CDN_DIR or ~/origa-cdn).
        #[arg(long, default_value = None)]
        cdn_dir: Option<PathBuf>,
    },
}

#[cfg(test)]
mod tests {
    use super::Cli;
    use clap::CommandFactory;

    /// The README catalog must know the live command set: every CLI
    /// subcommand is mentioned in `utils/README.md`. The only intentional
    /// omission is `generate-grammar-prompt` (the README says so — a
    /// removal candidate alongside `generate-grammar`).
    #[test]
    fn readme_catalog_lists_all_cli_subcommands() {
        let readme = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md"))
            .expect("utils/README.md must be readable from the crate root");

        let intentional = ["help", "generate-grammar-prompt"];
        let missing: Vec<String> = Cli::command()
            .get_subcommands()
            .map(|sub| sub.get_name().to_string())
            .filter(|name| !intentional.contains(&name.as_str()))
            .filter(|name| !readme.contains(&format!("`{name}`")))
            .collect();

        assert!(
            missing.is_empty(),
            "utils/README.md misses CLI commands: {missing:?}"
        );
    }
}
