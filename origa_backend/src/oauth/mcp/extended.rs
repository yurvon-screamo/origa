//! Extended MCP tools for origa#3165: content checks, material intake,
//! analytics and mock tests. Implementations stay on existing domain
//! functions (`score_content`, dictionary constructors, JLPT content);
//! this module only adapts them to tool arguments. Tool families:
//! material, sets, analytics, mock_test, situation.

mod analytics;
mod material;
mod mock_test;
mod sets;
mod situation;

use serde_json::Value;

use super::tools::ToolError;

pub(super) const MAX_ITEMS: usize = 50;

pub(super) fn invalid(message: impl Into<String>) -> ToolError {
    ToolError::new("invalid_argument", message, false)
}

pub(super) fn not_found(message: impl Into<String>) -> ToolError {
    ToolError::new("not_found", message, false)
}

pub(super) fn text_argument(arguments: &Value) -> Result<String, ToolError> {
    let text = arguments
        .get("text")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid("text is required"))?;
    if text.chars().count() > 4000 {
        return Err(invalid("text is longer than 4000 characters"));
    }
    Ok(text.to_string())
}

pub use analytics::{error_breakdown, insights, load_plan, readiness_forecast};
pub use material::{add_material, check_text_coverage, check_writing, commit_cards, mine_text};
pub use mock_test::{create_mock_test, submit_mock_test};
pub use sets::{import_set, list_sets, save_school_lesson, search_grammar_rules};
pub use situation::situation_set;
