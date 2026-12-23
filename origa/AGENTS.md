# AGENTS.md: `origa` crate

Core business logic of Origa: domain models, use cases, traits, OCR, STT, dictionaries. Rust 2024 edition. Layering: use cases depend on the domain and on traits, not on infrastructure.

## Structure

```text
origa/src/
├── domain/            entities and rules
│   ├── error.rs       OrigaError and ErrorCategory
│   ├── srs.rs         FSRS scheduling
│   ├── knowledge/     card, vocabulary, kanji, grammar, phrase, lesson, stats
│   ├── memory/        SRS memory state (value objects)
│   ├── tokenizer/     part-of-speech and translation types
│   └── grammar/       grammar forms and quiz generation
├── use_cases/         business workflows, one file each; tests in use_cases/tests/
├── traits/            UserRepository, CdnProvider, Transcriber
├── ocr/, stt/         NDLOCR-Lite and Whisper pipelines on ONNX Runtime
├── dictionary/        furigana, grammar, kanji, phrase, vocabulary, pitch audio, counters
└── corpus.rs          local corpus resolution contract (root AGENTS.md, Local corpus)
```

## Error handling

One `OrigaError` enum (`domain/error.rs`, `thiserror`). `.category()` maps an error to `ErrorCategory`: `Domain`, `Infrastructure`, `Import`. Use the category for UI handling.

```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
pub enum OrigaError {
    #[error("Card with id {card_id} not found")]
    CardNotFound { card_id: Ulid },
    #[error("OCR processing failed: {reason}")]
    OcrFailed { reason: String },
}
```

Never `unwrap()` in production.

## Native and WASM

The crate builds for native targets and for `wasm32-unknown-unknown`; the split is `cfg(target_arch = "wasm32")`. The ONNX pipelines carry `*_wasm.rs` counterparts (`ocr/*_wasm.rs`, `stt/whisper_wasm.rs`). `ort` runs natively, `ort-web` is the WASM backend. `hound` is native only.

## Key dependencies

`rs-fsrs` (scheduling), `lindera` with SudachiDict (tokenization), `ort` (ONNX Runtime for OCR and STT), `rkyv` (zero-copy dictionary deserialization), `rusqlite` (SQLite for the Anki import), `ulid` (identifiers).

## Conventions

- **IDs:** always `Ulid`, never raw strings or integers.
- **Logging:** `tracing` only. Never `println!`.
- **Async:** `async fn` in traits directly. Never `#[async_trait]`.
- **Dead code:** never `#[allow(dead_code)]`.
- **Types:** explicit signatures on every public function.
- **Vocabulary:** domain terms in code, tests and docs follow `origa/docs/glossary.md`. A concept that is missing there is added before it is used.

## Testing

```bash
cargo test -p origa                    # all tests
cargo test -p origa test_name          # one test by name
cargo test -p origa -- --nocapture     # with output
```

Tests are executable specifications. Four rules apply to every test in this crate. Canonical examples: `domain/knowledge/daily_history_tests.rs`, `domain/srs.rs`, `use_cases/tests/journeys/card_lifecycle.rs`.

### Naming: behavior, not method

Pattern (a guideline, not a parser rule): `<subject>_<condition>_<expected_result>`. The name alone tells what behavior is verified.

- `merge_with_takes_higher_lessons`: what the merge does.
- `toggle_favorite_twice_returns_to_original_state`: a multi-step behavior reads as a spec.
- `rate_mode_serde_roundtrip_preserves_wire_format`: a parameterized test names the shared behavior.

No `test_` prefix: the `#[test]` attribute is the marker. One concept per test. When a name asserts two outcomes that can fail independently, split the test. A name may contain "and" when the outcomes are facets of one behavior (`rate_memory_again_on_new_card_returns_short_interval_and_learning_state`).

### Structure: AAA with explicit comments

Non-trivial tests carry `// Arrange`, `// Act` and `// Assert` comments:

```rust
#[tokio::test]
async fn toggle_favorite_twice_returns_to_original_state() {
    // Arrange
    let repo = InMemoryUserRepository::with_user(user_with_card("word"));
    let card_id = first_card_id(&repo).await;
    let use_case = ToggleFavoriteUseCase::new(&repo);

    // Act
    let first = use_case.execute(card_id).await.unwrap();
    let second = use_case.execute(card_id).await.unwrap();

    // Assert
    assert!(first, "first toggle turns favorite on");
    assert!(!second, "second toggle turns favorite off");
}
```

Trivial one-liners skip the comments. Extract the setup into helpers (`user_with_card`, `first_card_id`) when the same arrangement repeats.

### Parameterization: `rstest` when three or more cases share a behavior

Three or more tests that differ only in input data and assert the same invariant collapse into one `#[rstest]` test.

```rust
#[rstest]
#[case::phrase_review(RateMode::PhraseReview, "PhraseReview")]
#[case::onboarding_scoring(RateMode::OnboardingScoring, "OnboardingScoring")]
#[case::grammar_review(RateMode::GrammarReview, "GrammarReview")]
#[case::kanji_review(RateMode::KanjiReview, "KanjiReview")]
#[case::short_term_backcompat(RateMode::ShortTerm, "FixationLesson")]
fn rate_mode_serde_roundtrip_preserves_wire_format(
    #[case] mode: RateMode,
    #[case] expected_json: &str,
) {
    let json = serde_json::to_string(&mode).unwrap();
    assert_eq!(json, format!("\"{expected_json}\""));
    let deserialized: RateMode = serde_json::from_str(&json).unwrap();
    assert_eq!(deserialized, mode);
}
```

- The function name describes the shared behavior, not one case.
- Each `#[case]` is a data variant. The body asserts one invariant for all of them.
- `#[case::named]` shows a sub-behavior in the test output.

Do not collapse tests whose bodies diverge in setup or assertions. The four "Again on new card" tests in `srs.rs` look similar and stay apart: the Standard case asserts the next-review bounds and `CardState::Learning`, the phrase case asserts the state, the grammar and kanji cases assert the interval only. A collapse would lose coverage or silently change what is asserted.

### Behavior, not implementation

Assert observable outcomes (state, return values), not internal dispatch or private fields. A refactor that preserves behavior must not break a test.

## Boundaries

**Always:** `cargo clippy -p origa -- -D warnings`, `cargo fmt` and a green `cargo test -p origa` before a commit.
**Ask first:** changes in `domain/` or in `Cargo.toml`.
**Never:** `unwrap()` in production, `#[async_trait]`, `#[allow(dead_code)]`, `println!` or `console.log`, removing tests.
