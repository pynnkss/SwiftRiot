use base64::Engine;
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB};

/// Encrypts a UTF-8 string using Windows DPAPI (`CryptProtectData`) and returns base64.
pub fn encrypt(data: &str) -> Result<String, String> {
    let bytes = data.as_bytes();
    let mut data_in = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr() as *mut u8,
    };
    let mut data_out = CRYPT_INTEGER_BLOB::default();

    unsafe {
        CryptProtectData(&mut data_in, None, None, None, None, 0, &mut data_out)
            .map_err(|e| format!("CryptProtectData failed: {:?}", e))?;
        let encrypted = std::slice::from_raw_parts(data_out.pbData, data_out.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(data_out.pbData as *mut _)));
        Ok(base64::engine::general_purpose::STANDARD.encode(&encrypted))
    }
}

/// Decrypts a base64-encoded Windows DPAPI payload back into UTF-8.
pub fn decrypt(encrypted_b64: &str) -> Result<String, String> {
    let encrypted_bytes = base64::engine::general_purpose::STANDARD
        .decode(encrypted_b64)
        .map_err(|e| format!("Base64 decode failed: {}", e))?;

    let mut data_in = CRYPT_INTEGER_BLOB {
        cbData: encrypted_bytes.len() as u32,
        pbData: encrypted_bytes.as_ptr() as *mut u8,
    };
    let mut data_out = CRYPT_INTEGER_BLOB::default();

    unsafe {
        CryptUnprotectData(&mut data_in, None, None, None, None, 0, &mut data_out)
            .map_err(|e| format!("CryptUnprotectData failed: {:?}", e))?;
        let decrypted_bytes = std::slice::from_raw_parts(data_out.pbData, data_out.cbData as usize);
        let decrypted = String::from_utf8(decrypted_bytes.to_vec())
            .map_err(|e| format!("UTF-8 decode failed: {}", e))?;
        let _ = LocalFree(Some(HLOCAL(data_out.pbData as *mut _)));
        Ok(decrypted)
    }
}
