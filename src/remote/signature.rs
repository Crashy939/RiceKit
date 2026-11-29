// SPDX-License-Identifier: GPL-3.0-or-later
//! Ed25519 signature handling (REMOTE-009/011).

use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use sha2::{Digest, Sha256};

use crate::error::{Result, RiceKitError};

/// Hex-encodes bytes for signature and key files.
pub fn hex(bytes: &[u8]) -> String {
    const TABLE: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(TABLE[(byte >> 4) as usize] as char);
        output.push(TABLE[(byte & 0x0f) as usize] as char);
    }
    output
}

/// Decodes a fixed-length hex string.
fn decode_hex(input: &str, expected: usize, label: &str) -> Result<Vec<u8>> {
    let clean = input.trim();
    if clean.len() != expected * 2 {
        return Err(RiceKitError::Validation(format!(
            "{label} must be {expected} bytes of hex"
        )));
    }
    let mut output = Vec::with_capacity(expected);
    let bytes = clean.as_bytes();
    for pair in bytes.as_chunks::<2>().0 {
        let high = (pair[0] as char)
            .to_digit(16)
            .ok_or_else(|| RiceKitError::Validation(format!("{label} contains invalid hex")))?;
        let low = (pair[1] as char)
            .to_digit(16)
            .ok_or_else(|| RiceKitError::Validation(format!("{label} contains invalid hex")))?;
        output.push((high * 16 + low) as u8);
    }
    Ok(output)
}

/// Stable fingerprint of a public key.
pub fn fingerprint(public_key_hex: &str) -> Result<String> {
    let bytes = decode_hex(public_key_hex, 32, "public key")?;
    Ok(hex(&Sha256::digest(&bytes)))
}

pub fn key_id(public_key_hex: &str) -> Result<String> {
    Ok(fingerprint(public_key_hex)?.chars().take(16).collect())
}

/// Verifies a detached Ed25519 signature over the exact bytes provided.
pub fn verify_detached(public_key_hex: &str, signature_hex: &str, payload: &[u8]) -> Result<bool> {
    let key_bytes = decode_hex(public_key_hex, 32, "public key")?;
    let signature_bytes = decode_hex(signature_hex, 64, "signature")?;
    let mut key_array = [0u8; 32];
    key_array.copy_from_slice(&key_bytes);
    let mut signature_array = [0u8; 64];
    signature_array.copy_from_slice(&signature_bytes);
    let key = VerifyingKey::from_bytes(&key_array)
        .map_err(|error| RiceKitError::Validation(format!("invalid public key: {error}")))?;
    let signature = Signature::from_bytes(&signature_array);
    Ok(key.verify(payload, &signature).is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    #[test]
    fn verifies_and_rejects_modified_payloads() {
        let signing = SigningKey::from_bytes(&[7u8; 32]);
        let public = hex(signing.verifying_key().as_bytes());
        let signature = hex(&signing.sign(b"catalog").to_bytes());
        assert!(verify_detached(&public, &signature, b"catalog").unwrap());
        assert!(!verify_detached(&public, &signature, b"modified").unwrap());
        assert_eq!(key_id(&public).unwrap().len(), 16);
    }
}
