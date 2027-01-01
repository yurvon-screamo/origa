//! Encryption at rest for the TrailBase session tokens in Postgres
//! (AES-256-GCM, the key derived from `SECRET_KEY`). A leaked database dump
//! must not hand over live user sessions.

use aes_gcm::aead::Aead;
use aes_gcm::{Aes256Gcm, KeyInit, Nonce};
use hmac::{Hmac, Mac};
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CipherError {
    #[error("the stored token could not be decrypted")]
    Decrypt,
    #[error("the token could not be encrypted")]
    Encrypt,
}

/// AES-256-GCM under a key derived from `SECRET_KEY` with HKDF-SHA256 (RFC
/// 5869: extract with a zero salt, no info), so the stored key bytes are not
/// the raw hash of the secret. A random nonce per message: fine below 2^32
/// messages per key, far above one row update per login or refresh.
#[derive(Clone)]
pub struct Cipher(Aes256Gcm);

impl std::fmt::Debug for Cipher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Cipher(<key>)")
    }
}

impl Cipher {
    pub fn new(secret_key: &str) -> Self {
        // HKDF-SHA256 extract (RFC 5869): PRK = HMAC-SHA256(salt = 0^32, ikm).
        // A 32-byte key is always valid for HMAC-SHA256; the fallback is the
        // same all-zero key, so the branch is equivalent, not a guess.
        let zero: aes_gcm::aead::generic_array::GenericArray<u8, _> = Default::default();
        let mut mac = <HmacSha256 as KeyInit>::new_from_slice(&[0u8; 32])
            .unwrap_or_else(|_| <HmacSha256 as KeyInit>::new(&zero));
        mac.update(secret_key.as_bytes());
        let prk = mac.finalize().into_bytes();
        Self(Aes256Gcm::new(&prk))
    }

    pub fn encrypt(&self, plaintext: &[u8]) -> Result<Vec<u8>, CipherError> {
        use rand::RngCore;
        let mut nonce_bytes = [0u8; 12];
        rand::rng().fill_bytes(&mut nonce_bytes);
        let ciphertext = self
            .0
            .encrypt(Nonce::from_slice(&nonce_bytes), plaintext)
            .map_err(|_| CipherError::Encrypt)?;
        let mut out = Vec::with_capacity(nonce_bytes.len() + ciphertext.len());
        out.extend_from_slice(&nonce_bytes);
        out.extend_from_slice(&ciphertext);
        Ok(out)
    }

    pub fn decrypt(&self, blob: &[u8]) -> Result<Vec<u8>, CipherError> {
        if blob.len() <= 12 {
            return Err(CipherError::Decrypt);
        }
        let (nonce, ciphertext) = blob.split_at(12);
        self.0
            .decrypt(Nonce::from_slice(nonce), ciphertext)
            .map_err(|_| CipherError::Decrypt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_returns_the_plaintext() {
        let cipher = Cipher::new("local-test-key");
        let blob = cipher.encrypt(b"refresh-token").expect("encrypt");
        assert_eq!(
            cipher.decrypt(&blob).expect("decrypt"),
            b"refresh-token".to_vec()
        );
    }

    #[test]
    fn two_encryptions_differ_and_do_not_leak_the_plaintext() {
        let cipher = Cipher::new("local-test-key");
        let a = cipher.encrypt(b"secret").expect("encrypt");
        let b = cipher.encrypt(b"secret").expect("encrypt");
        assert_ne!(a, b);
        let text = String::from_utf8_lossy(&a);
        assert!(!text.contains("secret"));
    }

    #[test]
    fn a_wrong_key_or_a_truncated_blob_fails_to_decrypt() {
        let cipher = Cipher::new("local-test-key");
        let blob = cipher.encrypt(b"secret").expect("encrypt");
        assert!(Cipher::new("other-key").decrypt(&blob).is_err());
        assert!(cipher.decrypt(&blob[..8]).is_err());
        let mut flipped = blob.clone();
        *flipped.last_mut().expect("non-empty") ^= 1;
        assert!(cipher.decrypt(&flipped).is_err());
    }
}
