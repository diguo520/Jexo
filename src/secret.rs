//! API keys at rest: DPAPI on Windows, so settings.json holds only ciphertext.

#[cfg(windows)]
pub fn protect(plain: &str) -> String {
    if plain.is_empty() {
        return String::new();
    }
    match encrypt(plain) {
        Some(bytes) => format!("dpapi:{}", hex(&bytes)),
        None => plain.to_string(),
    }
}

#[cfg(not(windows))]
pub fn protect(plain: &str) -> String {
    plain.to_string()
}

#[cfg(windows)]
pub fn unprotect(stored: &str) -> String {
    match stored.strip_prefix("dpapi:") {
        Some(encoded) => dehex(encoded).and_then(|b| decrypt(&b)).unwrap_or_default(),
        None => stored.to_string(),
    }
}

#[cfg(not(windows))]
pub fn unprotect(stored: &str) -> String {
    stored.to_string()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn dehex(s: &str) -> Option<Vec<u8>> {
    (s.len() % 2 == 0).then(|| (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16)).collect::<Result<Vec<_>, _>>().ok()).flatten()
}

#[cfg(windows)]
fn encrypt(plain: &str) -> Option<Vec<u8>> {
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Cryptography::{CRYPT_INTEGER_BLOB, CryptProtectData};
    let bytes = plain.as_bytes();
    let input = CRYPT_INTEGER_BLOB { cbData: bytes.len() as u32, pbData: bytes.as_ptr() as *mut u8 };
    let mut output = CRYPT_INTEGER_BLOB::default();
    unsafe { CryptProtectData(&input, windows::core::PCWSTR::null(), None, None, None, 0, &mut output).ok()? };
    let data = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) }.to_vec();
    unsafe { LocalFree(Some(HLOCAL(output.pbData.cast()))) };
    Some(data)
}

#[cfg(windows)]
fn decrypt(bytes: &[u8]) -> Option<String> {
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Cryptography::{CRYPT_INTEGER_BLOB, CryptUnprotectData};
    let input = CRYPT_INTEGER_BLOB { cbData: bytes.len() as u32, pbData: bytes.as_ptr() as *mut u8 };
    let mut output = CRYPT_INTEGER_BLOB::default();
    unsafe { CryptUnprotectData(&input, None, None, None, None, 0, &mut output).ok()? };
    let data = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) }.to_vec();
    unsafe { LocalFree(Some(HLOCAL(output.pbData.cast()))) };
    String::from_utf8(data).ok()
}
