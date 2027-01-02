//! The request language of the MCP canon (instructions and prompts).
//! Moved out of the deleted HTML pages (task origa#3581): the MCP surface
//! still speaks the five landing locales.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    Ru,
    Ko,
    Vi,
    Ja,
}

impl Lang {
    /// Every locale the MCP canon carries.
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

    /// The locale code in the landing canon folder.
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Ru => "ru",
            Lang::Ko => "ko",
            Lang::Vi => "vi",
            Lang::Ja => "ja",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderMap;

    fn headers(value: &str) -> HeaderMap {
        let mut map = HeaderMap::new();
        map.insert(
            axum::http::header::ACCEPT_LANGUAGE,
            axum::http::HeaderValue::from_str(value).expect("header"),
        );
        map
    }

    #[test]
    fn language_follows_the_first_accept_language_prefix() {
        assert_eq!(Lang::from_headers(&headers("ru-RU,ru;q=0.9")), Lang::Ru);
        assert_eq!(Lang::from_headers(&headers("ko")), Lang::Ko);
        assert_eq!(Lang::from_headers(&headers("vi-VN")), Lang::Vi);
        assert_eq!(Lang::from_headers(&headers("ja")), Lang::Ja);
        assert_eq!(Lang::from_headers(&headers("en-US")), Lang::En);
        assert_eq!(Lang::from_headers(&HeaderMap::new()), Lang::En);
    }
}
