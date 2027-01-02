//! Writing generated content back into a rule: one language section
//! at a time, preserving the curated corpus title (#501).

use serde_json::Value;

use crate::api::GrammarContent;

pub(super) fn update_rule_content(rule: &mut Value, language: &str, content: &GrammarContent) {
    let lang_obj = rule.get_mut("content").and_then(|c| c.get_mut(language));
    let Some(lang_obj) = lang_obj else {
        return;
    };

    // Title convention (#501): the corpus title is curated by hand
    // (pattern + localized qualifier) and must survive LLM enrichment.
    // Only a hollow rule (empty title) takes the generated one.
    let existing_title = lang_obj.get("title").and_then(|v| v.as_str()).unwrap_or("");
    if existing_title.trim().is_empty() {
        lang_obj["title"] = Value::String(content.title.clone());
    }
    lang_obj["short_description"] = Value::String(content.short_description.clone());
    lang_obj["explanation"] = Value::String(content.explanation.clone());
    lang_obj["how_to_form"] = Value::String(content.how_to_form.clone());
    lang_obj["examples"] = Value::String(content.examples.clone());
    lang_obj["nuances"] = Value::String(content.nuances.clone());
    lang_obj["pro_tip"] = Value::String(content.pro_tip.clone());
    if let Some(rp) = &content.related_patterns {
        lang_obj["related_patterns"] = Value::String(rp.clone());
    } else {
        lang_obj
            .as_object_mut()
            .map(|obj| obj.remove("related_patterns"));
    }
}
