//! HTML pages of the OAuth host: login, consent and connections. Five
//! locales, `DESIGN.md` rules (Cormorant headings, Noto Sans body, no
//! border radius, hard offset shadows). Strings live here until the
//! landing canon (slice 8) becomes their home.

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Ru,
    Ko,
    Vi,
    Ja,
}

impl Lang {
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

    pub(crate) fn pick(
        &self,
        en: &'static str,
        ru: &'static str,
        ko: &'static str,
        vi: &'static str,
        ja: &'static str,
    ) -> &'static str {
        match self {
            Self::En => en,
            Self::Ru => ru,
            Self::Ko => ko,
            Self::Vi => vi,
            Self::Ja => ja,
        }
    }
}

fn esc(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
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
         <title>{title}</title><style>\
         body{{font-family:'Noto Sans',sans-serif;margin:2rem auto;max-width:34rem;padding:0 1rem;color:#1a1a1a}}\
         h1{{font-family:'Cormorant Garamond',serif}}\
         .card{{border:2px solid #1a1a1a;padding:1.5rem;box-shadow:6px 6px 0 #1a1a1a}}\
         button{{font:inherit;padding:.6rem 1.2rem;border:2px solid #1a1a1a;background:#fff;cursor:pointer}}\
         button.primary{{background:#1a1a1a;color:#fff}}\
         input{{font:inherit;padding:.5rem;border:2px solid #1a1a1a;width:100%;box-sizing:border-box;margin:.3rem 0 1rem}}\
         .row{{display:flex;gap:.75rem;flex-wrap:wrap}} a{{color:#1a1a1a}}\
         </style></head><body>{body}</body></html>"
    )
}

pub fn login_page(lang: Lang, next: &str, error: Option<&str>) -> String {
    let title = lang.pick(
        "Sign in to Origa",
        "Войдите в Origa",
        "Origa에 로그인",
        "Đăng nhập Origa",
        "Origaにログイン",
    );
    let error_html = error
        .map(|e| format!("<p role=\"alert\">{}</p>", esc(e)))
        .unwrap_or_default();
    let body = format!(
        "<main class=\"card\"><h1>{title}</h1>{error_html}\
         <p>{}</p><div class=\"row\">{}\
         </div><form method=\"post\" action=\"/oauth/login\">\
         <label>{}<input name=\"email\" type=\"email\" required></label>\
         <label>{}<input name=\"password\" type=\"password\" required></label>\
         <input type=\"hidden\" name=\"next\" value=\"{}\">\
         <div class=\"row\"><button class=\"primary\" type=\"submit\" name=\"action\" value=\"login\">{}</button>\
         <button type=\"submit\" name=\"action\" value=\"register\">{}</button></div></form></main>",
        lang.pick(
            "Choose how to sign in:",
            "Выберите способ входа:",
            "로그인 방법을 선택하세요:",
            "Chọn cách đăng nhập:",
            "ログイン方法を選択してください:",
        ),
        ["google", "apple", "yandex"]
            .iter()
            .map(|provider| format!(
                "<a href=\"/oauth/provider/{provider}?next={}\"><button type=\"button\">{}</button></a>",
                esc(next),
                provider_name(provider)
            ))
            .collect::<String>(),
        lang.pick("Email", "Почта", "이메일", "Email", "メール"),
        lang.pick("Password", "Пароль", "비밀번호", "Mật khẩu", "パスワード"),
        esc(next),
        lang.pick("Sign in", "Войти", "로그인", "Đăng nhập", "로그イン"),
        lang.pick(
            "Create account",
            "Создать аккаунт",
            "계정 만들기",
            "Tạo tài khoản",
            "アカウントを作成",
        ),
    );
    page(lang, title, &body)
}

fn provider_name(provider: &str) -> &'static str {
    match provider {
        "google" => "Google",
        "apple" => "Apple",
        _ => "Yandex",
    }
}

pub fn consent_page(
    lang: Lang,
    client_id: &str,
    scope: &str,
    return_to: &str,
    csrf: &str,
) -> String {
    let title = lang.pick(
        "Allow access?",
        "Разрешить доступ?",
        "접근을 허용할까요?",
        "Cho phép truy cập?",
        "アクセスを許可しますか？",
    );
    let body = format!(
        "<main class=\"card\"><h1>{title}</h1>\
         <p>{} <strong>{}</strong></p><p>{} <code>{}</code></p>\
         <form method=\"post\" action=\"/oauth/consent\">\
         <input type=\"hidden\" name=\"csrf\" value=\"{}\">\
         <input type=\"hidden\" name=\"client_id\" value=\"{}\">\
         <input type=\"hidden\" name=\"scope\" value=\"{}\">\
         <input type=\"hidden\" name=\"return_to\" value=\"{}\">\
         <div class=\"row\">\
         <button type=\"submit\" name=\"decision\" value=\"deny\">{}</button>\
         <button type=\"submit\" name=\"decision\" value=\"once\">{}</button>\
         <button class=\"primary\" type=\"submit\" name=\"decision\" value=\"remember\">{}</button>\
         </div></form></main>",
        lang.pick(
            "Application",
            "Приложение",
            "애플리케이션",
            "Ứng dụng",
            "アプリケーション"
        ),
        esc(client_id),
        lang.pick(
            "It will be able to:",
            "Оно сможет:",
            "할 수 있는 작업:",
            "Ứng dụng có thể:",
            "できること:"
        ),
        esc(scope),
        esc(csrf),
        esc(client_id),
        esc(scope),
        esc(return_to),
        lang.pick("Deny", "Запретить", "거부", "Từ chối", "拒否"),
        lang.pick(
            "Allow once",
            "Разрешить один раз",
            "한 번 허용",
            "Cho phép một lần",
            "1回だけ許可"
        ),
        lang.pick(
            "Allow and remember",
            "Разрешить и запомнить",
            "허용하고 기억하기",
            "Cho phép và ghi nhớ",
            "許可して覚える",
        ),
    );
    page(lang, title, &body)
}

pub fn connections_page(
    lang: Lang,
    rows: &[ConnectionRow],
    csrf: &str,
    error: Option<&str>,
) -> String {
    let title = lang.pick(
        "Connected apps",
        "Подключённые приложения",
        "연결된 앱",
        "Ứng dụng đã kết nối",
        "接続済みアプリ",
    );
    let empty = lang.pick(
        "Nothing is connected yet. Connect Origa to your AI assistant and it will appear here.",
        "Пока ничего не подключено. Подключите Origa к вашему ИИ-ассистенту, и оно появится здесь.",
        "아직 연결된 앱이 없습니다. AI 어시스턴트에 Origa를 연결하면 여기에 표시됩니다.",
        "Chưa có ứng dụng nào được kết nối. Kết nối Origa với trợ lý AI của bạn và nó sẽ hiện ở đây.",
        "まだ接続されていません。AIアシスタントにOrigaを接続するとここに表示されます。",
    );
    let revoke = lang.pick("Revoke", "Отозвать", "철회", "Thu hồi", "取り消し");
    let body_rows = if rows.is_empty() {
        format!("<p>{empty}</p>")
    } else {
        rows.iter()
            .map(|row| {
                format!(
                    "<li><strong>{}</strong> — <code>{}</code> \
                     <form method=\"post\" action=\"/oauth/connections/revoke\" style=\"display:inline\">\
                     <input type=\"hidden\" name=\"csrf\" value=\"{}\">\
                     <input type=\"hidden\" name=\"consent_id\" value=\"{}\">\
                     <button type=\"submit\">{revoke}</button></form></li>",
                    esc(&row.client_name),
                    esc(&row.scope),
                    esc(csrf),
                    esc(&row.consent_id),
                )
            })
            .collect::<String>()
    };
    let error_html = error
        .map(|e| format!("<p role=\"alert\">{}</p>", esc(e)))
        .unwrap_or_default();
    let body =
        format!("<main class=\"card\"><h1>{title}</h1>{error_html}<ul>{body_rows}</ul></main>");
    page(lang, title, &body)
}

pub struct ConnectionRow {
    pub client_name: String,
    pub scope: String,
    pub consent_id: String,
}
