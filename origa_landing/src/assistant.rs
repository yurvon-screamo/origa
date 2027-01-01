//! The `/assistant` page: Origa in an AI chatbot over MCP (origa#3165).
//! The text of every locale is markdown in `content/assistant/<locale>/`,
//! the only carrier of the instruction canon. Titles, the home block and
//! button labels are localized strings of the content module, like every
//! other page.

use leptos::prelude::*;

use crate::blog::render::markdown_to_html;
use crate::content::Locale;

/// The MCP endpoint the landing names (llms.txt names the same one).
pub const MCP_ENDPOINT: &str = "https://api.origa.jp/mcp";

/// The instruction page of a locale as sanitized HTML.
pub fn page_html(locale: Locale) -> String {
    let source = match locale {
        Locale::En => include_str!("../content/assistant/en/index.md"),
        Locale::Ru => include_str!("../content/assistant/ru/index.md"),
        Locale::Ko => include_str!("../content/assistant/ko/index.md"),
        Locale::Vi => include_str!("../content/assistant/vi/index.md"),
        Locale::Ja => include_str!("../content/assistant/ja/index.md"),
    };
    markdown_to_html(source)
}

/// The endpoint with the copy button. One component for the home block and
/// the `/assistant` page, so the two never show different addresses.
#[component]
pub fn EndpointBox(locale: Locale) -> impl IntoView {
    let c = locale.content();
    view! {
        <div class="assistant-endpoint">
            <code class="assistant-endpoint__code">{MCP_ENDPOINT}</code>
            <button
                class="btn assistant-endpoint__copy"
                type="button"
                data-copy=MCP_ENDPOINT
                data-copied=c.assistant_copied
                data-label=c.assistant_copy
            >
                {c.assistant_copy}
            </button>
            <script inner_html=COPY_SCRIPT/>
        </div>
    }
}

/// Copies the address, then shows the "copied" label for two seconds. One
/// delegated listener on the document, so several boxes on a page share it.
const COPY_SCRIPT: &str = r#"
    (function() {
        function init() {
            if (window.__origaCopyReady) return;
            window.__origaCopyReady = true;
            document.addEventListener('click', function(event) {
                var button = event.target.closest('[data-copy]');
                if (!button) return;
                var text = button.getAttribute('data-copy');
                var done = function() {
                    var label = button.getAttribute('data-label');
                    button.textContent = button.getAttribute('data-copied');
                    setTimeout(function() { button.textContent = label; }, 2000);
                };
                var fallback = function() {
                    var input = document.createElement('textarea');
                    input.value = text;
                    input.setAttribute('readonly', '');
                    document.body.appendChild(input);
                    input.select();
                    try { document.execCommand('copy'); done(); } catch (e) {}
                    document.body.removeChild(input);
                };
                if (navigator.clipboard && window.isSecureContext) {
                    navigator.clipboard.writeText(text).then(done, fallback);
                } else {
                    fallback();
                }
            });
        }
        if (document.readyState === 'loading') {
            document.addEventListener('DOMContentLoaded', init);
        } else {
            init();
        }
    })();
"#;
