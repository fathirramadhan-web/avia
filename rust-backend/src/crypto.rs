

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::Engine;
use sha2::{Digest, Sha256};

pub fn key_from_app_key(app_key: &str) -> [u8; 32] {
    let raw = app_key.strip_prefix("base64:").unwrap_or(app_key);
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(raw)
        .unwrap_or_else(|_| raw.as_bytes().to_vec());
    let mut key = [0u8; 32];
    if decoded.len() == 32 {
        key.copy_from_slice(&decoded);
    } else {

        key.copy_from_slice(&Sha256::digest(&decoded));
    }
    key
}

pub fn encrypt(key: &[u8; 32], plaintext: &str) -> String {
    let cipher = Aes256Gcm::new(key.into());
    let mut nonce_bytes = [0u8; 12];
    rand::RngCore::fill_bytes(&mut rand::thread_rng(), &mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ct = cipher
        .encrypt(nonce, plaintext.as_bytes())
        .expect("enkripsi gagal");
    let mut out = nonce_bytes.to_vec();
    out.extend_from_slice(&ct);
    base64::engine::general_purpose::STANDARD.encode(out)
}

pub fn decrypt(key: &[u8; 32], payload: &str) -> Option<String> {
    let data = base64::engine::general_purpose::STANDARD.decode(payload).ok()?;
    if data.len() < 13 {
        return None;
    }
    let (nonce_bytes, ct) = data.split_at(12);
    let cipher = Aes256Gcm::new(key.into());
    let pt = cipher.decrypt(Nonce::from_slice(nonce_bytes), ct).ok()?;
    String::from_utf8(pt).ok()
}

pub fn redact(text: &str) -> String {
    const MARKERS: [&str; 9] = [
        "Bearer ", "x-goog-api-key:", "sk-or-v1-", "AIza", "act.", "rft.",
        "client_secret=", "access_token=", "refresh_token=",
    ];
    let mut out = text.to_string();
    for marker in MARKERS {
        let mut from = 0usize;
        while let Some(pos) = out[from..].find(marker) {
            let start = from + pos + marker.len();
            let end = out[start..]
                .find(|c: char| c.is_whitespace() || c == '&' || c == '"' || c == ',')
                .map(|e| start + e)
                .unwrap_or(out.len());
            if end > start {
                out.replace_range(start..end, "[REDACTED]");
                from = start + 10;
            } else {
                from = end + 1;
            }
            if from >= out.len() {
                break;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn encrypt_decrypt_roundtrip() {
        let key = key_from_app_key("base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=");
        let payload = encrypt(&key, "sk-or-v1-rahasia");
        assert_ne!(payload, "sk-or-v1-rahasia");
        assert_eq!(decrypt(&key, &payload).unwrap(), "sk-or-v1-rahasia");
    }
    #[test]
    fn redact_hides_secrets() {
        let out = redact("Bearer abc123 dan x-goog-api-key: AIzaXYZ dan key=rahasia");
        assert!(!out.contains("abc123"));
        assert!(!out.contains("AIzaXYZ"));
        assert!(out.contains("[REDACTED]"));
    }
}

