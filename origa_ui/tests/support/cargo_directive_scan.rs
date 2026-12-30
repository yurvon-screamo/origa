//! Expression-level detector for `cargo:` directives printed to stderr.
//!
//! Cargo reads its directives from a build script's stdout; anything written
//! to stderr is invisible in a default build. The contract is the channel,
//! not a particular macro spelling: a literal `eprintln!("cargo:…")` and
//! `let msg = "cargo:…"; eprintln!("{}", msg)` are the same bug. This module
//! tokenizes Rust source (no Rust parser dependency) and decides per
//! statement whether a stderr write carries a directive string.
//!
//! Deliberately conservative: an unknown expression form is not treated as
//! a directive. The detector covers the print macros, `write!/writeln!`
//! with a stderr sink, `.write*` methods on a stderr handle, and local
//! constant bindings of directive strings (including `format!` and
//! `concat!` results, which are seen as their literal arguments).

// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Token {
    Ident(String),
    Str(String),
    Bytes(String),
    Punct(char),
    /// Numbers, char literals and other opaque tokens: they separate
    /// expressions but never carry a directive prefix.
    Opaque,
}

fn is_ident_start(c: char) -> bool {
    c == '_' || c.is_alphabetic()
}

fn is_ident_continue(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

/// Consume a quoted literal at `start`. `prefix` is the text before the
/// opening quote (`""`, `r`, `b`, `br`, or a raw-string hash suffix).
/// Returns the token and the index just after the closing quote.
fn quoted(chars: &[char], start: usize, prefix: &str) -> Option<(Token, usize)> {
    let hashes = prefix.chars().filter(|c| *c == '#').count();
    let is_raw = prefix.starts_with('r');
    let is_bytes = prefix.contains('b');
    let mut i = start + 1;
    let mut content = String::new();
    while i < chars.len() {
        if chars[i] == '"' {
            if !is_raw {
                return Some((
                    if is_bytes {
                        Token::Bytes(content)
                    } else {
                        Token::Str(content)
                    },
                    i + 1,
                ));
            }
            let closing = i + 1;
            if (0..hashes).all(|n| chars.get(closing + n) == Some(&'#')) {
                return Some((
                    if is_bytes {
                        Token::Bytes(content)
                    } else {
                        Token::Str(content)
                    },
                    closing + hashes,
                ));
            }
        }
        if !is_raw && chars[i] == '\\' && i + 1 < chars.len() {
            let escaped = chars[i + 1];
            let decoded = match escaped {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                '0' => '\0',
                other => other,
            };
            content.push(decoded);
            i += 2;
            continue;
        }
        content.push(chars[i]);
        i += 1;
    }
    None // unterminated literal: no directive can be proven
}

/// Try a prefixed literal (`r"…"`, `r#"…"#`, `b"…"`, `br#"…"#`) at `start`.
fn prefixed_literal(chars: &[char], start: usize) -> Option<(Token, usize)> {
    if !matches!(chars.get(start), Some('r' | 'b')) {
        return None;
    }
    let mut prefix = chars[start].to_string();
    let mut at = start + 1;
    if chars.get(at) == Some(&'r') && prefix == "b" {
        prefix.push('r');
        at += 1;
    }
    while chars.get(at) == Some(&'#') {
        prefix.push('#');
        at += 1;
    }
    if chars.get(at) != Some(&'"') {
        return None;
    }
    quoted(chars, at, &prefix)
}

pub(crate) fn tokenize(source: &str) -> Vec<Token> {
    let chars: Vec<char> = source.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '/' && chars.get(i + 1) == Some(&'/') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '/' && chars.get(i + 1) == Some(&'*') {
            let mut depth = 1;
            i += 2;
            while i < chars.len() && depth > 0 {
                if chars[i] == '/' && chars.get(i + 1) == Some(&'*') {
                    depth += 1;
                    i += 2;
                } else if chars[i] == '*' && chars.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            continue;
        }
        if let Some((token, end)) = prefixed_literal(&chars, i) {
            tokens.push(token);
            i = end;
            continue;
        }
        if c == '"' {
            if let Some((token, end)) = quoted(&chars, i, "") {
                tokens.push(token);
                i = end;
                continue;
            }
        }
        if c == '\'' {
            // A char literal consumes through its closing quote; a lifetime
            // (`'static`, `'a`) must NOT: swallowing from `'` to the next
            // quote hides the rest of the statement, including a canonical
            // `eprintln!("cargo:…")` after a typed binding. Emit the quote
            // as punctuation and let the normal ident/string paths handle
            // what follows when there is no closing quote after the name.
            let mut end = i + 1;
            if chars.get(end) == Some(&'\\') {
                end += 2;
            } else if chars.get(end).is_some_and(|next| is_ident_start(*next)) {
                while chars.get(end).is_some_and(|next| is_ident_continue(*next)) {
                    end += 1;
                }
            } else {
                end += 1;
            }
            if chars.get(end) == Some(&'\'') {
                tokens.push(Token::Opaque);
                i = end + 1;
            } else {
                tokens.push(Token::Punct('\''));
                i += 1;
            }
            continue;
        }
        if is_ident_start(c) {
            let mut name = String::new();
            while i < chars.len() && is_ident_continue(chars[i]) {
                name.push(chars[i]);
                i += 1;
            }
            tokens.push(if name.chars().all(|ch| ch.is_ascii_digit()) {
                Token::Opaque
            } else {
                Token::Ident(name)
            });
            continue;
        }
        tokens.push(Token::Punct(c));
        i += 1;
    }
    tokens
}

#[derive(Default)]
struct Bindings {
    cargo: BTreeSet<String>,
    stderr: BTreeSet<String>,
}

fn nesting_delta(token: &Token) -> i32 {
    match token {
        Token::Punct('(' | '[') => 1,
        Token::Punct(')' | ']') => -1,
        _ => 0,
    }
}

/// Tokens of an initializer that follows `let name[: type] =` or `name =`.
fn initializer(tokens: &[Token], start: usize) -> Option<&[Token]> {
    let mut depth = 0;
    for (index, token) in tokens.iter().enumerate().skip(start) {
        depth += nesting_delta(token);
        if depth < 0 {
            return None;
        }
        if depth == 0 && token == &Token::Punct('=') {
            let rest = &tokens[index + 1..];
            let mut rest_depth = 0;
            for (end, token) in rest.iter().enumerate() {
                rest_depth += nesting_delta(token);
                if rest_depth == 0 && token == &Token::Punct(';') {
                    return Some(&rest[..end]);
                }
            }
            return Some(rest);
        }
    }
    None
}

fn binding_name(tokens: &[Token]) -> Option<String> {
    for token in tokens {
        if let Token::Ident(name) = token {
            if name != "mut" && name != "ref" {
                return Some(name.clone());
            }
        }
        if token == &Token::Punct('=') {
            return None;
        }
    }
    None
}

fn has_cargo_string(tokens: &[Token], bindings: &Bindings) -> bool {
    tokens.iter().any(|token| match token {
        Token::Str(value) | Token::Bytes(value) => value.starts_with("cargo:"),
        Token::Ident(name) => bindings.cargo.contains(name),
        _ => false,
    })
}

fn has_stderr_sink(tokens: &[Token], bindings: &Bindings) -> bool {
    tokens.iter().any(|token| match token {
        Token::Ident(name) => name == "stderr" || bindings.stderr.contains(name),
        _ => false,
    })
}

/// Fixed point over constant bindings: `let inner = "cargo:…"` taints
/// `outer` when `outer = format!("{}", inner)`, and a handle binding is
/// remembered for `writeln!(handle, …)`.
fn collect_bindings(tokens: &[Token]) -> Bindings {
    let mut bindings = Bindings::default();
    for _ in 0..tokens.len().max(1) {
        let mut changed = false;
        for (index, token) in tokens.iter().enumerate() {
            let is_binding = matches!(token, Token::Ident(name) if name == "let" || name == "const" || name == "static");
            let is_assignment = matches!(token, Token::Ident(_))
                && tokens.get(index + 1) == Some(&Token::Punct('='))
                && tokens.get(index + 2) != Some(&Token::Punct('='));
            if !is_binding && !is_assignment {
                continue;
            }
            let after_name = if is_binding { index + 1 } else { index };
            let Some(name) = binding_name(&tokens[after_name..]) else {
                continue;
            };
            let Some(value) = initializer(tokens, after_name) else {
                continue;
            };
            if has_cargo_string(value, &bindings) && bindings.cargo.insert(name.clone()) {
                changed = true;
            }
            if is_binding && has_stderr_sink(value, &bindings) && bindings.stderr.insert(name) {
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    bindings
}

fn statements(tokens: &[Token]) -> Vec<&[Token]> {
    let mut result = Vec::new();
    let mut start = 0;
    let mut depth = 0;
    for (index, token) in tokens.iter().enumerate() {
        depth += nesting_delta(token);
        if depth == 0 && token == &Token::Punct(';') {
            result.push(&tokens[start..index]);
            start = index + 1;
        }
    }
    if start < tokens.len() {
        result.push(&tokens[start..]);
    }
    result
}

fn has_stderr_output(tokens: &[Token], bindings: &Bindings) -> bool {
    for (index, token) in tokens.iter().enumerate() {
        let Token::Ident(name) = token else {
            continue;
        };
        let is_macro = tokens.get(index + 1) == Some(&Token::Punct('!'));
        if is_macro && matches!(name.as_str(), "eprintln" | "eprint" | "dbg") {
            return true;
        }
        let writes = name.starts_with("write");
        if !writes {
            continue;
        }
        if is_macro {
            // `write!/writeln!` are stderr writes only when the first
            // argument is a stderr handle.
            if let Some(Token::Punct('(')) = tokens.get(index + 2) {
                let args = &tokens[index + 3..];
                if has_stderr_sink(args, bindings) {
                    return true;
                }
            }
        } else if tokens.get(index + 1) == Some(&Token::Punct('('))
            && has_stderr_sink(&tokens[..index], bindings)
        {
            // `stderr().write_all(b"cargo:…")` and `handle.write_fmt(…)`.
            return true;
        }
    }
    false
}

/// True when some stderr write in the source carries a `cargo:` directive.
pub(crate) fn prints_cargo_directive_to_stderr(source: &str) -> bool {
    let tokens = tokenize(source);
    let bindings = collect_bindings(&tokens);
    statements(&tokens).iter().any(|statement| {
        has_stderr_output(statement, &bindings) && has_cargo_string(statement, &bindings)
    })
}

#[cfg(test)]
mod tests {
    use super::prints_cargo_directive_to_stderr;
    use rstest::rstest;

    #[rstest]
    #[case::literal(r#"eprintln!("cargo:warning=skipped");"#)]
    #[case::rustfmt_wrapped("eprintln!(\n    \"cargo:warning=Skipping set: {:?}\",\n    level\n);")]
    #[case::variable(r#"let msg = "cargo:warning=skipped"; eprintln!("{}", msg);"#)]
    #[case::typed_variable(r#"let msg: &str = "cargo:warning=skipped"; eprintln!("{}", msg);"#)]
    #[case::typed_static_variable(
        r#"let msg: &'static str = "cargo:warning=skipped"; eprintln!("{}", msg);"#
    )]
    #[case::typed_static_const(
        r#"const W: &'static str = "cargo:warning=skipped"; eprintln!("{}", W);"#
    )]
    #[case::literal_after_lifetime(r#"let s: &'static str = "x"; eprintln!("cargo:warning=z");"#)]
    #[case::format_variable(
        r#"let msg = format!("cargo:warning={}", name); eprintln!("{}", msg);"#
    )]
    #[case::nested_format(r#"eprintln!("{}", format!("cargo:warning={}", name));"#)]
    #[case::eprint(r#"eprint!("cargo:warning=skipped");"#)]
    #[case::dbg(r#"dbg!("cargo:warning=skipped");"#)]
    #[case::writeln_stderr(r#"writeln!(io::stderr(), "cargo:warning=skipped");"#)]
    #[case::write_stderr_handle(
        r#"let mut err = io::stderr(); write!(err, "cargo:warning={}", name).ok();"#
    )]
    #[case::write_all_method(r#"io::stderr().write_all(b"cargo:warning=skipped").ok();"#)]
    #[case::write_fmt_method(
        r#"let mut err = io::stderr(); err.write_fmt(format_args!("cargo:warning=x")).ok();"#
    )]
    #[case::raw_string(r##"eprintln!(r#"cargo:warning=skipped"#);"##)]
    #[case::after_comment(
        r#"// a diagnostic, not a directive
        eprintln!("cargo:warning=skipped");"#
    )]
    fn detects_every_stderr_print_form(#[case] source: &str) {
        assert!(prints_cargo_directive_to_stderr(source), "source: {source}");
    }

    #[rstest]
    #[case::stdout_directive(r#"println!("cargo:warning=ok");"#)]
    #[case::stdout_variable(r#"let msg = "cargo:warning=ok"; println!("{}", msg);"#)]
    #[case::plain_diagnostic(r#"eprintln!("progress: {} items done", n);"#)]
    #[case::cargo_word_without_colon(r#"eprintln!("cargo not found in PATH");"#)]
    #[case::stdout_write(r#"let out = io::stdout(); write!(out, "cargo:warning=ok").ok();"#)]
    #[case::separate_statements(
        r#"let msg = "cargo:warning=ok"; let n = 1; eprintln!("count {}", n);"#
    )]
    fn ignores_non_directive_output(#[case] source: &str) {
        assert!(
            !prints_cargo_directive_to_stderr(source),
            "source: {source}"
        );
    }
}
