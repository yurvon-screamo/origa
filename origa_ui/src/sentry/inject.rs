//! Loader-script injection: parse the DSN public key, append the
//! `<script>` tag that fetches the SDK.

use wasm_bindgen::JsValue;
use web_sys::{Document, Element};

/// Extract the public key (first URL segment before `@`) from a Sentry DSN.
///
/// DSN format: `https://<public_key>@<host>/<project_id>`. Returns `None` for
/// malformed inputs so `init_with` can fail gracefully.
pub(super) fn extract_public_key(dsn: &str) -> Option<&str> {
    let before_at = dsn.split_once('@')?.0;
    let key = before_at
        .rsplit_once("://")
        .map(|(_, k)| k)
        .unwrap_or(before_at);
    if key.is_empty() {
        return None;
    }
    Some(key)
}

/// Create and append a `<script src=url crossorigin data-lazy=no>` element to
/// `<head>`.
///
/// `data-lazy="no"` forces the loader to fetch the full SDK immediately (on the
/// next event-loop tick) instead of waiting for the first error. This is
/// required for performance monitoring: BrowserTracing must be active *before*
/// the app's `fetch` calls to capture them as transactions. Without it, the
/// loader only downloads the SDK when an error occurs — by which point the
/// dictionary-loading `fetch` requests have already happened uninstrumented.
pub(super) fn inject_script(
    document: &Document,
    head: &web_sys::HtmlHeadElement,
    url: &str,
) -> Result<(), JsValue> {
    let script: Element = document.create_element("script")?;
    script.set_attribute("src", url)?;
    script.set_attribute("crossorigin", "anonymous")?;
    script.set_attribute("data-lazy", "no")?;
    head.append_child(&script)?;
    Ok(())
}
