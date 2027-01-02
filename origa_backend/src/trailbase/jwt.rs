//! Reading a TrailBase access token's claims. Two trust shapes exist:
//! tokens TrailBase issued on this backend's own connection (login and
//! refresh responses) are decoded as-is, exactly as the client does
//! (`origa_ui/src/repository/trailbase_auth.rs`). Caller-supplied tokens
//! (the bridge form, the Bearer of the JSON calls) are NEVER trusted
//! from the claims alone: the subject is read to locate the records
//! probe, and TrailBase verifies the signature itself on that records
//! read before any claim is acted on (`validate_subject` in
//! `oauth/routes.rs`).

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct JwtClaims {
    /// TrailBase user id, url-safe base64 of a UUID.
    pub sub: String,
    pub exp: Option<i64>,
    #[serde(default)]
    pub email: Option<String>,
    /// TrailBase provider id: `0` for a password account.
    #[serde(default)]
    pub provider: u8,
}

#[derive(Debug, thiserror::Error)]
pub enum JwtError {
    #[error("token is not a JWT: {0}")]
    Shape(String),
    #[error("token claims are not valid: {0}")]
    Decode(String),
}

impl JwtClaims {
    pub fn decode(token: &str) -> Result<Self, JwtError> {
        let payload = token
            .split('.')
            .nth(1)
            .filter(|part| !part.is_empty())
            .ok_or_else(|| JwtError::Shape("missing payload segment".to_string()))?;
        let bytes = base64_decode_url(payload)?;
        serde_json::from_slice(&bytes).map_err(|e| JwtError::Decode(e.to_string()))
    }
}

/// Encodes bytes as url-safe base64 without padding.
pub fn encode_base64url(bytes: &[u8]) -> String {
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
}

/// Decodes url-safe base64 with or without padding.
fn base64_decode_url(input: &str) -> Result<Vec<u8>, JwtError> {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buffer = 0u32;
    let mut bits = 0u32;
    for byte in input.bytes().filter(|b| *b != b'=') {
        let value = ALPHABET
            .iter()
            .position(|c| *c == byte)
            .ok_or_else(|| JwtError::Shape("payload is not url-safe base64".to_string()))?
            as u32;
        buffer = (buffer << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds an unsecured JWT with the given payload for the tests.
    fn token(payload: &serde_json::Value) -> String {
        let payload = serde_json::to_string(payload).expect("payload serializes");
        format!("header.{}.signature", base64_encode_url(payload.as_bytes()))
    }

    fn base64_encode_url(input: &[u8]) -> String {
        encode_base64url(input)
    }

    #[test]
    fn decodes_the_claims_the_pinned_trailbase_emits() {
        // Shape captured from TrailBase v0.35.10 on the e2e fixture.
        let claims = JwtClaims::decode(&token(&serde_json::json!({
            "sub": "A2rIWFcSTym4bqxjoG0H2Q==",
            "iat": 1798745637,
            "exp": 1798832037,
            "type": 1,
            "provider": 0,
            "email": "probe@example.org",
            "username": null,
            "csrf_token": "zyxYqfEuMTxpZGVNOeu7c2Yf"
        })))
        .expect("claims decode");
        assert_eq!(claims.sub, "A2rIWFcSTym4bqxjoG0H2Q==");
        assert_eq!(claims.email.as_deref(), Some("probe@example.org"));
        assert_eq!(claims.provider, 0);
        assert_eq!(claims.exp, Some(1798832037));
    }

    #[test]
    fn provider_defaults_to_password_when_absent() {
        let claims =
            JwtClaims::decode(&token(&serde_json::json!({ "sub": "abc" }))).expect("claims decode");
        assert_eq!(claims.provider, 0);
        assert_eq!(claims.email, None);
    }

    #[test]
    fn rejects_a_token_without_payload() {
        assert!(JwtClaims::decode("not-a-jwt").is_err());
        assert!(JwtClaims::decode("a..b").is_err());
    }
}
