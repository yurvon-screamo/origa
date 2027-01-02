//! `utils build-word-steps` и `utils build-step-sets` (uwuwu#3164):
//! сборка `dictionary/word_steps.json` и сетов ступеней в локальном
//! корпусе. Логика — в `origa::dictionary::vocabulary::word_steps_build` и
//! `origa::domain::step_sets`, здесь только файлы корпуса.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use origa::dictionary::vocabulary::word_steps_build::WordStepsStats;
use origa::dictionary::vocabulary::word_steps_build::{
    CLEF_SOURCE, V8_SOURCE, WORD_STEPS_FILE, build_word_steps, clean_surfaces_by_step,
};
use origa::domain::{
    OrigaError, STEP_SET_TYPE, Step, StepSet, merge_step_set_meta, split_step_sets, step_set_json,
    with_step_type,
};

const CHUNK_COUNT: usize = 11;
const SETS_META: &str = "well_known_set/well_known_sets_meta.json";
const TYPES_META: &str = "well_known_set/well_known_types_meta.json";

fn read(cdn_dir: &Path, relative: &str) -> Result<String, OrigaError> {
    let path = cdn_dir.join(relative);
    fs::read_to_string(&path).map_err(|e| OrigaError::RepositoryError {
        reason: format!("failed to read {}: {e}", path.display()),
    })
}

fn write(cdn_dir: &Path, relative: &str, text: &str) -> Result<(), OrigaError> {
    let path = cdn_dir.join(relative);
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    fs::write(&path, text).map_err(|e| OrigaError::RepositoryError {
        reason: format!("failed to write {}: {e}", path.display()),
    })
}

fn chunk_texts(cdn_dir: &Path) -> Result<Vec<String>, OrigaError> {
    (1..=CHUNK_COUNT)
        .map(|index| read(cdn_dir, &format!("dictionary/chunk_{index:02}.json")))
        .collect()
}

/// Пишет `dictionary/word_steps.json`; возвращает счётчики сборки.
pub fn build_steps_file(cdn_dir: &Path) -> Result<WordStepsStats, OrigaError> {
    let clef = read(cdn_dir, CLEF_SOURCE)?;
    let v8 = read(cdn_dir, V8_SOURCE)?;
    let chunks = chunk_texts(cdn_dir)?;
    let refs: Vec<&str> = chunks.iter().map(String::as_str).collect();
    let build = build_word_steps(&clef, &v8, &refs)?;
    write(cdn_dir, WORD_STEPS_FILE, &build.json)?;
    Ok(build.stats)
}

/// Пишет `well_known_set/step_*.json`, обновляет метаданные наборов и
/// типов; возвращает число файлов сетов.
pub fn build_step_set_files(cdn_dir: &Path) -> Result<usize, OrigaError> {
    let table = read(cdn_dir, WORD_STEPS_FILE)?;
    let by_step = clean_surfaces_by_step(&table)?;
    let sets: Vec<StepSet> = split_step_sets(by_step);
    for set in &sets {
        let json = step_set_json(set).map_err(|e| OrigaError::RepositoryError {
            reason: e.to_string(),
        })?;
        write(cdn_dir, &format!("well_known_set/{}.json", set.id()), &json)?;
    }
    let meta = read(cdn_dir, SETS_META)?;
    let merged = merge_step_set_meta(&meta, &sets).map_err(|e| OrigaError::RepositoryError {
        reason: e.to_string(),
    })?;
    write(cdn_dir, SETS_META, &merged)?;
    let types = read(cdn_dir, TYPES_META)?;
    let with_type = with_step_type(&types).map_err(|e| OrigaError::RepositoryError {
        reason: e.to_string(),
    })?;
    write(cdn_dir, TYPES_META, &with_type)?;
    Ok(sets.len())
}

fn summary(by_step: &BTreeMap<Step, usize>) -> String {
    by_step
        .iter()
        .map(|(step, count)| format!("{step}={count}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn set_summary(cdn_dir: &Path) -> Result<String, OrigaError> {
    let table = read(cdn_dir, WORD_STEPS_FILE)?;
    let by_step: BTreeMap<Step, usize> = clean_surfaces_by_step(&table)?
        .into_iter()
        .map(|(step, surfaces)| (step, surfaces.len()))
        .collect();
    Ok(summary(&by_step))
}

pub fn run_build_word_steps(cdn_dir: Option<PathBuf>) -> Result<(), OrigaError> {
    let cdn_dir = cdn_dir.unwrap_or_else(crate::utils::cdn_dir);
    let stats = build_steps_file(&cdn_dir)?;
    println!(
        "word_steps.json: surfaces={} clean={} excluded_model={} no_model_score={} without_freq={}",
        stats.surfaces, stats.clean, stats.excluded_model, stats.no_model_score, stats.without_freq
    );
    println!("clean surfaces by step: {}", set_summary(&cdn_dir)?);
    Ok(())
}

pub fn run_build_step_sets(cdn_dir: Option<PathBuf>) -> Result<(), OrigaError> {
    let cdn_dir = cdn_dir.unwrap_or_else(crate::utils::cdn_dir);
    let files = build_step_set_files(&cdn_dir)?;
    println!("step sets written: {files} files (type {STEP_SET_TYPE})");
    Ok(())
}
