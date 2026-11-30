//! DPAPI, current-user scope: only this Windows user on this machine can decrypt.

use secrecy::SecretString;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
};

use crate::error::{AppError, AppResult};

fn take(blob: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    let bytes = unsafe { std::slice::from_raw_parts(blob.pbData, blob.cbData as usize).to_vec() };
    unsafe {
        let _ = LocalFree(HLOCAL(blob.pbData.cast()));
    }
    bytes
}

pub fn protect(plain: &str) -> AppResult<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: plain.len() as u32,
        pbData: plain.as_ptr() as *mut u8,
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe {
        CryptProtectData(
            &input,
            PCWSTR::null(),
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out,
        )
    }
    .map_err(|e| AppError::Crypto(e.message()))?;
    Ok(take(out))
}

pub fn unprotect(encrypted: &[u8]) -> AppResult<SecretString> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: encrypted.len() as u32,
        pbData: encrypted.as_ptr() as *mut u8,
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe {
        CryptUnprotectData(
            &input,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out,
        )
    }
    .map_err(|e| AppError::Crypto(e.message()))?;
    let mut bytes = take(out);
    let text = String::from_utf8(std::mem::take(&mut bytes))
        .map_err(|_| AppError::Crypto("not utf-8".into()))?;
    Ok(SecretString::from(text))
}

#[cfg(test)]
mod tests {
    use secrecy::ExposeSecret;

    use super::*;

    #[test]
    fn round_trip() {
        let enc = protect("_|WARNING|_secret-value").unwrap();
        assert!(!enc.windows(6).any(|w| w == b"secret"));
        assert_eq!(
            unprotect(&enc).unwrap().expose_secret(),
            "_|WARNING|_secret-value"
        );
    }

    #[test]
    fn rejects_garbage() {
        assert!(unprotect(b"not dpapi").is_err());
    }
}
