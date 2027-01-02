//! Sentry fingerprint of a WASM-layer event: the event class, stable
//! between releases. The file of the LAST locator in the text and the
//! class token (`features=` / `feature=`) or message head — a line
//! number or a variable part must not split a class.

/// Sentry fingerprint of a WASM-layer event: the event class, stable
/// between releases. Every `error!` and panic text is wrapped in `new Error`
/// at one call site, so the stack is the same for all of them and Sentry's
/// stack grouping puts every class into one issue (uwuwu#3216). The
/// fingerprint replaces that grouping: `['ui', <file>, <class>]`.
///
/// - file: the path of the LAST `[<path>:<line>]` locator in the text (the
///   `tracing_console` layer appends one), or the location of a panic
///   header (`panicked at <path>:<line>:<col>:`), without the line number
///   and without the `origa_ui/` prefix; a dependency path normalizes to
///   `<crate>/<file>`; `no-file` without a locator.
/// - class, first match wins: the token `features=<list>` (checked before
///   `feature=`, which is its substring), then the token `feature=<name>`
///   (structural fields of the degradation events), then the message head:
///   the text up to the first `: ` or ` (`, at most 80 characters. Every
///   locator is cut out of the text first: one inside the message
///   (`report_network_failure`) names a call site, not a class.
///
/// A line number would give every class a new group on each release; a
/// variable part (`reason=`, `raw=`, a chunk id) must not split a class.
pub(super) fn event_fingerprint(text: &str) -> Vec<String> {
    const HEAD_LIMIT: usize = 80;
    let (file, body) = split_locator(text);
    let head = body.trim();
    let class = struct_token(head, "features")
        .or_else(|| struct_token(head, "feature"))
        .map(str::to_owned)
        .unwrap_or_else(|| message_head(head, HEAD_LIMIT));
    vec!["ui".to_owned(), file, class]
}

/// The file of the event and the text its class is read from.
fn split_locator(text: &str) -> (String, String) {
    if let Some(rest) = text.strip_prefix("panicked at ") {
        if let Some((location, body)) = rest.split_once(":\n") {
            return (strip_line(location), body.to_owned());
        }
    }
    let spans = locator_spans(text);
    if spans.is_empty() {
        return ("no-file".to_owned(), text.to_owned());
    }
    let Some(&(last_start, last_end)) = spans.last() else {
        return ("no-file".to_owned(), text.to_owned());
    };
    let file = strip_line(&text[last_start + 1..last_end - 1]);
    let mut body = String::with_capacity(text.len());
    let mut from = 0;
    for (start, end) in spans {
        body.push_str(&text[from..start]);
        from = end;
    }
    body.push_str(&text[from..]);
    (file, body)
}

/// Every `[<path>:<line>]` locator in the text as a `(start, end)` range
/// over `text`, in order. A locator is a path with a dot and no whitespace,
/// closed by `:<line>`: a bracketed word of prose does not qualify.
fn locator_spans(text: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut from = 0;
    while let Some(at) = text[from..].find('[') {
        let open = from + at;
        let Some(len) = text[open..].find(']') else {
            break;
        };
        let close = open + len + 1;
        let inner = &text[open + 1..close - 1];
        if is_locator(inner) {
            spans.push((open, close));
        }
        from = close;
    }
    spans
}

fn is_locator(inner: &str) -> bool {
    if inner.contains(char::is_whitespace) || !inner.contains('.') {
        return false;
    }
    match inner.rsplit_once(':') {
        Some((path, line)) => {
            !path.is_empty() && !line.is_empty() && line.bytes().all(|b| b.is_ascii_digit())
        },
        _ => false,
    }
}

/// Drops the trailing `:<line>[:<col>]` and the crate prefix of a path.
fn strip_line(path: &str) -> String {
    let mut path = path;
    while let Some((head, tail)) = path.rsplit_once(':') {
        if tail.is_empty() || !tail.bytes().all(|b| b.is_ascii_digit()) {
            break;
        }
        path = head;
    }
    if let Some(rest) = path.strip_prefix("origa_ui/") {
        return rest.to_owned();
    }
    // An absolute checkout path (`/home/<user>/…/origa_ui/src/…`) normalizes
    // to the same key as the relative one.
    if let Some((_, rest)) = path.split_once("/origa_ui/src/") {
        return format!("src/{rest}");
    }
    // A dependency panic carries the registry path of the build machine
    // (`~/.cargo/registry/src/<index>/<crate>-<version>/src/<file>`): the
    // group key must not depend on the machine, so it becomes
    // `<crate>/<file>` with the version dropped.
    if let Some((_, tail)) = path.split_once("/registry/src/") {
        if let Some((_, crate_dir)) = tail.split_once('/') {
            if let Some((crate_ver, rel)) = crate_dir.split_once('/') {
                if let Some(file) = rel.strip_prefix("src/") {
                    return format!("{}/{}", crate_name(crate_ver), file);
                }
            }
        }
    }
    path.to_owned()
}

/// `<crate>-<version>` → `<crate>` when the suffix after the last `-` is a
/// version (`0.2.128`); anything else is the crate name as is.
fn crate_name(crate_ver: &str) -> &str {
    match crate_ver.rsplit_once('-') {
        Some((name, version))
            if version.chars().next().is_some_and(|c| c.is_ascii_digit())
                && version.chars().all(|c| c.is_ascii_digit() || c == '.') =>
        {
            name
        },
        _ => crate_ver,
    }
}

/// `<key>=<value>` as one whitespace-delimited token at a word boundary.
fn struct_token<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let pattern = format!("{key}=");
    let mut from = 0;
    while let Some(at) = text[from..].find(&pattern) {
        let start = from + at;
        let word_start = start == 0 || text[..start].ends_with(char::is_whitespace);
        let end = text[start..]
            .find(char::is_whitespace)
            .map_or(text.len(), |len| start + len);
        if word_start && end > start + pattern.len() {
            return Some(&text[start..end]);
        }
        from = end.max(start + 1);
    }
    None
}

/// The message up to its variable part: the first `: ` or ` (`.
fn message_head(text: &str, limit: usize) -> String {
    let cut = [": ", " ("]
        .iter()
        .filter_map(|sep| text.find(sep))
        .min()
        .unwrap_or(text.len());
    let mut head: String = text[..cut].chars().take(limit).collect();
    if head.is_empty() {
        head = text.chars().take(limit).collect();
    }
    head
}
