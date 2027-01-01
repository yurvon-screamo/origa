#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests: expect() is the assertion language here
//! Helpers of the learning store tests: an unsigned JWT in the shape
//! TrailBase issues.

/// Builds a JWT with a readable payload; the backend reads claims without
/// verifying the signature (the token arrives from TrailBase itself).
pub fn unsigned_jwt(payload: &serde_json::Value) -> String {
    let encode = |bytes: &[u8]| {
        const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let b = [
                chunk[0],
                *chunk.get(1).unwrap_or(&0),
                *chunk.get(2).unwrap_or(&0),
            ];
            let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
            out.push(ALPHABET[(n >> 18) as usize & 63] as char);
            out.push(ALPHABET[(n >> 12) as usize & 63] as char);
            if chunk.len() > 1 {
                out.push(ALPHABET[(n >> 6) as usize & 63] as char);
            }
            if chunk.len() > 2 {
                out.push(ALPHABET[n as usize & 63] as char);
            }
        }
        out
    };
    let payload = serde_json::to_string(payload).expect("payload serializes");
    format!("e30.{}.c2ln", encode(payload.as_bytes()))
}

/// An access token for a TrailBase user, valid for an hour.
pub fn access_token(sub: &str, email: &str) -> String {
    let exp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock after epoch")
        .as_secs()
        + 3600;
    unsigned_jwt(
        &serde_json::json!({ "sub": sub, "exp": exp as i64, "provider": 0, "email": email }),
    )
}
