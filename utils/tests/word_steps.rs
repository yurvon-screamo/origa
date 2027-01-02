//! Coverage and pin of `dictionary/word_steps.json` (uwuwu#3164, LV-3164-2).
//!
//! Every dictionary surface carries either a step with a frequency or an
//! `excluded` reason; the counts are the Design measurement of #3164
//! (clean 70 317, excluded by the model 4 282, no model score 24 465,
//! 99 064 surfaces). The pin follows the corpus contract: a drifted or
//! absent corpus skips locally and fails in CI. When the model tables are
//! present in the corpus (origin machine only), the delivered file must be
//! byte-equal to a fresh build.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use origa::corpus::cdn_dir;
use origa::dictionary::vocabulary::word_steps::{NO_MODEL_SCORE, WordLevel, WordStepTable};
use origa::dictionary::vocabulary::word_steps_build::{
    CLEF_SOURCE, V8_SOURCE, WORD_STEPS_FILE, build_word_steps,
};
use origa::domain::Step;
use sha2::{Digest, Sha256};

const PIN: &str = include_str!("../../origa/tests/fixtures/word_steps.sha256");
const EXPECTED_SURFACES: usize = 99_064;
const EXPECTED_CLEAN: usize = 70_317;
const EXPECTED_NO_MODEL_SCORE: usize = 24_465;
const EXPECTED_EXCLUDED_MODEL: usize = 4_282;
const CHUNK_COUNT: usize = 11;

/// Steps of the 70 140 clean identities (Design measurement): the same
/// numbers `StepContent` totals are checked against.
const EXPECTED_IDENTITIES: [(Step, usize); 16] = [
    (Step::A1_1, 353),
    (Step::A1_2, 354),
    (Step::A1_3, 357),
    (Step::A2_1, 638),
    (Step::A2_2, 636),
    (Step::A2_3, 647),
    (Step::B1_1, 2_080),
    (Step::B1_2, 2_088),
    (Step::B1_3, 2_134),
    (Step::B2_1, 4_321),
    (Step::B2_2, 4_345),
    (Step::B2_3, 4_547),
    (Step::C1_1, 6_331),
    (Step::C1_2, 6_333),
    (Step::C1_3, 6_816),
    (Step::C2, 28_160),
];

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn read(path: &Path, what: &str) -> Option<String> {
    if !origa::corpus::corpus_available(what, path) {
        return None;
    }
    let bytes = fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    Some(String::from_utf8(bytes).unwrap_or_else(|e| panic!("{}: {e}", path.display())))
}

/// The delivered table behind the corpus gate and the pin; `None` = skip.
fn delivered_table(what: &str) -> Option<(String, WordStepTable)> {
    let path = cdn_dir().join(WORD_STEPS_FILE);
    let json = read(&path, what)?;
    let seen = hex(&Sha256::digest(json.as_bytes()));
    let (pinned, _) = PIN
        .split_once("  ")
        .unwrap_or_else(|| panic!("malformed pin line: {PIN}"));
    if !origa::corpus::corpus_pin_matches(what, &path, &seen, pinned) {
        return None;
    }
    let table = WordStepTable::parse(&json).expect("delivered word_steps.json parses");
    Some((json, table))
}

fn read_sources() -> Option<(String, String, Vec<String>)> {
    let root = cdn_dir();
    // The model tables live only on the origin machine (never deployed):
    // their absence is a plain skip in every mode, unlike the delivered
    // table above, which the corpus gate pins.
    if !root.join(CLEF_SOURCE).exists() || !root.join(V8_SOURCE).exists() {
        eprintln!("[skip] word steps model tables not in the corpus — origin machine only");
        return None;
    }
    let clef = fs::read_to_string(root.join(CLEF_SOURCE)).expect("clef table reads");
    let v8 = fs::read_to_string(root.join(V8_SOURCE)).expect("v8 table reads");
    let mut chunks = Vec::with_capacity(CHUNK_COUNT);
    for index in 1..=CHUNK_COUNT {
        chunks.push(read(
            &root.join(format!("dictionary/chunk_{index:02}.json")),
            "dictionary chunk",
        )?);
    }
    Some((clef, v8, chunks))
}

#[test]
fn word_steps_cover_every_dictionary_surface() {
    let Some((_, table)) = delivered_table("word steps") else {
        return;
    };
    assert_eq!(table.len(), EXPECTED_SURFACES);

    let mut clean = 0;
    let mut no_model = 0;
    let mut excluded_model = 0;
    for (surface, level) in table.iter() {
        let WordLevel {
            step,
            freq_z,
            excluded_reason,
        } = level;
        match excluded_reason.as_deref() {
            None => {
                clean += 1;
                assert!(step.is_some(), "clean surface has a step");
            },
            Some(NO_MODEL_SCORE) => {
                no_model += 1;
                assert!(step.is_none(), "{surface}: tail carries no step");
                assert!(freq_z.is_none(), "{surface}: tail carries no frequency");
            },
            Some(_) => {
                excluded_model += 1;
                let step = step.expect("model-excluded surface keeps its band tail");
                assert_eq!(
                    step.band_tail(),
                    step,
                    "excluded keeps the third tier of its band"
                );
            },
        }
    }
    assert_eq!(clean, EXPECTED_CLEAN);
    assert_eq!(no_model, EXPECTED_NO_MODEL_SCORE);
    assert_eq!(excluded_model, EXPECTED_EXCLUDED_MODEL);
    assert_eq!(
        clean + no_model + excluded_model,
        EXPECTED_SURFACES,
        "no surface is left out"
    );
}

#[test]
fn word_steps_identity_totals_match_design_measurement() {
    let Some((_, table)) = delivered_table("word steps") else {
        return;
    };
    let mut identities: BTreeMap<String, Step> = BTreeMap::new();
    let mut counted: BTreeMap<Step, usize> = BTreeMap::new();
    for (surface, level) in table.iter() {
        if level.clean_step().is_none() {
            continue;
        }
        let Some(step) = table.identity_step(surface) else {
            panic!("{surface}: clean surface must resolve to a step");
        };
        let key = origa::domain::canonical_surface(surface).to_string();
        match identities.get(&key) {
            Some(seen) => assert_eq!(*seen, step, "{surface}: one step per identity"),
            None => {
                identities.insert(key, step);
                *counted.entry(step).or_default() += 1;
            },
        }
    }
    for (step, expected) in EXPECTED_IDENTITIES {
        assert_eq!(counted.get(&step).copied().unwrap_or(0), expected, "{step}");
    }
    assert_eq!(identities.len(), 70_140);
}

#[test]
fn word_steps_delivered_file_equals_fresh_build() {
    let Some((delivered, _)) = delivered_table("word steps") else {
        return;
    };
    let Some((clef, v8, chunks)) = read_sources() else {
        eprintln!("[skip] word steps model tables not in the corpus — origin machine only");
        return;
    };
    let refs: Vec<&str> = chunks.iter().map(String::as_str).collect();
    let build = build_word_steps(&clef, &v8, &refs).expect("fresh build");
    assert_eq!(
        build.json, delivered,
        "delivered file is stale: rerun `utils build-word-steps`"
    );
}

#[test]
fn word_steps_pin_names_the_delivered_file() {
    let pinned = PathBuf::from(PIN.trim().split_once("  ").expect("sha256sum format").1);
    assert_eq!(pinned, PathBuf::from(WORD_STEPS_FILE));
}
