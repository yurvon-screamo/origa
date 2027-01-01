//! The `prompts` capability: ready-made prompts of the landing canon
//! (`content/assistant/<locale>/prompts.md`, task origa#3165 section 6). A
//! prompt is a `## name` heading, a `description:` line and a body.

use super::super::pages::Lang;
use serde_json::{Value, json};

fn source(lang: Lang) -> &'static str {
    match lang {
        Lang::En => include_str!("../../../../origa_landing/content/assistant/en/prompts.md"),
        Lang::Ru => include_str!("../../../../origa_landing/content/assistant/ru/prompts.md"),
        Lang::Ko => include_str!("../../../../origa_landing/content/assistant/ko/prompts.md"),
        Lang::Vi => include_str!("../../../../origa_landing/content/assistant/vi/prompts.md"),
        Lang::Ja => include_str!("../../../../origa_landing/content/assistant/ja/prompts.md"),
    }
}

/// `(name, description, body)` of every prompt of the canon, in order.
fn parse(markdown: &str) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    let mut name: Option<String> = None;
    let mut description = String::new();
    let mut body: Vec<&str> = Vec::new();
    for line in markdown.lines() {
        if let Some(heading) = line.strip_prefix("## ") {
            if let Some(previous) = name.take() {
                out.push((
                    previous,
                    description.trim().to_string(),
                    body.join("\n").trim().to_string(),
                ));
                description = String::new();
                body.clear();
            }
            name = Some(heading.trim().to_string());
        } else if let Some(rest) = line.trim().strip_prefix("description:") {
            description.push_str(rest.trim());
        } else if name.is_some() {
            body.push(line);
        }
    }
    if let Some(previous) = name {
        out.push((
            previous,
            description.trim().to_string(),
            body.join("\n").trim().to_string(),
        ));
    }
    out
}

/// `prompts/list` in the language of the request.
pub fn list(lang: Lang) -> Value {
    let prompts: Vec<Value> = parse(source(lang))
        .iter()
        .map(|(name, description, _)| json!({ "name": name, "description": description }))
        .collect();
    json!({ "prompts": prompts })
}

/// `prompts/get` in the language of the request (`Accept-Language`); the
/// names are the same in every locale, so a client lists in English and
/// gets the text in its own language.
pub fn get(params: &Value, lang: Lang) -> Result<Value, (i32, String)> {
    let wanted = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| (-32602, "prompts/get needs a name".to_string()))?;
    let prompts = parse(source(lang));
    let Some((_, description, body)) = prompts.into_iter().find(|(name, ..)| name == wanted) else {
        return Err((-32602, format!("unknown prompt: {wanted}")));
    };
    Ok(json!({
        "description": description,
        "messages": [{
            "role": "user",
            "content": { "type": "text", "text": body }
        }]
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_locale_lists_the_same_prompts_with_a_description_and_a_body() {
        let english: Vec<String> = parse(source(Lang::En))
            .into_iter()
            .map(|(n, ..)| n)
            .collect();
        assert_eq!(english, ["today", "mine", "mock-test"]);
        for lang in Lang::ALL.iter().copied().filter(|lang| *lang != Lang::En) {
            let parsed = parse(source(lang));
            let names: Vec<String> = parsed.iter().map(|(n, ..)| n.clone()).collect();
            assert_eq!(names, english, "{lang:?}");
            for (_, description, body) in parsed {
                assert!(!description.is_empty() && !body.is_empty(), "{lang:?}");
            }
        }
    }

    #[test]
    fn get_returns_the_named_prompt_or_a_protocol_error() {
        let value = get(&json!({ "name": "today" }), Lang::Ru).expect("prompt");
        assert!(
            value["messages"][0]["content"]["text"]
                .as_str()
                .expect("text")
                .contains("профил")
        );
        assert_eq!(
            get(&json!({ "name": "nope" }), Lang::En)
                .expect_err("unknown")
                .0,
            -32602
        );
    }
}
