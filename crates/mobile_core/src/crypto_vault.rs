use crate::error::MobileCoreError;
use chacha20poly1305::{
    aead::{Aead, KeyInit, Payload},
    ChaCha20Poly1305, Key, Nonce,
};
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SealedPayload {
    pub nonce: Vec<u8>,
    pub ciphertext: Vec<u8>,
    pub key_id: String,
}

/// Derives a 32-byte subkey using HKDF-SHA256 from raw master key material and app context.
pub fn derive_subkey(master_key: &[u8], context: &[u8]) -> Result<[u8; 32], MobileCoreError> {
    if master_key.len() < 16 {
        return Err(MobileCoreError::InvalidInput {
            reason: "master_key must be at least 16 bytes".into(),
        });
    }
    let hk = Hkdf::<Sha256>::new(Some(b"mobilerust-uniffi-v1"), master_key);
    let mut okm = [0u8; 32];
    hk.expand(context, &mut okm)
        .map_err(|e| MobileCoreError::CryptoFailure {
            reason: format!("HKDF expansion failed: {e}"),
        })?;
    Ok(okm)
}

pub fn seal_bytes(
    master_key: &[u8],
    key_id: &str,
    plaintext: &[u8],
    aad: &[u8],
) -> Result<SealedPayload, MobileCoreError> {
    let subkey = derive_subkey(master_key, key_id.as_bytes())?;
    let cipher = ChaCha20Poly1305::new(Key::from_slice(&subkey));
    let mut nonce_bytes = [0u8; 12];
    getrandom::getrandom(&mut nonce_bytes).map_err(|e| MobileCoreError::CryptoFailure {
        reason: format!("CSPRNG failed: {e}"),
    })?;
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(
            nonce,
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .map_err(|e| MobileCoreError::CryptoFailure {
            reason: format!("AEAD encrypt failed: {e}"),
        })?;
    Ok(SealedPayload {
        nonce: nonce_bytes.to_vec(),
        ciphertext,
        key_id: key_id.to_string(),
    })
}

pub fn open_bytes(
    master_key: &[u8],
    sealed: &SealedPayload,
    aad: &[u8],
) -> Result<Vec<u8>, MobileCoreError> {
    if sealed.nonce.len() != 12 {
        return Err(MobileCoreError::InvalidInput {
            reason: format!("nonce must be 12 bytes, got {}", sealed.nonce.len()),
        });
    }
    let subkey = derive_subkey(master_key, sealed.key_id.as_bytes())?;
    let cipher = ChaCha20Poly1305::new(Key::from_slice(&subkey));
    let nonce = Nonce::from_slice(&sealed.nonce);
    cipher
        .decrypt(
            nonce,
            Payload {
                msg: &sealed.ciphertext,
                aad,
            },
        )
        .map_err(|_| MobileCoreError::CryptoFailure {
            reason: "AEAD authentication failed (wrong key, nonce, AAD, or tampered payload)"
                .into(),
        })
}

pub fn sign_hmac_hex(secret: &[u8], message: &[u8]) -> Result<String, MobileCoreError> {
    if secret.is_empty() {
        return Err(MobileCoreError::InvalidInput {
            reason: "HMAC secret cannot be empty".into(),
        });
    }
    let mut mac = <HmacSha256 as Mac>::new_from_slice(secret).map_err(|e| {
        MobileCoreError::CryptoFailure {
            reason: format!("HMAC init failed: {e}"),
        }
    })?;
    mac.update(message);
    let result = mac.finalize().into_bytes();
    Ok(result.iter().map(|b| format!("{b:02x}")).collect())
}

pub fn verify_hmac_hex(
    secret: &[u8],
    message: &[u8],
    expected_hex: &str,
) -> Result<bool, MobileCoreError> {
    if expected_hex.len() != 64 || !expected_hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Ok(false);
    }
    let computed = sign_hmac_hex(secret, message)?;
    // Constant-time comparison across fixed 64 lowercase hex chars
    let mut diff: u8 = 0;
    for (a, b) in computed
        .as_bytes()
        .iter()
        .zip(expected_hex.to_ascii_lowercase().as_bytes().iter())
    {
        diff |= a ^ b;
    }
    Ok(diff == 0)
}

pub fn sha256_hex(data: &[u8]) -> String {
    let digest = Sha256::digest(data);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}
