use base64::engine::general_purpose::STANDARD;
use base64::Engine;

const DPAPI_PREFIX: &str = "dpapi:v1:";

/// Returns a masked UI hint (never revealing the full API key).
pub fn mask_secret(secret: &str) -> String {
    let trimmed = secret.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() >= 8 {
        let tail: String = chars[chars.len() - 4..].iter().collect();
        format!("••••{tail}")
    } else {
        "••••••".to_string()
    }
}

/// Encrypts a secret at rest using Windows DPAPI (`CryptProtectData`), bound to the current Windows user.
pub fn protect_secret(plaintext: &str) -> Result<String, String> {
    let trimmed = plaintext.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    if trimmed.starts_with(DPAPI_PREFIX) {
        return Ok(trimmed.to_string());
    }

    #[cfg(target_os = "windows")]
    {
        use std::ffi::c_void;
        use windows::core::PCWSTR;
        use windows::Win32::Foundation::{LocalFree, HLOCAL};
        use windows::Win32::Security::Cryptography::{
            CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
        };

        let mut input_bytes = trimmed.as_bytes().to_vec();
        let in_blob = CRYPT_INTEGER_BLOB {
            cbData: u32::try_from(input_bytes.len()).map_err(|_| "Secret too long".to_string())?,
            pbData: input_bytes.as_mut_ptr(),
        };
        let mut out_blob = CRYPT_INTEGER_BLOB::default();
        let entropy_bytes = b"AuraIsland::AskSecret::v1";
        let entropy_blob = CRYPT_INTEGER_BLOB {
            cbData: entropy_bytes.len() as u32,
            pbData: entropy_bytes.as_ptr() as *mut u8,
        };

        let res = unsafe {
            CryptProtectData(
                &in_blob,
                PCWSTR::null(),
                Some(&entropy_blob),
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
        };

        input_bytes.fill(0);

        res.map_err(|e| format!("Failed to protect secret with Windows DPAPI: {e}"))?;

        let cipher = unsafe {
            let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
            let encoded = STANDARD.encode(slice);
            let _ = LocalFree(Some(HLOCAL(out_blob.pbData as *mut c_void)));
            encoded
        };

        Ok(format!("{DPAPI_PREFIX}{cipher}"))
    }

    #[cfg(not(target_os = "windows"))]
    {
        Err("OS credential encryption requires Windows DPAPI".to_string())
    }
}

/// Decrypts a DPAPI-protected secret for in-memory backend use only.
pub fn unprotect_secret(stored: &str) -> Result<String, String> {
    let trimmed = stored.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    let Some(b64) = trimmed.strip_prefix(DPAPI_PREFIX) else {
        // Legacy plaintext stored prior to DPAPI hardening: return once in memory cleanly.
        return Ok(trimmed.to_string());
    };

    #[cfg(target_os = "windows")]
    {
        use std::ffi::c_void;
        use windows::Win32::Foundation::{LocalFree, HLOCAL};
        use windows::Win32::Security::Cryptography::{
            CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
        };

        let mut cipher_bytes = STANDARD
            .decode(b64)
            .map_err(|_| "Corrupted protected secret encoding".to_string())?;
        let in_blob = CRYPT_INTEGER_BLOB {
            cbData: u32::try_from(cipher_bytes.len())
                .map_err(|_| "Protected secret too large".to_string())?,
            pbData: cipher_bytes.as_mut_ptr(),
        };
        let mut out_blob = CRYPT_INTEGER_BLOB::default();
        let entropy_bytes = b"AuraIsland::AskSecret::v1";
        let entropy_blob = CRYPT_INTEGER_BLOB {
            cbData: entropy_bytes.len() as u32,
            pbData: entropy_bytes.as_ptr() as *mut u8,
        };

        let res = unsafe {
            CryptUnprotectData(
                &in_blob,
                None,
                Some(&entropy_blob),
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
        };
        res.map_err(|e| format!("Failed to decrypt protected secret: {e}"))?;

        let plain = unsafe {
            let slice = std::slice::from_raw_parts_mut(out_blob.pbData, out_blob.cbData as usize);
            let s = String::from_utf8(slice.to_vec())
                .map_err(|_| "Protected secret is not valid UTF-8".to_string());
            slice.fill(0);
            let _ = LocalFree(Some(HLOCAL(out_blob.pbData as *mut c_void)));
            s
        }?;

        Ok(plain)
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = b64;
        Err("OS credential decryption requires Windows DPAPI".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mask_secret_never_exposes_prefix() {
        assert_eq!(mask_secret(""), "");
        assert_eq!(mask_secret("short"), "••••••");
        assert_eq!(mask_secret("sk-live-secret-9876"), "••••9876");
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn test_dpapi_roundtrip_hides_plaintext() {
        let secret = "sk-test-aura-12345678";
        let encrypted = protect_secret(secret).expect("dpapi encrypt");
        assert!(encrypted.starts_with(DPAPI_PREFIX));
        assert!(!encrypted.contains(secret));

        let decrypted = unprotect_secret(&encrypted).expect("dpapi decrypt");
        assert_eq!(decrypted, secret);
    }
}
