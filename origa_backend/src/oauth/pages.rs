//! HTML pages of the OAuth host: login, consent and connections. The text
//! and the markup of every page are the landing canon (task origa#3165,
//! slice 9): `origa_landing/content/assistant/<locale>/ui/` holds one HTML
//! template per page (`{{name}}` placeholders, filled with escaped values)
//! and `strings.json` with the titles and messages. This file only fills
//! them; `DESIGN.md` rules (Cormorant headings, Noto Sans body, no border
//! radius, hard offset shadows) stay in the page frame.

use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    Ru,
    Ko,
    Vi,
    Ja,
}

impl Lang {
    /// Every locale the canon carries; the `ui()` match below and the
    /// tests iterate it, so a new locale is added in one place.
    pub const ALL: &[Lang] = &[Lang::En, Lang::Ru, Lang::Ko, Lang::Vi, Lang::Ja];

    pub fn from_headers(headers: &axum::http::HeaderMap) -> Self {
        let lang = headers
            .get(axum::http::header::ACCEPT_LANGUAGE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        let lowered = lang.to_lowercase();
        for (prefix, candidate) in [
            ("ru", Self::Ru),
            ("ko", Self::Ko),
            ("vi", Self::Vi),
            ("ja", Self::Ja),
        ] {
            if lowered.starts_with(prefix) {
                return candidate;
            }
        }
        Self::En
    }

    /// The templates and strings of the locale, embedded at compile time
    /// from the landing canon.
    fn ui(self) -> Ui {
        macro_rules! dir {
            ($path:literal) => {
                Ui {
                    // Parsed here, before the fallback: the raw-strings test
                    // reads it, so a broken file cannot hide behind it.
                    #[cfg(test)]
                    raw_strings: serde_json::from_str(include_str!(concat!(
                        $path,
                        "/strings.json"
                    ))),
                    login: include_str!(concat!($path, "/login.html")),
                    consent: include_str!(concat!($path, "/consent.html")),
                    connections_head: include_str!(concat!($path, "/connections_head.html")),
                    connections_empty: include_str!(concat!($path, "/connections_empty.html")),
                    connections_row: include_str!(concat!($path, "/connections_row.html")),
                    connections_tail: include_str!(concat!($path, "/connections_tail.html")),
                    // A broken canon file falls back to English, never to
                    // raw keys; the raw-strings test keeps every file parseable.
                    strings: serde_json::from_str(include_str!(concat!($path, "/strings.json")))
                        .unwrap_or_else(|_| {
                            serde_json::from_str(include_str!(
                                "../../../origa_landing/content/assistant/en/ui/strings.json"
                            ))
                            .unwrap_or(Value::Null)
                        }),
                }
            };
        }
        match self {
            Self::En => dir!("../../../origa_landing/content/assistant/en/ui"),
            Self::Ru => dir!("../../../origa_landing/content/assistant/ru/ui"),
            Self::Ko => dir!("../../../origa_landing/content/assistant/ko/ui"),
            Self::Vi => dir!("../../../origa_landing/content/assistant/vi/ui"),
            Self::Ja => dir!("../../../origa_landing/content/assistant/ja/ui"),
        }
    }
}

struct Ui {
    #[cfg(test)]
    raw_strings: Result<Value, serde_json::Error>,
    login: &'static str,
    consent: &'static str,
    connections_head: &'static str,
    connections_empty: &'static str,
    connections_row: &'static str,
    connections_tail: &'static str,
    strings: Value,
}

impl Ui {
    /// A message of the locale by its key in `strings.json`; English is the
    /// fallback, the key itself the last resort, so a page never fails on
    /// a missing translation.
    fn text(&self, key: &str) -> String {
        self.strings
            .get(key)
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| key.to_string())
    }
}

fn esc(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Fills every `{{name}}` of the template: dynamic values are escaped;
/// `html` is our own markup (the alert block) and goes as is.
fn fill(template: &str, values: &[(&str, &str)], html: &[(&str, &str)]) -> String {
    let escaped = values
        .iter()
        .fold(template.to_string(), |out, (name, value)| {
            out.replace(&format!("{{{{{name}}}}}"), &esc(value))
        });
    html.iter().fold(escaped, |out, (name, markup)| {
        out.replace(&format!("{{{{{name}}}}}"), markup)
    })
}

fn page(lang: Lang, title: &str, body: &str) -> String {
    let code = match lang {
        Lang::En => "en",
        Lang::Ru => "ru",
        Lang::Ko => "ko",
        Lang::Vi => "vi",
        Lang::Ja => "ja",
    };
    format!(
        "<!doctype html><html lang=\"{code}\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <title>{}</title><style>\
         body{{font-family:'Noto Sans',sans-serif;margin:2rem auto;max-width:34rem;padding:0 1rem;color:#1a1a1a}}\
         h1{{font-family:'Cormorant Garamond',serif}}\
         .card{{border:2px solid #1a1a1a;padding:1.5rem;box-shadow:6px 6px 0 #1a1a1a}}\
         button{{font:inherit;padding:.6rem 1.2rem;border:2px solid #1a1a1a;background:#fff;cursor:pointer}}\
         button.primary{{background:#1a1a1a;color:#fff}}\
         input{{font:inherit;padding:.5rem;border:2px solid #1a1a1a;width:100%;box-sizing:border-box;margin:.3rem 0 1rem}}\
         .row{{display:flex;gap:.75rem;flex-wrap:wrap}} a{{color:#1a1a1a}}\
         ul{{padding-left:1.4rem}} ul.scopes li{{margin-bottom:.35rem}}\
         .card,code,strong{{overflow-wrap:anywhere;word-break:break-word}}\
         .client-id{{display:block;font-size:.85em;color:#6b665a;margin-top:.25rem}}\
         .granted{{font-size:.85em;color:#6b665a}}\
         </style></head><body>{body}<script>\
         document.addEventListener('submit',function(event){{\
         var form=event.target; var question=form.getAttribute('data-confirm');\
         if(question && !window.confirm(question)){{event.preventDefault();}}\
         }});</script></body></html>",
        esc(title)
    )
}

fn alert(ui: &Ui, error: Option<&str>) -> String {
    error
        .map(|key| format!("<p role=\"alert\">{}</p>", esc(&ui.text(key))))
        .unwrap_or_default()
}

/// `error` is a key of `strings.json` (a message of the locale).
pub fn login_page(lang: Lang, next: &str, error: Option<&str>) -> String {
    let ui = lang.ui();
    let title = ui.text("login_title");
    // The provider links carry `next` in a query string: percent-encoded
    // first, otherwise its own `&` cuts the request into pieces.
    let body = fill(
        ui.login,
        &[
            ("login_title", &title),
            ("next", next),
            ("next_url", &super::routes::percent_encode(next)),
        ],
        &[("error", &alert(&ui, error))],
    );
    page(lang, &title, &body)
}

pub fn consent_page(
    lang: Lang,
    client_id: &str,
    client_name: &str,
    scope: &str,
    return_to: &str,
    csrf: &str,
) -> String {
    let ui = lang.ui();
    let title = ui.text("consent_title");
    // Every scope with its words for a person; a scope without a
    // description in the canon is shown by its name.
    let scope_list = scope
        .split_whitespace()
        .map(|token| {
            let described = ui.text(&format!("scope_{token}"));
            let shown = if described == format!("scope_{token}") {
                token
            } else {
                &described
            };
            format!("<li>{}</li>", esc(shown))
        })
        .collect::<Vec<_>>()
        .join("\n");
    let body = fill(
        ui.consent,
        &[
            ("consent_title", &title),
            ("client_id", client_id),
            ("client_name", client_name),
            ("scope", scope),
            ("return_to", return_to),
            ("csrf", csrf),
        ],
        &[("scope_list", &scope_list)],
    );
    page(lang, &title, &body)
}

pub struct ConnectionRow {
    pub client_name: String,
    pub scope: String,
    pub consent_id: String,
    /// When the user granted the access (YYYY-MM-DD).
    pub granted_at: String,
}

pub fn connections_page(
    lang: Lang,
    rows: &[ConnectionRow],
    csrf: &str,
    error: Option<&str>,
) -> String {
    let ui = lang.ui();
    let title = ui.text("connections_title");
    let list = if rows.is_empty() {
        ui.connections_empty.to_string()
    } else {
        let mut out = String::from("<ul>");
        for row in rows {
            out.push_str(&fill(
                ui.connections_row,
                &[
                    ("client_name", &row.client_name),
                    ("scope", &row.scope),
                    ("csrf", csrf),
                    ("consent_id", &row.consent_id),
                    ("granted_at", &row.granted_at),
                    ("revoke_confirm", &ui.text("revoke_confirm")),
                ],
                &[],
            ));
        }
        out.push_str(ui.connections_tail);
        out
    };
    let head = fill(
        ui.connections_head,
        &[("connections_title", &title)],
        &[("error", &alert(&ui, error))],
    );
    let body = format!("{head}{list}");
    page(lang, &title, &body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_locale_renders_its_pages_without_leftover_placeholders() {
        for lang in Lang::ALL.iter().copied() {
            let login = login_page(lang, "/x?a=1", Some("login_failed_401"));
            assert!(login.contains("role=\"alert\""), "{lang:?}: {login}");
            assert!(!login.contains("{{"), "{lang:?}: {login}");
            let consent = consent_page(
                lang,
                "client",
                "Bot",
                "read review",
                "/authorize?x=1",
                "csrf",
            );
            assert!(
                consent.contains("<strong>Bot</strong>"),
                "the client is named"
            );
            assert!(!consent.contains("scope_"), "no raw key: {consent}");
            assert!(consent.contains("value=\"client\""), "{lang:?}");
            assert!(!consent.contains("{{"), "{lang:?}: {consent}");
            let empty = connections_page(lang, &[], "csrf", None);
            assert!(!empty.contains("{{"), "{lang:?}");
            let rows = [ConnectionRow {
                client_name: "Bot <b>".to_string(),
                scope: "read".to_string(),
                consent_id: "c1".to_string(),
                granted_at: "2027-01-01".to_string(),
            }];
            let full = connections_page(lang, &rows, "csrf", None);
            assert!(full.contains("Bot &lt;b&gt;"), "dynamic text is escaped");
            assert!(!full.contains("{{"), "{lang:?}");
        }
    }

    /// Decodes what `percent_encode` wrote (test helper).
    fn percent_decode(value: &str) -> String {
        let bytes = value.as_bytes();
        let mut out = Vec::new();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'%' && i + 2 < bytes.len() {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).expect("hex");
                out.push(u8::from_str_radix(hex, 16).expect("byte"));
                i += 3;
            } else {
                out.push(bytes[i]);
                i += 1;
            }
        }
        String::from_utf8(out).expect("utf8")
    }

    #[test]
    fn provider_links_carry_the_whole_next_request() {
        let next = "/authorize?response_type=code&client_id=abc&state=s1&scope=read%20review";
        let login = login_page(Lang::En, next, None);
        let link = login
            .split("href=\"")
            .find(|part| part.starts_with("/oauth/provider/google"))
            .expect("google link")
            .split('"')
            .next()
            .expect("href");
        let query = link.split('?').nth(1).expect("query");
        let pairs: Vec<(&str, &str)> = query
            .split('&')
            .map(|pair| pair.split_once('=').unwrap_or((pair, "")))
            .collect();
        assert_eq!(pairs.len(), 1, "one parameter, not cut by `&`: {query}");
        assert_eq!(pairs[0].0, "next");
        assert_eq!(
            percent_decode(pairs[0].1),
            next,
            "the authorize request survives the round trip"
        );
        // The hidden field of the password form keeps the same target.
        let escaped = next.replace('&', "&amp;");
        assert!(
            login.contains(&format!("name=\"next\" value=\"{escaped}\"")),
            "hidden next"
        );
    }

    #[test]
    fn every_locale_strings_file_parses_and_covers_the_english_keys() {
        let mut keys_by_lang: Vec<(Lang, Vec<String>)> = Vec::new();
        // The list of locales comes from the `ui()` macro: a new locale
        // is checked the moment it is added there.
        for lang in Lang::ALL.iter().copied() {
            let parsed = lang.ui().raw_strings;
            let value =
                parsed.unwrap_or_else(|e| panic!("{lang:?}: strings.json does not parse: {e}"));
            let mut keys: Vec<String> = value
                .as_object()
                .expect("strings.json is an object")
                .keys()
                .cloned()
                .collect();
            keys.sort();
            keys_by_lang.push((lang, keys));
        }
        let (_, english) = keys_by_lang.remove(0);
        assert!(english.len() >= 20, "the English file carries the full set");
        for (lang, keys) in keys_by_lang {
            assert_eq!(keys, english, "{lang:?}: strings.json is incomplete");
        }
    }

    #[test]
    fn every_locale_renders_text_not_keys() {
        let keys = [
            "login_title",
            "consent_title",
            "connections_title",
            "register_exists",
            "provider_refused",
            "login_failed_401",
        ];
        for lang in Lang::ALL.iter().copied() {
            let ui = lang.ui();
            for key in keys {
                assert_ne!(
                    ui.text(key),
                    key,
                    "{lang:?}: {key} is missing from strings.json"
                );
            }
        }
    }

    #[test]
    fn fill_escapes_the_values() {
        assert_eq!(fill("{{a}}", &[("a", "1<2")], &[]), "1&lt;2");
        assert_eq!(fill("{{a}}{{a}}", &[("a", "x")], &[]), "xx");
        assert_eq!(fill("{{b}}", &[("a", "x")], &[]), "{{b}}");
        assert_eq!(fill("{{e}}", &[], &[("e", "<p>x</p>")]), "<p>x</p>");
    }
}

#[cfg(test)]
mod render_for_shots {
    use super::*;
    /// Writes the two pages of the review to `/tmp/opencode/3165/shots`
    /// (`cargo test ... render_pages_for_the_screenshots -- --ignored`).
    #[test]
    #[ignore]
    fn render_pages_for_the_screenshots() {
        let dir = "/tmp/opencode/3165/shots";
        let _ = std::fs::create_dir_all(dir);
        std::fs::write(
            format!("{dir}/consent.html"),
            consent_page(
                Lang::En,
                "client-123",
                "Origa Study Bot",
                "read review write",
                "/authorize",
                "csrf",
            ),
        )
        .expect("write");
        let rows = [ConnectionRow {
            client_name: "Origa Study Bot".to_string(),
            scope: "read review write".to_string(),
            consent_id: "c1".to_string(),
            granted_at: "2027-01-01".to_string(),
        }];
        std::fs::write(
            format!("{dir}/connections.html"),
            connections_page(Lang::En, &rows, "csrf", None),
        )
        .expect("write");
    }
}
