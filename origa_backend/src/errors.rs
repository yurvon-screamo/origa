//! Shared error formatting helpers for the crate.

/// The full source chain of a transport error, joined by ": ". The
/// top-level Display of a reqwest error hides the root cause (DNS,
/// connect, TLS), which is exactly what a failed live deploy needs.
pub fn error_chain(err: &dyn std::error::Error) -> String {
    let mut out = err.to_string();
    let mut source = err.source();
    while let Some(cause) = source {
        out.push_str(": ");
        out.push_str(&cause.to_string());
        source = cause.source();
    }
    out
}
