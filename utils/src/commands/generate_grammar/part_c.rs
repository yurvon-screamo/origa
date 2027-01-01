//! Part of `generate_grammar.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

pub(crate) fn resolve_grammar_path(custom_path: Option<&PathBuf>) -> PathBuf {
    match custom_path {
        Some(p) => p.clone(),
        None => crate::utils::cdn_dir()
            .join("grammar")
            .join("grammar_v3.json"),
    }
}
pub(crate) fn load_grammar_json(path: &PathBuf) -> Result<Value, OrigaError> {
    let content = fs::read_to_string(path).map_err(|e| OrigaError::TokenizerError {
        reason: format!("Failed to read {}: {}", path.display(), e),
    })?;
    // Strip UTF-8 BOM if present
    let content = content.strip_prefix('\u{FEFF}').unwrap_or(&content);
    serde_json::from_str(content).map_err(|e| OrigaError::TokenizerError {
        reason: format!("Failed to parse {}: {}", path.display(), e),
    })
}
