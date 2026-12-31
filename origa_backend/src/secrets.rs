//! Encryption at rest for the TrailBase session tokens in Postgres
//! (AES-256-GCM, the key derived from `SECRET_KEY`). A leaked database dump
//! must not hand over live user sessions.

use aes_gcm::aead::Aead;
use aes_gcm::{Aes256Gcm, KeyInit, Nonce};
use sha2::{Digest, Sha256};

#[derive(Debug, thiserror::Error)]
pub enum CipherError {
    #[error("the stored token could not be decrypted")]
    Decrypt,
}

/// A random nonce is fine for AES-GCM below 2^32 messages per key; one row update
/// per login or refresh stays far below that.
#[derive(Clone)]
pub struct Cipher(Aes256Gcm);

impl std::fmt::Debug for Cipher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Cipher(<key>)")
    }
}

impl Cipher {
    pub fn new(secret_key: &str) -> Self {
        let digest = Sha256::digest(secret_key.as_bytes());
        Self(Aes256Gcm::new_from_slice(&digest).expect("SHA-256 yields a 32-byte key"))
    }

    pub fn encrypt(&self, plaintext: &[u8]) -> Vec<u8> {
        use rand::RngCore;
        let mut nonce_bytes = [0u8; 12];
        rand::rng().fill_bytes(&mut nonce_bytes);
        let ciphertext = self
            .0
            .encrypt(Nonce::from_slice(&nonce_bytes), plaintext)
            .expect("AES-GCM encryption of in-memory data does not fail");
        let mut out = Vec::with_capacity(nonce_bytes.len() + ciphertext.len());
        out.extend_from_slice(&nonce_bytes);
        out.extend_from_slice(&ciphertext);
        out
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
        let blob = cipher.encrypt(b"refresh-token");
        assert_eq!(cipher.decrypt(&blob).expect("decrypt"), b"refresh-token");
    }

    #[test]
    fn two_encryptions_differ_and_do_not_leak_the_plaintext() {
        let cipher = Cipher::new("local-test-key");
        let a = cipher.encrypt(b"secret");
        let b = cipher.encrypt(b"secret");
        assert_ne!(a, b);
        let text = String::from_utf8_lossy(&a);
        assert!(!text.contains("secret"));
    }

    #[test]
    fn a_wrong_key_or_a_truncated_blob_fails_to_decrypt() {
        let cipher = Cipher::new("local-test-key");
        let blob = cipher.encrypt(b"secret");
        assert!(Cipher::new("other-key").decrypt(&blob).is_err());
        assert!(cipher.decrypt(&blob[..8]).is_err());
        let mut flipped = blob.clone();
        *flipped.last_mut().expect("non-empty") ^= 1;
        assert!(cipher.decrypt(&flipped).is_err());
    }
}
