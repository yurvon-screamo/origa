//! Log-safe summaries of deep-link payloads and URLs (uwuwu#2293).
//!
//! The host handler for `deep-link://new-url` logs to Sentry Logs /
//! breadcrumbs and (on Android) logcat. OAuth callbacks carry secrets in
//! the query (`origa://auth/callback?code=…&state=…`) and potentially in
//! the fragment (`#access_token=…`), so raw payloads/URLs must never reach
//! a log line. Owner variant A: keep scheme + path and the URL count for
//! delivery diagnostics, drop everything from the first `?` or `#` on.
//!
//! Accepted residual: authority and path survive the cut, so a foreign URL
//! with userinfo would keep it. The `origa://` contour has no such URLs.

/// Reduces a URL to scheme + path: everything before the first `?` or `#`.
/// An empty result (empty input, or input starting with `?`/`#`) becomes
/// the `(empty)` placeholder so the log line keeps its shape.
pub fn summarize_url(url: &str) -> String {
    let cut = url.find(['?', '#']).unwrap_or(url.len());
    let head = &url[..cut];
    if head.is_empty() {
        "(empty)".to_string()
    } else {
        head.to_string()
    }
}

/// Summarizes a raw `deep-link://new-url` payload: the URL count plus each
/// URL's [`summarize_url`] reduction. An unparseable payload contributes
/// only its byte length — never its content.
pub fn summarize_payload(payload: &str) -> String {
    match serde_json::from_str::<Vec<String>>(payload) {
        Ok(urls) => {
            let summaries: Vec<String> = urls.iter().map(|url| summarize_url(url)).collect();
            format!("{} url(s): {}", urls.len(), summaries.join(", "))
        },
        Err(_) => format!("unparseable payload ({} bytes)", payload.len()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_query_is_cut_including_the_code() {
        let summary = summarize_url("origa://auth/callback?code=SECRET&state=s1");
        assert_eq!(summary, "origa://auth/callback");
        assert!(!summary.contains("code="));
        assert!(!summary.contains("SECRET"));
    }

    #[test]
    fn url_fragment_is_cut_including_the_token() {
        let summary = summarize_url("origa://auth/callback#access_token=SECRET");
        assert_eq!(summary, "origa://auth/callback");
        assert!(!summary.contains("access_token="));
        assert!(!summary.contains("SECRET"));
    }

    #[test]
    fn url_without_query_or_fragment_is_kept_whole() {
        assert_eq!(
            summarize_url("origa://auth/callback"),
            "origa://auth/callback"
        );
    }

    #[test]
    fn empty_and_query_only_urls_become_the_placeholder() {
        assert_eq!(summarize_url(""), "(empty)");
        assert_eq!(summarize_url("?code=SECRET"), "(empty)");
        assert_eq!(summarize_url("#access_token=SECRET"), "(empty)");
    }

    #[test]
    fn payload_list_keeps_the_count_and_drops_secrets() {
        let payload =
            r#"["origa://auth/callback?code=SECRET&state=s1","origa://library?x=1#frag"]"#;
        let summary = summarize_payload(payload);
        assert_eq!(summary, "2 url(s): origa://auth/callback, origa://library");
        assert!(!summary.contains("SECRET"));
        assert!(!summary.contains("code="));
    }

    #[test]
    fn unparseable_payload_contributes_only_its_byte_length() {
        let summary = summarize_payload("not json with SECRET inside");
        assert_eq!(summary, "unparseable payload (27 bytes)");
        assert!(!summary.contains("SECRET"));
    }
}
